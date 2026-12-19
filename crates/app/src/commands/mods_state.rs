//! Activar y desactivar mods, perfiles (qué mods están activos) y duplicados exactos.
//! Desactivar mueve el archivo a `Modshelf_Desactivados`, junto a Mods: no se borra nada.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::State;

use crate::dto::{to_dto, LibraryDto};
use crate::error::{blocking, lock, AppError, AppResult};
use crate::state::{
    app_dir, backup_root, cache_path, ensure_game_closed, folder_tag, sims_dir, validate_target_in_mods, AppState,
};

fn off_root(state: &AppState) -> AppResult<PathBuf> {
    Ok(sims_dir(state)?.join("Modshelf_Desactivados"))
}

/// Rutas que vienen de la interfaz: seguras, de mods, y sin salir de su carpeta.
fn check_rels(root: &std::path::Path, rels: &[String]) -> AppResult<()> {
    if rels.is_empty() {
        return Err("No elegiste ningún archivo.".into());
    }
    std::fs::create_dir_all(root)?;
    for r in rels {
        let l = r.to_ascii_lowercase();
        if !(l.ends_with(".package") || l.ends_with(".ts4script")) {
            return Err("Ruta no permitida".into());
        }
        validate_target_in_mods(root, r)?;
    }
    Ok(())
}

/// Vuelve a leer esos archivos en la biblioteca (los que ya no están se sacan).
fn refresh(state: &AppState, rels: &[String]) -> AppResult<LibraryDto> {
    lock(&state.open)?.clear();
    let mut guard = lock(&state.library)?;
    let lib = guard.as_mut().ok_or("Todavía no se escaneó Mods")?;
    s4core::update_files(lib, rels);
    let dto = to_dto(lib, 0);
    if let Some(cache) = cache_path(&lib.root) {
        let copy = lib.clone();
        std::thread::spawn(move || {
            let _ = s4core::save_library_cache(&copy, &cache);
        });
    }
    Ok(dto)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disabled {
    pub rel: String,
    pub size: u64,
}

#[tauri::command]
pub async fn list_disabled(state: State<'_, AppState>) -> AppResult<Vec<Disabled>> {
    let off = off_root(&state)?;
    blocking(move || {
        Ok(s4core::disable::list_disabled(&off)
            .into_iter()
            .map(|(rel, size)| Disabled { rel, size })
            .collect())
    })
    .await
}

/// Desactiva (`on = false`) o activa (`on = true`) estos archivos.
#[tauri::command]
pub async fn set_mods_enabled(state: State<'_, AppState>, rels: Vec<String>, on: bool) -> AppResult<LibraryDto> {
    ensure_game_closed()?;
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    let off = off_root(&state)?;
    check_rels(&mods, &rels)?;
    check_rels(&off, &rels)?;
    let r2 = rels.clone();
    blocking(move || {
        if on {
            s4core::disable::enable(&mods, &off, &r2)?;
        } else {
            s4core::disable::disable(&mods, &off, &r2)?;
        }
        Ok(())
    })
    .await?;
    refresh(&state, &rels)
}

// ---------------------------------------------------------------- Perfiles

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub name: String,
    /// Archivos desactivados en este perfil (rutas relativas a Mods).
    pub disabled: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Profiles {
    pub active: Option<String>,
    pub list: Vec<Profile>,
}

fn profiles_path(state: &AppState) -> AppResult<PathBuf> {
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    Ok(app_dir()
        .ok_or("Sin carpeta de datos")?
        .join(format!("perfiles-{}.json", folder_tag(&mods))))
}

fn load_profiles(state: &AppState) -> AppResult<Profiles> {
    let p = profiles_path(state)?;
    Ok(std::fs::read(p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())
}

fn save_profiles(state: &AppState, ps: &Profiles) -> AppResult<()> {
    let p = profiles_path(state)?;
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let data = serde_json::to_vec_pretty(ps).map_err(|e| AppError::Message(format!("No se pudo guardar: {e}")))?;
    std::fs::write(p, data)?;
    Ok(())
}

fn clean_profile_name(name: &str) -> AppResult<String> {
    let n: String = name.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    if n.trim().is_empty() {
        return Err("Poné un nombre para el perfil.".into());
    }
    Ok(n.trim().to_string())
}

#[tauri::command]
pub fn list_profiles(state: State<'_, AppState>) -> AppResult<Profiles> {
    load_profiles(&state)
}

/// Guarda qué mods están desactivados ahora como un perfil (lo crea o lo reemplaza).
#[tauri::command]
pub fn save_profile(state: State<'_, AppState>, name: String) -> AppResult<Profiles> {
    let name = clean_profile_name(&name)?;
    let disabled: Vec<String> = s4core::disable::list_disabled(&off_root(&state)?)
        .into_iter()
        .map(|(r, _)| r)
        .collect();
    let mut ps = load_profiles(&state)?;
    match ps.list.iter_mut().find(|p| p.name == name) {
        Some(p) => p.disabled = disabled,
        None => ps.list.push(Profile { name: name.clone(), disabled }),
    }
    ps.active = Some(name);
    save_profiles(&state, &ps)?;
    Ok(ps)
}

#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, name: String) -> AppResult<Profiles> {
    let mut ps = load_profiles(&state)?;
    ps.list.retain(|p| p.name != name);
    if ps.active.as_deref() == Some(name.as_str()) {
        ps.active = None;
    }
    save_profiles(&state, &ps)?;
    Ok(ps)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSwitch {
    pub library: LibraryDto,
    /// Lo que se activó y lo que se desactivó (para deshacer).
    pub enabled: Vec<String>,
    pub disabled: Vec<String>,
    /// Archivos del perfil que ya no existen en Mods.
    pub missing: usize,
}

/// Deja activos y desactivados los mods como dice el perfil.
#[tauri::command]
pub async fn apply_profile(state: State<'_, AppState>, name: String) -> AppResult<ProfileSwitch> {
    ensure_game_closed()?;
    let mut ps = load_profiles(&state)?;
    let want: BTreeSet<String> = ps
        .list
        .iter()
        .find(|p| p.name == name)
        .ok_or("Ese perfil ya no existe.")?
        .disabled
        .iter()
        .cloned()
        .collect();
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    let off = off_root(&state)?;
    std::fs::create_dir_all(&off)?;
    let now: BTreeSet<String> = s4core::disable::list_disabled(&off).into_iter().map(|(r, _)| r).collect();
    let enable: Vec<String> = now.difference(&want).cloned().collect();
    let candidates: Vec<String> = want.difference(&now).cloned().collect();
    let disable: Vec<String> = candidates.iter().filter(|r| mods.join(r).is_file()).cloned().collect();
    let missing = candidates.len() - disable.len();
    for r in enable.iter().chain(&disable) {
        if !s4core::is_safe_rel_path(r) {
            return Err("Ruta no permitida".into());
        }
        validate_target_in_mods(&mods, r)?;
        validate_target_in_mods(&off, r)?;
    }
    let (m2, o2, e2, d2) = (mods.clone(), off.clone(), enable.clone(), disable.clone());
    blocking(move || {
        if !e2.is_empty() {
            s4core::disable::enable(&m2, &o2, &e2)?;
        }
        if !d2.is_empty() {
            if let Err(e) = s4core::disable::disable(&m2, &o2, &d2) {
                // Deja todo como estaba.
                let _ = s4core::disable::disable(&m2, &o2, &e2);
                return Err(e.into());
            }
        }
        Ok(())
    })
    .await?;
    ps.active = Some(name);
    save_profiles(&state, &ps)?;
    let all: Vec<String> = enable.iter().chain(&disable).cloned().collect();
    let library = refresh(&state, &all)?;
    Ok(ProfileSwitch { library, enabled: enable, disabled: disable, missing })
}

// ---------------------------------------------------------------- Duplicados exactos

#[tauri::command]
pub async fn find_exact_duplicates(state: State<'_, AppState>) -> AppResult<Vec<Vec<String>>> {
    let lib = lock(&state.library)?
        .clone()
        .ok_or("Todavía no se escaneó Mods")?;
    blocking(move || Ok(s4core::disable::exact_duplicates(&lib))).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DupRemoval {
    pub library: LibraryDto,
    pub moved: Vec<(String, String)>,
}

/// Saca las copias de más (cada una tiene que ser idéntica a otra que se queda).
#[tauri::command]
pub async fn remove_exact_duplicates(state: State<'_, AppState>) -> AppResult<DupRemoval> {
    ensure_game_closed()?;
    let lib = lock(&state.library)?
        .clone()
        .ok_or("Todavía no se escaneó Mods")?;
    let mods = lib.root.clone();
    let backups = backup_root(&state)?;
    let moved = blocking(move || {
        // Se vuelve a calcular acá: la interfaz no elige qué archivos salen.
        let extra: Vec<String> = s4core::disable::exact_duplicates(&lib)
            .into_iter()
            .flat_map(|g| g.into_iter().skip(1))
            .collect();
        if extra.is_empty() {
            return Err(AppError::Message("No hay copias exactas para sacar.".into()));
        }
        Ok(s4core::edit::backup_files(&mods, &extra, &backups)?)
    })
    .await?;
    let rels: Vec<String> = moved.iter().map(|(r, _)| r.clone()).collect();
    let library = refresh(&state, &rels)?;
    Ok(DupRemoval {
        library,
        moved: moved.into_iter().map(|(r, b)| (r, b.display().to_string())).collect(),
    })
}
