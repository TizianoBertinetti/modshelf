//! Comandos de configuración, copia de miniaturas en SSD y caché de miniaturas del juego.

use std::sync::atomic::Ordering;

use serde::Serialize;
use tauri::State;

use crate::error::{blocking, lock, AppResult};
use crate::state::{
    app_dir, cf_key, default_mods, ensure_game_closed, folder_tag, load_settings, save_settings,
    sims_dir, start_thumb_sync, validate_mods_dir, AppState,
};
use crate::{thumbs, win32};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub thumbs_on_ssd: bool,
    /// Unidad donde se guarda la copia (la del sistema) y si Mods está en un disco mecánico.
    pub app_drive: String,
    pub mods_hdd: Option<bool>,
    pub app_hdd: Option<bool>,
    /// Lo que ocupa hoy la copia en disco.
    pub thumbs_disk: u64,
    pub copying: bool,
    /// Se puede usar CurseForge (con la clave incluida en la app o con una propia).
    pub curseforge: bool,
    /// El usuario pegó una clave propia.
    pub curseforge_own: bool,
    /// La carpeta Mods se eligió a mano en Ajustes.
    pub mods_custom: bool,
    /// La carpeta Mods viene de `MODSHELF_MODS` (pruebas): elegir otra no tiene efecto.
    pub mods_env: bool,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> SettingsDto {
    let dir = app_dir().unwrap_or_default();
    let mods = lock(&state.mods).ok().and_then(|g| g.clone());
    let tag = mods.as_deref().map(folder_tag).unwrap_or_default();
    let settings = load_settings();
    SettingsDto {
        thumbs_on_ssd: settings.thumbs_on_ssd,
        app_drive: dir.to_string_lossy().get(0..2).unwrap_or("").to_string(),
        mods_hdd: mods.as_deref().and_then(win32::seek_penalty),
        app_hdd: win32::seek_penalty(&dir),
        thumbs_disk: ["bin", "idx"]
            .iter()
            .map(|e| {
                std::fs::metadata(dir.join(format!("miniaturas-{tag}.{e}"))).map_or(0, |m| m.len())
            })
            .sum(),
        copying: lock(&state.thumb_job).is_ok_and(|g| g.is_some()),
        curseforge: cf_key().is_ok(),
        curseforge_own: !settings.curseforge_key.is_empty(),
        mods_custom: !settings.mods_dir.is_empty(),
        mods_env: std::env::var_os("MODSHELF_MODS").is_some(),
    }
}

/// Cuánto ocuparían las miniaturas y cuánto ya está copiado.
#[tauri::command]
pub async fn thumb_estimate(state: State<'_, AppState>) -> AppResult<thumbs::Estimate> {
    let lib = lock(&state.library)?
        .clone()
        .ok_or("Todavía no se escaneó Mods")?;
    let dir = app_dir().ok_or("Sin carpeta de datos")?;
    let tag = folder_tag(&lib.root);
    blocking(move || {
        let store = thumbs::ThumbStore::open(&dir, &tag)?;
        let e = store.estimate(&lib);
        drop(store);
        // Abrir la copia para medir no debe dejar archivos vacíos si la opción está apagada.
        if !load_settings().thumbs_on_ssd {
            thumbs::ThumbStore::remove(&dir, &tag);
        }
        Ok(e)
    })
    .await
}

/// Activa o desactiva la copia. Al desactivarla se borra y devuelve los bytes liberados.
#[tauri::command]
pub async fn set_thumbs_on_ssd(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    on: bool,
) -> AppResult<u64> {
    let mut s = load_settings();
    s.thumbs_on_ssd = on;
    save_settings(&s)?;
    if on {
        start_thumb_sync(&app);
        return Ok(0);
    }
    if let Some(job) = lock(&state.thumb_job)?.take() {
        job.store(true, Ordering::Relaxed);
    }
    // Espera a que la copia en curso suelte el archivo (corta entre un .package y el siguiente).
    let mut store = lock(&state.thumbs)?;
    *store = None;
    let mods = lock(&state.mods)?.clone();
    Ok(match (app_dir(), mods) {
        (Some(dir), Some(m)) => thumbs::ThumbStore::remove(&dir, &folder_tag(&m)),
        _ => 0,
    })
}

/// Tamaño de `localthumbcache.package` (0 si no existe).
#[tauri::command]
pub fn thumb_cache_size(state: State<'_, AppState>) -> AppResult<u64> {
    Ok(std::fs::metadata(sims_dir(&state)?.join("localthumbcache.package")).map_or(0, |m| m.len()))
}

/// Borra `localthumbcache.package`: el juego la vuelve a crear al abrir.
#[tauri::command]
pub fn clear_thumb_cache(state: State<'_, AppState>) -> AppResult<u64> {
    ensure_game_closed()?;
    let path = sims_dir(&state)?.join("localthumbcache.package");
    let size = std::fs::metadata(&path).map_or(0, |m| m.len());
    if size > 0 {
        std::fs::remove_file(&path)?;
    }
    Ok(size)
}

/// Cambia la carpeta Mods (`None`: volver a buscarla sola en Documentos). Suelta la biblioteca
/// actual; la interfaz vuelve a leer la carpeta nueva. Devuelve la ruta que queda en uso.
#[tauri::command]
pub fn set_mods_dir(state: State<'_, AppState>, path: Option<String>) -> AppResult<String> {
    if std::env::var_os("MODSHELF_MODS").is_some() {
        return Err("Modshelf se abrió con MODSHELF_MODS: cerralo y abrilo sin esa variable para elegir otra carpeta.".into());
    }
    let chosen = match path.as_deref() {
        Some(p) => Some(validate_mods_dir(p)?),
        None => None,
    };
    let mut s = load_settings();
    s.mods_dir = chosen.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
    save_settings(&s)?;
    let next = default_mods().ok_or("No se encontró la carpeta Mods de Los Sims 4 en Documentos.")?;
    if let Some(job) = lock(&state.details)?.take() {
        job.cancel.store(true, Ordering::Relaxed);
    }
    if let Some(job) = lock(&state.thumb_job)?.take() {
        job.store(true, Ordering::Relaxed);
    }
    *lock(&state.thumbs)? = None;
    lock(&state.open)?.clear();
    lock(&state.staged)?.clear();
    *lock(&state.organize_plan)? = None;
    *lock(&state.library)? = None;
    *lock(&state.mods)? = Some(next.clone());
    Ok(next.display().to_string())
}
