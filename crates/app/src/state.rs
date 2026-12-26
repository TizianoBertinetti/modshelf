//! Estado compartido de la app, configuración persistente, workers en segundo plano
//! y validaciones de seguridad para rutas y nombres de archivo.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use dbpf::{IndexEntry, Package, ResourceKey};
use s4core::Library;
use serde::Serialize;
use tauri::{Emitter, Manager};

use crate::error::{lock, AppError, AppResult};
use crate::{thumbs, win32};

type OpenPackage = (Package, HashMap<ResourceKey, IndexEntry>);

/// Archivos que quedan abiertos para servir miniaturas.
const MAX_OPEN: usize = 24;

struct OpenSlot {
    last_use: u64,
    package: Arc<Mutex<Option<OpenPackage>>>,
}

/// Archivos abiertos para servir miniaturas, con su índice por clave. Cada archivo tiene su propio
/// candado: leer una miniatura de uno no hace esperar a las de los demás.
#[derive(Default)]
pub struct OpenPackages {
    slots: Mutex<(u64, HashMap<usize, OpenSlot>)>,
}

impl OpenPackages {
    /// Un recurso del archivo `p`, que está en `path`. Lo abre si hace falta.
    pub fn read(&self, p: usize, path: &Path, key: &ResourceKey) -> Option<Vec<u8>> {
        let package = self.slot(p)?;
        let mut package = lock(&package).ok()?;
        if package.is_none() {
            let pkg = Package::open(path).ok()?;
            let map = pkg.entries().iter().map(|e| (e.key, e.clone())).collect();
            *package = Some((pkg, map));
        }
        let (pkg, map) = package.as_mut()?;
        let entry = map.get(key)?.clone();
        pkg.read(&entry).ok()
    }

    fn slot(&self, p: usize) -> Option<Arc<Mutex<Option<OpenPackage>>>> {
        let mut guard = lock(&self.slots).ok()?;
        let (clock, slots) = &mut *guard;
        *clock += 1;
        if !slots.contains_key(&p) && slots.len() >= MAX_OPEN {
            let oldest = slots.iter().min_by_key(|(_, s)| s.last_use).map(|(&k, _)| k);
            oldest.and_then(|k| slots.remove(&k));
        }
        let slot = slots.entry(p).or_insert_with(|| OpenSlot { last_use: 0, package: Arc::default() });
        slot.last_use = *clock;
        Some(slot.package.clone())
    }

    /// Cierra todos, esperando a los que se estén leyendo: Windows no deja mover un archivo abierto.
    pub fn close_all(&self) -> AppResult<()> {
        let slots = std::mem::take(&mut lock(&self.slots)?.1);
        for slot in slots.into_values() {
            lock(&slot.package)?.take();
        }
        Ok(())
    }
}

pub const BUILT_IN_CF_KEY: Option<&str> = option_env!("MODSHELF_CF_KEY");

#[derive(Default)]
pub struct AppState {
    pub mods: Mutex<Option<PathBuf>>,
    pub library: Mutex<Option<Library>>,
    pub open: OpenPackages,
    /// Archivos preparados para instalar.
    pub staged: Mutex<Vec<s4core::install::Staged>>,
    /// Lectura en segundo plano de los ítems de los archivos que solo tienen su índice.
    pub details: Mutex<Option<Arc<DetailsJob>>>,
    /// Copia de miniaturas en el disco del sistema, si está activada en Ajustes.
    pub thumbs: Mutex<Option<thumbs::ThumbStore>>,
    /// Para cortar la copia de miniaturas en curso.
    pub thumb_job: Mutex<Option<Arc<AtomicBool>>>,
    /// Último orden sugerido para la carpeta Mods (se aplica tal cual).
    pub organize_plan: Mutex<Option<Vec<s4core::organize::Move>>>,
    /// Turno para leer y escribir el historial en disco.
    pub history: Mutex<()>,
}

#[derive(Serialize, serde::Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Copiar las miniaturas al disco del sistema.
    pub thumbs_on_ssd: bool,
    /// Clave de la API de CurseForge que pegó el usuario (nunca vuelve a la pantalla).
    pub curseforge_key: String,
    /// Carpeta Mods elegida a mano (vacía: la de Documentos).
    pub mods_dir: String,
}

pub fn settings_path() -> Option<PathBuf> {
    Some(app_dir()?.join("ajustes.json"))
}

pub fn load_settings() -> Settings {
    settings_path().and_then(|p| read_json(&p)).unwrap_or_default()
}

/// Lee un JSON de la carpeta de datos. Si está dañado lo aparta (no lo pisa) y lo anota en el
/// registro; el que llama sigue con los valores de fábrica.
pub fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let data = std::fs::read(path).ok()?;
    match serde_json::from_slice(&data) {
        Ok(v) => Some(v),
        Err(e) => {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let aside = path.with_file_name(format!("{name}-dañado-{}.json", s4core::edit::stamp()));
            let _ = std::fs::rename(path, &aside);
            crate::log::error(&format!("{name}.json estaba dañado y se apartó: {e}"));
            None
        }
    }
}

pub fn save_settings(s: &Settings) -> AppResult<()> {
    let p = settings_path().ok_or("No se encontró la carpeta de datos de la app")?;
    let data = serde_json::to_vec_pretty(s)
        .map_err(|e| AppError::Message(format!("No se pudo guardar la configuración: {e}")))?;
    s4core::write_atomic(&p, &data)?;
    Ok(())
}

/// La clave propia del usuario, si pegó una; si no, la incluida en la app.
pub fn cf_key() -> AppResult<String> {
    let k = load_settings().curseforge_key;
    if !k.is_empty() {
        return Ok(k);
    }
    BUILT_IN_CF_KEY
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(String::from)
        .ok_or_else(|| AppError::Message("Falta la clave de CurseForge.".into()))
}

/// Pool acotado de hilos para resolver pedidos asíncronos de protocolos (`thumb:`, `cas3d:`, `tray:`).
pub struct WorkerPool {
    tx: mpsc::Sender<Box<dyn FnOnce() + Send>>,
}

impl WorkerPool {
    pub fn new(size: usize) -> Arc<Self> {
        let count = size.max(1);
        let (tx, rx) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
        let rx = Arc::new(Mutex::new(rx));
        for i in 0..count {
            let rx = rx.clone();
            let _ = std::thread::Builder::new()
                .name(format!("modshelf-proto-{i}"))
                .spawn(move || loop {
                    let job = {
                        let Ok(guard) = rx.lock() else { break };
                        guard.recv()
                    };
                    match job {
                        Ok(f) => f(),
                        Err(_) => break,
                    }
                });
        }
        Arc::new(Self { tx })
    }

    pub fn execute(&self, job: impl FnOnce() + Send + 'static) {
        let _ = self.tx.send(Box::new(job));
    }
}

/// Carpeta Mods: la de `MODSHELF_MODS` (para pruebas con una copia), la elegida en Ajustes
/// o la de Documentos.
pub fn default_mods() -> Option<PathBuf> {
    let chosen = load_settings().mods_dir;
    let p = match std::env::var_os("MODSHELF_MODS") {
        Some(dir) => PathBuf::from(dir),
        // Si no está (disco desconectado), no se pasa a otra: se podría ordenar la carpeta equivocada
        None if !chosen.is_empty() => PathBuf::from(chosen),
        None => dirs::document_dir()?
            .join("Electronic Arts")
            .join("The Sims 4")
            .join("Mods"),
    };
    p.is_dir().then_some(p)
}

/// Valida una carpeta Mods elegida por el usuario: tiene que existir, llamarse «Mods», no ser
/// un acceso directo (symlink o junction) y tener carpeta padre (ahí van Tray y las copias).
pub fn validate_mods_dir(raw: &str) -> AppResult<PathBuf> {
    let p = PathBuf::from(raw.trim());
    let meta = std::fs::symlink_metadata(&p).map_err(|_| AppError::Message("Esa carpeta no existe.".into()))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("Elegí una carpeta común (no un acceso directo).".into());
    }
    let canon = p.canonicalize()?;
    let s = canon.to_string_lossy();
    let plain = PathBuf::from(plain_path(&s));
    let named_mods = plain
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("Mods"));
    if !named_mods || plain.parent().and_then(Path::parent).is_none() {
        return Err("Elegí la carpeta que se llama «Mods», dentro de la carpeta de Los Sims 4.".into());
    }
    Ok(plain)
}

/// Saca el prefijo `\\?\` que agrega `canonicalize`; en rutas de red `\\?\UNC\srv\x` queda `\\srv\x`.
fn plain_path(s: &str) -> String {
    s.strip_prefix(r"\\?\UNC\")
        .map(|u| format!(r"\\{u}"))
        .unwrap_or_else(|| s.strip_prefix(r"\\?\").unwrap_or(s).to_string())
}

/// Identifica la carpeta Mods en los nombres de los perfiles y las cachés. Es FNV-1a, escrito acá:
/// el hash de la biblioteca de Rust puede cambiar entre versiones y se perderían los perfiles.
pub fn folder_tag(mods: &Path) -> String {
    let h = mods.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    format!("{h:016x}")
}

/// Hasta la 0.1 los nombres salían del hash de Rust: se pasan una vez al nuevo.
pub fn rename_old_tags(dir: &Path, mods: &Path) {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    mods.hash(&mut h);
    let (old, new) = (format!("{:016x}", h.finish()), folder_tag(mods));
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let target = dir.join(name.replace(&old, &new));
        if name.contains(&old) && !target.exists() {
            let _ = std::fs::rename(e.path(), target);
        }
    }
}

/// Carpeta de datos de Modshelf (ajustes, perfiles y cachés): `%LOCALAPPDATA%\ar.modshelf.desktop\datos`.
/// Va separada de la carpeta donde se instala el programa (`%LOCALAPPDATA%\Modshelf`), y la opción
/// «Eliminar los datos de aplicación» del desinstalador la borra junto con la de WebView.
pub fn app_dir() -> Option<PathBuf> {
    static DIR: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let local = dirs::data_local_dir()?;
        let dir = local.join("ar.modshelf.desktop").join("datos");
        if !dir.exists() {
            std::fs::create_dir_all(&dir).ok()?;
            // Antes los datos iban en %LOCALAPPDATA%\Modshelf (y antes en «Sim Vault»): se mueven una
            // vez, así no hay que volver a leer la carpeta Mods entera.
            for old in [local.join("Modshelf"), local.join(["Sim", "Vault"].concat())] {
                move_old_data(&old, &dir);
            }
        }
        Some(dir)
    })
    .clone()
}

/// Mueve los datos de una carpeta vieja a la nueva, dejando el programa instalado donde está.
fn move_old_data(old: &Path, new: &Path) {
    let Ok(entries) = std::fs::read_dir(old) else { return };
    for e in entries.flatten() {
        let name = e.file_name();
        let lower = name.to_string_lossy().to_lowercase();
        // El programa y lo que el instalador deja al lado (licencias).
        if ["modshelf.exe", "uninstall.exe", "license.txt", "third-party-notices.txt"].contains(&lower.as_str()) {
            continue;
        }
        let _ = std::fs::rename(e.path(), new.join(&name));
    }
    // Solo se va si quedó vacía (sin programa instalado adentro).
    let _ = std::fs::remove_dir(old);
}

/// Una caché por carpeta Mods, así una carpeta de prueba no pisa la real.
pub fn cache_path(mods: &Path) -> Option<PathBuf> {
    Some(app_dir()?.join(format!("indice-{}.bin", folder_tag(mods))))
}

/// Cuántos archivos leer a la vez: pocos en un disco mecánico, para no hacerlo saltar.
/// Medido en frío sobre un HDD: 8 hilos leen igual o algo mejor que 2 (37 s contra 40 s para 5,5 GB)
/// y 16 empeora; el límite es la velocidad del disco, así que se usa lo mismo en cualquier disco.
pub fn scan_workers(_mods: &Path) -> usize {
    s4core::default_workers()
}

/// Carpeta de Los Sims 4 (la que contiene Mods).
pub fn sims_dir(state: &AppState) -> AppResult<PathBuf> {
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    mods.parent()
        .map(PathBuf::from)
        .ok_or_else(|| AppError::Message("Carpeta Mods sin carpeta padre".into()))
}

/// Copias de seguridad fuera de Mods, para que el juego no las cargue.
pub fn backup_root(state: &AppState) -> AppResult<PathBuf> {
    Ok(sims_dir(state)?.join("Modshelf_Backups"))
}

pub fn ensure_game_closed() -> AppResult<()> {
    if win32::is_game_running() {
        Err(AppError::Message(
            "Cerrá Los Sims 4 antes de hacer cambios en tus mods.".into(),
        ))
    } else {
        Ok(())
    }
}

pub fn parse_key(s: &str) -> Option<ResourceKey> {
    let mut it = s.split(':');
    let k = ResourceKey::new(
        u32::from_str_radix(it.next()?, 16).ok()?,
        u32::from_str_radix(it.next()?, 16).ok()?,
        u64::from_str_radix(it.next()?, 16).ok()?,
    );
    it.next().is_none().then_some(k)
}

/// Verifica que un destino nuevo (o su ancestro existente más cercano) permanezca dentro de `mods`.
pub fn validate_target_in_mods(mods: &Path, rel: &str) -> AppResult<PathBuf> {
    validate_targets_in_mods(mods, [rel])?;
    Ok(mods.join(rel))
}

/// Lo mismo para muchos de una vez: cada carpeta se mira una sola vez.
pub fn validate_targets_in_mods<'a>(mods: &Path, rels: impl IntoIterator<Item = &'a str>) -> AppResult<()> {
    let mods_canon = mods.canonicalize()?;
    let mut checked = std::collections::HashSet::new();
    rels.into_iter().try_for_each(|rel| check_target(mods, &mods_canon, rel, &mut checked))
}

fn check_target(mods: &Path, mods_canon: &Path, rel: &str, checked: &mut std::collections::HashSet<PathBuf>) -> AppResult<()> {
    if !s4core::is_safe_rel_path(rel) {
        return Err("Ruta no permitida".into());
    }
    let mut cur = mods.to_path_buf();
    for seg in rel.split(['\\', '/']) {
        cur.push(seg);
        if checked.contains(&cur) {
            continue;
        }
        if let Ok(meta) = std::fs::symlink_metadata(&cur) {
            if meta.file_type().is_symlink() {
                return Err("Ruta no permitida".into());
            }
            if !cur.canonicalize()?.starts_with(mods_canon) {
                return Err("Ruta fuera de Mods".into());
            }
            checked.insert(cur.clone());
        }
    }
    Ok(())
}

/// Nombre de archivo seguro para Windows, terminado en `.package`.
pub fn clean_file_name(name: &str) -> AppResult<String> {
    let base = name.trim().trim_end_matches(".package").trim();
    let ok: String = base
        .chars()
        .map(|c| {
            if r#"<>:"/\|?*"#.contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let ok = ok.trim_matches(['.', ' ']).to_string();
    if ok.is_empty() {
        return Err("El nombre no puede quedar vacío.".into());
    }
    if s4core::is_reserved_windows_name(&ok) {
        return Err("Ese nombre está reservado por Windows.".into());
    }
    Ok(format!("{ok}.package"))
}

pub fn file_stem_clean(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let c: String = stem
        .chars()
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    c.trim().trim_matches('.').to_string()
}

pub fn package_paths(state: &AppState, ps: &[usize]) -> AppResult<Vec<s4core::edit::MergeInput>> {
    let lib = lock(&state.library)?;
    let lib = lib.as_ref().ok_or("Todavía no se escaneó Mods")?;
    ps.iter()
        .map(|&p| {
            let f = lib.packages.get(p).ok_or("Archivo desconocido")?;
            Ok(s4core::edit::MergeInput {
                path: lib.root.join(&f.rel),
                rel: f.rel.clone(),
            })
        })
        .collect()
}

/// Copia (en segundo plano) las miniaturas que falten, si la opción está activada.
pub fn start_thumb_sync(app: &tauri::AppHandle) {
    if !load_settings().thumbs_on_ssd {
        return;
    }
    let state = app.state::<AppState>();
    let Ok(lib_guard) = lock(&state.library) else { return };
    let Some(lib) = lib_guard.clone() else { return };
    drop(lib_guard);
    let Some(dir) = app_dir() else { return };
    let stop = Arc::new(AtomicBool::new(false));
    if let Ok(mut job_guard) = lock(&state.thumb_job) {
        if let Some(old) = job_guard.replace(stop.clone()) {
            old.store(true, Ordering::Relaxed);
        }
    } else {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        {
            let Ok(mut guard) = lock(&state.thumbs) else { return };
            if guard.is_none() && !stop.load(Ordering::Relaxed) {
                match thumbs::ThumbStore::open(&dir, &folder_tag(&lib.root)) {
                    Ok(store) => *guard = Some(store),
                    Err(e) => crate::log::error(&format!("No se pudo abrir la copia de miniaturas: {e}")),
                }
            }
        }
        let progress = |d: usize, t: usize| {
            let _ = app.emit("thumbs-progress", (d, t));
        };
        let copied = thumbs::sync(&state.thumbs, &lib, &progress, &|| stop.load(Ordering::Relaxed)).unwrap_or_else(|e| {
            crate::log::error(&format!("No se pudieron copiar las miniaturas: {e}"));
            0
        });
        if let Ok(mut job) = lock(&state.thumb_job) {
            if job.as_ref().is_some_and(|j| Arc::ptr_eq(j, &stop)) {
                *job = None;
            }
        }
        let _ = app.emit("thumbs-done", copied);
    });
}

/// Segunda fase del escaneo: lee los ítems de cada archivo pendiente, de a varios a la vez.
pub struct DetailsJob {
    pub cancel: AtomicBool,
    /// `(ruta relativa, tamaño, fecha)`, de menor a mayor tamaño.
    pub todo: Vec<(String, u64, u64)>,
    /// Pedidos con prioridad (la carpeta que se está mirando), el siguiente en orden
    /// y cuáles ya tomó un hilo.
    pub queue: Mutex<(VecDeque<usize>, usize, Vec<bool>)>,
}

impl DetailsJob {
    pub fn next(&self) -> Option<usize> {
        let Ok(mut q) = lock(&self.queue) else {
            return None;
        };
        let (first, next, taken) = &mut *q;
        while let Some(i) = first.pop_front() {
            if !taken[i] {
                taken[i] = true;
                return Some(i);
            }
        }
        while *next < taken.len() {
            let i = *next;
            *next += 1;
            if !taken[i] {
                taken[i] = true;
                return Some(i);
            }
        }
        None
    }

    pub fn prioritize(&self, rels: &[String]) {
        let Ok(mut q) = lock(&self.queue) else {
            return;
        };
        for rel in rels.iter().rev() {
            if let Some(i) = self.todo.iter().position(|t| t.0.eq_ignore_ascii_case(rel)) {
                if !q.2[i] {
                    q.0.push_front(i);
                }
            }
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct DetailsProgress {
    pub done: usize,
    pub total: usize,
    pub done_bytes: u64,
    pub total_bytes: u64,
    /// Archivos que ya tienen sus ítems desde el aviso anterior.
    pub rels: Vec<String>,
    pub finished: bool,
}

/// Arranca (o vuelve a arrancar) la segunda fase con lo que le falta a la biblioteca actual.
pub fn start_details(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let (root, todo) = {
        let Ok(lib_guard) = lock(&state.library) else {
            return;
        };
        match lib_guard.as_ref() {
            Some(l) => (l.root.clone(), s4core::pending_details(l)),
            None => return,
        }
    };
    if let Ok(mut det_guard) = lock(&state.details) {
        if let Some(old) = det_guard.take() {
            old.cancel.store(true, Ordering::Relaxed);
        }
    } else {
        return;
    }
    if todo.is_empty() {
        return;
    }
    let n = todo.len();
    let job = Arc::new(DetailsJob {
        cancel: AtomicBool::new(false),
        todo,
        queue: Mutex::new((VecDeque::new(), 0, vec![false; n])),
    });
    if let Ok(mut det_guard) = lock(&state.details) {
        *det_guard = Some(job.clone());
    } else {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || run_details(app, root, job));
}

fn run_details(app: tauri::AppHandle, root: PathBuf, job: Arc<DetailsJob>) {
    use std::sync::mpsc::{channel, RecvTimeoutError};
    let total = job.todo.len();
    let total_bytes: u64 = job.todo.iter().map(|t| t.1).sum();
    let (tx, rx) = channel::<(usize, s4core::PackageIndex)>();
    for _ in 0..s4core::default_workers() {
        let (job, tx, root) = (job.clone(), tx.clone(), root.clone());
        std::thread::spawn(move || {
            while !job.cancel.load(Ordering::Relaxed) {
                let Some(i) = job.next() else { break };
                let (rel, size, modified) = &job.todo[i];
                let idx = s4core::index_package(&root.join(rel), *size, *modified);
                if tx.send((i, idx)).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    let cache = cache_path(&root);
    let mut buffer: Vec<(usize, s4core::PackageIndex)> = Vec::new();
    let (mut done, mut done_bytes) = (0usize, 0u64);
    let (mut last_save, mut unsaved) = (Instant::now(), false);
    loop {
        let finished = match rx.recv_timeout(Duration::from_millis(700)) {
            Ok(r) => {
                buffer.push(r);
                buffer.extend(rx.try_iter());
                false
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => true,
        };
        if job.cancel.load(Ordering::Relaxed) {
            return;
        }
        let state = app.state::<AppState>();
        let mut rels = Vec::new();
        if !buffer.is_empty() {
            // Mientras un refresco tiene la biblioteca, los resultados esperan acá.
            if let Ok(mut lib_guard) = lock(&state.library) {
                if let Some(lib) = lib_guard.as_mut() {
                    for (i, idx) in buffer.drain(..) {
                        let (rel, size, _) = &job.todo[i];
                        done += 1;
                        done_bytes += size;
                        if s4core::apply_details(lib, rel, idx) {
                            rels.push(rel.clone());
                        }
                    }
                    unsaved = true;
                }
            }
        }
        let all_in = finished && buffer.is_empty();
        if !rels.is_empty() || all_in {
            let _ = app.emit(
                "details-progress",
                DetailsProgress {
                    done,
                    total,
                    done_bytes,
                    total_bytes,
                    rels,
                    finished: all_in,
                },
            );
        }
        // La caché se guarda cada tanto: si se cierra la app, la próxima vez sigue desde ahí.
        if unsaved && (all_in || last_save.elapsed() > Duration::from_secs(30)) {
            let copy = lock(&state.library).ok().and_then(|g| g.clone());
            if let Some(lib) = copy {
                if let Some(cache) = cache.as_ref() {
                    let _ = s4core::save_library_cache(&lib, cache);
                }
                unsaved = false;
                last_save = Instant::now();
            }
        }
        if all_in && !unsaved {
            if let Ok(mut d) = lock(&state.details) {
                if d.as_ref().is_some_and(|j| Arc::ptr_eq(j, &job)) {
                    *d = None;
                }
            }
            start_thumb_sync(&app);
            return;
        }
        if finished {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn leer_un_archivo_no_espera_a_los_demas() {
        use super::*;
        let dir = std::env::temp_dir().join(format!("modshelf-abiertos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let key = ResourceKey::new(0x0123, 0, 7);
        let path = |i: usize| dir.join(format!("{i}.package"));
        let total = MAX_OPEN + 6;
        for i in 0..total {
            let mut w = dbpf::PackageWriter::new();
            w.add(dbpf::RawResource::uncompressed(key, vec![i as u8; 9]));
            w.write_to_path(path(i)).unwrap();
        }
        let open = OpenPackages::default();
        for i in (0..total).chain(0..total) {
            assert_eq!(open.read(i, &path(i), &key), Some(vec![i as u8; 9]));
        }
        assert_eq!(open.slots.lock().unwrap().1.len(), MAX_OPEN);
        assert_eq!(open.read(1, &path(1), &ResourceKey::new(1, 1, 1)), None);
        assert_eq!(open.read(99, &path(99), &key), None);

        // Con el archivo 1 ocupado, el 2 se lee igual
        let busy = open.slot(1).unwrap();
        let guard = busy.lock().unwrap();
        std::thread::scope(|s| assert!(s.spawn(|| open.read(2, &path(2), &key)).join().unwrap().is_some()));
        drop(guard);

        // Al cerrar se vuelve a leer del disco lo que haya cambiado
        open.close_all().unwrap();
        std::fs::rename(path(3), path(2)).unwrap();
        assert_eq!(open.read(2, &path(2), &key), Some(vec![3; 9]));
        open.close_all().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn los_perfiles_sobreviven_al_cambio_de_nombre() {
        use std::hash::{Hash, Hasher};
        let mods = std::path::Path::new(r"C:\\Juegos\\Mods");
        assert_eq!(super::folder_tag(std::path::Path::new("a")), "af63dc4c8601ec8c", "FNV-1a de 64 bits");
        let dir = std::env::temp_dir().join(format!("modshelf-nombres-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        mods.hash(&mut h);
        std::fs::write(dir.join(format!("perfiles-{:016x}.json", h.finish())), "míos").unwrap();
        super::rename_old_tags(&dir, mods);
        let new = dir.join(format!("perfiles-{}.json", super::folder_tag(mods)));
        assert_eq!(std::fs::read_to_string(new).unwrap(), "míos");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn solo_se_escribe_dentro_de_mods() {
        let base = std::env::temp_dir().join(format!("modshelf-rutas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (mods, outside) = (base.join("Los Sims 4").join("Mods"), base.join("afuera"));
        std::fs::create_dir_all(mods.join("Pelo")).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let target = |rel: &str| super::validate_target_in_mods(&mods, rel);
        assert_eq!(target("Pelo\\nuevo.package").unwrap(), mods.join("Pelo\\nuevo.package"));
        assert!(target("Sin crear\\a.package").is_ok());
        for bad in ["..\\a.package", "Pelo\\..\\..\\a.package", "C:\\a.package", "\\a.package"] {
            assert!(target(bad).is_err(), "{bad}");
        }
        let link = mods.join("Enlace");
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&link).arg(&outside).output().unwrap();
        assert!(made.status.success());
        assert!(target("Enlace\\a.package").is_err(), "una junction lleva afuera de Mods");
        let many = |rels: &[&str]| super::validate_targets_in_mods(&mods, rels.iter().copied());
        assert!(many(&["Pelo\\a.package", "Pelo\\b.package"]).is_ok());
        assert!(many(&["Pelo\\a.package", "Enlace\\a.package"]).is_err() && many(&["Pelo\\a.package", "..\\b.package"]).is_err());

        let folder = |p: &std::path::Path| super::validate_mods_dir(&p.to_string_lossy());
        assert!(folder(&mods).is_ok());
        assert!(folder(&outside).is_err() && folder(&link).is_err() && folder(&base.join("no existe")).is_err());
        std::fs::remove_dir(&link).unwrap();
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn move_old_data_keeps_the_program() {
        let base = std::env::temp_dir().join(format!("modshelf-mover-{}", std::process::id()));
        let (old, new) = (base.join("viejo"), base.join("nuevo"));
        std::fs::create_dir_all(old.join("preparado")).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        let program = ["modshelf.exe", "uninstall.exe", "LICENSE.txt", "THIRD-PARTY-NOTICES.txt"];
        for f in ["ajustes.json", "indice-1.bin"].into_iter().chain(program) {
            std::fs::write(old.join(f), f).unwrap();
        }
        super::move_old_data(&old, &new);
        assert!(new.join("ajustes.json").is_file() && new.join("indice-1.bin").is_file() && new.join("preparado").is_dir());
        for f in program {
            assert!(old.join(f).is_file() && !new.join(f).exists(), "{f}");
        }
        // Sin programa adentro, la carpeta vieja desaparece.
        for f in program {
            std::fs::remove_file(old.join(f)).unwrap();
        }
        super::move_old_data(&old, &new);
        assert!(!old.exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn damaged_json_is_set_aside() {
        let d = std::env::temp_dir().join(format!("modshelf-json-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let path = d.join("ajustes.json");
        let saved = Settings { mods_dir: "D:\\Mods".into(), ..Default::default() };
        s4core::write_atomic(&path, &serde_json::to_vec(&saved).unwrap()).unwrap();
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1); // sin temporales
        assert_eq!(read_json::<Settings>(&path).unwrap().mods_dir, "D:\\Mods");

        std::fs::write(&path, b"{\"modsDir\": \"D:").unwrap();
        assert!(read_json::<Settings>(&path).is_none());
        assert!(!path.exists());
        let aside = std::fs::read_dir(&d).unwrap().next().unwrap().unwrap().path();
        assert_eq!(std::fs::read(aside).unwrap(), b"{\"modsDir\": \"D:");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn plain_path_handles_local_and_network() {
        assert_eq!(super::plain_path(r"\\?\C:\Juegos\Mods"), r"C:\Juegos\Mods");
        assert_eq!(super::plain_path(r"\\?\UNC\srv\comp\Sims\Mods"), r"\\srv\comp\Sims\Mods");
        assert_eq!(super::plain_path(r"D:\Mods"), r"D:\Mods");
    }

    use super::*;

    fn job(n: usize) -> DetailsJob {
        let todo = (0..n)
            .map(|i| (format!("C\\f{i}.package"), i as u64, 0))
            .collect();
        DetailsJob {
            cancel: AtomicBool::new(false),
            todo,
            queue: Mutex::new((VecDeque::new(), 0, vec![false; n])),
        }
    }

    #[test]
    fn prioritized_files_go_first_and_nothing_repeats() {
        let j = job(6);
        assert_eq!(j.next(), Some(0));
        // La carpeta abierta pide 4 y 2 (y 0, que ya se tomó).
        j.prioritize(&[
            "C\\f4.package".into(),
            "c\\F2.PACKAGE".into(),
            "C\\f0.package".into(),
        ]);
        assert_eq!(j.next(), Some(4));
        assert_eq!(j.next(), Some(2));
        let rest: Vec<usize> = std::iter::from_fn(|| j.next()).collect();
        assert_eq!(rest, vec![1, 3, 5]);
    }

    #[test]
    fn clean_file_name_rejects_reserved_windows_names() {
        assert!(clean_file_name("CON").is_err());
        assert!(clean_file_name("nul.package").is_err());
        assert_eq!(clean_file_name("Mi Merge").unwrap(), "Mi Merge.package");
    }

    #[test]
    fn worker_pool_runs_all_jobs_on_bounded_threads() {
        use std::sync::atomic::AtomicUsize;

        let pool = WorkerPool::new(4);
        let count = Arc::new(AtomicUsize::new(0));
        let (done_tx, done_rx) = mpsc::channel();
        for _ in 0..32 {
            let count = count.clone();
            let tx = done_tx.clone();
            pool.execute(move || {
                count.fetch_add(1, Ordering::Relaxed);
                let _ = tx.send(());
            });
        }
        drop(done_tx);
        for _ in 0..32 {
            done_rx.recv().unwrap();
        }
        assert_eq!(count.load(Ordering::Relaxed), 32);
    }
}
