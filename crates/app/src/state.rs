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

pub type OpenPackage = (Package, HashMap<ResourceKey, IndexEntry>);

pub const BUILT_IN_CF_KEY: Option<&str> = option_env!("MODSHELF_CF_KEY");

#[derive(Default)]
pub struct AppState {
    pub mods: Mutex<Option<PathBuf>>,
    pub library: Mutex<Option<Library>>,
    /// Archivos abiertos para servir miniaturas, con su índice por clave.
    pub open: Mutex<HashMap<usize, OpenPackage>>,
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
    settings_path()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_settings(s: &Settings) -> AppResult<()> {
    let p = settings_path().ok_or("No se encontró la carpeta de datos de la app")?;
    let parent = p
        .parent()
        .ok_or("No se encontró la carpeta de datos de la app")?;
    std::fs::create_dir_all(parent)?;
    let data = serde_json::to_vec_pretty(s)
        .map_err(|e| AppError::Message(format!("No se pudo guardar la configuración: {e}")))?;
    std::fs::write(p, data)?;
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
        None if !chosen.is_empty() && Path::new(&chosen).is_dir() => PathBuf::from(chosen),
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

/// Identifica la carpeta Mods en los nombres de archivo de la caché.
pub fn folder_tag(mods: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    mods.hash(&mut h);
    format!("{:016x}", h.finish())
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
        if lower == "modshelf.exe" || lower == "uninstall.exe" {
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

/// Verifica que `backup` exista como archivo real dentro de `root` (sin traversal ni symlinks).
pub fn validate_backup_path(root: &Path, backup: &Path) -> AppResult<PathBuf> {
    let root_canon = root
        .canonicalize()
        .map_err(|_| AppError::Message("Ruta no permitida".into()))?;
    let backup_canon = backup
        .canonicalize()
        .map_err(|_| AppError::Message("Ruta no permitida".into()))?;
    if !backup_canon.starts_with(&root_canon) || !backup_canon.is_file() {
        return Err("Ruta no permitida".into());
    }
    Ok(backup_canon)
}

/// Verifica que un destino nuevo (o su ancestro existente más cercano) permanezca dentro de `mods`.
pub fn validate_target_in_mods(mods: &Path, rel: &str) -> AppResult<PathBuf> {
    if !s4core::is_safe_rel_path(rel) {
        return Err("Ruta no permitida".into());
    }
    let mods_canon = mods.canonicalize()?;
    let mut cur = mods.to_path_buf();
    for seg in rel.split(['\\', '/']) {
        cur.push(seg);
        if let Ok(meta) = std::fs::symlink_metadata(&cur) {
            if meta.file_type().is_symlink() {
                return Err("Ruta no permitida".into());
            }
            if !cur.canonicalize()?.starts_with(&mods_canon) {
                return Err("Ruta fuera de Mods".into());
            }
        }
    }
    Ok(mods.join(rel))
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
        let Ok(mut guard) = lock(&state.thumbs) else { return };
        if guard.is_none() {
            *guard = thumbs::ThumbStore::open(&dir, &folder_tag(&lib.root)).ok();
        }
        let mut copied = 0;
        if let Some(store) = guard.as_mut() {
            let progress = |d: usize, t: usize| {
                let _ = app.emit("thumbs-progress", (d, t));
            };
            copied = store
                .sync(&lib, &progress, &|| stop.load(Ordering::Relaxed))
                .unwrap_or(0);
        }
        drop(guard);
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
    fn move_old_data_keeps_the_program() {
        let base = std::env::temp_dir().join(format!("modshelf-mover-{}", std::process::id()));
        let (old, new) = (base.join("viejo"), base.join("nuevo"));
        std::fs::create_dir_all(old.join("preparado")).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        for f in ["ajustes.json", "indice-1.bin", "modshelf.exe", "uninstall.exe"] {
            std::fs::write(old.join(f), f).unwrap();
        }
        super::move_old_data(&old, &new);
        assert!(new.join("ajustes.json").is_file() && new.join("indice-1.bin").is_file() && new.join("preparado").is_dir());
        assert!(old.join("modshelf.exe").is_file() && old.join("uninstall.exe").is_file());
        assert!(!new.join("modshelf.exe").exists());
        // Sin programa adentro, la carpeta vieja desaparece.
        std::fs::remove_file(old.join("modshelf.exe")).unwrap();
        std::fs::remove_file(old.join("uninstall.exe")).unwrap();
        super::move_old_data(&old, &new);
        assert!(!old.exists());
        std::fs::remove_dir_all(&base).unwrap();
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
    fn validate_backup_path_rejects_traversal_and_accepts_real_backup() {
        let base = std::env::temp_dir().join("modshelf-validate-backup-test");
        let _ = std::fs::remove_dir_all(&base);
        let backups = base.join("Modshelf_Backups");
        let nested = backups.join("2026-12-03_120000");
        std::fs::create_dir_all(&nested).unwrap();
        let ok = nested.join("ok.package");
        let outside = base.join("outside.package");
        std::fs::write(&ok, b"DBPF").unwrap();
        std::fs::write(&outside, b"DBPF").unwrap();

        assert!(validate_backup_path(&backups, &ok).is_ok());
        // Lexical starts_with(&backups) sería true, pero canonicalize lo frena.
        let traversal = backups.join("..").join("outside.package");
        assert!(traversal.starts_with(&backups));
        assert!(validate_backup_path(&backups, &traversal).is_err());

        let _ = std::fs::remove_dir_all(&base);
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
