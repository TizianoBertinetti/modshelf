//! Comandos de escaneo, carga y actualización de la biblioteca de Mods.

use tauri::{Emitter, State};

use crate::dto::{to_dto, LibraryDto};
use crate::error::{blocking, lock, AppResult};
use crate::state::{
    cache_path, default_mods, load_settings, scan_workers, start_details, start_thumb_sync, AppState,
};

/// Lee primero los archivos de la carpeta que se está mirando.
#[tauri::command]
pub fn prioritize(state: State<'_, AppState>, rels: Vec<String>) {
    if let Ok(det) = lock(&state.details) {
        if let Some(job) = det.as_ref() {
            job.prioritize(&rels);
        }
    }
}

/// La biblioteca tal como está ahora (con lo que ya completó la segunda fase).
#[tauri::command]
pub async fn library_now(state: State<'_, AppState>) -> AppResult<LibraryDto> {
    let g = lock(&state.library)?;
    let lib = g.as_ref().ok_or("Todavía no se escaneó Mods")?;
    Ok(to_dto(lib, 0))
}

/// Lo que había la última vez, sin tocar Mods: para mostrar la app al instante.
#[tauri::command]
pub async fn load_cached(state: State<'_, AppState>) -> AppResult<Option<LibraryDto>> {
    let mods = {
        let mut m = lock(&state.mods)?;
        if m.is_none() {
            *m = default_mods();
        }
        match m.clone() {
            Some(m) => m,
            None => return Ok(None),
        }
    };
    let start = std::time::Instant::now();
    let Some(cache) = cache_path(&mods) else {
        return Ok(None);
    };
    let lib = blocking(move || Ok(s4core::load_cached(&mods, &cache))).await?;
    let Some(lib) = lib else {
        return Ok(None);
    };
    let dto = to_dto(&lib, start.elapsed().as_millis());
    *lock(&state.library)? = Some(lib);
    Ok(Some(dto))
}

/// De a un refresco: mientras corre, la biblioteca está prestada y otro la encontraría vacía.
static REFRESHING: tauri::async_runtime::Mutex<()> = tauri::async_runtime::Mutex::const_new(());

/// Después de un cambio: vuelve a leer solo esos archivos (rutas relativas a Mods).
#[tauri::command]
pub async fn refresh_files(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    rels: Vec<String>,
) -> AppResult<LibraryDto> {
    if rels.iter().any(|r| !s4core::is_safe_rel_path(r)) {
        return Err("Ruta no permitida".into());
    }
    let _turn = REFRESHING.lock().await;
    lock(&state.open)?.clear();
    let start = std::time::Instant::now();
    let mut lib = lock(&state.library)?
        .take()
        .ok_or("Todavía no se escaneó Mods")?;
    let rels: Vec<String> = rels.into_iter().map(|r| r.replace('/', "\\")).collect();
    let lib = blocking(move || {
        s4core::update_files(&mut lib, &rels);
        Ok(lib)
    })
    .await?;
    let dto = to_dto(&lib, start.elapsed().as_millis());
    // La caché se guarda aparte, sin hacer esperar a la interfaz.
    if let Some(cache) = cache_path(&lib.root) {
        let copy = lib.clone();
        std::thread::spawn(move || {
            let _ = s4core::save_library_cache(&copy, &cache);
        });
    }
    *lock(&state.library)? = Some(lib);
    if lock(&state.details)?.is_none() {
        start_thumb_sync(&app);
    }
    Ok(dto)
}

#[tauri::command]
pub async fn load_library(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<LibraryDto> {
    let mods = {
        let mut m = lock(&state.mods)?;
        if m.is_none() {
            *m = default_mods();
        }
        m.clone()
            .ok_or(if load_settings().mods_dir.is_empty() {
                "No se encontró la carpeta Mods de Los Sims 4 en Documentos."
            } else {
                "La carpeta Mods que elegiste no está disponible. Si está en otro disco, conectalo y volvé a intentar."
            })?
    };
    let handle = app.clone();
    let (lib, ms) = blocking(move || {
        let start = std::time::Instant::now();
        let cache = cache_path(&mods);
        let workers = scan_workers(&mods);
        let lib = s4core::scan_quick(&mods, cache.as_deref(), workers, &|done, total| {
            let _ = handle.emit("scan-progress", (done, total));
        });
        Ok((lib, start.elapsed().as_millis()))
    })
    .await?;
    let dto = to_dto(&lib, ms);
    lock(&state.open)?.clear();
    *lock(&state.library)? = Some(lib);
    start_details(&app);
    if lock(&state.details)?.is_none() {
        start_thumb_sync(&app);
    }
    Ok(dto)
}
