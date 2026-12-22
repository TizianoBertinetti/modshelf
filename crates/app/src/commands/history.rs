//! Historial de cambios (persistente), deshacer, copias de seguridad y diagnóstico.
//! La interfaz nunca manda rutas para deshacer: solo el número del cambio.

use std::path::PathBuf;

use s4core::history::{available, relative_backup, Action, Folders, History};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::dto::LibraryDto;
use crate::error::{blocking, lock, AppResult};
use crate::state::{backup_root, ensure_game_closed, sims_dir, start_thumb_sync, AppState};
use crate::{log, win32};

/// Anota un cambio ya hecho. Si no se puede guardar, el cambio sigue valiendo (las copias están)
/// y queda en el registro; la interfaz avisa que no lo ve en el historial.
pub(crate) fn record(state: &AppState, label: String, action: Action) {
    let result = (|| -> AppResult<()> {
        let _guard = lock(&state.history)?;
        let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
        let root = backup_root(state)?;
        let mut h = History::load(&root)?;
        h.push(label, &mods, action);
        h.save(&root)?;
        Ok(())
    })();
    if let Err(e) = result {
        log::error(&format!("no se pudo guardar el historial: {e}"));
    }
}

/// Anota un cambio que se deshace devolviendo copias y sacando lo creado.
pub(crate) fn record_restore(state: &AppState, label: String, moved: &[(String, PathBuf)], created: &[String]) {
    if moved.is_empty() && created.is_empty() {
        return;
    }
    let Ok(root) = backup_root(state) else { return };
    let restores: Option<Vec<(String, String)>> =
        moved.iter().map(|(rel, b)| Some((rel.clone(), relative_backup(&root, b)?))).collect();
    match restores {
        Some(restores) => record(state, label, Action::Restore { restores, created: created.to_vec() }),
        None => log::error("no se pudo anotar el cambio: una copia quedó fuera de Modshelf_Backups"),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryRow {
    pub id: u64,
    pub label: String,
    /// Segundos desde 1970.
    pub time: u64,
    pub undone: bool,
    /// Las copias que hacen falta para deshacerlo siguen en disco.
    pub available: bool,
}

/// Cuándo se abrió la app (segundos desde 1970). Se fija en la primera llamada, desde `main`.
pub(crate) fn session_start() -> u64 {
    static START: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *START.get_or_init(s4core::edit::unix_now)
}

/// Los de la carpeta Mods actual, del más nuevo al más viejo.
#[tauri::command]
pub async fn history_list(app: AppHandle) -> AppResult<Vec<HistoryRow>> {
    blocking(move || {
        let state = app.state::<AppState>();
        let _guard = lock(&state.history)?;
        let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
        let root = backup_root(&state)?;
        Ok(History::load(&root)?
            .in_folder(&mods)
            .rev()
            .map(|e| HistoryRow {
                id: e.id,
                label: e.label.clone(),
                time: e.time,
                undone: e.undone,
                available: e.undone || available(&e.action, &root),
            })
            .collect())
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoCheck {
    /// El cambio es de antes de abrir la app.
    pub previous_session: bool,
    /// Archivos que ya no están como los dejó el cambio.
    pub changed: usize,
}

/// Lo que hay que avisar antes de deshacer el cambio `id`. No toca nada.
#[tauri::command]
pub async fn history_check(app: AppHandle, id: u64) -> AppResult<UndoCheck> {
    blocking(move || {
        let state = app.state::<AppState>();
        let _guard = lock(&state.history)?;
        let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
        let h = History::load(&backup_root(&state)?)?;
        let entry = h.in_folder(&mods).find(|e| e.id == id).ok_or("Ese cambio ya no está en el historial")?;
        Ok(UndoCheck { previous_session: entry.time < session_start(), changed: h.changed_files(id, &mods) })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoDto {
    pub library: LibraryDto,
    /// Archivos ordenados que ya no estaban y se saltearon.
    pub skipped: usize,
}

/// Deshace el cambio `id` (el último sin deshacer). Si falla, queda en el historial.
#[tauri::command]
pub async fn history_undo(app: AppHandle, id: u64) -> AppResult<UndoDto> {
    ensure_game_closed()?;
    blocking(move || {
        let state = app.state::<AppState>();
        let _guard = lock(&state.history)?;
        let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
        let folders = Folders {
            mods,
            off: sims_dir(&state)?.join("Modshelf_Desactivados"),
            backups: backup_root(&state)?,
        };
        if lock(&state.library)?.is_none() {
            return Err("Todavía no se escaneó Mods".into());
        }
        lock(&state.open)?.clear();
        let mut h = History::load(&folders.backups)?;
        let undone = h.undo(id, &folders)?;
        // Los archivos ya volvieron: si no se puede guardar, igual hay que actualizar la biblioteca.
        if let Err(e) = h.save(&folders.backups) {
            log::error(&format!("se deshizo «{}» pero no se pudo guardar el historial: {e}", undone.label));
        }
        let library = if undone.renamed.is_empty() {
            super::mods_state::refresh(&state, &undone.rels)?
        } else {
            super::organize::rename_in_library(&state, &undone.renamed)?
        };
        if lock(&state.details)?.is_none() {
            start_thumb_sync(&app);
        }
        Ok(UndoDto { library, skipped: undone.skipped })
    })
    .await
}

/// Quita un cambio de la lista sin tocar archivos (por ejemplo, si sus copias ya no están).
#[tauri::command]
pub fn history_discard(state: State<'_, AppState>, id: u64) -> AppResult<()> {
    let _guard = lock(&state.history)?;
    let root = backup_root(&state)?;
    let mut h = History::load(&root)?;
    if h.discard(id) {
        h.save(&root)?;
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupsDto {
    pub sets: usize,
    pub bytes: u64,
}

impl From<s4core::backups::Usage> for BackupsDto {
    fn from(u: s4core::backups::Usage) -> Self {
        Self { sets: u.sets, bytes: u.bytes }
    }
}

/// Cuánto ocupan las copias de seguridad.
#[tauri::command]
pub async fn backups_info(state: State<'_, AppState>) -> AppResult<BackupsDto> {
    let root = backup_root(&state)?;
    blocking(move || Ok(s4core::backups::usage(&root).into())).await
}

/// Borra copias (a pedido y con confirmación en la interfaz): las de más de `older_than_days`
/// días, o todas con 0. Devuelve lo que se borró.
#[tauri::command]
pub async fn backups_clean(app: AppHandle, older_than_days: u32) -> AppResult<BackupsDto> {
    ensure_game_closed()?;
    blocking(move || {
        let state = app.state::<AppState>();
        let _guard = lock(&state.history)?;
        let root = backup_root(&state)?;
        let removed = s4core::backups::clean(&root, older_than_days);
        let mut h = History::load(&root)?;
        h.prune(&root);
        h.save(&root)?;
        log::info(&format!("limpieza de copias: {} carpetas, {} bytes", removed.sets, removed.bytes));
        Ok(removed.into())
    })
    .await
}

/// Error que ocurrió en la interfaz.
#[tauri::command]
pub fn log_ui(message: String) {
    log::error(&format!("interfaz: {}", message.chars().take(300).collect::<String>()));
}

/// Texto para pegar en un reporte: versión, entorno, cantidades y últimos errores.
/// No lleva rutas de la PC, nombres de usuario ni claves.
#[tauri::command]
pub async fn diagnostics(app: AppHandle, lang: String) -> AppResult<String> {
    let version = app.package_info().version.to_string();
    blocking(move || {
        let state = app.state::<AppState>();
        let lang = if lang == "en" { "en" } else { "es" };
        let yes = |b: bool| if b { "sí" } else { "no" };
        let tools = s4core::install::Tools::detect();
        let mut out = vec![
            format!("Modshelf {version}"),
            format!("Windows build {}", win32::windows_build().unwrap_or_else(|| "desconocido".into())),
            format!("WebView2 {}", tauri::webview_version().unwrap_or_else(|_| "desconocido".into())),
            format!("Idioma: {lang}"),
            format!("WinRAR (.rar): {} · WinRAR o 7-Zip (.7z): {}", yes(tools.unrar.is_some()), yes(tools.seven.is_some())),
            format!("Juego abierto: {}", yes(win32::is_game_running())),
        ];
        match lock(&state.library)?.as_ref() {
            Some(lib) => {
                let net = lib.root.to_string_lossy().starts_with(r"\\");
                let disk = match win32::seek_penalty(&lib.root) {
                    Some(true) => "mecánico",
                    Some(false) => "sólido",
                    None => "desconocido",
                };
                out.push(format!("Carpeta Mods: disco {disk}, unidad de red: {}", yes(net)));
                out.push(format!(
                    "Biblioteca: {} paquetes ({} con error), {} scripts, {} ítems, {} conflictos",
                    lib.packages.len(),
                    lib.packages.iter().filter(|p| p.index.error.is_some()).count(),
                    lib.scripts.len(),
                    lib.packages.iter().map(|p| p.index.items.len()).sum::<usize>(),
                    lib.conflicts.len()
                ));
            }
            None => out.push("Biblioteca: sin cargar".into()),
        }
        if let Ok(root) = backup_root(&state) {
            let u = s4core::backups::usage(&root);
            out.push(format!("Copias: {} carpetas, {} MB", u.sets, u.bytes / 1_048_576));
            let _guard = lock(&state.history)?;
            if let Ok(h) = History::load(&root) {
                let pending = h.entries.iter().filter(|e| !e.undone).count();
                out.push(format!("Historial: {} cambios, {pending} sin deshacer", h.entries.len()));
            }
        }
        out.push(String::new());
        out.push("Últimas líneas del registro:".into());
        out.extend(log::tail(60));
        Ok(out.join("\n"))
    })
    .await
}
