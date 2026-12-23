//! Ordenar la carpeta Mods: propone una carpeta por tipo, mueve los archivos y lo deshace.
//! Solo cambia rutas dentro de Mods; el contenido de los archivos no se toca.

use s4core::organize::{self, Move, Plan};
use tauri::State;

use crate::dto::{to_dto, LibraryDto};
use crate::error::{blocking, lock, AppResult};
use crate::state::{cache_path, ensure_game_closed, validate_target_in_mods, AppState};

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

/// Aplica el último orden propuesto y lo anota en el historial, que es como se deshace.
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
    let (m2, mods2) = (moves.clone(), mods.clone());
    blocking(move || {
        organize::apply(&mods2, &m2)?;
        Ok(())
    })
    .await?;
    super::history::record(
        &state,
        format!("ordenar {} en carpetas", super::plural(moves.len(), "archivo", "archivos")),
        s4core::history::Action::Organize { moves: moves.clone() },
    );
    let library = rename_in_library(&state, &moves)?;
    Ok(OrganizeDone { moves, library })
}

pub(crate) fn rename_in_library(state: &AppState, moves: &[Move]) -> AppResult<LibraryDto> {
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
