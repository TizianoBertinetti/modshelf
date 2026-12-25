//! Cambios sobre archivos de Mods. Toda escritura sigue el mismo orden:
//! 1. se escribe el archivo nuevo al lado, con una extensión que el juego no carga;
//! 2. el original se mueve a la carpeta de copias de seguridad (fuera de Mods);
//! 3. el nuevo toma el nombre del original.
//!
//! Si algo falla en el paso 3, el original vuelve a su lugar.

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use dbpf::{copy_filtered, IndexEntry, Package, ResourceKey};

use crate::index::index_with_resources;

#[derive(Debug)]
pub enum EditError {
    /// Un ítem pedido ya no está en el archivo (cambió desde el último escaneo).
    ItemNotFound(ResourceKey),
    Io(std::io::Error),
    Package(dbpf::Error),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ItemNotFound(k) => write!(f, "el ítem {k} ya no está en el archivo; volvé a escanear"),
            Self::Io(e) => write!(f, "{e}"),
            Self::Package(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for EditError {}

impl From<std::io::Error> for EditError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<dbpf::Error> for EditError {
    fn from(e: dbpf::Error) -> Self {
        Self::Package(e)
    }
}

pub type EditResult<T> = Result<T, EditError>;

/// Resultado de quitar ítems de un archivo.
#[derive(Debug, Clone)]
pub struct Removal {
    pub removed_items: usize,
    pub removed_resources: usize,
    /// Recursos que usaban los ítems quitados pero que siguen porque otro ítem también los usa.
    pub kept_shared: usize,
    pub size_before: u64,
    /// 0 si el archivo quedó vacío y se sacó de Mods.
    pub size_after: u64,
    /// Dónde quedó el original.
    pub backup: PathBuf,
}

/// Segundos desde 1970 (UTC).
pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Fecha y hora UTC en formato `2026-11-26_153012`, sin dependencias.
pub fn stamp() -> String {
    stamp_at(unix_now())
}

/// [`stamp`] para un momento dado. Las carpetas de copias se llaman así, y se ordenan solas.
pub(crate) fn stamp_at(secs: u64) -> String {
    let secs = secs as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Algoritmo de Howard Hinnant: días desde 1970 a fecha civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}_{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Mueve un archivo; si `rename` no puede (otra unidad), copia y borra.
/// Nunca pisa: si `to` ya existe, falla (así una copia de seguridad no se pierde).
pub(crate) fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.symlink_metadata().is_ok() {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("ya existe {}", to.display())));
    }
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            std::fs::copy(from, to)?;
            // Si el original no se puede sacar, se borra la copia recién hecha: queda como estaba.
            std::fs::remove_file(from).inspect_err(|_| {
                let _ = std::fs::remove_file(to);
            })
        }
    }
}

/// Ruta de copia de seguridad para `rel` (relativa a Mods) dentro de `backup_root`.
pub fn backup_path(backup_root: &Path, rel: &str) -> PathBuf {
    let mut p = backup_root.join(stamp());
    for part in rel.split(['\\', '/']) {
        p.push(part);
    }
    // Si ya existe (dos cambios en el mismo segundo), se agrega un número.
    let mut candidate = p.clone();
    let mut n = 2;
    while candidate.exists() {
        candidate = p.with_file_name(format!("{} ({n})", p.file_name().unwrap().to_string_lossy()));
        n += 1;
    }
    candidate
}

/// Ítems elegidos de un archivo y sus recursos.
struct Selection {
    /// Recursos que salen del archivo: los de los ítems que ningún ítem que queda usa.
    gone: HashSet<ResourceKey>,
    /// Todos los recursos de los ítems elegidos (incluye los compartidos).
    all: HashSet<ResourceKey>,
    items: usize,
    shared: usize,
}

/// Busca los ítems cuyo recurso raíz es `roots` (cualquiera de sus swatches).
fn select_items(path: &Path, roots: &[ResourceKey]) -> EditResult<Selection> {
    let (index, lists) = index_with_resources(path)?;
    let wanted: HashSet<ResourceKey> = roots.iter().copied().collect();
    let mut found = HashSet::new();
    let (mut gone, mut kept) = (HashSet::new(), HashSet::new());
    for (item, res) in index.items.iter().zip(&lists) {
        // Un ítem se identifica por cualquiera de sus swatches: así sirve aunque cambie el orden.
        let hit = item.swatches.iter().map(|s| s.casp).find(|k| wanted.contains(k));
        match hit {
            Some(k) => {
                found.insert(k);
                gone.extend(res.iter().copied());
            }
            None => kept.extend(res.iter().copied()),
        }
    }
    if let Some(missing) = roots.iter().find(|k| !found.contains(k)) {
        return Err(EditError::ItemNotFound(*missing));
    }
    let all = gone.clone();
    let shared = gone.intersection(&kept).count();
    gone.retain(|k| !kept.contains(k));
    Ok(Selection { gone, all, items: found.len(), shared })
}
/// Quita ítems de un `.package`. El original queda en `backup`.
pub fn remove_items(path: &Path, rel: &str, roots: &[ResourceKey], backup_root: &Path) -> EditResult<Removal> {
    let size_before = std::fs::metadata(path)?.len();
    let Selection { gone, items: removed_items, shared: kept_shared, .. } = select_items(path, roots)?;

    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".modshelf-tmp");
    let tmp = PathBuf::from(tmp);
    let remaining = {
        let mut pkg = Package::open(path)?;
        let n = copy_filtered(&mut pkg, |e| !gone.contains(&e.key), &tmp);
        match n {
            Ok(n) => n,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e.into());
            }
        }
    };

    // No quedó nada: el archivo sale de Mods. El temporal vacío se borra antes de tocar el original:
    // si algo lo tiene tomado (un antivirus), el cambio falla sin haber movido nada.
    if remaining == 0 {
        std::fs::remove_file(&tmp)?;
    }
    let backup = backup_path(backup_root, rel);
    if let Err(e) = move_file(path, &backup) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    let size_after = if remaining == 0 {
        0
    } else {
        if let Err(e) = std::fs::rename(&tmp, path) {
            let _ = move_file(&backup, path);
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        std::fs::metadata(path)?.len()
    };
    Ok(Removal { removed_items, removed_resources: gone.len(), kept_shared, size_before, size_after, backup })
}

/// Resultado de cambiar "permitir en Sims al azar".
#[derive(Debug)]
pub struct RandomChange {
    /// Partes (CASP) que cambiaron.
    pub changed: usize,
    pub backup: PathBuf,
}

/// Permite (`allow`) o impide que el juego use estas prendas al crear Sims al azar
/// (bits `AllowForRandom` y `AllowForLiveRandom` de cada CASP, en todos sus colores).
/// El original queda completo en `backup`; el resto del archivo se copia tal cual.
pub fn set_random(path: &Path, rel: &str, roots: &[ResourceKey], allow: bool, backup_root: &Path) -> EditResult<RandomChange> {
    let (index, _) = index_with_resources(path)?;
    let wanted: HashSet<ResourceKey> = roots.iter().copied().collect();
    let mut casps: HashSet<ResourceKey> = HashSet::new();
    for item in &index.items {
        if item.swatches.iter().any(|s| wanted.contains(&s.casp)) {
            casps.extend(item.swatches.iter().map(|s| s.casp));
        }
    }
    if let Some(missing) = roots.iter().find(|k| !casps.contains(k)) {
        return Err(EditError::ItemNotFound(*missing));
    }
    let bits = dbpf::PARM_ALLOW_RANDOM | dbpf::PARM_ALLOW_LIVE_RANDOM;

    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".modshelf-tmp");
    let tmp = PathBuf::from(tmp);
    let write = || -> EditResult<(usize, usize)> {
        let mut pkg = Package::open(path)?;
        let entries: Vec<IndexEntry> =
            pkg.entries().iter().filter(|e| e.compression != dbpf::Compression::Deleted).cloned().collect();
        let mut w = dbpf::StreamWriter::create(&tmp)?;
        let (mut changed, mut unreadable) = (0, 0);
        for e in &entries {
            if casps.contains(&e.key) {
                let mut data = pkg.read(e)?;
                // Solo si se entendió toda la estructura: si no, la posición podría no ser la correcta.
                let off = dbpf::parse_casp(&data).ok().filter(|c| c.fully_parsed).and_then(|c| c.parm_flags_offset);
                if off.is_none() {
                    unreadable += 1;
                }
                if let Some(off) = off {
                    let old = data[off];
                    let new = if allow { old | bits } else { old & !bits };
                    if new != old {
                        data[off] = new;
                        changed += 1;
                        w.add(&dbpf::RawResource::compressed(e.key, &data))?;
                        continue;
                    }
                }
            }
            w.copy_from(&mut pkg, e)?;
        }
        w.finish()?;
        Ok((changed, unreadable))
    };
    let (changed, unreadable) = match write() {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };
    if changed == 0 {
        let _ = std::fs::remove_file(&tmp);
        return Err(EditError::Io(std::io::Error::other(if unreadable > 0 {
            "no pudimos leer bien la estructura de esas prendas, así que no se cambió nada"
        } else if allow {
            "esas prendas ya se usan en Sims al azar"
        } else {
            "esas prendas ya no se usan en Sims al azar"
        })));
    }
    let backup = backup_path(backup_root, rel);
    if let Err(e) = move_file(path, &backup) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = move_file(&backup, path);
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(RandomChange { changed, backup })
}

/// Lugar en `dir` para apartar lo que hay hoy en `rel`, sin pisar un `.deshecho` anterior.
fn aside_path(dir: &Path, rel: &str) -> PathBuf {
    let mut name = rel_in(dir, rel).into_os_string();
    name.push(".deshecho");
    let base = PathBuf::from(&name);
    let mut candidate = base.clone();
    let mut n = 2;
    while candidate.exists() {
        let mut next = base.as_os_str().to_owned();
        next.push(format!(" ({n})"));
        candidate = PathBuf::from(next);
        n += 1;
    }
    candidate
}

/// Mueve y lo anota en `done`, para poder volver atrás.
fn move_logged(from: &Path, to: &Path, done: &mut Vec<(PathBuf, PathBuf)>) -> std::io::Result<()> {
    move_file(from, to)?;
    done.push((from.to_path_buf(), to.to_path_buf()));
    Ok(())
}

fn move_back(done: &[(PathBuf, PathBuf)]) {
    for (from, to) in done.iter().rev() {
        let _ = move_file(to, from);
    }
}

// ---------------------------------------------------------------- Combinar

/// Claves que están en más de un archivo de los que se van a combinar, agrupadas por
/// el conjunto de archivos que las tienen (índices en la lista de entrada).
#[derive(Debug, Clone, PartialEq)]
pub struct DupGroup {
    pub files: Vec<usize>,
    pub keys: Vec<ResourceKey>,
}

/// Archivo que participa en una combinación.
#[derive(Debug, Clone)]
pub struct MergeInput {
    pub path: PathBuf,
    /// Relativa a Mods.
    pub rel: String,
}

#[derive(Debug, Clone)]
pub struct MergeOutcome {
    pub resources: usize,
    pub size: u64,
    /// Copias de recursos repetidos que no entraron.
    pub dropped_duplicates: usize,
    /// Archivos que salieron de Mods: (ruta relativa, copia de seguridad).
    pub moved: Vec<(String, PathBuf)>,
    /// Archivo nuevo creado (ruta relativa), si el destino no existía.
    pub created: Vec<String>,
}

/// Lee solo los índices y devuelve las claves repetidas entre archivos.
pub fn plan_merge(inputs: &[PathBuf]) -> EditResult<Vec<DupGroup>> {
    let mut owners: std::collections::HashMap<ResourceKey, Vec<usize>> = std::collections::HashMap::new();
    for (i, path) in inputs.iter().enumerate() {
        let pkg = Package::open(path)?;
        for e in pkg.entries().iter().filter(|e| e.compression != dbpf::Compression::Deleted) {
            let v = owners.entry(e.key).or_default();
            if v.last() != Some(&i) {
                v.push(i);
            }
        }
    }
    let mut groups: std::collections::BTreeMap<Vec<usize>, Vec<ResourceKey>> = std::collections::BTreeMap::new();
    for (k, files) in owners {
        if files.len() > 1 {
            groups.entry(files).or_default().push(k);
        }
    }
    Ok(groups
        .into_iter()
        .map(|(files, mut keys)| {
            keys.sort();
            DupGroup { files, keys }
        })
        .collect())
}

/// Carpeta nueva y única para las copias de un cambio.
pub(crate) fn new_backup_dir(backup_root: &Path) -> PathBuf {
    let base = backup_root.join(stamp());
    let mut dir = base.clone();
    let mut n = 2;
    while dir.exists() {
        dir = PathBuf::from(format!("{} ({n})", base.display()));
        n += 1;
    }
    dir
}

pub(crate) fn rel_in(dir: &Path, rel: &str) -> PathBuf {
    let mut p = dir.to_path_buf();
    for part in rel.split(['\\', '/']) {
        p.push(part);
    }
    p
}

/// Combina `inputs` en `target`. Si `target_exists`, `inputs[0]` es el destino y se reescribe;
/// si no, se crea. Cuando una clave está en varios archivos, gana el elegido en `winners`
/// para ese grupo de archivos (como lo devolvió [`plan_merge`]) o, si no se eligió, el primero.
/// Todos los archivos de entrada salen de Mods a la carpeta de copias.
pub fn merge(
    inputs: &[MergeInput],
    target: &MergeInput,
    target_exists: bool,
    winners: &[(Vec<usize>, usize)],
    backup_root: &Path,
) -> EditResult<MergeOutcome> {
    let other = |msg: &str| EditError::Io(std::io::Error::other(msg.to_string()));
    if inputs.len() < 2 {
        return Err(other("hacen falta al menos dos archivos para combinar"));
    }
    let unique: HashSet<&Path> = inputs.iter().map(|i| i.path.as_path()).collect();
    if unique.len() != inputs.len() {
        return Err(other("un archivo aparece dos veces"));
    }
    if target_exists && inputs[0].path != target.path {
        return Err(other("el destino tiene que ser el primer archivo"));
    }
    if !target_exists && target.path.exists() {
        return Err(other("ya existe un archivo con ese nombre en la carpeta"));
    }

    // Dueño de cada clave.
    let groups = plan_merge(&inputs.iter().map(|i| i.path.clone()).collect::<Vec<_>>())?;
    let mut owner: std::collections::HashMap<ResourceKey, usize> = std::collections::HashMap::new();
    let mut dropped = 0;
    for g in &groups {
        let w = winners.iter().find(|(files, _)| files == &g.files).map_or(g.files[0], |(_, w)| *w);
        if !g.files.contains(&w) {
            return Err(other("la versión elegida no está entre los archivos del grupo"));
        }
        for k in &g.keys {
            owner.insert(*k, w);
        }
        dropped += g.keys.len() * (g.files.len() - 1);
    }

    if let Some(dir) = target.path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = target.path.as_os_str().to_owned();
    tmp.push(".modshelf-tmp");
    let tmp = PathBuf::from(tmp);
    let written = (|| -> EditResult<usize> {
        let mut w = dbpf::StreamWriter::create(&tmp)?;
        let mut seen = HashSet::new();
        for (i, input) in inputs.iter().enumerate() {
            let mut pkg = Package::open(&input.path)?;
            let entries = pkg.entries().to_vec();
            for e in entries.iter().filter(|e| e.compression != dbpf::Compression::Deleted) {
                if owner.get(&e.key).is_some_and(|&o| o != i) || !seen.insert(e.key) {
                    continue;
                }
                w.copy_from(&mut pkg, e)?;
            }
        }
        Ok(w.finish()?)
    })();
    let resources = match written {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };

    // Los originales salen de Mods. Si algo falla, todo vuelve a su lugar.
    let dir = new_backup_dir(backup_root);
    let mut moved: Vec<(String, PathBuf)> = Vec::new();
    let rollback = |moved: &[(String, PathBuf)], inputs: &[MergeInput]| {
        for (rel, b) in moved {
            if let Some(inp) = inputs.iter().find(|i| &i.rel == rel) {
                let _ = move_file(b, &inp.path);
            }
        }
        let _ = std::fs::remove_file(&tmp);
    };
    for inp in inputs {
        let b = rel_in(&dir, &inp.rel);
        if let Err(e) = move_file(&inp.path, &b) {
            rollback(&moved, inputs);
            return Err(e.into());
        }
        moved.push((inp.rel.clone(), b));
    }
    if let Err(e) = std::fs::rename(&tmp, &target.path) {
        rollback(&moved, inputs);
        return Err(e.into());
    }
    let size = std::fs::metadata(&target.path)?.len();
    Ok(MergeOutcome {
        resources,
        size,
        dropped_duplicates: dropped,
        moved,
        created: if target_exists { Vec::new() } else { vec![target.rel.clone()] },
    })
}

/// Deshace un cambio: saca de Mods el archivo creado (si hubo) y devuelve cada copia a su lugar.
/// Lo que se saca de Mods queda con el sufijo `.deshecho` en una carpeta de copias **de hoy**, no en
/// la del cambio original: así «borrar las de más de N días» no se lleva algo recién apartado.
/// Todo o nada: si un paso falla, lo ya movido vuelve atrás y se puede reintentar.
pub fn undo_change(mods: &Path, restores: &[(String, PathBuf)], created: &[String], backup_root: &Path) -> EditResult<()> {
    for (_, b) in restores {
        if !b.is_file() {
            return Err(EditError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "falta una copia de seguridad")));
        }
    }
    let aside_dir = new_backup_dir(backup_root);
    let mut done = Vec::new();
    let result = (|| -> std::io::Result<()> {
        for rel in created {
            let path = rel_in(mods, rel);
            // Si el creado también es un destino a restaurar, se aparta en el paso siguiente.
            if path.exists() && !restores.iter().any(|(r, _)| r == rel) {
                move_logged(&path, &aside_path(&aside_dir, rel), &mut done)?;
            }
        }
        for (rel, backup) in restores {
            let path = rel_in(mods, rel);
            if path.exists() {
                move_logged(&path, &aside_path(&aside_dir, rel), &mut done)?;
            }
            move_logged(backup, &path, &mut done)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        move_back(&done);
        // Que un intento fallido no deje una carpeta de copias vacía.
        for (_, to) in done.iter().filter(|(_, to)| to.starts_with(&aside_dir)) {
            let mut dir = to.parent();
            while let Some(d) = dir.filter(|d| d.starts_with(&aside_dir) && std::fs::remove_dir(d).is_ok()) {
                dir = d.parent();
            }
        }
        return Err(e.into());
    }
    // Las carpetas que quedaron vacías al sacar lo creado se borran (solo si están vacías).
    for rel in created {
        let mut dir = rel_in(mods, rel).parent().map(Path::to_path_buf);
        while let Some(d) = dir {
            if d == mods || !d.starts_with(mods) || std::fs::remove_dir(&d).is_err() {
                break;
            }
            dir = d.parent().map(Path::to_path_buf);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------- Resolver conflictos

/// Resultado de sacar claves repetidas de varios archivos.
#[derive(Debug, Clone)]
pub struct DropOutcome {
    /// Archivos reescritos o sacados de Mods: (ruta relativa, copia del original).
    pub moved: Vec<(String, PathBuf)>,
    pub removed_resources: usize,
    pub removed_items: usize,
    /// Archivos que quedaron vacíos y salieron de Mods.
    pub emptied: Vec<String>,
}

/// Qué recursos salen de un archivo al sacarle `keys`: esas claves, y además los recursos
/// de los ítems definidos por esas claves que ningún otro ítem del archivo usa.
fn plan_drop(path: &Path, keys: &HashSet<ResourceKey>) -> EditResult<(HashSet<ResourceKey>, usize)> {
    let (index, lists) = index_with_resources(path)?;
    let (mut gone, mut kept) = (HashSet::new(), HashSet::new());
    let mut items = 0;
    for (item, res) in index.items.iter().zip(&lists) {
        // Si solo algunos colores están repetidos, el ítem se queda con los que no están en ningún otro lado
        if !item.swatches.is_empty() && item.swatches.iter().all(|s| keys.contains(&s.casp)) {
            items += 1;
            gone.extend(res.iter().copied());
        } else {
            kept.extend(res.iter().copied());
        }
    }
    gone.retain(|k| !kept.contains(k));
    // Las claves repetidas salen aunque otro ítem de este archivo las use: el juego las
    // sigue encontrando en el archivo que se conserva.
    let pkg = Package::open(path)?;
    gone.extend(pkg.entries().iter().map(|e| e.key).filter(|k| keys.contains(k)));
    Ok((gone, items))
}

/// Saca de cada archivo sus claves. Todos los cambios se preparan antes de mover nada;
/// si uno falla, no se toca ningún archivo.
pub fn drop_keys(files: &[(MergeInput, HashSet<ResourceKey>)], backup_root: &Path) -> EditResult<DropOutcome> {
    struct Prepared {
        input: MergeInput,
        tmp: PathBuf,
        remaining: usize,
    }
    let mut prepared: Vec<Prepared> = Vec::new();
    let cleanup = |prepared: &[Prepared]| {
        for p in prepared {
            let _ = std::fs::remove_file(&p.tmp);
        }
    };
    let (mut removed_resources, mut removed_items) = (0, 0);
    for (input, keys) in files {
        let step = (|| -> EditResult<Prepared> {
            let (gone, items) = plan_drop(&input.path, keys)?;
            removed_resources += gone.len();
            removed_items += items;
            let mut tmp = input.path.as_os_str().to_owned();
            tmp.push(".modshelf-tmp");
            let tmp = PathBuf::from(tmp);
            let mut pkg = Package::open(&input.path)?;
            let remaining = copy_filtered(&mut pkg, |e| !gone.contains(&e.key), &tmp)?;
            Ok(Prepared { input: input.clone(), tmp, remaining })
        })();
        match step {
            Ok(p) => prepared.push(p),
            Err(e) => {
                cleanup(&prepared);
                return Err(e);
            }
        }
    }

    let dir = new_backup_dir(backup_root);
    let mut moved: Vec<(String, PathBuf)> = Vec::new();
    let mut emptied = Vec::new();
    let rollback = |moved: &[(String, PathBuf)], prepared: &[Prepared]| {
        for (rel, b) in moved {
            if let Some(p) = prepared.iter().find(|p| &p.input.rel == rel) {
                let _ = std::fs::remove_file(&p.input.path);
                let _ = move_file(b, &p.input.path);
            }
        }
        cleanup(prepared);
    };
    for p in &prepared {
        let b = rel_in(&dir, &p.input.rel);
        if let Err(e) = move_file(&p.input.path, &b) {
            rollback(&moved, &prepared);
            return Err(e.into());
        }
        moved.push((p.input.rel.clone(), b));
        let placed = if p.remaining == 0 {
            emptied.push(p.input.rel.clone());
            std::fs::remove_file(&p.tmp)
        } else {
            std::fs::rename(&p.tmp, &p.input.path)
        };
        if let Err(e) = placed {
            rollback(&moved, &prepared);
            return Err(e.into());
        }
    }
    Ok(DropOutcome { moved, removed_resources, removed_items, emptied })
}
// ---------------------------------------------------------------- Mover y extraer

#[derive(Debug, Clone)]
pub struct MoveOutcome {
    pub items: usize,
    /// Recursos que entraron al destino.
    pub added: usize,
    /// Recursos que el destino ya tenía (se dejó su copia).
    pub already_there: usize,
    /// Si el origen quedó vacío y salió de Mods.
    pub source_emptied: bool,
    pub moved: Vec<(String, PathBuf)>,
    pub created: Vec<String>,
}

/// Mueve ítems de `src` a `dest`. Si `dest_exists`, se reescribe con los recursos nuevos al
/// final (si ya tenía una clave, se queda la suya); si no, se crea con solo esos ítems
/// (eso es "extraer"). Del origen salen los recursos que ningún ítem que queda usa.
pub fn move_items(
    src: &MergeInput,
    roots: &[ResourceKey],
    dest: &MergeInput,
    dest_exists: bool,
    backup_root: &Path,
) -> EditResult<MoveOutcome> {
    let other = |msg: &str| EditError::Io(std::io::Error::other(msg.to_string()));
    if src.path == dest.path {
        return Err(other("el origen y el destino son el mismo archivo"));
    }
    if !dest_exists && dest.path.exists() {
        return Err(other("ya existe un archivo con ese nombre en la carpeta"));
    }
    let sel = select_items(&src.path, roots)?;

    let tmp_of = |p: &Path| {
        let mut t = p.as_os_str().to_owned();
        t.push(".modshelf-tmp");
        PathBuf::from(t)
    };
    let (src_tmp, dest_tmp) = (tmp_of(&src.path), tmp_of(&dest.path));
    let cleanup = || {
        let _ = std::fs::remove_file(&src_tmp);
        let _ = std::fs::remove_file(&dest_tmp);
    };

    let prepared = (|| -> EditResult<(usize, usize, usize)> {
        if let Some(dir) = dest.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut w = dbpf::StreamWriter::create(&dest_tmp)?;
        let mut have = HashSet::new();
        if dest_exists {
            let mut d = Package::open(&dest.path)?;
            let entries = d.entries().to_vec();
            for e in entries.iter().filter(|e| e.compression != dbpf::Compression::Deleted) {
                if have.insert(e.key) {
                    w.copy_from(&mut d, e)?;
                }
            }
        }
        let mut s = Package::open(&src.path)?;
        let entries = s.entries().to_vec();
        let (mut added, mut already) = (0, 0);
        for e in entries.iter().filter(|e| e.compression != dbpf::Compression::Deleted && sel.all.contains(&e.key)) {
            if have.insert(e.key) {
                w.copy_from(&mut s, e)?;
                added += 1;
            } else {
                already += 1;
            }
        }
        w.finish()?;
        let remaining = copy_filtered(&mut s, |e| !sel.gone.contains(&e.key), &src_tmp)?;
        Ok((added, already, remaining))
    })();
    let (added, already_there, remaining) = match prepared {
        Ok(x) => x,
        Err(e) => {
            cleanup();
            return Err(e);
        }
    };

    let dir = new_backup_dir(backup_root);
    let mut moved: Vec<(String, PathBuf)> = Vec::new();
    let mut targets = vec![src];
    if dest_exists {
        targets.push(dest);
    }
    let rollback = |moved: &[(String, PathBuf)]| {
        for (rel, b) in moved {
            if let Some(t) = [src, dest].into_iter().find(|t| &t.rel == rel) {
                let _ = std::fs::remove_file(&t.path);
                let _ = move_file(b, &t.path);
            }
        }
        if !dest_exists {
            let _ = std::fs::remove_file(&dest.path);
        }
        cleanup();
    };
    for t in &targets {
        let b = rel_in(&dir, &t.rel);
        if let Err(e) = move_file(&t.path, &b) {
            rollback(&moved);
            return Err(e.into());
        }
        moved.push((t.rel.clone(), b));
    }
    let place = (|| -> std::io::Result<()> {
        std::fs::rename(&dest_tmp, &dest.path)?;
        if remaining == 0 {
            std::fs::remove_file(&src_tmp)
        } else {
            std::fs::rename(&src_tmp, &src.path)
        }
    })();
    if let Err(e) = place {
        rollback(&moved);
        return Err(e.into());
    }
    Ok(MoveOutcome {
        items: sel.items,
        added,
        already_there,
        source_emptied: remaining == 0,
        moved,
        created: if dest_exists { Vec::new() } else { vec![dest.rel.clone()] },
    })
}
// ---------------------------------------------------------------- Sacar archivos enteros

/// Saca archivos enteros de Mods a una carpeta nueva de copias (para arreglos en lote, como
/// quitar duplicados exactos). Devuelve `(ruta relativa, copia)` para deshacer con
/// [`undo_change`]. Todo o nada: si uno falla, vuelve atrás los anteriores.
pub fn backup_files(mods: &Path, rels: &[String], backup_root: &Path) -> EditResult<Vec<(String, PathBuf)>> {
    let dir = new_backup_dir(backup_root);
    let mut moved: Vec<(String, PathBuf)> = Vec::new();
    for rel in rels {
        let b = rel_in(&dir, rel);
        if let Err(e) = move_file(&rel_in(mods, rel), &b) {
            for (r, bk) in moved.iter().rev() {
                let _ = move_file(bk, &rel_in(mods, r));
            }
            return Err(e.into());
        }
        moved.push((rel.clone(), b));
    }
    Ok(moved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbpf::{PackageWriter, RawResource, CASP_TYPE};

    /// CASP mínimo v0x1B con nombre y lista de recursos.
    fn casp(name: &str, refs: &[ResourceKey]) -> Vec<u8> {
        casp_with_body(name, refs, &[])
    }

    /// Un CASP v27 completo, sin colores ni mallas, con estas opciones de aparición al azar.
    fn full_casp(name: &str, parm_flags: u8) -> Vec<u8> {
        let mut body = [0u8; 14 + 1 + 64];
        body[14] = parm_flags;
        casp_with_body(name, &[], &body)
    }

    fn casp_with_body(name: &str, refs: &[ResourceKey], body: &[u8]) -> Vec<u8> {
        let mut d = Vec::new();
        d.extend_from_slice(&0x1Bu32.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        let units: Vec<u16> = name.encode_utf16().collect();
        d.push((units.len() * 2) as u8);
        for u in units {
            d.extend_from_slice(&u.to_be_bytes());
        }
        d.extend_from_slice(body);
        let tgi = d.len();
        d.push(refs.len() as u8);
        for k in refs {
            d.extend_from_slice(&k.instance.to_le_bytes());
            d.extend_from_slice(&k.group.to_le_bytes());
            d.extend_from_slice(&k.type_id.to_le_bytes());
        }
        d[4..8].copy_from_slice(&((tgi - 8) as u32).to_le_bytes());
        d
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join("s4core-tests").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const GEOM: u32 = 0x015A_1849;
    const IMG: u32 = 0x3453_CF95;

    /// Dos prendas: A (malla propia + textura compartida) y B (otra malla + la misma textura),
    /// más un recurso suelto que no es de nadie.
    fn sample(path: &Path) -> (ResourceKey, ResourceKey) {
        let mesh_a = ResourceKey::new(GEOM, 0, 1);
        let mesh_b = ResourceKey::new(GEOM, 0, 2);
        let tex = ResourceKey::new(IMG, 0, 3);
        let a = ResourceKey::new(CASP_TYPE, 0, 10);
        let b = ResourceKey::new(CASP_TYPE, 0, 11);
        let mut w = PackageWriter::new();
        w.add(RawResource::uncompressed(a, casp("Ana_yfTop", &[mesh_a, tex])));
        w.add(RawResource::uncompressed(b, casp("Ana_yfBottom", &[mesh_b, tex])));
        for k in [mesh_a, mesh_b, tex] {
            w.add(RawResource::compressed(k, &[k.instance as u8; 64]));
        }
        w.add(RawResource::uncompressed(ResourceKey::new(0x0333_406C, 0, 99), b"<tuning/>".to_vec()));
        w.write_to_path(path).unwrap();
        (a, b)
    }

    #[test]
    fn move_file_never_overwrites() {
        let d = dir("move_no_overwrite");
        std::fs::write(d.join("nuevo"), b"nuevo").unwrap();
        std::fs::write(d.join("copia"), b"original").unwrap();
        let e = move_file(&d.join("nuevo"), &d.join("copia")).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(d.join("copia")).unwrap(), b"original");
        assert_eq!(std::fs::read(d.join("nuevo")).unwrap(), b"nuevo");
    }

    #[test]
    fn set_random_never_touches_casp_it_cannot_fully_read() {
        let d = dir("random_unreadable");
        let file = d.join("Mods").join("Merged.package");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let (a, _) = sample(&file);
        let before = std::fs::read(&file).unwrap();
        let e = set_random(&file, "Merged.package", &[a], false, &d.join("backups")).unwrap_err();
        assert!(e.to_string().contains("no se cambió nada"), "{e}");
        assert_eq!(std::fs::read(&file).unwrap(), before);
        assert!(!d.join("backups").exists());
    }

    #[test]
    fn set_random_changes_only_those_bits_of_that_item() {
        let d = dir("random_bits");
        let file = d.join("Mods").join("Merged.package");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let (a, b, tuning) = (ResourceKey::new(CASP_TYPE, 0, 10), ResourceKey::new(CASP_TYPE, 0, 11), ResourceKey::new(0x0333_406C, 0, 99));
        let mut w = PackageWriter::new();
        w.add(RawResource::uncompressed(a, full_casp("Ana_yfTop", 0xFF)));
        w.add(RawResource::uncompressed(b, full_casp("Ana_yfBottom", 0xFF)));
        w.add(RawResource::uncompressed(tuning, b"<tuning/>".to_vec()));
        w.write_to_path(&file).unwrap();
        let before = std::fs::read(&file).unwrap();
        let read = |key: ResourceKey| {
            let mut p = Package::open(&file).unwrap();
            let e = p.entries().iter().find(|e| e.key == key).unwrap().clone();
            p.read(&e).unwrap()
        };
        let bits = dbpf::PARM_ALLOW_RANDOM | dbpf::PARM_ALLOW_LIVE_RANDOM;
        assert!(dbpf::parse_casp(&read(a)).unwrap().fully_parsed);

        let r = set_random(&file, "Merged.package", &[a], false, &d.join("bk1")).unwrap();
        assert_eq!(r.changed, 1);
        assert_eq!(read(a), full_casp("Ana_yfTop", !bits));
        assert_eq!(read(b), full_casp("Ana_yfBottom", 0xFF));
        assert_eq!(read(tuning), b"<tuning/>");
        assert_eq!(std::fs::read(&r.backup).unwrap(), before);

        set_random(&file, "Merged.package", &[a], true, &d.join("bk2")).unwrap();
        assert_eq!(read(a), full_casp("Ana_yfTop", 0xFF));
    }

    /// Una prenda con dos colores en un merge y solo uno repetido en otro archivo: el otro color no se pierde.
    #[test]
    fn drop_keys_keeps_the_colours_that_are_nowhere_else() {
        let d = dir("drop_partial");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        let file = mods.join("Merged.package");
        let mesh = ResourceKey::new(GEOM, 0, 1);
        let (one, two) = (ResourceKey::new(CASP_TYPE, 0, 10), ResourceKey::new(CASP_TYPE, 0, 11));
        let mut w = PackageWriter::new();
        w.add(RawResource::uncompressed(one, casp("Ana_yfTop_01", &[mesh])));
        w.add(RawResource::uncompressed(two, casp("Ana_yfTop_02", &[mesh])));
        w.add(RawResource::compressed(mesh, &[1; 64]));
        w.write_to_path(&file).unwrap();
        assert_eq!(index_with_resources(&file).unwrap().0.items.len(), 1, "los dos colores son la misma prenda");
        drop_keys(&[(input(&mods, "Merged.package"), HashSet::from([one]))], &d.join("bk")).unwrap();
        let left: Vec<u64> = Package::open(&file).unwrap().entries().iter().map(|e| e.key.instance).collect();
        assert_eq!(left, vec![11, 1]);
    }

    #[test]
    fn removing_one_item_keeps_shared_texture_and_loose_tuning() {
        let d = dir("remove_one");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        let file = mods.join("Merged.package");
        let (a, _b) = sample(&file);

        let r = remove_items(&file, "Merged.package", &[a], &d.join("backups")).unwrap();
        assert_eq!(r.removed_items, 1);
        assert_eq!(r.removed_resources, 2); // el CASP y su malla
        assert_eq!(r.kept_shared, 1); // la textura la sigue usando B
        assert!(r.backup.is_file());

        let pkg = Package::open(&file).unwrap();
        let keys: Vec<u64> = pkg.entries().iter().map(|e| e.key.instance).collect();
        assert_eq!(keys, vec![11, 2, 3, 99]);
        // La copia es el archivo original, completo.
        assert_eq!(Package::open(&r.backup).unwrap().entries().len(), 6);
    }

    /// Abre un archivo sin permitir que otro lo borre o lo mueva, como hace un antivirus.
    #[cfg(windows)]
    fn hold(path: &Path) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().read(true).share_mode(1 | 2).open(path).unwrap()
    }

    #[cfg(windows)]
    #[test]
    fn a_locked_file_never_takes_the_original_out_of_mods() {
        let d = dir("remove_locked");
        let (mods, bk) = (d.join("Mods"), d.join("backups"));
        std::fs::create_dir_all(&mods).unwrap();
        // Un archivo con un solo ítem: al quitarlo queda vacío.
        let (file, tmp) = (mods.join("Uno.package"), mods.join("Uno.package.modshelf-tmp"));
        let key = ResourceKey::new(CASP_TYPE, 0, 10);
        let mut w = PackageWriter::new();
        w.add(RawResource::uncompressed(key, casp("Ana_yfTop", &[])));
        w.write_to_path(&file).unwrap();

        // El temporal está tomado: no se puede borrar.
        std::fs::write(&tmp, b"").unwrap();
        let held = hold(&tmp);
        assert!(remove_items(&file, "Uno.package", &[key], &bk).is_err());
        assert!(file.is_file(), "el original tiene que seguir en Mods");
        drop(held);

        // El original está tomado: no se puede mover, y el temporal no queda dando vueltas.
        let (file, tmp) = (mods.join("Dos.package"), mods.join("Dos.package.modshelf-tmp"));
        let (a, _) = sample(&file);
        let held = hold(&file);
        assert!(remove_items(&file, "Dos.package", &[a], &bk).is_err());
        assert!(file.is_file() && !tmp.exists());
        drop(held);

        let r = remove_items(&mods.join("Uno.package"), "Uno.package", &[key], &bk).unwrap();
        assert_eq!(r.size_after, 0);
        assert!(!mods.join("Uno.package").exists() && r.backup.is_file());
    }

    #[test]
    fn undo_puts_the_original_back() {
        let d = dir("restore");
        let file = d.join("Mods").join("Merged.package");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let (a, _) = sample(&file);
        let before = std::fs::read(&file).unwrap();
        let r = remove_items(&file, "Merged.package", &[a], &d.join("backups")).unwrap();
        undo_change(&d.join("Mods"), &[("Merged.package".to_string(), r.backup)], &[], &d.join("backups")).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }

    #[test]
    fn what_undo_sets_aside_survives_cleaning_old_backups() {
        let d = std::env::temp_dir().join(format!("s4core-undo-limpieza-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (mods, bk) = (d.join("Mods"), d.join("bk"));
        let old = bk.join("2020-01-01_120000");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(mods.join("a.package"), b"actualizado a mano").unwrap();
        std::fs::write(mods.join("nuevo.package"), b"creado").unwrap();
        std::fs::write(old.join("a.package"), b"viejo").unwrap();
        let restores = [("a.package".to_string(), old.join("a.package"))];
        undo_change(&mods, &restores, &["nuevo.package".to_string()], &bk).unwrap();

        assert_eq!(crate::backups::clean(&bk, 30).sets, 1);
        let kept: Vec<PathBuf> = std::fs::read_dir(&bk).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(kept.len(), 1);
        assert_eq!(std::fs::read(kept[0].join("a.package.deshecho")).unwrap(), b"actualizado a mano");
        assert_eq!(std::fs::read(kept[0].join("nuevo.package.deshecho")).unwrap(), b"creado");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unknown_item_changes_nothing() {
        let d = dir("unknown");
        let file = d.join("Merged.package");
        sample(&file);
        let before = std::fs::read(&file).unwrap();
        let err = remove_items(&file, "Merged.package", &[ResourceKey::new(CASP_TYPE, 0, 777)], &d.join("b")).unwrap_err();
        assert!(matches!(err, EditError::ItemNotFound(_)));
        assert_eq!(std::fs::read(&file).unwrap(), before);
        assert!(!d.join("b").exists());
    }

    #[test]
    fn stamp_looks_like_a_date() {
        let s = stamp();
        assert_eq!(s.len(), 17);
        assert!(s.starts_with("20"));
    }

    fn pkg_with(path: &Path, items: &[(u64, u8)]) {
        let mut w = PackageWriter::new();
        for &(inst, byte) in items {
            w.add(RawResource::compressed(ResourceKey::new(IMG, 0, inst), &[byte; 40]));
        }
        w.write_to_path(path).unwrap();
    }

    fn input(mods: &Path, rel: &str) -> MergeInput {
        MergeInput { path: mods.join(rel), rel: rel.to_string() }
    }

    #[test]
    fn merge_new_file_picks_chosen_duplicate_and_undo_restores() {
        let d = dir("merge_new");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        pkg_with(&mods.join("a.package"), &[(1, 1), (2, 1)]);
        pkg_with(&mods.join("b.package"), &[(2, 2), (3, 2)]);
        let ins = vec![input(&mods, "a.package"), input(&mods, "b.package")];
        let groups = plan_merge(&ins.iter().map(|i| i.path.clone()).collect::<Vec<_>>()).unwrap();
        assert_eq!(groups, vec![DupGroup { files: vec![0, 1], keys: vec![ResourceKey::new(IMG, 0, 2)] }]);

        let target = input(&mods, "Merged_01.package");
        let r = merge(&ins, &target, false, &[(vec![0, 1], 1)], &d.join("bk")).unwrap();
        assert_eq!((r.resources, r.dropped_duplicates), (3, 1));
        assert!(!mods.join("a.package").exists() && !mods.join("b.package").exists());
        let mut out = Package::open(&target.path).unwrap();
        let e2 = out.entries().iter().find(|e| e.key.instance == 2).unwrap().clone();
        assert_eq!(out.read(&e2).unwrap(), vec![2u8; 40]); // ganó b
        drop(out);

        undo_change(&mods, &r.moved, r.created.as_slice(), &d.join("bk")).unwrap();
        assert!(mods.join("a.package").exists() && mods.join("b.package").exists());
        assert!(!target.path.exists());
    }

    #[test]
    fn merge_into_existing_target() {
        let d = dir("merge_existing");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        pkg_with(&mods.join("Merged.package"), &[(1, 1)]);
        pkg_with(&mods.join("nuevo.package"), &[(5, 5)]);
        let before = std::fs::read(mods.join("Merged.package")).unwrap();
        let ins = vec![input(&mods, "Merged.package"), input(&mods, "nuevo.package")];
        let r = merge(&ins, &ins[0].clone(), true, &[], &d.join("bk")).unwrap();
        assert_eq!(r.resources, 2);
        assert!(r.created.is_empty());
        undo_change(&mods, &r.moved, &[], &d.join("bk")).unwrap();
        assert_eq!(std::fs::read(mods.join("Merged.package")).unwrap(), before);
        assert!(mods.join("nuevo.package").exists());
    }

    #[test]
    fn merge_refuses_existing_name() {
        let d = dir("merge_exists");
        pkg_with(&d.join("a.package"), &[(1, 1)]);
        pkg_with(&d.join("b.package"), &[(2, 1)]);
        let ins = vec![input(&d, "a.package"), input(&d, "b.package")];
        assert!(merge(&ins, &input(&d, "a.package"), false, &[], &d.join("bk")).is_err());
        assert!(d.join("a.package").exists() && d.join("b.package").exists());
    }

    #[test]
    fn drop_keys_removes_duplicate_item_with_its_mesh_and_undo_restores() {
        let d = dir("drop_item");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        let win = mods.join("Nuevo.package");
        let lose = mods.join("Viejo.package");
        let (a, b) = sample(&win);
        sample(&lose); // mismo contenido: todo repetido
        let before = std::fs::read(&lose).unwrap();
        // Conflicto solo por la prenda A (su CASP).
        let keys: HashSet<ResourceKey> = [a].into_iter().collect();
        let r = drop_keys(&[(input(&mods, "Viejo.package"), keys)], &d.join("bk")).unwrap();
        assert_eq!(r.removed_items, 1);
        let left: Vec<u64> = Package::open(&lose).unwrap().entries().iter().map(|e| e.key.instance).collect();
        // Sale el CASP de A y su malla; la textura compartida con B y el tuning se quedan.
        assert_eq!(left, vec![b.instance, 2, 3, 99]);
        undo_change(&mods, &r.moved, &[], &d.join("bk")).unwrap();
        assert_eq!(std::fs::read(&lose).unwrap(), before);
    }

    #[test]
    fn drop_keys_empties_file_and_takes_it_out() {
        let d = dir("drop_empty");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        pkg_with(&mods.join("x.package"), &[(1, 1), (2, 1)]);
        let keys: HashSet<ResourceKey> = [ResourceKey::new(IMG, 0, 1), ResourceKey::new(IMG, 0, 2)].into_iter().collect();
        let r = drop_keys(&[(input(&mods, "x.package"), keys)], &d.join("bk")).unwrap();
        assert_eq!(r.emptied, vec!["x.package".to_string()]);
        assert!(!mods.join("x.package").exists());
        undo_change(&mods, &r.moved, &[], &d.join("bk")).unwrap();
        assert!(mods.join("x.package").exists());
    }

    #[test]
    fn drop_keys_touches_nothing_if_one_file_fails() {
        let d = dir("drop_fail");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        pkg_with(&mods.join("ok.package"), &[(1, 1), (2, 1)]);
        std::fs::write(mods.join("roto.package"), b"no es un package").unwrap();
        let before = std::fs::read(mods.join("ok.package")).unwrap();
        let k: HashSet<ResourceKey> = [ResourceKey::new(IMG, 0, 1)].into_iter().collect();
        let files = vec![(input(&mods, "ok.package"), k.clone()), (input(&mods, "roto.package"), k)];
        assert!(drop_keys(&files, &d.join("bk")).is_err());
        assert_eq!(std::fs::read(mods.join("ok.package")).unwrap(), before);
        assert!(!d.join("bk").exists());
        assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 2); // sin temporales
    }

    #[test]
    fn move_item_carries_shared_texture_and_undo_restores_both() {
        let d = dir("move");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        let (a, b) = sample(&mods.join("Origen.package"));
        pkg_with(&mods.join("Destino.package"), &[(50, 5)]);
        let before_src = std::fs::read(mods.join("Origen.package")).unwrap();
        let before_dst = std::fs::read(mods.join("Destino.package")).unwrap();
        let r = move_items(&input(&mods, "Origen.package"), &[a], &input(&mods, "Destino.package"), true, &d.join("bk")).unwrap();
        assert_eq!((r.items, r.added, r.already_there), (1, 3, 0)); // CASP, malla y textura
        let src: Vec<u64> = Package::open(mods.join("Origen.package")).unwrap().entries().iter().map(|e| e.key.instance).collect();
        assert_eq!(src, vec![b.instance, 2, 3, 99]); // la textura sigue: la usa B
        let dst: Vec<u64> = Package::open(mods.join("Destino.package")).unwrap().entries().iter().map(|e| e.key.instance).collect();
        assert_eq!(dst, vec![50, a.instance, 1, 3]);
        undo_change(&mods, &r.moved, r.created.as_slice(), &d.join("bk")).unwrap();
        assert_eq!(std::fs::read(mods.join("Origen.package")).unwrap(), before_src);
        assert_eq!(std::fs::read(mods.join("Destino.package")).unwrap(), before_dst);
    }

    #[test]
    fn extract_creates_new_file_and_undo_removes_it() {
        let d = dir("extract");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        let (_, b) = sample(&mods.join("Origen.package"));
        let new = input(&mods, "Extraido.package");
        let r = move_items(&input(&mods, "Origen.package"), &[b], &new, false, &d.join("bk")).unwrap();
        assert_eq!(r.created, vec!["Extraido.package".to_string()]);
        assert_eq!(Package::open(&new.path).unwrap().entries().len(), 3);
        undo_change(&mods, &r.moved, r.created.as_slice(), &d.join("bk")).unwrap();
        assert!(!new.path.exists());
        assert_eq!(Package::open(mods.join("Origen.package")).unwrap().entries().len(), 6);
    }

    #[test]
    fn a_failed_undo_leaves_everything_as_before_and_can_be_retried() {
        let d = std::env::temp_dir().join(format!("s4core-undo-atomico-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (mods, bk) = (d.join("Mods"), d.join("bk"));
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::create_dir_all(&bk).unwrap();
        std::fs::write(mods.join("a.package"), b"a nuevo").unwrap();
        std::fs::write(bk.join("a.package"), b"a viejo").unwrap();
        std::fs::write(bk.join("b.package"), b"b viejo").unwrap();
        // Donde tendría que ir la carpeta de «b» hay un archivo: el segundo paso falla.
        std::fs::write(mods.join("Sub"), b"estorbo").unwrap();
        let restores = vec![
            ("a.package".to_string(), bk.join("a.package")),
            ("Sub\\b.package".to_string(), bk.join("b.package")),
        ];
        assert!(undo_change(&mods, &restores, &[], &bk).is_err());
        assert_eq!(std::fs::read_dir(&bk).unwrap().count(), 2, "solo quedan las dos copias");
        assert_eq!(std::fs::read(mods.join("a.package")).unwrap(), b"a nuevo");
        assert_eq!(std::fs::read(bk.join("a.package")).unwrap(), b"a viejo");
        assert_eq!(std::fs::read(bk.join("b.package")).unwrap(), b"b viejo");

        std::fs::remove_file(mods.join("Sub")).unwrap();
        undo_change(&mods, &restores, &[], &bk).unwrap();
        assert_eq!(std::fs::read(mods.join("a.package")).unwrap(), b"a viejo");
        assert_eq!(std::fs::read(mods.join("Sub").join("b.package")).unwrap(), b"b viejo");
        let _ = std::fs::remove_dir_all(&d);
    }
}
