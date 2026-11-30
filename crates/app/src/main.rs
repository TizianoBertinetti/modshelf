//! Modshelf: ventana de Tauri sobre el escaneo de `s4core`.
//!
//! Por ahora la app solo lee. La carpeta Mods no se modifica.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod game;
mod pose;
mod catalog;
mod sim;
mod thumbs;
mod viewer;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dbpf::{body_type_name, age_gender_labels, type_info, IndexEntry, Package, ResourceKey};
use s4core::{ItemKind, Library};
use serde::Serialize;
use tauri::http::{Request, Response};
use tauri::{Emitter, Manager, State};

#[derive(Default)]
struct AppState {
    mods: Mutex<Option<PathBuf>>,
    library: Mutex<Option<Library>>,
    /// Archivos abiertos para servir miniaturas, con su índice por clave.
    open: Mutex<HashMap<usize, (Package, HashMap<ResourceKey, IndexEntry>)>>,
    /// Archivos preparados para instalar.
    staged: Mutex<Vec<s4core::install::Staged>>,
    /// Lectura en segundo plano de los ítems de los archivos que solo tienen su índice.
    details: Mutex<Option<Arc<DetailsJob>>>,
    /// Copia de miniaturas en el disco del sistema, si está activada en Ajustes.
    thumbs: Mutex<Option<thumbs::ThumbStore>>,
    /// Para cortar la copia de miniaturas en curso.
    thumb_job: Mutex<Option<Arc<AtomicBool>>>,
}

#[derive(Serialize, serde::Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    /// Copiar las miniaturas al disco del sistema.
    thumbs_on_ssd: bool,
    /// Clave de la API de CurseForge que pegó el usuario (nunca vuelve a la pantalla).
    curseforge_key: String,
}

fn settings_path() -> Option<PathBuf> {
    Some(app_dir()?.join("ajustes.json"))
}

fn load_settings() -> Settings {
    settings_path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_settings(s: &Settings) -> Result<(), String> {
    let p = settings_path().ok_or("No se encontró la carpeta de datos de la app")?;
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(p, serde_json::to_vec_pretty(s).unwrap()).map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsDto {
    thumbs_on_ssd: bool,
    /// Unidad donde se guarda la copia (la del sistema) y si Mods está en un disco mecánico.
    app_drive: String,
    mods_hdd: Option<bool>,
    app_hdd: Option<bool>,
    /// Lo que ocupa hoy la copia en disco.
    thumbs_disk: u64,
    copying: bool,
    /// Se puede usar CurseForge (con la clave incluida en la app o con una propia).
    curseforge: bool,
    /// El usuario pegó una clave propia.
    curseforge_own: bool,
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> SettingsDto {
    let dir = app_dir().unwrap_or_default();
    let mods = state.mods.lock().unwrap().clone();
    let tag = mods.as_deref().map(folder_tag).unwrap_or_default();
    SettingsDto {
        thumbs_on_ssd: load_settings().thumbs_on_ssd,
        app_drive: dir.to_string_lossy().get(0..2).unwrap_or("").to_string(),
        mods_hdd: mods.as_deref().and_then(seek_penalty),
        app_hdd: seek_penalty(&dir),
        thumbs_disk: ["bin", "idx"].iter().map(|e| std::fs::metadata(dir.join(format!("miniaturas-{tag}.{e}"))).map_or(0, |m| m.len())).sum(),
        copying: state.thumb_job.lock().unwrap().is_some(),
        curseforge: cf_key().is_ok(),
        curseforge_own: !load_settings().curseforge_key.is_empty(),
    }
}

/* ------------------------------ Catálogo de mods ------------------------------ */

/// Clave de CurseForge de Modshelf, incluida al compilar con la variable de entorno
/// `MODSHELF_CF_KEY` (nunca en el código fuente).
const BUILT_IN_CF_KEY: Option<&str> = option_env!("MODSHELF_CF_KEY");

/// La clave propia del usuario, si pegó una; si no, la incluida en la app.
fn cf_key() -> Result<String, String> {
    let k = load_settings().curseforge_key;
    if !k.is_empty() {
        return Ok(k);
    }
    BUILT_IN_CF_KEY.map(str::trim).filter(|k| !k.is_empty()).map(String::from).ok_or_else(|| "Falta la clave de CurseForge.".into())
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Guarda la clave de CurseForge después de comprobar que funciona; vacía la borra.
#[tauri::command]
async fn cf_set_key(key: String) -> Result<(), String> {
    let key: String = key.trim().chars().filter(|c| !c.is_whitespace()).collect();
    if !key.is_empty() {
        let k = key.clone();
        blocking(move || catalog::check_key(&k)).await?;
    }
    let mut s = load_settings();
    s.curseforge_key = key;
    save_settings(&s)
}

#[tauri::command]
async fn cf_categories() -> Result<Vec<catalog::Category>, String> {
    let key = cf_key()?;
    blocking(move || catalog::categories(&key)).await
}

#[tauri::command]
async fn cf_search(query: catalog::SearchQuery) -> Result<catalog::SearchResult, String> {
    let key = cf_key()?;
    blocking(move || catalog::search(&key, &query)).await
}

#[tauri::command]
async fn cf_description(mod_id: u64) -> Result<String, String> {
    let key = cf_key()?;
    blocking(move || catalog::description(&key, mod_id)).await
}

/// Descarga un archivo de CurseForge a la caché y devuelve su ruta, para instalarlo con el
/// flujo de siempre (que muestra qué trae y dónde va antes de copiar nada).
#[tauri::command]
async fn cf_download(mod_id: u64, file_id: u64) -> Result<String, String> {
    let key = cf_key()?;
    let dir = dirs::cache_dir().ok_or("Sin carpeta de caché")?.join("Modshelf").join("descargas");
    blocking(move || catalog::download(&key, mod_id, file_id, &dir)).await.map(|p| p.to_string_lossy().to_string())
}

/// Mods bajados a Descargas en los últimos días.
#[tauri::command]
async fn recent_downloads(state: State<'_, AppState>, days: u64) -> Result<Vec<catalog::Download>, String> {
    let names: std::collections::HashSet<String> = state
        .library
        .lock()
        .unwrap()
        .as_ref()
        .map(|lib| lib.packages.iter().map(|p| &p.rel).chain(lib.scripts.iter().map(|s| &s.rel)).map(|r| r.rsplit('\\').next().unwrap_or(r).to_lowercase()).collect())
        .unwrap_or_default();
    blocking(move || Ok(catalog::recent_downloads(days.clamp(1, 90), &|n| names.contains(n)))).await
}

/// Abre un sitio de mods en el navegador (solo sitios conocidos, por HTTPS).
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !catalog::can_open(&url) {
        return Err("Ese enlace no se abre desde Modshelf.".into());
    }
    std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", &url]).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Cuánto ocuparían las miniaturas y cuánto ya está copiado.
#[tauri::command]
async fn thumb_estimate(state: State<'_, AppState>) -> Result<thumbs::Estimate, String> {
    let lib = state.library.lock().unwrap().clone().ok_or("Todavía no se escaneó Mods")?;
    let dir = app_dir().ok_or("Sin carpeta de datos")?;
    let tag = folder_tag(&lib.root);
    tauri::async_runtime::spawn_blocking(move || {
        let store = thumbs::ThumbStore::open(&dir, &tag).map_err(|e| e.to_string())?;
        let e = store.estimate(&lib);
        drop(store);
        // Abrir la copia para medir no debe dejar archivos vacíos si la opción está apagada.
        if !load_settings().thumbs_on_ssd {
            thumbs::ThumbStore::remove(&dir, &tag);
        }
        Ok(e)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Activa o desactiva la copia. Al desactivarla se borra y devuelve los bytes liberados.
#[tauri::command]
async fn set_thumbs_on_ssd(app: tauri::AppHandle, state: State<'_, AppState>, on: bool) -> Result<u64, String> {
    let mut s = load_settings();
    s.thumbs_on_ssd = on;
    save_settings(&s)?;
    if on {
        start_thumb_sync(&app);
        return Ok(0);
    }
    if let Some(job) = state.thumb_job.lock().unwrap().take() {
        job.store(true, Ordering::Relaxed);
    }
    // Espera a que la copia en curso suelte el archivo (corta entre un .package y el siguiente).
    let mut store = state.thumbs.lock().unwrap();
    *store = None;
    let mods = state.mods.lock().unwrap().clone();
    Ok(match (app_dir(), mods) {
        (Some(dir), Some(m)) => thumbs::ThumbStore::remove(&dir, &folder_tag(&m)),
        _ => 0,
    })
}

/// Copia (en segundo plano) las miniaturas que falten, si la opción está activada.
fn start_thumb_sync(app: &tauri::AppHandle) {
    if !load_settings().thumbs_on_ssd {
        return;
    }
    let state = app.state::<AppState>();
    let Some(lib) = state.library.lock().unwrap().clone() else { return };
    let Some(dir) = app_dir() else { return };
    let stop = Arc::new(AtomicBool::new(false));
    if let Some(old) = state.thumb_job.lock().unwrap().replace(stop.clone()) {
        old.store(true, Ordering::Relaxed);
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let mut guard = state.thumbs.lock().unwrap();
        if guard.is_none() {
            *guard = thumbs::ThumbStore::open(&dir, &folder_tag(&lib.root)).ok();
        }
        let mut copied = 0;
        if let Some(store) = guard.as_mut() {
            let progress = |d: usize, t: usize| {
                let _ = app.emit("thumbs-progress", (d, t));
            };
            copied = store.sync(&lib, &progress, &|| stop.load(Ordering::Relaxed)).unwrap_or(0);
        }
        drop(guard);
        let mut job = state.thumb_job.lock().unwrap();
        if job.as_ref().is_some_and(|j| Arc::ptr_eq(j, &stop)) {
            *job = None;
        }
        drop(job);
        let _ = app.emit("thumbs-done", copied);
    });
}

/// Segunda fase del escaneo: lee los ítems de cada archivo pendiente, de a varios a la vez.
struct DetailsJob {
    cancel: AtomicBool,
    /// `(ruta relativa, tamaño, fecha)`, de menor a mayor tamaño.
    todo: Vec<(String, u64, u64)>,
    /// Pedidos con prioridad (la carpeta que se está mirando), el siguiente en orden
    /// y cuáles ya tomó un hilo.
    queue: Mutex<(VecDeque<usize>, usize, Vec<bool>)>,
}

impl DetailsJob {
    fn next(&self) -> Option<usize> {
        let mut q = self.queue.lock().unwrap();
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

    fn prioritize(&self, rels: &[String]) {
        let mut q = self.queue.lock().unwrap();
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
struct DetailsProgress {
    done: usize,
    total: usize,
    done_bytes: u64,
    total_bytes: u64,
    /// Archivos que ya tienen sus ítems desde el aviso anterior.
    rels: Vec<String>,
    finished: bool,
}

/// Arranca (o vuelve a arrancar) la segunda fase con lo que le falta a la biblioteca actual.
fn start_details(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let (root, todo) = match state.library.lock().unwrap().as_ref() {
        Some(l) => (l.root.clone(), s4core::pending_details(l)),
        None => return,
    };
    if let Some(old) = state.details.lock().unwrap().take() {
        old.cancel.store(true, Ordering::Relaxed);
    }
    if todo.is_empty() {
        return;
    }
    let n = todo.len();
    let job = Arc::new(DetailsJob { cancel: AtomicBool::new(false), todo, queue: Mutex::new((VecDeque::new(), 0, vec![false; n])) });
    *state.details.lock().unwrap() = Some(job.clone());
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
            if let Some(lib) = state.library.lock().unwrap().as_mut() {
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
        let all_in = finished && buffer.is_empty();
        if !rels.is_empty() || all_in {
            let _ = app.emit("details-progress", DetailsProgress { done, total, done_bytes, total_bytes, rels, finished: all_in });
        }
        // La caché se guarda cada tanto: si se cierra la app, la próxima vez sigue desde ahí.
        if unsaved && (all_in || last_save.elapsed() > Duration::from_secs(30)) {
            let copy = state.library.lock().unwrap().clone();
            if let Some(lib) = copy {
                if let Some(cache) = cache.as_ref() {
                    let _ = s4core::save_library_cache(&lib, cache);
                }
                unsaved = false;
                last_save = Instant::now();
            }
        }
        if all_in && !unsaved {
            let mut d = state.details.lock().unwrap();
            if d.as_ref().is_some_and(|j| Arc::ptr_eq(j, &job)) {
                *d = None;
            }
            drop(d);
            start_thumb_sync(&app);
            return;
        }
        if finished {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrayEntryDto {
    id: String,
    kind: &'static str,
    name: String,
    description: String,
    creator: String,
    sims: Vec<String>,
    image: Option<String>,
    sim_images: Vec<Option<String>>,
    size: u64,
    modified: u64,
    error: Option<String>,
    /// CC de Mods que usa: (archivo relativo a Mods, clave del ítem).
    items: Vec<(String, String)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TrayDto {
    path: String,
    exists: bool,
    entries: Vec<TrayEntryDto>,
    ms: u128,
}

/// Familias, terrenos y habitaciones de la carpeta Tray, con el CC de Mods que usa cada una.
#[tauri::command]
async fn load_tray(state: State<'_, AppState>) -> Result<TrayDto, String> {
    let dir = sims_dir(&state)?.join("Tray");
    let lib = state.library.lock().unwrap().clone().ok_or("Todavía no se escaneó Mods")?;
    tauri::async_runtime::spawn_blocking(move || {
        use s4core::tray;
        let start = Instant::now();
        let exists = dir.is_dir();
        let entries = if exists { tray::list_tray(&dir) } else { Vec::new() };
        let instances = tray::item_instances(&lib);
        let entries = entries
            .into_iter()
            .map(|e| {
                let used = tray::items_used(&tray::tray_refs(&dir, &e), &instances);
                TrayEntryDto {
                    id: format!("{:016x}", e.id),
                    kind: match e.kind {
                        tray::TrayKind::Household => "household",
                        tray::TrayKind::Lot => "lot",
                        tray::TrayKind::Room => "room",
                        tray::TrayKind::Other(_) => "other",
                    },
                    items: used
                        .into_iter()
                        .filter_map(|(p, i)| {
                            let f = &lib.packages[p];
                            Some((f.rel.clone(), f.index.items[i].root_key()?.to_string()))
                        })
                        .collect(),
                    name: e.name,
                    description: e.description,
                    creator: e.creator,
                    sims: e.sims,
                    image: e.image,
                    sim_images: e.sim_images,
                    size: e.size,
                    modified: e.modified,
                    error: e.error,
                }
            })
            .collect();
        TrayDto { path: dir.display().to_string(), exists, entries, ms: start.elapsed().as_millis() }
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SimPartDto {
    body_type: u32,
    /// "mods" (está en tu carpeta Mods), "game" (es del juego) o "missing".
    source: &'static str,
    instance: String,
    /// Para las de Mods: archivo en la biblioteca y clave del CASP.
    p: Option<usize>,
    key: Option<String>,
    name: String,
    /// Piel: cabeza y partes desnudas (se muestran con color parejo).
    skin: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SimOutfitDto {
    name: String,
    age: u32,
    gender: u32,
    /// Instancia del tono de piel.
    skin_tone: String,
    /// Esqueleto para la pose: "au", "cu" o "pu" (sin pose para bebés).
    rig: Option<&'static str>,
    /// Forma guardada para las mallas (`/pose/<rig>/<shape>/...`) y cuántos sliders se aplican.
    shape: String,
    modifiers: usize,
    shaped: usize,
    /// Categorías de los atuendos, en orden.
    outfits: Vec<u32>,
    outfit: usize,
    parts: Vec<SimPartDto>,
}

/// Partes del atuendo `outfit` (por defecto, el primero diario) de un Sim de una familia de Tray.
#[tauri::command]
async fn sim_outfit(state: State<'_, AppState>, id: String, sim: usize, outfit: Option<usize>) -> Result<SimOutfitDto, String> {
    let dir = sims_dir(&state)?.join("Tray");
    let lib = state.library.lock().unwrap().clone().ok_or("Todavía no se escaneó Mods")?;
    tauri::async_runtime::spawn_blocking(move || {
        let sims = sim::household(&dir, &id)?;
        let s = sims.get(sim).ok_or("No existe ese Sim.")?;
        let (body_shape, shaped) = sim::Resolver::new(lib.clone()).sim_shape(s, body_prefix(s.age, s.gender));
        let shape = format!("{}-{sim}", id.to_ascii_lowercase());
        crate::pose::remember_shape(shape.clone(), body_shape);
        if s.outfits.is_empty() {
            return Err("Este Sim no tiene atuendos guardados.".into());
        }
        let oi = outfit.filter(|&o| o < s.outfits.len()).unwrap_or_else(|| s.outfits.iter().position(|o| o.category == 0).unwrap_or(0));
        let instances = s4core::tray::item_instances(&lib);
        let game = crate::game::game_index().ok();
        let parts = s.outfits[oi]
            .parts
            .iter()
            .map(|&(bt, inst)| {
                let mods = instances.get(&inst).and_then(|v| v.first()).and_then(|&(p, i)| {
                    let it = &lib.packages[p].index.items[i];
                    let sw = it.swatches.iter().find(|s| s.casp.instance == inst)?;
                    Some((p, sw.casp, it.title.clone()))
                });
                let (source, p, key, name) = match mods {
                    Some((p, k, name)) => ("mods", Some(p), Some(format!("{:08X}/{:08X}/{:016X}", k.type_id, k.group, k.instance)), name),
                    None => match &game {
                        Some(g) if g.has_part(inst) => {
                            let name = crate::game::game_part(inst).map(|(c, _, _)| c.name).unwrap_or_default();
                            ("game", None, None, name)
                        }
                        _ => ("missing", None, None, String::new()),
                    },
                };
                let skin = bt == 3 || name.to_ascii_lowercase().contains("nude");
                SimPartDto { body_type: bt, source, instance: format!("{inst:016X}"), p, key, name, skin }
            })
            .collect();
        Ok(SimOutfitDto { name: s.name.clone(), age: s.age, gender: s.gender, skin_tone: format!("{:016X}", s.skin_tone), rig: rig_prefix(s.age), shape, modifiers: s.modifiers.len(), shaped, outfits: s.outfits.iter().map(|o| o.category).collect(), outfit: oi, parts })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `http://tray.localhost/<archivo de Tray>[?alpha]`: la foto decodificada.
fn tray_image_response(app: &tauri::AppHandle, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let not_found = || Response::builder().status(404).body(Vec::new()).unwrap();
    let name = req.uri().path().trim_matches('/');
    let name = percent_decode(name);
    // Solo nombres de archivo de Tray, sin carpetas.
    let ok_ext = [".hhi", ".sgi", ".bpi", ".rmi"].iter().any(|e| name.to_ascii_lowercase().ends_with(e));
    if !ok_ext || name.contains(['/', '\\', ':']) || name.contains("..") || !name.contains('!') {
        return not_found();
    }
    let Ok(dir) = sims_dir(&app.state::<AppState>()) else { return not_found() };
    let Ok(raw) = std::fs::read(dir.join("Tray").join(&name)) else { return not_found() };
    let Some(jpeg) = s4core::tray::decode_image(&raw) else { return not_found() };
    thumb_body(jpeg, req.uri().query().is_some_and(|q| q.contains("alpha")))
}

/// Prefijo de los mapas de cuerpo del juego según edad y género.
fn body_prefix(age: u32, gender: u32) -> Option<&'static str> {
    match age {
        1 | 2 | 0x80 => None,
        4 => Some("cu"),
        _ if gender & 0x1000 != 0 => Some("ym"),
        _ => Some("yf"),
    }
}

/// Edad del Sim (banderas de CAS) → esqueleto del juego.
fn rig_prefix(age: u32) -> Option<&'static str> {
    match age {
        1 => None,
        0x80 => Some("iu"),
        2 => Some("pu"),
        4 => Some("cu"),
        _ => Some("au"),
    }
}

/// `http://cas3d.localhost/skin/<familia>/<sim>/<atuendo>`: la piel compuesta del Sim (PNG).
fn skin_response(app: &tauri::AppHandle, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let fail = |m: &str| Response::builder().status(404).header("Access-Control-Allow-Origin", "*").body(m.as_bytes().to_vec()).unwrap();
    let parts: Vec<&str> = req.uri().path().trim_matches('/').split('/').collect();
    let ["skin", id, sim, outfit] = parts[..] else { return fail("Pedido inválido.") };
    let (Ok(si), Ok(oi)) = (sim.parse::<usize>(), outfit.parse::<usize>()) else { return fail("Pedido inválido.") };
    let state = app.state::<AppState>();
    let Ok(dir) = sims_dir(&state) else { return fail("No se encontró la carpeta de Los Sims 4.") };
    let Some(lib) = state.library.lock().unwrap().clone() else { return fail("Todavía no se escaneó Mods.") };
    let result = sim::household(&dir.join("Tray"), id).and_then(|sims| {
        let s = sims.get(si).ok_or("No existe ese Sim.")?;
        let o = s.outfits.get(oi).ok_or("No existe ese atuendo.")?;
        let mut r = sim::Resolver::new(lib);
        sim::skin_atlas(&mut r, &o.parts, s.skin_tone)
    });
    match result {
        Ok(img) => Response::builder()
            .header("Content-Type", "image/png")
            .header("Access-Control-Allow-Origin", "*")
            .body(dbpf::encode_png(&img))
            .unwrap(),
        Err(e) => fail(&e),
    }
}

/// `%21` → `!` y similares (el nombre llega codificado en la URL).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Lee primero los archivos de la carpeta que se está mirando.
#[tauri::command]
fn prioritize(state: State<'_, AppState>, rels: Vec<String>) {
    if let Some(job) = state.details.lock().unwrap().as_ref() {
        job.prioritize(&rels);
    }
}

/// La biblioteca tal como está ahora (con lo que ya completó la segunda fase).
#[tauri::command]
async fn library_now(state: State<'_, AppState>) -> Result<LibraryDto, String> {
    let g = state.library.lock().unwrap();
    let lib = g.as_ref().ok_or("Todavía no se escaneó Mods")?;
    Ok(to_dto(lib, 0))
}

/// Carpeta Mods: la de Documentos, o la de `MODSHELF_MODS` (para pruebas con una copia).
fn default_mods() -> Option<PathBuf> {
    let p = match std::env::var_os("MODSHELF_MODS") {
        Some(dir) => PathBuf::from(dir),
        None => dirs::document_dir()?.join("Electronic Arts").join("The Sims 4").join("Mods"),
    };
    p.is_dir().then_some(p)
}

/// Identifica la carpeta Mods en los nombres de archivo de la caché.
fn folder_tag(mods: &std::path::Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    mods.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Carpeta de Modshelf en el disco del sistema (`%LOCALAPPDATA%\Modshelf`).
fn app_dir() -> Option<PathBuf> {
    let base = dirs::cache_dir()?;
    let dir = base.join("Modshelf");
    // La app se llamaba «Sim Vault»: la caché de antes se mueve una vez, así no hay que volver a leer todo
    let old = base.join(["Sim", "Vault"].concat());
    if !dir.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &dir);
    }
    Some(dir)
}

/// Una caché por carpeta Mods, así una carpeta de prueba no pisa la real.
fn cache_path(mods: &std::path::Path) -> Option<PathBuf> {
    Some(app_dir()?.join(format!("indice-{}.bin", folder_tag(mods))))
}

fn key_str(k: &ResourceKey) -> String {
    key_with(k, b'/')
}

/// `TTTTTTTT<sep>GGGGGGGG<sep>IIIIIIIIIIIIIIII` en hexadecimal, sin pasar por `format!` (se arma
/// una por ítem al abrir la biblioteca: unas 90.000 veces).
fn key_with(k: &ResourceKey, sep: u8) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    fn put(out: &mut Vec<u8>, v: u64, digits: u32) {
        for i in (0..digits).rev() {
            out.push(HEX[((v >> (i * 4)) & 0xF) as usize]);
        }
    }
    let mut out = Vec::with_capacity(34);
    put(&mut out, k.type_id as u64, 8);
    out.push(sep);
    put(&mut out, k.group as u64, 8);
    out.push(sep);
    put(&mut out, k.instance, 16);
    String::from_utf8(out).unwrap()
}

fn type_tag(t: u32) -> String {
    type_info(t).map_or_else(|| format!("{t:08X}"), |i| i.tag.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PackageDto {
    rel: String,
    size: u64,
    modified: u64,
    resources: u32,
    items: u32,
    loose: u32,
    unreadable: u32,
    error: Option<String>,
    /// Todavía no se leyeron sus ítems.
    partial: bool,
}

/// Valores repetidos (creadores, categorías…): se manda la lista una vez y cada ítem lleva el índice.
struct Dict<T> {
    list: Vec<T>,
    map: HashMap<T, u32>,
}

impl<T: std::hash::Hash + Eq + Clone> Dict<T> {
    fn new() -> Self {
        Dict { list: Vec::new(), map: HashMap::new() }
    }
    fn id(&mut self, v: T) -> u32 {
        if let Some(&i) = self.map.get(&v) {
            return i;
        }
        let i = self.list.len() as u32;
        self.list.push(v.clone());
        self.map.insert(v, i);
        i
    }
}

/// Los ítems por columnas: una lista por campo, en el mismo orden. Así no se repiten los
/// nombres de los campos en cada uno de los ~45.000 ítems, y los textos repetidos van una vez.
/// La interfaz los vuelve a armar (`unpackItems`).
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct ItemCols {
    /// Archivo de la biblioteca.
    p: Vec<u32>,
    /// 1 si es un objeto, 0 si es CAS.
    obj: Vec<u8>,
    name: Vec<String>,
    /// Vacío si es igual al nombre (o, en objetos, a "Objeto " + nombre).
    title: Vec<String>,
    /// Índices en `creators`, `cats`, `genders` y `ageSets`.
    creator: Vec<u32>,
    creators: Vec<String>,
    cat: Vec<u32>,
    cats: Vec<&'static str>,
    gender: Vec<u32>,
    genders: Vec<&'static str>,
    ages: Vec<u32>,
    age_sets: Vec<Vec<&'static str>>,
    sw: Vec<u32>,
    /// Colores de los swatches como RGB (número).
    colors: Vec<Vec<u32>>,
    size: Vec<u64>,
    res: Vec<u32>,
    shared: Vec<u32>,
    /// Clave del ítem: tipo y grupo (`TTTTTTTT:GGGGGGGG`, índice en `keyTg`) e instancia.
    key_tg: Vec<u32>,
    key_tgs: Vec<String>,
    key_inst: Vec<String>,
    /// Miniatura: tipo y grupo (`TTTTTTTT/GGGGGGGG`, índice en `thumbTgs`, o -1 si no hay) e
    /// instancia (vacía si es la misma del ítem).
    thumb_tg: Vec<i32>,
    thumb_tgs: Vec<String>,
    thumb_inst: Vec<String>,
    /// Ítems con algún conflicto (índices).
    conflicts: Vec<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConflictDto {
    packages: Vec<usize>,
    keys: usize,
    types: BTreeMap<String, usize>,
    /// Ítems afectados (índices en `items`).
    items: Vec<usize>,
    /// Hasta 20 claves de ejemplo.
    sample: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ScriptDto {
    rel: String,
    size: u64,
    depth: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryDto {
    mods_path: String,
    packages: Vec<PackageDto>,
    items: ItemCols,
    conflicts: Vec<ConflictDto>,
    scripts: Vec<ScriptDto>,
    script_max_depth: usize,
    reindexed: usize,
    scan_ms: u128,
    /// true si Mods está en un disco mecánico.
    hdd: Option<bool>,
    /// Archivos a los que les faltan los ítems, y cuánto pesan.
    pending: usize,
    pending_bytes: u64,
}

fn to_dto(lib: &Library, scan_ms: u128) -> LibraryDto {
    let conflict_map = lib.conflict_map();
    let mut items = ItemCols::default();
    let (mut creators, mut cats, mut genders, mut age_sets) = (Dict::new(), Dict::new(), Dict::new(), Dict::new());
    let (mut key_tgs, mut thumb_tgs) = (Dict::new(), Dict::new());
    // Ítems de cada clave raíz, para enlazar conflictos con ítems.
    let mut item_of_key: HashMap<(usize, ResourceKey), usize> = HashMap::new();
    for (pi, p) in lib.packages.iter().enumerate() {
        for it in &p.index.items {
            let id = items.p.len();
            let mut conflict = false;
            // Solo hace falta saber el ítem de las claves que están en conflicto.
            for s in &it.swatches {
                if conflict_map.contains_key(&s.casp) {
                    item_of_key.insert((pi, s.casp), id);
                    conflict = true;
                }
            }
            let obj = it.kind == ItemKind::Object;
            let (ages, gender) = age_gender_labels(it.age_gender);
            let mut colors: Vec<u32> = it.swatches.iter().filter_map(|s| s.colors.first()).map(|&c| c & 0x00FF_FFFF).collect();
            colors.dedup();
            colors.truncate(12);
            items.p.push(pi as u32);
            items.obj.push(obj as u8);
            let same_title = it.title == it.name || (obj && it.title.strip_prefix("Objeto ") == Some(&it.name));
            items.name.push(it.name.clone());
            items.title.push(if same_title { String::new() } else { it.title.clone() });
            items.creator.push(creators.id(it.creator.clone().unwrap_or_default()));
            items.cat.push(cats.id(if obj { "Objetos" } else { body_type_name(it.body_type) }));
            items.gender.push(genders.id(if obj { "—" } else { gender }));
            items.ages.push(age_sets.id(if obj { Vec::new() } else { ages }));
            items.sw.push(it.swatches.len() as u32);
            items.colors.push(colors);
            items.size.push(it.size);
            items.res.push(it.resource_count);
            items.shared.push(it.shared_count);
            let key = it.root_key().map(|k| key_with(&k, b':')).unwrap_or_default();
            let (tg, inst) = key.split_at(key.len().saturating_sub(16));
            items.key_tg.push(key_tgs.id(tg.trim_end_matches(':').to_string()));
            items.key_inst.push(inst.to_string());
            match it.thumbnail.as_ref().map(key_str) {
                Some(t) => {
                    let (tg, ti) = t.split_at(t.len() - 16);
                    items.thumb_tg.push(thumb_tgs.id(tg.trim_end_matches('/').to_string()) as i32);
                    items.thumb_inst.push(if ti == inst { String::new() } else { ti.to_string() });
                }
                None => {
                    items.thumb_tg.push(-1);
                    items.thumb_inst.push(String::new());
                }
            }
            if conflict {
                items.conflicts.push(id as u32);
            }
        }
    }
    items.creators = creators.list;
    items.cats = cats.list;
    items.genders = genders.list;
    items.age_sets = age_sets.list;
    items.key_tgs = key_tgs.list;
    items.thumb_tgs = thumb_tgs.list;
    let conflicts = lib
        .conflicts
        .iter()
        .map(|c| {
            let mut types = BTreeMap::new();
            let mut its = Vec::new();
            for k in &c.keys {
                *types.entry(type_tag(k.type_id)).or_default() += 1;
                for &p in &c.packages {
                    if let Some(&i) = item_of_key.get(&(p, *k)) {
                        its.push(i);
                    }
                }
            }
            its.sort_unstable();
            its.dedup();
            ConflictDto {
                packages: c.packages.clone(),
                keys: c.keys.len(),
                types,
                items: its,
                sample: c.keys.iter().take(20).map(|k| k.to_string()).collect(),
            }
        })
        .collect();
    LibraryDto {
        mods_path: lib.root.display().to_string(),
        packages: lib
            .packages
            .iter()
            .map(|p| PackageDto {
                rel: p.rel.clone(),
                size: p.index.size,
                modified: p.index.modified,
                resources: p.index.resource_count,
                items: p.index.items.len() as u32,
                loose: p.index.loose.values().sum(),
                unreadable: p.index.unreadable,
                error: p.index.error.clone(),
                partial: p.index.partial,
            })
            .collect(),
        items,
        conflicts,
        scripts: lib.scripts.iter().map(|s| ScriptDto { rel: s.rel.clone(), size: s.size, depth: s.depth }).collect(),
        script_max_depth: s4core::SCRIPT_MAX_DEPTH,
        reindexed: lib.reindexed,
        scan_ms,
        hdd: seek_penalty(&lib.root),
        pending: lib.packages.iter().filter(|p| p.index.partial).count(),
        pending_bytes: lib.packages.iter().filter(|p| p.index.partial).map(|p| p.index.size).sum(),
    }
}

/// Si el disco de `path` es mecánico (Windows informa una "penalidad de búsqueda").
#[cfg(windows)]
fn seek_penalty(path: &std::path::Path) -> Option<bool> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows_sys::Win32::System::Ioctl::{
        PropertyStandardQuery, StorageDeviceSeekPenaltyProperty, DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY,
        STORAGE_PROPERTY_QUERY,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    let s = path.to_string_lossy();
    let drive = s.get(0..2).filter(|d| d.ends_with(':'))?;
    let dev: Vec<u16> = format!("\\\\.\\{drive}").encode_utf16().chain([0]).collect();
    // SAFETY: llamadas a la API de Windows con punteros a variables locales del tamaño indicado.
    unsafe {
        let h = CreateFileW(dev.as_ptr(), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceSeekPenaltyProperty, QueryType: PropertyStandardQuery, AdditionalParameters: [0] };
        let mut out: DEVICE_SEEK_PENALTY_DESCRIPTOR = std::mem::zeroed();
        let mut ret = 0u32;
        let ok = DeviceIoControl(
            h,
            IOCTL_STORAGE_QUERY_PROPERTY,
            &q as *const _ as *const _,
            std::mem::size_of_val(&q) as u32,
            &mut out as *mut _ as *mut _,
            std::mem::size_of_val(&out) as u32,
            &mut ret,
            std::ptr::null_mut(),
        );
        CloseHandle(h);
        (ok != 0).then_some(out.IncursSeekPenalty != 0)
    }
}

#[cfg(not(windows))]
fn seek_penalty(_: &std::path::Path) -> Option<bool> {
    None
}

/// Cuántos archivos leer a la vez: pocos en un disco mecánico, para no hacerlo saltar.
/// Medido en frío sobre un HDD: 8 hilos leen igual o algo mejor que 2 (37 s contra 40 s para 5,5 GB)
/// y 16 empeora; el límite es la velocidad del disco, así que se usa lo mismo en cualquier disco.
fn scan_workers(_mods: &std::path::Path) -> usize {
    s4core::default_workers()
}

/// Lo que había la última vez, sin tocar Mods: para mostrar la app al instante.
#[tauri::command]
async fn load_cached(state: State<'_, AppState>) -> Result<Option<LibraryDto>, String> {
    let mods = {
        let mut m = state.mods.lock().unwrap();
        if m.is_none() {
            *m = default_mods();
        }
        match m.clone() {
            Some(m) => m,
            None => return Ok(None),
        }
    };
    let start = std::time::Instant::now();
    let Some(cache) = cache_path(&mods) else { return Ok(None) };
    let lib = tauri::async_runtime::spawn_blocking(move || s4core::load_cached(&mods, &cache)).await.map_err(|e| e.to_string())?;
    let Some(lib) = lib else { return Ok(None) };
    let dto = to_dto(&lib, start.elapsed().as_millis());
    *state.library.lock().unwrap() = Some(lib);
    Ok(Some(dto))
}

/// Después de un cambio: vuelve a leer solo esos archivos (rutas relativas a Mods).
#[tauri::command]
async fn refresh_files(app: tauri::AppHandle, state: State<'_, AppState>, rels: Vec<String>) -> Result<LibraryDto, String> {
    if rels.iter().any(|r| r.split(['\\', '/']).any(|c| c == "..") || r.contains(':')) {
        return Err("Ruta no permitida".into());
    }
    state.open.lock().unwrap().clear();
    let start = std::time::Instant::now();
    let mut lib = state.library.lock().unwrap().take().ok_or("Todavía no se escaneó Mods")?;
    let rels: Vec<String> = rels.into_iter().map(|r| r.replace('/', "\\")).collect();
    let lib = tauri::async_runtime::spawn_blocking(move || {
        s4core::update_files(&mut lib, &rels);
        lib
    })
    .await
    .map_err(|e| e.to_string())?;
    let dto = to_dto(&lib, start.elapsed().as_millis());
    // La caché se guarda aparte, sin hacer esperar a la interfaz.
    if let Some(cache) = cache_path(&lib.root) {
        let copy = lib.clone();
        std::thread::spawn(move || {
            let _ = s4core::save_library_cache(&copy, &cache);
        });
    }
    *state.library.lock().unwrap() = Some(lib);
    if state.details.lock().unwrap().is_none() {
        start_thumb_sync(&app);
    }
    Ok(dto)
}
#[tauri::command]
async fn load_library(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<LibraryDto, String> {
    let mods = {
        let mut m = state.mods.lock().unwrap();
        if m.is_none() {
            *m = default_mods();
        }
        m.clone().ok_or("No se encontró la carpeta Mods de Los Sims 4 en Documentos.")?
    };
    let handle = app.clone();
    let (lib, ms) = tauri::async_runtime::spawn_blocking(move || {
        let start = std::time::Instant::now();
        let cache = cache_path(&mods);
        let workers = scan_workers(&mods);
        let lib = s4core::scan_quick(&mods, cache.as_deref(), workers, &|done, total| {
            let _ = handle.emit("scan-progress", (done, total));
        });
        (lib, start.elapsed().as_millis())
    })
    .await
    .map_err(|e| e.to_string())?;
    let dto = to_dto(&lib, ms);
    state.open.lock().unwrap().clear();
    *state.library.lock().unwrap() = Some(lib);
    start_details(&app);
    if state.details.lock().unwrap().is_none() {
        start_thumb_sync(&app);
    }
    Ok(dto)
}

/// Si Los Sims 4 está abierto (mientras tanto no se escribe nada).
#[tauri::command]
fn game_running() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq TS4_x64.exe", "/NH", "/FO", "CSV"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains("TS4_x64.exe"))
        .unwrap_or(false)
}

/// Abre el Explorador de Windows con el archivo seleccionado.
#[tauri::command]
fn reveal(state: State<'_, AppState>, rel: String) -> Result<(), String> {
    let mods = state.mods.lock().unwrap().clone().ok_or("Sin carpeta Mods")?;
    let path = mods.join(&rel);
    // Solo rutas dentro de Mods.
    let canon = path.canonicalize().map_err(|e| e.to_string())?;
    if !canon.starts_with(mods.canonicalize().map_err(|e| e.to_string())?) {
        return Err("Ruta fuera de Mods".into());
    }
    std::process::Command::new("explorer").arg(format!("/select,{}", canon.display())).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

// ---------------------------------------------------------------- Escritura

/// Carpeta de Los Sims 4 (la que contiene Mods).
fn sims_dir(state: &AppState) -> Result<PathBuf, String> {
    let mods = state.mods.lock().unwrap().clone().ok_or("Sin carpeta Mods")?;
    mods.parent().map(PathBuf::from).ok_or_else(|| "Carpeta Mods sin carpeta padre".into())
}

/// Copias de seguridad fuera de Mods, para que el juego no las cargue.
fn backup_root(state: &AppState) -> Result<PathBuf, String> {
    Ok(sims_dir(state)?.join("Modshelf_Backups"))
}

fn ensure_game_closed() -> Result<(), String> {
    if game_running() {
        Err("Cerrá Los Sims 4 antes de hacer cambios en tus mods.".into())
    } else {
        Ok(())
    }
}

fn parse_key(s: &str) -> Option<ResourceKey> {
    let mut it = s.split(':');
    let k = ResourceKey::new(
        u32::from_str_radix(it.next()?, 16).ok()?,
        u32::from_str_radix(it.next()?, 16).ok()?,
        u64::from_str_radix(it.next()?, 16).ok()?,
    );
    it.next().is_none().then_some(k)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RemovalDto {
    rel: String,
    removed_items: usize,
    removed_resources: usize,
    kept_shared: usize,
    size_before: u64,
    size_after: u64,
    backup: String,
}

/// Quita ítems de un archivo. `roots` son las claves de sus CASP u OBJD.
#[tauri::command]
async fn remove_items(state: State<'_, AppState>, p: usize, roots: Vec<String>) -> Result<RemovalDto, String> {
    ensure_game_closed()?;
    let keys: Vec<ResourceKey> = roots.iter().map(|r| parse_key(r).ok_or(format!("Clave inválida: {r}"))).collect::<Result<_, _>>()?;
    if keys.is_empty() {
        return Err("No hay ítems para quitar.".into());
    }
    let (path, rel) = {
        let lib = state.library.lock().unwrap();
        let lib = lib.as_ref().ok_or("Todavía no se escaneó Mods")?;
        let f = lib.packages.get(p).ok_or("Archivo desconocido")?;
        (lib.root.join(&f.rel), f.rel.clone())
    };
    // Se sueltan los archivos abiertos para las miniaturas antes de reemplazar nada.
    state.open.lock().unwrap().clear();
    let backups = backup_root(&state)?;
    let r = tauri::async_runtime::spawn_blocking(move || s4core::edit::remove_items(&path, &rel, &keys, &backups).map(|r| (r, rel)))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    let (r, rel) = r;
    Ok(RemovalDto {
        rel,
        removed_items: r.removed_items,
        removed_resources: r.removed_resources,
        kept_shared: r.kept_shared,
        size_before: r.size_before,
        size_after: r.size_after,
        backup: r.backup.display().to_string(),
    })
}

#[derive(serde::Deserialize)]
struct RemoveGroup {
    /// Archivo (posición en `packages`).
    p: usize,
    /// Claves de los CASP u OBJD a quitar de ese archivo.
    roots: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BulkRemovalDto {
    done: Vec<RemovalDto>,
    /// (archivo, error) de los que no se pudieron tocar; quedan como estaban.
    failed: Vec<(String, String)>,
}

/// Quita ítems de muchos archivos. Cada archivo se trata como `remove_items` (copia completa en
/// Modshelf_Backups antes de reescribirlo); si uno falla, se sigue con los demás. Avisa el
/// avance con el evento `remove-progress` (hechos, total, archivo).
#[tauri::command]
async fn remove_items_bulk(app: tauri::AppHandle, state: State<'_, AppState>, groups: Vec<RemoveGroup>) -> Result<BulkRemovalDto, String> {
    ensure_game_closed()?;
    let mut jobs = Vec::new();
    {
        let lib = state.library.lock().unwrap();
        let lib = lib.as_ref().ok_or("Todavía no se escaneó Mods")?;
        for g in groups {
            let keys: Vec<ResourceKey> = g.roots.iter().map(|r| parse_key(r).ok_or(format!("Clave inválida: {r}"))).collect::<Result<_, _>>()?;
            let f = lib.packages.get(g.p).ok_or("Archivo desconocido")?;
            if !keys.is_empty() {
                jobs.push((lib.root.join(&f.rel), f.rel.clone(), keys));
            }
        }
    }
    if jobs.is_empty() {
        return Err("No hay ítems para quitar.".into());
    }
    state.open.lock().unwrap().clear();
    let backups = backup_root(&state)?;
    tauri::async_runtime::spawn_blocking(move || {
        let total = jobs.len();
        let mut out = BulkRemovalDto { done: Vec::new(), failed: Vec::new() };
        for (i, (path, rel, keys)) in jobs.into_iter().enumerate() {
            let _ = app.emit("remove-progress", (i, total, &rel));
            if game_running() {
                out.failed.push((rel, "Se abrió Los Sims 4: se frenó antes de tocar este archivo.".into()));
                continue;
            }
            match s4core::edit::remove_items(&path, &rel, &keys, &backups) {
                Ok(r) => out.done.push(RemovalDto {
                    rel,
                    removed_items: r.removed_items,
                    removed_resources: r.removed_resources,
                    kept_shared: r.kept_shared,
                    size_before: r.size_before,
                    size_after: r.size_after,
                    backup: r.backup.display().to_string(),
                }),
                Err(e) => out.failed.push((rel, e.to_string())),
            }
        }
        let _ = app.emit("remove-progress", (total, total, ""));
        out
    })
    .await
    .map_err(|e| e.to_string())
}

/// Espacio libre (bytes) en el disco de la carpeta Mods, donde van las copias de seguridad.
#[tauri::command]
fn free_space(state: State<'_, AppState>) -> Result<u64, String> {
    let dir = sims_dir(&state)?;
    disk_free(&dir).ok_or_else(|| "No se pudo medir el espacio libre.".into())
}

#[cfg(windows)]
fn disk_free(dir: &std::path::Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: `wide` termina en 0 y `free` vive durante la llamada.
    let ok = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    (ok != 0).then_some(free)
}

#[cfg(not(windows))]
fn disk_free(_dir: &std::path::Path) -> Option<u64> {
    None
}

/// Deshace un cambio: saca de Mods el archivo creado (si hubo) y devuelve cada copia a su lugar.
#[tauri::command]
async fn undo_change(state: State<'_, AppState>, restores: Vec<(String, String)>, created: Vec<String>) -> Result<(), String> {
    ensure_game_closed()?;
    let mods = state.mods.lock().unwrap().clone().ok_or("Sin carpeta Mods")?;
    let root = backup_root(&state)?;
    let bad_rel = |r: &str| r.split(['\\', '/']).any(|c| c == ".." || c.is_empty()) || r.contains(':');
    let mut list = Vec::new();
    for (rel, b) in restores {
        let b = PathBuf::from(b);
        // Solo copias de Modshelf y destinos dentro de Mods.
        if !b.starts_with(&root) || bad_rel(&rel) {
            return Err("Ruta no permitida".into());
        }
        list.push((rel, b));
    }
    if created.iter().any(|c| bad_rel(c)) {
        return Err("Ruta no permitida".into());
    }
    state.open.lock().unwrap().clear();
    tauri::async_runtime::spawn_blocking(move || s4core::edit::undo_change(&mods, &list, &created, &root))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DupGroupDto {
    /// Índices de archivo (como en `packages`).
    files: Vec<usize>,
    keys: usize,
    types: BTreeMap<String, usize>,
    /// Claves de CASP u OBJD repetidas, para mostrar los ítems (hasta 300).
    roots: Vec<String>,
}

fn package_paths(state: &AppState, ps: &[usize]) -> Result<Vec<s4core::edit::MergeInput>, String> {
    let lib = state.library.lock().unwrap();
    let lib = lib.as_ref().ok_or("Todavía no se escaneó Mods")?;
    ps.iter()
        .map(|&p| {
            let f = lib.packages.get(p).ok_or("Archivo desconocido")?;
            Ok(s4core::edit::MergeInput { path: lib.root.join(&f.rel), rel: f.rel.clone() })
        })
        .collect()
}

/// Claves repetidas entre los archivos que se van a combinar (primero el destino, si existe).
#[tauri::command]
async fn plan_merge(state: State<'_, AppState>, files: Vec<usize>) -> Result<Vec<DupGroupDto>, String> {
    let inputs = package_paths(&state, &files)?;
    let paths: Vec<PathBuf> = inputs.into_iter().map(|i| i.path).collect();
    let groups = tauri::async_runtime::spawn_blocking(move || s4core::edit::plan_merge(&paths))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(groups
        .into_iter()
        .map(|g| {
            let mut types = BTreeMap::new();
            for k in &g.keys {
                *types.entry(type_tag(k.type_id)).or_default() += 1;
            }
            DupGroupDto {
                files: g.files.iter().map(|&i| files[i]).collect(),
                keys: g.keys.len(),
                types,
                roots: g.keys.iter().filter(|k| k.type_id == dbpf::CASP_TYPE || k.type_id == 0xC0DB_5AE7).take(300).map(|k| k.to_string()).collect(),
            }
        })
        .collect())
}

#[derive(serde::Deserialize)]
struct WinnerDto {
    files: Vec<usize>,
    winner: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MergeDto {
    rel: String,
    resources: usize,
    size: u64,
    dropped_duplicates: usize,
    moved: Vec<(String, String)>,
    created: Vec<String>,
}

/// Nombre de archivo seguro para Windows, terminado en `.package`.
fn clean_file_name(name: &str) -> Result<String, String> {
    let base = name.trim().trim_end_matches(".package").trim();
    let ok: String = base.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let ok = ok.trim_matches(['.', ' ']).to_string();
    if ok.is_empty() {
        return Err("El nombre no puede quedar vacío.".into());
    }
    Ok(format!("{ok}.package"))
}

/// Combina `files` en `existing` (índice de archivo) o en un archivo nuevo `folder\name`.
#[tauri::command]
async fn merge_files(
    state: State<'_, AppState>,
    files: Vec<usize>,
    existing: Option<usize>,
    folder: String,
    name: String,
    winners: Vec<WinnerDto>,
) -> Result<MergeDto, String> {
    ensure_game_closed()?;
    let mut order: Vec<usize> = existing.into_iter().collect();
    order.extend(files.iter().copied().filter(|f| Some(*f) != existing));
    let inputs = package_paths(&state, &order)?;
    let mods = state.mods.lock().unwrap().clone().ok_or("Sin carpeta Mods")?;
    let target = match existing {
        Some(_) => inputs[0].clone(),
        None => {
            if folder.split(['\\', '/']).any(|c| c == "..") || folder.contains(':') {
                return Err("Carpeta no permitida".into());
            }
            let file = clean_file_name(&name)?;
            let rel = if folder.is_empty() { file } else { format!("{}\\{file}", folder.trim_matches(['\\', '/'])) };
            s4core::edit::MergeInput { path: mods.join(&rel), rel }
        }
    };
    // Los ganadores llegan como índices de archivo; el core usa posiciones en `order`.
    let pos = |p: usize| order.iter().position(|&o| o == p).ok_or("Archivo fuera de la combinación");
    let mut w = Vec::new();
    for x in winners {
        let mut fs = x.files.iter().map(|&f| pos(f)).collect::<Result<Vec<_>, _>>()?;
        fs.sort_unstable();
        w.push((fs, pos(x.winner)?));
    }
    state.open.lock().unwrap().clear();
    let backups = backup_root(&state)?;
    let rel = target.rel.clone();
    let r = tauri::async_runtime::spawn_blocking(move || s4core::edit::merge(&inputs, &target, existing.is_some(), &w, &backups))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(MergeDto {
        rel,
        resources: r.resources,
        size: r.size,
        dropped_duplicates: r.dropped_duplicates,
        moved: r.moved.into_iter().map(|(a, b)| (a, b.display().to_string())).collect(),
        created: r.created,
    })
}
#[derive(serde::Deserialize)]
struct ResolveChoice {
    /// Índice del conflicto (como en `conflicts`).
    conflict: usize,
    /// Archivos del conflicto, para comprobar que el escaneo no cambió.
    packages: Vec<usize>,
    /// Archivo que conserva su copia.
    winner: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResolveDto {
    moved: Vec<(String, String)>,
    removed_resources: usize,
    removed_items: usize,
    emptied: Vec<String>,
}

/// Resuelve conflictos: en cada uno, los demás archivos pierden las claves repetidas.
#[tauri::command]
async fn resolve_conflicts(state: State<'_, AppState>, choices: Vec<ResolveChoice>) -> Result<ResolveDto, String> {
    ensure_game_closed()?;
    if choices.is_empty() {
        return Err("No hay conflictos elegidos.".into());
    }
    let files = {
        let lib = state.library.lock().unwrap();
        let lib = lib.as_ref().ok_or("Todavía no se escaneó Mods")?;
        let mut per_file: BTreeMap<usize, std::collections::HashSet<ResourceKey>> = BTreeMap::new();
        for c in &choices {
            let conf = lib.conflicts.get(c.conflict).ok_or("Conflicto desconocido")?;
            if conf.packages != c.packages {
                return Err("Los archivos cambiaron desde el último escaneo; volvé a escanear.".into());
            }
            if !conf.packages.contains(&c.winner) {
                return Err("El archivo elegido no es parte del conflicto.".into());
            }
            for &p in conf.packages.iter().filter(|&&p| p != c.winner) {
                per_file.entry(p).or_default().extend(conf.keys.iter().copied());
            }
        }
        per_file
            .into_iter()
            .map(|(p, keys)| {
                let f = &lib.packages[p];
                (s4core::edit::MergeInput { path: lib.root.join(&f.rel), rel: f.rel.clone() }, keys)
            })
            .collect::<Vec<_>>()
    };
    state.open.lock().unwrap().clear();
    let backups = backup_root(&state)?;
    let r = tauri::async_runtime::spawn_blocking(move || s4core::edit::drop_keys(&files, &backups))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(ResolveDto {
        moved: r.moved.into_iter().map(|(a, b)| (a, b.display().to_string())).collect(),
        removed_resources: r.removed_resources,
        removed_items: r.removed_items,
        emptied: r.emptied,
    })
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MoveDto {
    dest_rel: String,
    items: usize,
    added: usize,
    already_there: usize,
    source_emptied: bool,
    moved: Vec<(String, String)>,
    created: Vec<String>,
}

/// Mueve ítems del archivo `p` al archivo `dest`, o los extrae a un archivo nuevo `name`
/// en la misma carpeta que el origen.
#[tauri::command]
async fn move_items(
    state: State<'_, AppState>,
    p: usize,
    roots: Vec<String>,
    dest: Option<usize>,
    name: Option<String>,
) -> Result<MoveDto, String> {
    ensure_game_closed()?;
    let keys: Vec<ResourceKey> = roots.iter().map(|r| parse_key(r).ok_or(format!("Clave inválida: {r}"))).collect::<Result<_, _>>()?;
    if keys.is_empty() {
        return Err("No hay ítems elegidos.".into());
    }
    let src = package_paths(&state, &[p])?.remove(0);
    let (target, exists) = match (dest, name) {
        (Some(d), _) => (package_paths(&state, &[d])?.remove(0), true),
        (None, Some(n)) => {
            let file = clean_file_name(&n)?;
            let rel = match src.rel.rsplit_once('\\') {
                Some((dir, _)) => format!("{dir}\\{file}"),
                None => file,
            };
            let mods = state.mods.lock().unwrap().clone().ok_or("Sin carpeta Mods")?;
            (s4core::edit::MergeInput { path: mods.join(&rel), rel }, false)
        }
        (None, None) => return Err("Falta el destino.".into()),
    };
    state.open.lock().unwrap().clear();
    let backups = backup_root(&state)?;
    let dest_rel = target.rel.clone();
    let r = tauri::async_runtime::spawn_blocking(move || s4core::edit::move_items(&src, &keys, &target, exists, &backups))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(MoveDto {
        dest_rel,
        items: r.items,
        added: r.added,
        already_there: r.already_there,
        source_emptied: r.source_emptied,
        moved: r.moved.into_iter().map(|(a, b)| (a, b.display().to_string())).collect(),
        created: r.created,
    })
}
// ---------------------------------------------------------------- Instalar

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallRowDto {
    id: usize,
    source: String,
    inner: String,
    name: String,
    size: u64,
    kind: &'static str,
    /// Carpeta sugerida, relativa a Mods (con `\`).
    folder: String,
    /// Por qué se sugiere esa carpeta.
    reason: String,
    /// Ya hay un archivo con el mismo nombre en Mods: es una actualización.
    update: bool,
    items: usize,
    category: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallPlanDto {
    rows: Vec<InstallRowDto>,
    /// Leeme, imágenes y demás que no se instalan.
    ignored: Vec<String>,
    folders: Vec<String>,
}

fn file_stem_clean(name: &str) -> String {
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    let c: String = stem.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) { '_' } else { c }).collect();
    c.trim().trim_matches('.').to_string()
}

/// Prepara lo que se va a instalar y sugiere un destino para cada archivo.
#[tauri::command]
async fn prepare_install(state: State<'_, AppState>, paths: Vec<String>) -> Result<InstallPlanDto, String> {
    if paths.is_empty() {
        return Err("No hay archivos.".into());
    }
    let inputs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    let staging = dirs::cache_dir().ok_or("Sin carpeta de caché")?.join("Modshelf").join("preparado");
    let _ = std::fs::remove_dir_all(&staging);
    let st = staging.clone();
    let ins = inputs.clone();
    let staged = tauri::async_runtime::spawn_blocking(move || s4core::install::stage(&ins, &st, &s4core::install::Tools::detect()))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;

    // Qué hay en cada .package (para sugerir carpeta).
    let infos: Vec<Option<s4core::PackageIndex>> = {
        let list: Vec<(usize, PathBuf)> = staged.iter().enumerate().filter(|(_, s)| s.kind == s4core::install::FileKind::Package).map(|(i, s)| (i, s.path.clone())).collect();
        let n = staged.len();
        tauri::async_runtime::spawn_blocking(move || {
            let mut v = vec![None; n];
            for (i, p) in list {
                v[i] = Some(s4core::index_package(&p, 0, 0));
            }
            v
        })
        .await
        .map_err(|e| e.to_string())?
    };

    let lib_guard = state.library.lock().unwrap();
    let lib = lib_guard.as_ref().ok_or("Todavía no se escaneó Mods")?;
    let dir_of = |rel: &str| rel.rsplit_once('\\').map_or(String::new(), |(d, _)| d.to_string());
    // Nombre de archivo → carpeta donde ya está (para actualizaciones).
    let mut existing: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for rel in lib.packages.iter().map(|p| &p.rel).chain(lib.scripts.iter().map(|s| &s.rel)) {
        let name = rel.rsplit('\\').next().unwrap_or(rel).to_lowercase();
        existing.entry(name).or_insert_with(|| dir_of(rel));
    }
    // Categoría → carpeta con más ítems de esa categoría.
    let mut by_cat: std::collections::HashMap<&'static str, BTreeMap<String, usize>> = std::collections::HashMap::new();
    for p in &lib.packages {
        for it in &p.index.items {
            let cat = if it.kind == ItemKind::Object { "Objetos" } else { body_type_name(it.body_type) };
            *by_cat.entry(cat).or_default().entry(dir_of(&p.rel)).or_default() += 1;
        }
    }
    let best_folder = |cat: &str| by_cat.get(cat).and_then(|m| m.iter().max_by_key(|(_, n)| **n)).map(|(f, _)| f.clone());
    let source_has_script: Vec<bool> = (0..inputs.len()).map(|i| staged.iter().any(|s| s.source == i && s.kind == s4core::install::FileKind::Script)).collect();
    let source_name = |i: usize| inputs[i].file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();

    let mut rows = Vec::new();
    let mut ignored = Vec::new();
    for (id, s) in staged.iter().enumerate() {
        let name = s.inner.rsplit('/').next().unwrap_or(&s.inner).to_string();
        let kind = match s.kind {
            s4core::install::FileKind::Package => "package",
            s4core::install::FileKind::Script => "script",
            s4core::install::FileKind::Other => {
                ignored.push(format!("{} › {}", source_name(s.source), s.inner));
                continue;
            }
        };
        let info = infos[id].as_ref();
        let items = info.map_or(0, |i| i.items.len());
        let mut cats: BTreeMap<&'static str, usize> = BTreeMap::new();
        for it in info.into_iter().flat_map(|i| &i.items) {
            *cats.entry(if it.kind == ItemKind::Object { "Objetos" } else { body_type_name(it.body_type) }).or_default() += 1;
        }
        let category = cats.iter().max_by_key(|(_, n)| **n).map(|(c, _)| c.to_string()).unwrap_or_default();
        let is_archive = !inputs[s.source].is_file() || s.path != inputs[s.source];
        let own_folder = file_stem_clean(&source_name(s.source));
        let (folder, reason, update) = if let Some(f) = existing.get(&name.to_lowercase()) {
            (f.clone(), "Ya está instalado: se actualiza en el mismo lugar".to_string(), true)
        } else if source_has_script[s.source] {
            (own_folder, "Mod con script: va en su propia carpeta, a un nivel de Mods".to_string(), false)
        } else if let Some(f) = (!category.is_empty() && category != "Otros").then(|| best_folder(&category)).flatten() {
            (f, format!("Donde tenés más {}", category.to_lowercase()), false)
        } else if is_archive {
            (own_folder, "En una carpeta con el nombre del comprimido".to_string(), false)
        } else {
            (String::new(), "En la carpeta Mods".to_string(), false)
        };
        rows.push(InstallRowDto { id, source: source_name(s.source), inner: s.inner.clone(), name, size: s.size, kind, folder, reason, update, items, category });
    }
    let mut folders: Vec<String> = lib.packages.iter().map(|p| dir_of(&p.rel)).chain(lib.scripts.iter().map(|s| dir_of(&s.rel))).collect();
    folders.sort();
    folders.dedup();
    drop(lib_guard);
    *state.staged.lock().unwrap() = staged;
    Ok(InstallPlanDto { rows, ignored, folders })
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstallChoice {
    id: usize,
    folder: String,
    name: String,
    /// "replace", "keepBoth" o "skip".
    on_existing: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallDto {
    created: Vec<String>,
    moved: Vec<(String, String)>,
    skipped: usize,
    bytes: u64,
}

#[tauri::command]
async fn run_install(state: State<'_, AppState>, choices: Vec<InstallChoice>) -> Result<InstallDto, String> {
    ensure_game_closed()?;
    let mods = state.mods.lock().unwrap().clone().ok_or("Sin carpeta Mods")?;
    let items = {
        let staged = state.staged.lock().unwrap();
        choices
            .iter()
            .map(|c| {
                let s = staged.get(c.id).ok_or("Archivo preparado desconocido; volvé a soltarlo")?;
                Ok(s4core::install::InstallItem {
                    from: s.path.clone(),
                    folder: c.folder.replace('/', "\\"),
                    name: c.name.clone(),
                    on_existing: match c.on_existing.as_str() {
                        "replace" => s4core::install::OnExisting::Replace,
                        "skip" => s4core::install::OnExisting::Skip,
                        _ => s4core::install::OnExisting::KeepBoth,
                    },
                })
            })
            .collect::<Result<Vec<_>, String>>()?
    };
    let backups = backup_root(&state)?;
    state.open.lock().unwrap().clear();
    let r = tauri::async_runtime::spawn_blocking(move || s4core::install::install(&mods, &items, &backups))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    discard_install(state);
    Ok(InstallDto {
        created: r.created,
        moved: r.replaced.into_iter().map(|(a, b)| (a, b.display().to_string())).collect(),
        skipped: r.skipped,
        bytes: r.bytes,
    })
}

/// Borra la carpeta temporal de lo preparado.
#[tauri::command]
fn discard_install(state: State<'_, AppState>) {
    state.staged.lock().unwrap().clear();
    if let Some(d) = dirs::cache_dir() {
        let _ = std::fs::remove_dir_all(d.join("Modshelf").join("preparado"));
    }
}
/// Tamaño de `localthumbcache.package` (0 si no existe).
#[tauri::command]
fn thumb_cache_size(state: State<'_, AppState>) -> Result<u64, String> {
    Ok(std::fs::metadata(sims_dir(&state)?.join("localthumbcache.package")).map_or(0, |m| m.len()))
}

/// Borra `localthumbcache.package`: el juego la vuelve a crear al abrir.
#[tauri::command]
fn clear_thumb_cache(state: State<'_, AppState>) -> Result<u64, String> {
    ensure_game_closed()?;
    let path = sims_dir(&state)?.join("localthumbcache.package");
    let size = std::fs::metadata(&path).map_or(0, |m| m.len());
    if size > 0 {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(size)
}

/// Recorta el PNG de transparencia que va dentro del bloque `ALFA` de las miniaturas JPEG.
fn alpha_png(jpeg: &[u8]) -> Option<&[u8]> {
    const SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
    const END: &[u8] = b"IEND\xAE\x42\x60\x82";
    let start = jpeg.windows(SIG.len()).position(|w| w == SIG)?;
    let end = jpeg[start..].windows(END.len()).position(|w| w == END)? + start + END.len();
    Some(&jpeg[start..end])
}

const OPAQUE_PNG: &[u8] = include_bytes!("../assets/opaque.png");

fn image_mime(data: &[u8]) -> &'static str {
    if data.starts_with(b"\x89PNG") {
        "image/png"
    } else if data.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else {
        "application/octet-stream"
    }
}

/// `http://thumb.localhost/<archivo>/<tipo>/<grupo>/<instancia>[?alpha]`
fn thumb_response(app: &tauri::AppHandle, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let not_found = || Response::builder().status(404).body(Vec::new()).unwrap();
    let parts: Vec<&str> = req.uri().path().trim_matches('/').split('/').collect();
    let [p, t, g, i] = parts[..] else { return not_found() };
    let (Ok(p), Ok(t), Ok(g), Ok(i)) =
        (p.parse::<usize>(), u32::from_str_radix(t, 16), u32::from_str_radix(g, 16), u64::from_str_radix(i, 16))
    else {
        return not_found();
    };
    let state = app.state::<AppState>();
    let key = ResourceKey::new(t, g, i);
    let want_alpha = req.uri().query().is_some_and(|q| q.contains("alpha"));
    // Primero la copia del disco del sistema (si se está copiando, se lee del .package).
    let copied = state.thumbs.try_lock().ok().and_then(|mut s| {
        let store = s.as_mut()?;
        let lib = state.library.lock().unwrap();
        store.get(lib.as_ref()?, p, &key)
    });
    if let Some(data) = copied {
        return thumb_body(data, want_alpha);
    }
    let Some(path) = ({
        let lib = state.library.lock().unwrap();
        lib.as_ref().and_then(|l| l.packages.get(p).map(|f| l.root.join(&f.rel)))
    }) else {
        return not_found();
    };
    let mut open = state.open.lock().unwrap();
    if !open.contains_key(&p) {
        if open.len() > 24 {
            open.clear();
        }
        let Ok(pkg) = Package::open(&path) else { return not_found() };
        let map = pkg.entries().iter().map(|e| (e.key, e.clone())).collect();
        open.insert(p, (pkg, map));
    }
    let (pkg, map) = open.get_mut(&p).unwrap();
    let Some(entry) = map.get(&key).cloned() else { return not_found() };
    let Ok(data) = pkg.read(&entry) else { return not_found() };
    drop(open);
    thumb_body(data, want_alpha)
}

fn thumb_body(data: Vec<u8>, want_alpha: bool) -> Response<Vec<u8>> {
    let body = if want_alpha {
        // Sin bloque de transparencia: máscara blanca de 1 píxel (todo visible).
        alpha_png(&data).map_or_else(|| OPAQUE_PNG.to_vec(), <[u8]>::to_vec)
    } else {
        data
    };
    Response::builder()
        .header("Content-Type", image_mime(&body))
        .header("Cache-Control", "max-age=86400")
        .header("Access-Control-Allow-Origin", "*")
        .body(body)
        .unwrap()
}

fn main() {
    // Diagnóstico: `modshelf --dump-json <archivo>` escribe lo que vería la interfaz y sale.
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--thumb-estimate") {
        let mods = default_mods().expect("no se encontró la carpeta Mods");
        let lib = s4core::load_cached(&mods, &cache_path(&mods).unwrap()).expect("sin caché");
        let store = thumbs::ThumbStore::open(&app_dir().unwrap(), &format!("{}-prueba", folder_tag(&mods))).unwrap();
        let start = std::time::Instant::now();
        let e = store.estimate(&lib);
        println!("{} miniaturas, {:.1} MB ({} ms)", e.count, e.bytes as f64 / 1048576.0, start.elapsed().as_millis());
        thumbs::ThumbStore::remove(&app_dir().unwrap(), &format!("{}-prueba", folder_tag(&mods)));
        return;
    }
    // Diagnóstico: cuánto tarda cada paso de abrir desde la caché.
    if args.iter().any(|a| a == "--time-open") {
        let mods = default_mods().expect("no se encontró la carpeta Mods");
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let lib = s4core::load_cached(&mods, &cache_path(&mods).unwrap()).expect("sin caché");
            let a = t.elapsed().as_millis();
            let t = std::time::Instant::now();
            let cm = lib.conflict_map();
            let b = t.elapsed().as_millis();
            drop(cm);
            let t = std::time::Instant::now();
            let hdd = seek_penalty(&lib.root);
            let c = t.elapsed().as_millis();
            let t = std::time::Instant::now();
            let dto = to_dto(&lib, 0);
            let d = t.elapsed().as_millis();
            let t = std::time::Instant::now();
            let json = serde_json::to_vec(&dto).unwrap();
            let e = t.elapsed().as_millis();
            println!("caché {a} ms, mapa de conflictos {b} ms, tipo de disco {c} ms ({hdd:?}), armar datos {d} ms, JSON {e} ms ({} MB)", json.len() / 1_048_576);
        }
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--dump-json") {
        let out = args.get(i + 1).expect("falta la ruta de salida");
        let mods = default_mods().expect("no se encontró la carpeta Mods");
        let start = std::time::Instant::now();
        let lib = s4core::scan(&mods, cache_path(&mods).as_deref(), &|_, _| {});
        let dto = to_dto(&lib, start.elapsed().as_millis());
        std::fs::write(out, serde_json::to_vec(&dto).unwrap()).expect("no se pudo escribir");
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .register_asynchronous_uri_scheme_protocol("thumb", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || responder.respond(thumb_response(&app, &req)));
        })
        .register_asynchronous_uri_scheme_protocol("cas3d", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                // Solo se copia lo del archivo pedido: leer una malla no debe trabar al resto de la app.
                let state = app.state::<AppState>();
                let lookup = |p: usize| {
                    let g = state.library.lock().unwrap();
                    g.as_ref().and_then(|l| l.packages.get(p).map(|f| (l.root.join(&f.rel), f.index.items.clone())))
                };
                if req.uri().path().starts_with("/skin/") {
                    return responder.respond(skin_response(&app, &req));
                }
                // Otros archivos de Mods: la lista se copia para no tener la biblioteca
                // bloqueada mientras se arma el índice (la primera vez).
                let other = |k: &dbpf::ResourceKey| {
                    let (root, rels) = {
                        let g = state.library.lock().unwrap();
                        let l = g.as_ref()?;
                        (l.root.clone(), l.packages.iter().map(|f| f.rel.clone()).collect::<Vec<_>>())
                    };
                    let rels: Vec<&str> = rels.iter().map(String::as_str).collect();
                    sim::read_mods_asset(&root, &rels, k)
                };
                responder.respond(viewer::handle(lookup, &other, &req))
            });
        })
        .register_asynchronous_uri_scheme_protocol("tray", |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || responder.respond(tray_image_response(&app, &req)));
        })
        .invoke_handler(tauri::generate_handler![load_library, load_cached, refresh_files, prioritize, library_now, get_settings, thumb_estimate, set_thumbs_on_ssd, load_tray, sim_outfit, game_running, reveal, remove_items, undo_change, plan_merge, merge_files, resolve_conflicts, move_items, prepare_install, run_install, discard_install, thumb_cache_size, clear_thumb_cache, cf_set_key, cf_categories, cf_search, cf_description, cf_download, recent_downloads, open_url, remove_items_bulk, free_space])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Modshelf");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(n: usize) -> DetailsJob {
        let todo = (0..n).map(|i| (format!("C\\f{i}.package"), i as u64, 0)).collect();
        DetailsJob { cancel: AtomicBool::new(false), todo, queue: Mutex::new((VecDeque::new(), 0, vec![false; n])) }
    }

    #[test]
    fn prioritized_files_go_first_and_nothing_repeats() {
        let j = job(6);
        assert_eq!(j.next(), Some(0));
        // La carpeta abierta pide 4 y 2 (y 0, que ya se tomó).
        j.prioritize(&["C\\f4.package".into(), "c\\F2.PACKAGE".into(), "C\\f0.package".into()]);
        assert_eq!(j.next(), Some(4));
        assert_eq!(j.next(), Some(2));
        let rest: Vec<usize> = std::iter::from_fn(|| j.next()).collect();
        assert_eq!(rest, vec![1, 3, 5]);
    }
}
#[cfg(test)]
mod key_text {
    #[test]
    fn fast_key_text_matches_display() {
        let k = dbpf::ResourceKey::new(0x0354_796A, 0x8000_0000, 0x0012_ABCD_EF34_5678);
        assert_eq!(super::key_with(&k, b':'), k.to_string());
        assert_eq!(super::key_str(&k), "0354796A/80000000/0012ABCDEF345678");
    }
}
