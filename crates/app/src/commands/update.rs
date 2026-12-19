//! Actualizaciones de Modshelf: busca una versión nueva firmada en las Releases de GitHub,
//! la baja y la instala (el instalador cierra y vuelve a abrir la app).

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

use crate::error::AppResult;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    /// Versión nueva disponible (vacío si ya está al día).
    pub version: Option<String>,
    pub notes: Option<String>,
}

fn friendly(e: tauri_plugin_updater::Error) -> String {
    match e {
        // El servidor respondió, pero no hay ninguna versión publicada (o el repo no es público).
        tauri_plugin_updater::Error::ReleaseNotFound => "Todavía no hay versiones publicadas para descargar.".into(),
        e => format!("No se pudo buscar la actualización. Revisá tu conexión a internet ({e})."),
    }
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> AppResult<UpdateInfo> {
    let current = app.package_info().version.to_string();
    let update = app.updater().map_err(friendly)?.check().await.map_err(friendly)?;
    Ok(UpdateInfo {
        current,
        version: update.as_ref().map(|u| u.version.clone()),
        notes: update.and_then(|u| u.body),
    })
}

/// Baja e instala la versión nueva. En Windows el instalador cierra la app al terminar.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> AppResult<()> {
    let update = app
        .updater()
        .map_err(friendly)?
        .check()
        .await
        .map_err(friendly)?
        .ok_or("Ya tenés la última versión.")?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| format!("No se pudo instalar la actualización: {e}"))?;
    app.restart();
}
