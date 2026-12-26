//! Escaneo de la carpeta `Mods`: lee cada `.package`, agrupa sus recursos en ítems
//! (prendas, peinados, objetos) y detecta claves repetidas entre archivos.
//!
//! El índice de cada archivo se guarda en una caché en disco; un archivo solo se vuelve
//! a leer si cambió su tamaño o su fecha.

pub mod backups;
pub mod bisect;
pub mod disable;
pub mod edit;
pub mod history;
pub mod install;
mod index;
pub mod names;
pub mod organize;
pub mod tray;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use dbpf::ResourceKey;
use serde::{Deserialize, Serialize};

pub use index::{index_package, index_quick, index_with_resources, Item, ItemKind, PackageIndex, Swatch};
pub use install::{is_reserved_windows_name, is_safe_file_name, is_safe_rel_path};

/// Profundidad máxima (en carpetas, contando desde `Mods`) a la que el juego carga scripts.
pub const SCRIPT_MAX_DEPTH: usize = 1;
const CACHE_VERSION: u32 = 4;

#[derive(Debug, Clone)]
pub struct PackageFile {
    /// Ruta relativa a `Mods`, con `\` como separador.
    pub rel: String,
    pub index: PackageIndex,
}

#[derive(Debug, Clone)]
pub struct ScriptFile {
    pub rel: String,
    pub size: u64,
    /// Carpetas entre `Mods` y el archivo.
    pub depth: usize,
}

/// Una misma clave definida en más de un archivo: el juego usa solo una.
#[derive(Debug, Clone)]
pub struct Conflict {
    /// Índices en `Library::packages`, ordenados.
    pub packages: Vec<usize>,
    pub keys: Vec<ResourceKey>,
}

#[derive(Debug, Default, Clone)]
pub struct Library {
    pub root: PathBuf,
    pub packages: Vec<PackageFile>,
    pub scripts: Vec<ScriptFile>,
    /// Agrupados por conjunto de archivos involucrados.
    pub conflicts: Vec<Conflict>,
    /// Archivos que hubo que leer (el resto salió de la caché).
    pub reindexed: usize,
    /// Si no se pudo guardar la caché (el próximo escaneo va a leer todo de nuevo).
    pub cache_error: Option<String>,
}

impl Library {
    /// Para cada clave en conflicto, en qué archivos está.
    pub fn conflict_map(&self) -> HashMap<ResourceKey, &[usize]> {
        let mut m = HashMap::new();
        for c in &self.conflicts {
            for k in &c.keys {
                m.insert(*k, c.packages.as_slice());
            }
        }
        m
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Cache {
    version: u32,
    entries: HashMap<String, PackageIndex>,
}

/// Lo mismo que [`Cache`], sin copiar la biblioteca para guardarla.
#[derive(Serialize)]
struct CacheRef<'a> {
    version: u32,
    entries: HashMap<&'a str, &'a PackageIndex>,
}

impl<'a> CacheRef<'a> {
    fn new(packages: &'a [PackageFile]) -> Self {
        CacheRef { version: CACHE_VERSION, entries: packages.iter().map(|p| (p.rel.as_str(), &p.index)).collect() }
    }
}

/// Formato de la versión 3 (sin `partial`): se convierte al abrir, así una actualización
/// de Modshelf no obliga a volver a leer toda la carpeta.
#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct PackageIndexV3 {
    size: u64,
    modified: u64,
    resource_count: u32,
    items: Vec<Item>,
    loose: BTreeMap<u32, u32>,
    keys: Vec<ResourceKey>,
    unreadable: u32,
    error: Option<String>,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Serialize))]
struct CacheV3 {
    #[allow(dead_code)]
    version: u32,
    entries: HashMap<String, PackageIndexV3>,
}

fn load_cache(path: &Path) -> Cache {
    let Ok(b) = std::fs::read(path) else { return Cache::default() };
    // bincode escribe primero la versión, como u32 en little endian.
    let version = b.get(..4).map(|v| u32::from_le_bytes(v.try_into().unwrap()));
    match version {
        Some(CACHE_VERSION) => bincode::deserialize::<Cache>(&b).unwrap_or_default(),
        Some(3) => bincode::deserialize::<CacheV3>(&b).map_or_else(
            |_| Cache::default(),
            |old| Cache {
                version: CACHE_VERSION,
                entries: old
                    .entries
                    .into_iter()
                    .map(|(rel, o)| {
                        let idx = PackageIndex {
                            size: o.size,
                            modified: o.modified,
                            resource_count: o.resource_count,
                            items: o.items,
                            loose: o.loose,
                            keys: o.keys,
                            unreadable: o.unreadable,
                            error: o.error,
                            partial: false,
                        };
                        (rel, idx)
                    })
                    .collect(),
            },
        ),
        _ => Cache::default(),
    }
}

/// Un solo guardado a la vez (el refresco y la lectura en segundo plano pueden coincidir).
static SAVE_LOCK: Mutex<()> = Mutex::new(());

fn save_cache(path: &Path, cache: &impl Serialize) -> std::io::Result<()> {
    let _guard = SAVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let bytes = bincode::serialize(cache).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    // Con AppData virtualizado (apps empaquetadas) renombrar puede fallar: se copia y se borra.
    if std::fs::rename(&tmp, path).is_err() {
        std::fs::copy(&tmp, path)?;
        std::fs::remove_file(&tmp)?;
    }
    Ok(())
}

struct Found {
    path: PathBuf,
    rel: String,
    size: u64,
    modified: u64,
}

fn walk(root: &Path, dir: &Path, depth: usize, packages: &mut Vec<Found>, scripts: &mut Vec<ScriptFile>) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let mut children: Vec<_> = read.filter_map(|e| e.ok()).collect();
    children.sort_by_key(|e| e.file_name());
    for child in children {
        let path = child.path();
        let Ok(meta) = child.metadata() else { continue };
        if meta.is_dir() {
            walk(root, &path, depth + 1, packages, scripts);
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase());
        let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('/', "\\");
        match ext.as_deref() {
            Some("package") => packages.push(Found {
                path,
                rel,
                size: meta.len(),
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs()),
            }),
            Some("ts4script") => scripts.push(ScriptFile { rel, size: meta.len(), depth }),
            _ => {}
        }
    }
}

/// Progreso del escaneo: `(archivos listos, total)`.
pub type Progress<'a> = &'a (dyn Fn(usize, usize) + Sync);

/// Escanea `mods`. Usa y actualiza la caché en `cache_path` si se indica.
pub fn scan(mods: &Path, cache_path: Option<&Path>, progress: Progress) -> Library {
    scan_with(mods, cache_path, default_workers(), progress)
}

/// Hilos para leer en paralelo en un disco sólido.
pub fn default_workers() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).min(8)
}

/// Como [`scan`], eligiendo cuántos archivos se leen a la vez.
pub fn scan_with(mods: &Path, cache_path: Option<&Path>, workers: usize, progress: Progress) -> Library {
    scan_impl(mods, cache_path, workers, false, progress)
}

/// Primera fase: los archivos nuevos o cambiados se leen solo hasta su índice (`partial`),
/// lo que alcanza para la lista y los conflictos. Los ítems se completan después con
/// [`pending_details`], [`index_package`] y [`apply_details`].
pub fn scan_quick(mods: &Path, cache_path: Option<&Path>, workers: usize, progress: Progress) -> Library {
    scan_impl(mods, cache_path, workers, true, progress)
}

fn scan_impl(mods: &Path, cache_path: Option<&Path>, workers: usize, quick: bool, progress: Progress) -> Library {
    let mut found = Vec::new();
    let mut scripts = Vec::new();
    walk(mods, mods, 0, &mut found, &mut scripts);

    let cache = cache_path.map(load_cache).unwrap_or_default();
    let total = found.len();
    let mut results: Vec<Option<PackageIndex>> = found
        .iter()
        .map(|f| {
            cache
                .entries
                .get(&f.rel)
                // Un archivo que no se pudo leer se vuelve a probar: quizás otro programa lo tenía abierto
                .filter(|c| c.size == f.size && c.modified == f.modified && (quick || !c.partial) && c.error.is_none())
                .cloned()
        })
        .collect();
    let pending: Vec<usize> = (0..total).filter(|&i| results[i].is_none()).collect();
    let done = AtomicUsize::new(total - pending.len());
    progress(done.load(Ordering::Relaxed), total);

    // Lectura en paralelo de los archivos que no estaban en la caché.
    let next = AtomicUsize::new(0);
    let fresh: Mutex<Vec<(usize, PackageIndex)>> = Mutex::new(Vec::new());
    let workers = workers.max(1);
    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let n = next.fetch_add(1, Ordering::Relaxed);
                let Some(&i) = pending.get(n) else { break };
                let f = &found[i];
                let idx = if quick { index_quick(&f.path, f.size, f.modified) } else { index_package(&f.path, f.size, f.modified) };
                fresh.lock().unwrap().push((i, idx));
                progress(done.fetch_add(1, Ordering::Relaxed) + 1, total);
            });
        }
    });
    for (i, idx) in fresh.into_inner().unwrap() {
        results[i] = Some(idx);
    }

    let packages: Vec<PackageFile> = found
        .iter()
        .zip(results)
        .map(|(f, idx)| PackageFile { rel: f.rel.clone(), index: idx.unwrap_or_default() })
        .collect();

    let mut cache_error = None;
    // Solo se reescribe la caché si algo cambió.
    let unchanged = pending.is_empty() && cache.entries.len() == packages.len();
    if let Some(path) = cache_path.filter(|_| !unchanged) {
        cache_error = save_cache(path, &CacheRef::new(&packages)).err().map(|e| e.to_string());
    }

    let conflicts = find_conflicts(&packages);
    Library { root: mods.to_path_buf(), packages, scripts, conflicts, reindexed: pending.len(), cache_error }
}

/// Escribe al lado, fuerza los datos a disco y reemplaza: un corte a mitad de camino deja el archivo
/// de antes entero, nunca uno a medias.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".modshelf-tmp");
    let tmp = PathBuf::from(tmp);
    let written = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(data)?;
        f.sync_all()
    });
    written.and_then(|_| std::fs::rename(&tmp, path)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Orden de las rutas igual al del recorrido de carpetas (por nombre, nivel por nivel).
fn rel_key(rel: &str) -> Vec<&str> {
    rel.split('\\').collect()
}

/// Biblioteca armada solo con la caché, sin tocar la carpeta Mods: sirve para mostrar algo
/// al instante mientras se revisa en segundo plano qué cambió. Sin scripts (no están en la caché).
pub fn load_cached(mods: &Path, cache_path: &Path) -> Option<Library> {
    let cache = load_cache(cache_path);
    if cache.entries.is_empty() {
        return None;
    }
    let mut packages: Vec<PackageFile> = cache.entries.into_iter().map(|(rel, index)| PackageFile { rel, index }).collect();
    packages.sort_by(|a, b| rel_key(&a.rel).cmp(&rel_key(&b.rel)));
    let conflicts = find_conflicts(&packages);
    Some(Library { root: mods.to_path_buf(), packages, scripts: Vec::new(), conflicts, reindexed: 0, cache_error: None })
}

/// Vuelve a leer solo estos archivos (rutas relativas a Mods) después de un cambio:
/// los que ya no existen se sacan, los nuevos se agregan en su lugar. Recalcula los conflictos.
/// No guarda la caché: para eso está [`save_library_cache`].
pub fn update_files(lib: &mut Library, rels: &[String]) {
    let changed = read_changed(&lib.root, rels);
    apply_changed(lib, changed);
}

/// Un archivo vuelto a leer. Sin contenido, ya no está.
pub struct Changed {
    rel: String,
    now: Option<Now>,
}

enum Now {
    Package(PackageIndex),
    Script(u64),
}

/// Lee esos archivos en paralelo. No necesita la biblioteca: quien la tenga compartida la toma recién para aplicar.
pub fn read_changed(root: &Path, rels: &[String]) -> Vec<Changed> {
    let read = |rel: &String| {
        let path = root.join(rel);
        let now = std::fs::metadata(&path).ok().filter(|m| m.is_file()).and_then(|m| {
            let lower = rel.to_ascii_lowercase();
            if lower.ends_with(".package") {
                let modified = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
                Some(Now::Package(index_package(&path, m.len(), modified)))
            } else {
                lower.ends_with(".ts4script").then_some(Now::Script(m.len()))
            }
        });
        Changed { rel: rel.clone(), now }
    };
    in_parallel(rels, read)
}

/// Aplica `work` a cada elemento con varios hilos y devuelve los resultados en el mismo orden.
pub fn in_parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, R)>> = Mutex::new(Vec::with_capacity(items.len()));
    std::thread::scope(|s| {
        for _ in 0..default_workers().min(items.len()) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i) else { break };
                let result = work(item);
                done.lock().unwrap().push((i, result));
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

/// Pone en la biblioteca lo que devolvió [`read_changed`] y recalcula los conflictos.
pub fn apply_changed(lib: &mut Library, changed: Vec<Changed>) {
    lib.reindexed = changed.len();
    let place: HashMap<String, usize> = lib.packages.iter().enumerate().map(|(i, p)| (p.rel.to_ascii_lowercase(), i)).collect();
    let mut gone = HashSet::new();
    let mut added: Vec<PackageFile> = Vec::new();
    for Changed { rel, now } in changed {
        let lower = rel.to_ascii_lowercase();
        if lower.ends_with(".ts4script") {
            lib.scripts.retain(|s| s.rel != rel);
            if let Some(Now::Script(size)) = now {
                let depth = rel.split('\\').count() - 1;
                lib.scripts.push(ScriptFile { rel, size, depth });
            }
            continue;
        }
        match (now, place.get(&lower)) {
            (Some(Now::Package(index)), Some(&i)) => {
                gone.remove(&i);
                lib.packages[i] = PackageFile { rel, index };
            }
            (Some(Now::Package(index)), None) => {
                added.retain(|p| !p.rel.eq_ignore_ascii_case(&rel));
                added.push(PackageFile { rel, index });
            }
            (_, Some(&i)) => {
                gone.insert(i);
            }
            (_, None) => {}
        }
    }
    lib.scripts.sort_by(|a, b| rel_key(&a.rel).cmp(&rel_key(&b.rel)));
    let mut i = 0;
    lib.packages.retain(|_| {
        i += 1;
        !gone.contains(&(i - 1))
    });
    insert_in_order(&mut lib.packages, added);
    lib.conflicts = find_conflicts(&lib.packages);
}

/// Cada archivo nuevo va antes del primero que le sigue. No se ordena toda la lista: el orden del Explorador no
/// siempre coincide con el de texto.
fn insert_in_order(packages: &mut Vec<PackageFile>, mut added: Vec<PackageFile>) {
    if added.is_empty() {
        return;
    }
    added.sort_by(|a, b| rel_key(&a.rel).cmp(&rel_key(&b.rel)));
    let mut out = Vec::with_capacity(packages.len() + added.len());
    let mut added = added.into_iter().peekable();
    for p in packages.drain(..) {
        while let Some(new) = added.next_if(|new| rel_key(&p.rel) > rel_key(&new.rel)) {
            out.push(new);
        }
        out.push(p);
    }
    out.extend(added);
    *packages = out;
}

/// Después de mover archivos dentro de Mods (mismo contenido, otra ruta): cambia las rutas
/// sin volver a leerlos y recalcula los conflictos (los índices de archivo cambian).
pub fn rename_files(lib: &mut Library, moves: &[organize::Move]) {
    let map: HashMap<String, &str> = moves.iter().map(|m| (m.from.to_ascii_lowercase(), m.to.as_str())).collect();
    for p in &mut lib.packages {
        if let Some(to) = map.get(&p.rel.to_ascii_lowercase()) {
            p.rel = (*to).to_string();
        }
    }
    lib.packages.sort_by(|a, b| rel_key(&a.rel).cmp(&rel_key(&b.rel)));
    lib.conflicts = find_conflicts(&lib.packages);
}

/// Archivos a los que les falta leer los ítems: `(ruta relativa, tamaño, fecha)`, de menor a
/// mayor tamaño, así la mayoría de los archivos queda completa enseguida.
pub fn pending_details(lib: &Library) -> Vec<(String, u64, u64)> {
    let mut v: Vec<(String, u64, u64)> =
        lib.packages.iter().filter(|p| p.index.partial).map(|p| (p.rel.clone(), p.index.size, p.index.modified)).collect();
    v.sort_by_key(|x| x.1);
    v
}

/// Pone el índice completo de un archivo leído en segundo plano. Se descarta (y devuelve false)
/// si el archivo cambió o desapareció mientras tanto, o si ya tenía su índice completo.
/// Las claves de conflicto son las mismas en las dos fases, así que los conflictos no cambian.
pub fn apply_details(lib: &mut Library, rel: &str, mut index: PackageIndex) -> bool {
    let Some(p) = lib.packages.iter_mut().find(|p| p.rel == rel) else { return false };
    if !p.index.partial || p.index.size != index.size || p.index.modified != index.modified || index.partial {
        return false;
    }
    // Se conservan las claves de la primera fase: si la lectura completa falló a mitad de camino,
    // el archivo sigue contando para los conflictos igual que antes.
    index.keys = std::mem::take(&mut p.index.keys);
    p.index = index;
    true
}

/// Guarda la caché con el estado actual de la biblioteca.
pub fn save_library_cache(lib: &Library, cache_path: &Path) -> std::io::Result<()> {
    save_cache(cache_path, &CacheRef::new(&lib.packages))
}

fn find_conflicts(packages: &[PackageFile]) -> Vec<Conflict> {
    let mut all: Vec<(ResourceKey, u32)> = packages
        .iter()
        .enumerate()
        .flat_map(|(i, p)| p.index.keys.iter().map(move |k| (*k, i as u32)))
        .collect();
    all.sort_unstable();
    let mut by_set: BTreeMap<Vec<usize>, Vec<ResourceKey>> = BTreeMap::new();
    for run in all.chunk_by(|a, b| a.0 == b.0) {
        if run.len() > 1 {
            let mut pkgs: Vec<usize> = run.iter().map(|r| r.1 as usize).collect();
            pkgs.dedup();
            if pkgs.len() > 1 {
                by_set.entry(pkgs).or_default().push(run[0].0);
            }
        }
    }
    by_set.into_iter().map(|(packages, keys)| Conflict { packages, keys }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbpf::{PackageWriter, RawResource};

    fn pkg(path: &Path, inst: u64) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut w = PackageWriter::new();
        w.add(RawResource::uncompressed(ResourceKey::new(0x0333_406C, 0, inst), b"<t/>".to_vec()));
        w.write_to_path(path).unwrap();
    }

    #[test]
    fn cached_load_and_incremental_update_match_full_scan() {
        let d = std::env::temp_dir().join("s4core-lib").join("update");
        let _ = std::fs::remove_dir_all(&d);
        let mods = d.join("Mods");
        pkg(&mods.join("B").join("b.package"), 1);
        pkg(&mods.join("a.package"), 1); // misma clave que b: conflicto
        let cache = d.join("c.bin");
        let first = scan(&mods, Some(&cache), &|_, _| {});
        assert_eq!(first.conflicts.len(), 1);

        let cached = load_cached(&mods, &cache).unwrap();
        let rels = |l: &Library| l.packages.iter().map(|p| p.rel.clone()).collect::<Vec<_>>();
        assert_eq!(rels(&cached), rels(&first));
        assert_eq!(cached.conflicts.len(), 1);

        // Cambios: se borra a, aparece c, se agrega un script.
        let mut lib = cached;
        std::fs::remove_file(mods.join("a.package")).unwrap();
        pkg(&mods.join("C").join("c.package"), 2);
        std::fs::write(mods.join("C").join("m.ts4script"), b"py").unwrap();
        update_files(&mut lib, &["a.package".into(), "C\\c.package".into(), "C\\m.ts4script".into()]);
        let full = scan(&mods, None, &|_, _| {});
        assert_eq!(rels(&lib), rels(&full));
        assert!(lib.conflicts.is_empty());
        assert_eq!(lib.scripts.len(), 1);
        assert_eq!(lib.scripts[0].depth, 1);
    }

    #[test]
    fn muchos_cambios_juntos_dejan_lo_mismo_que_escanear_de_nuevo() {
        let d = std::env::temp_dir().join("s4core-lib").join("muchos");
        let _ = std::fs::remove_dir_all(&d);
        let mods = d.join("Mods");
        for n in 0..40u64 {
            pkg(&mods.join(format!("{}\\m{n:02}.package", ["A", "B", "C"][n as usize % 3])), n);
        }
        let mut lib = scan(&mods, None, &|_, _| {});
        let mut rels: Vec<String> = Vec::new();
        // Salen los pares, cambian algunos impares y aparecen otros en carpetas nuevas y viejas
        for n in 0..40u64 {
            let rel = format!("{}\\m{n:02}.package", ["A", "B", "C"][n as usize % 3]);
            if n % 2 == 0 {
                std::fs::remove_file(mods.join(&rel)).unwrap();
            } else {
                pkg(&mods.join(&rel), 1);
            }
            rels.push(rel);
            let new = format!("{}\\n{n:02}.package", ["A", "AA", "D"][n as usize % 3]);
            pkg(&mods.join(&new), n);
            rels.push(new);
        }
        rels.push("no-existe.package".into());
        rels.reverse();
        update_files(&mut lib, &rels);
        let full = scan(&mods, None, &|_, _| {});
        let view = |l: &Library| l.packages.iter().map(|p| (p.rel.clone(), p.index.size, p.index.modified)).collect::<Vec<_>>();
        assert_eq!(view(&lib), view(&full));
        assert_eq!((lib.packages.len(), lib.conflicts.len()), (60, full.conflicts.len()));
        assert_eq!(lib.reindexed, rels.len());
    }

    #[test]
    fn quick_scan_then_details_matches_full_scan() {
        let d = std::env::temp_dir().join("s4core-lib").join("quick");
        let _ = std::fs::remove_dir_all(&d);
        let mods = d.join("Mods");
        pkg(&mods.join("a.package"), 1);
        pkg(&mods.join("B").join("b.package"), 1);
        pkg(&mods.join("c.package"), 3);
        let cache = d.join("c.bin");
        let mut lib = scan_quick(&mods, Some(&cache), 2, &|_, _| {});
        assert!(lib.packages.iter().all(|p| p.index.partial));
        assert_eq!(lib.conflicts.len(), 1);

        // Con la caché de la primera fase, la próxima apertura sigue sabiendo qué falta.
        let again = scan_quick(&mods, Some(&cache), 2, &|_, _| {});
        assert_eq!(again.reindexed, 0);
        assert_eq!(pending_details(&again).len(), 3);

        // Un archivo cambia antes de que llegue su lectura completa: esa lectura se descarta.
        let pending = pending_details(&lib);
        let stale = index_package(&mods.join("c.package"), 1, 1);
        assert!(!apply_details(&mut lib, "c.package", stale));
        for (rel, size, modified) in pending {
            assert!(apply_details(&mut lib, &rel, index_package(&mods.join(&rel), size, modified)));
        }
        assert!(pending_details(&lib).is_empty());
        save_library_cache(&lib, &cache).unwrap();

        let full = scan(&mods, Some(&cache), &|_, _| {});
        assert_eq!(full.reindexed, 0, "la caché completa no se vuelve a leer");
        let summary = |l: &Library| l.packages.iter().map(|p| (p.rel.clone(), p.index.keys.clone(), p.index.partial)).collect::<Vec<_>>();
        assert_eq!(summary(&lib), summary(&full));
        assert_eq!(lib.conflicts.len(), full.conflicts.len());

        // Una caché parcial no le sirve al escaneo completo: lee lo que falta.
        let _ = std::fs::remove_file(&cache);
        scan_quick(&mods, Some(&cache), 2, &|_, _| {});
        let full = scan(&mods, Some(&cache), &|_, _| {});
        assert_eq!(full.reindexed, 3);
        assert!(full.packages.iter().all(|p| !p.index.partial));
    }

    #[test]
    fn version_3_cache_is_converted() {
        let d = std::env::temp_dir().join("s4core-lib").join("v3");
        let _ = std::fs::remove_dir_all(&d);
        let mods = d.join("Mods");
        pkg(&mods.join("a.package"), 1);
        let now = scan(&mods, None, &|_, _| {});
        let p = &now.packages[0].index;
        let old = CacheV3 {
            version: 3,
            entries: [(
                "a.package".to_string(),
                PackageIndexV3 {
                    size: p.size,
                    modified: p.modified,
                    resource_count: p.resource_count,
                    items: p.items.clone(),
                    loose: p.loose.clone(),
                    keys: p.keys.clone(),
                    unreadable: p.unreadable,
                    error: None,
                },
            )]
            .into(),
        };
        let cache = d.join("c.bin");
        std::fs::write(&cache, bincode::serialize(&old).unwrap()).unwrap();
        let lib = scan(&mods, Some(&cache), &|_, _| {});
        assert_eq!(lib.reindexed, 0);
        assert!(!lib.packages[0].index.partial);
    }

    #[test]
    fn scan_with_one_worker_gives_same_result() {
        let d = std::env::temp_dir().join("s4core-lib").join("workers");
        let _ = std::fs::remove_dir_all(&d);
        for i in 0..6 {
            pkg(&d.join(format!("p{i}.package")), i);
        }
        let a = scan_with(&d, None, 1, &|_, _| {});
        let b = scan_with(&d, None, 8, &|_, _| {});
        assert_eq!(a.packages.len(), 6);
        assert_eq!(a.packages.iter().map(|p| &p.rel).collect::<Vec<_>>(), b.packages.iter().map(|p| &p.rel).collect::<Vec<_>>());
    }
}
