//! Ordenar la carpeta Mods: propone una carpeta por tipo, mueve los archivos y lo deshace.
//! Solo cambia rutas dentro de Mods; el contenido de los archivos no se toca.

use s4core::organize::{self, Move, Plan};
use tauri::State;

use crate::dto::{to_dto, LibraryDto};
use crate::error::{blocking, lock, AppError, AppResult};
use crate::state::{backup_root, cache_path, ensure_game_closed, validate_target_in_mods, AppState};

/// Propone el orden y lo guarda para aplicarlo tal cual (la interfaz no manda rutas).
#[tauri::command]
pub async fn plan_organize(
    state: State<'_, AppState>,
    by_creator: bool,
    include_folders: bool,
) -> AppResult<Plan> {
    let lib = lock(&state.library)?
        .clone()
        .ok_or("Todavía no se escaneó Mods")?;
    let plan = blocking(move || Ok(organize::plan(&lib, by_creator, include_folders))).await?;
    *lock(&state.organize_plan)? = Some(plan.moves.clone());
    Ok(plan)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrganizeDone {
    pub moves: Vec<Move>,
    pub library: LibraryDto,
}

/// Aplica el último orden propuesto. Deja un registro en Modshelf_Backups por si hay que
/// deshacerlo después de cerrar la app.
#[tauri::command]
pub async fn apply_organize(state: State<'_, AppState>) -> AppResult<OrganizeDone> {
    ensure_game_closed()?;
    let moves = lock(&state.organize_plan)?
        .take()
        .ok_or("Primero mirá el orden sugerido.")?;
    if moves.is_empty() {
        return Err("No hay nada para mover.".into());
    }
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    for m in &moves {
        validate_target_in_mods(&mods, &m.from)?;
        validate_target_in_mods(&mods, &m.to)?;
    }
    let log_dir = backup_root(&state)?;
    let (m2, mods2) = (moves.clone(), mods.clone());
    blocking(move || {
        std::fs::create_dir_all(&log_dir)?;
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let log = serde_json::to_vec_pretty(&m2)
            .map_err(|e| AppError::Message(format!("No se pudo guardar el registro: {e}")))?;
        std::fs::write(log_dir.join(format!("orden-{secs}.json")), log)?;
        organize::apply(&mods2, &m2)?;
        Ok(())
    })
    .await?;
    let library = rename_in_library(&state, &moves)?;
    Ok(OrganizeDone { moves, library })
}

/// Devuelve los archivos a su lugar de antes.
#[tauri::command]
pub async fn undo_organize(state: State<'_, AppState>, moves: Vec<Move>) -> AppResult<LibraryDto> {
    ensure_game_closed()?;
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    for m in &moves {
        let pkg = |r: &str| r.to_ascii_lowercase().ends_with(".package");
        if !pkg(&m.from) || !pkg(&m.to) {
            return Err("Ruta no permitida".into());
        }
        validate_target_in_mods(&mods, &m.from)?;
        validate_target_in_mods(&mods, &m.to)?;
    }
    let mods2 = mods.clone();
    let back = blocking(move || {
        organize::undo(&mods2, &moves)?;
        // Solo los que de verdad volvieron.
        Ok(moves
            .into_iter()
            .filter(|m| mods2.join(&m.from).is_file())
            .map(|m| Move { from: m.to, to: m.from })
            .collect::<Vec<_>>())
    })
    .await?;
    rename_in_library(&state, &back)
}

fn rename_in_library(state: &AppState, moves: &[Move]) -> AppResult<LibraryDto> {
    lock(&state.open)?.clear();
    let mut guard = lock(&state.library)?;
    let lib = guard.as_mut().ok_or("Todavía no se escaneó Mods")?;
    s4core::rename_files(lib, moves);
    let dto = to_dto(lib, 0);
    if let Some(cache) = cache_path(&lib.root) {
        let copy = lib.clone();
        std::thread::spawn(move || {
            let _ = s4core::save_library_cache(&copy, &cache);
        });
    }
    Ok(dto)
}
