//! Comandos del catálogo de mods (CurseForge), descargas recientes y apertura de URLs.

use std::collections::HashSet;

use tauri::State;

use crate::catalog;
use crate::error::{blocking, lock, AppResult};
use crate::state::{cf_key, load_settings, save_settings, AppState};
use crate::win32;

/// Guarda la clave de CurseForge después de comprobar que funciona; vacía la borra.
#[tauri::command]
pub async fn cf_set_key(key: String) -> AppResult<()> {
    let key: String = key.trim().chars().filter(|c| !c.is_whitespace()).collect();
    if !key.is_empty() {
        let k = key.clone();
        blocking(move || Ok(catalog::check_key(&k)?)).await?;
    }
    let mut s = load_settings();
    s.curseforge_key = key;
    save_settings(&s)
}

#[tauri::command]
pub async fn cf_categories() -> AppResult<Vec<catalog::Category>> {
    let key = cf_key()?;
    blocking(move || Ok(catalog::categories(&key)?)).await
}

#[tauri::command]
pub async fn cf_search(query: catalog::SearchQuery) -> AppResult<catalog::SearchResult> {
    let key = cf_key()?;
    blocking(move || Ok(catalog::search(&key, &query)?)).await
}

#[tauri::command]
pub async fn cf_description(mod_id: u64) -> AppResult<String> {
    let key = cf_key()?;
    blocking(move || Ok(catalog::description(&key, mod_id)?)).await
}

/// Descarga un archivo de CurseForge a la caché y devuelve su ruta, para instalarlo con el
/// flujo de siempre (que muestra qué trae y dónde va antes de copiar nada).
#[tauri::command]
pub async fn cf_download(mod_id: u64, file_id: u64) -> AppResult<String> {
    let key = cf_key()?;
    let dir = dirs::cache_dir()
        .ok_or("Sin carpeta de caché")?
        .join("Modshelf")
        .join("descargas");
    blocking(move || Ok(catalog::download(&key, mod_id, file_id, &dir)?))
        .await
        .map(|p| p.to_string_lossy().to_string())
}

/// Mods bajados a Descargas en los últimos días.
#[tauri::command]
pub async fn recent_downloads(
    state: State<'_, AppState>,
    days: u64,
) -> AppResult<Vec<catalog::Download>> {
    let names: HashSet<String> = lock(&state.library)?
        .as_ref()
        .map(|lib| {
            lib.packages
                .iter()
                .map(|p| &p.rel)
                .chain(lib.scripts.iter().map(|s| &s.rel))
                .map(|r| r.rsplit('\\').next().unwrap_or(r).to_lowercase())
                .collect()
        })
        .unwrap_or_default();
    blocking(move || {
        Ok(catalog::recent_downloads(days.clamp(1, 90), &|n| {
            names.contains(n)
        }))
    })
    .await
}

/// Abre un sitio de mods en el navegador (solo sitios conocidos, por HTTPS).
#[tauri::command]
pub fn open_url(url: String) -> AppResult<()> {
    if !catalog::can_open(&url) {
        return Err("Ese enlace no se abre desde Modshelf.".into());
    }
    win32::shell_open_url(&url)
}
