//! Activar y desactivar mods, perfiles (qué mods están activos) y duplicados exactos.
//! Desactivar mueve el archivo a `Modshelf_Desactivados`, junto a Mods: no se borra nada.

use std::collections::BTreeSet;
use std::path::PathBuf;

use s4core::history::{Action, Toggle};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::history::{record, record_restore};
use super::{base_name, plural};
use crate::dto::{to_dto, LibraryDto};
use crate::error::{blocking, lock, AppError, AppResult};
use crate::state::{
    app_dir, backup_root, cache_path, ensure_game_closed, folder_tag, read_json, sims_dir, validate_targets_in_mods, AppState,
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
    }
    validate_targets_in_mods(root, rels.iter().map(String::as_str))
}

/// Vuelve a leer esos archivos en la biblioteca (los que ya no están se sacan).
///
/// La biblioteca se toma recién para aplicar: mientras se leen, las miniaturas siguen andando.
pub(crate) fn refresh(state: &AppState, rels: &[String]) -> AppResult<LibraryDto> {
    state.open.close_all()?;
    let changed = s4core::read_changed(&library_root(state)?, rels);
    apply_refresh(state, changed)
}

/// Lo mismo desde un comando que todavía está en el hilo que atiende a la ventana.
async fn refresh_apart(state: &AppState, rels: Vec<String>) -> AppResult<LibraryDto> {
    state.open.close_all()?;
    let root = library_root(state)?;
    let changed = blocking(move || Ok(s4core::read_changed(&root, &rels))).await?;
    apply_refresh(state, changed)
}

fn library_root(state: &AppState) -> AppResult<PathBuf> {
    Ok(lock(&state.library)?.as_ref().ok_or("Todavía no se escaneó Mods")?.root.clone())
}

fn apply_refresh(state: &AppState, changed: Vec<s4core::Changed>) -> AppResult<LibraryDto> {
    let mut guard = lock(&state.library)?;
    let lib = guard.as_mut().ok_or("Todavía no se escaneó Mods")?;
    s4core::apply_changed(lib, changed);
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
pub async fn set_mods_enabled(
    state: State<'_, AppState>,
    rels: Vec<String>,
    on: bool,
    label: Option<String>,
) -> AppResult<LibraryDto> {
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
    let label = label.map(|l| l.chars().take(120).collect::<String>()).unwrap_or_else(|| {
        let what = match rels.as_slice() {
            [one] => base_name(one).to_string(),
            many => plural(many.len(), "archivo", "archivos"),
        };
        format!("{} {what}", if on { "activar" } else { "desactivar" })
    });
    record(&state, label, Action::Enabled { steps: vec![Toggle { rels: rels.clone(), on: !on }] });
    refresh_apart(&state, rels).await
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
    Ok(read_json(&profiles_path(state)?).unwrap_or_default())
}

fn save_profiles(state: &AppState, ps: &Profiles) -> AppResult<()> {
    let data = serde_json::to_vec_pretty(ps).map_err(|e| AppError::Message(format!("No se pudo guardar: {e}")))?;
    s4core::write_atomic(&profiles_path(state)?, &data)?;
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
pub async fn save_profile(state: State<'_, AppState>, name: String) -> AppResult<Profiles> {
    let name = clean_profile_name(&name)?;
    let off = off_root(&state)?;
    let disabled: Vec<String> =
        blocking(move || Ok(s4core::disable::list_disabled(&off).into_iter().map(|(r, _)| r).collect())).await?;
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
    let (enable, disable, missing) = blocking(move || {
        std::fs::create_dir_all(&off)?;
        let now: BTreeSet<String> = s4core::disable::list_disabled(&off).into_iter().map(|(r, _)| r).collect();
        let enable: Vec<String> = now.difference(&want).cloned().collect();
        // Antes de mirar el disco: el perfil es un archivo que alguien pudo haber tocado
        let candidates: Vec<String> = want.difference(&now).cloned().collect();
        if !candidates.iter().all(|r| s4core::is_safe_rel_path(r)) {
            return Err("Ruta no permitida".into());
        }
        let disable: Vec<String> = candidates.iter().filter(|r| mods.join(r).is_file()).cloned().collect();
        for root in [&mods, &off] {
            validate_targets_in_mods(root, enable.iter().chain(&disable).map(String::as_str))?;
        }
        if !enable.is_empty() {
            s4core::disable::enable(&mods, &off, &enable)?;
        }
        if !disable.is_empty() {
            if let Err(e) = s4core::disable::disable(&mods, &off, &disable) {
                // Deja todo como estaba.
                let _ = s4core::disable::disable(&mods, &off, &enable);
                return Err(e.into());
            }
        }
        let missing = candidates.len() - disable.len();
        Ok((enable, disable, missing))
    })
    .await?;
    // Deshacer: primero se reactiva lo que el perfil desactivó y después lo contrario.
    let steps: Vec<Toggle> = [(&disable, true), (&enable, false)]
        .into_iter()
        .filter(|(rels, _)| !rels.is_empty())
        .map(|(rels, on)| Toggle { rels: rels.clone(), on })
        .collect();
    if !steps.is_empty() {
        record(&state, format!("usar el perfil {name}"), Action::Enabled { steps });
    }
    ps.active = Some(name);
    save_profiles(&state, &ps)?;
    let all: Vec<String> = enable.iter().chain(&disable).cloned().collect();
    let library = refresh_apart(&state, all).await?;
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
    let label = format!("sacar {}", plural(moved.len(), "copia exacta", "copias exactas"));
    record_restore(&state, label, &moved, &[]);
    let rels: Vec<String> = moved.iter().map(|(r, _)| r.clone()).collect();
    let library = refresh_apart(&state, rels).await?;
    Ok(DupRemoval {
        library,
        moved: moved.into_iter().map(|(r, b)| (r, b.display().to_string())).collect(),
    })
}

// ---------------------------------------------------------------- Asistente 50/50

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BisectDto {
    /// Prueba actual (empieza en 1).
    pub step: u32,
    pub steps_left: u32,
    pub total: usize,
    /// Unidades sospechosas que quedan.
    pub left: usize,
    /// Archivos desactivados en esta prueba.
    pub off: usize,
    pub confirm: bool,
    /// Para la confirmación: la sospechosa.
    pub suspect: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BisectStep {
    pub status: Option<BisectDto>,
    /// Al terminar: archivos culpables (vacío si no era un mod).
    pub found: Option<Vec<String>>,
    pub library: LibraryDto,
}

fn bisect_path(state: &AppState) -> AppResult<PathBuf> {
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    Ok(app_dir()
        .ok_or("Sin carpeta de datos")?
        .join(format!("cincuenta-{}.json", folder_tag(&mods))))
}

fn load_bisect(state: &AppState) -> AppResult<Option<s4core::bisect::Bisect>> {
    Ok(read_json(&bisect_path(state)?))
}

fn save_bisect(state: &AppState, b: Option<&s4core::bisect::Bisect>) -> AppResult<()> {
    let p = bisect_path(state)?;
    match b {
        Some(b) => {
            let data = serde_json::to_vec(b).map_err(|e| AppError::Message(format!("No se pudo guardar: {e}")))?;
            s4core::write_atomic(&p, &data)?;
        }
        None => {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(())
}

fn bisect_dto(b: &s4core::bisect::Bisect) -> BisectDto {
    BisectDto {
        step: b.step + 1,
        steps_left: b.steps_left(),
        total: b.total,
        left: b.cand.len(),
        off: b.off().len(),
        confirm: b.confirm,
        suspect: if b.confirm { b.cand[0].clone() } else { Vec::new() },
    }
}

/// Pasa de tener `from` desactivados a tener `to` desactivados, moviendo solo la diferencia.
async fn switch_off(state: &AppState, from: Vec<String>, to: Vec<String>) -> AppResult<LibraryDto> {
    ensure_game_closed()?;
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    let off = off_root(state)?;
    let a: BTreeSet<String> = from.into_iter().collect();
    let b: BTreeSet<String> = to.into_iter().collect();
    // La persona pudo borrar o activar alguno a mano: sin saltearlos, la búsqueda quedaba trabada
    let on_again = s4core::disable::movable(&off, &mods, a.difference(&b).cloned().collect());
    let off_now = s4core::disable::movable(&mods, &off, b.difference(&a).cloned().collect());
    std::fs::create_dir_all(&off)?;
    validate_targets_in_mods(&mods, on_again.iter().chain(&off_now).map(String::as_str))?;
    let (m2, o2, e2, d2) = (mods.clone(), off.clone(), on_again.clone(), off_now.clone());
    blocking(move || {
        if !e2.is_empty() {
            s4core::disable::enable(&m2, &o2, &e2)?;
        }
        if !d2.is_empty() {
            if let Err(e) = s4core::disable::disable(&m2, &o2, &d2) {
                // Volver a dejar todo como antes de esta prueba.
                if !e2.is_empty() {
                    let _ = s4core::disable::disable(&m2, &o2, &e2);
                }
                return Err(e.into());
            }
        }
        Ok(())
    })
    .await?;
    let changed: Vec<String> = on_again.into_iter().chain(off_now).collect();
    refresh(state, &changed)
}

#[tauri::command]
pub fn bisect_status(state: State<'_, AppState>) -> AppResult<Option<BisectDto>> {
    Ok(load_bisect(&state)?.as_ref().map(bisect_dto))
}

/// Cuántas unidades entrarían en el asistente (para el texto de "antes de empezar").
#[tauri::command]
pub async fn bisect_preview(state: State<'_, AppState>) -> AppResult<(usize, usize)> {
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    blocking(move || {
        let files: Vec<String> = s4core::disable::list_disabled(&mods).into_iter().map(|(r, _)| r).collect();
        let n = files.len();
        Ok((n, s4core::bisect::units(files).len()))
    })
    .await
}

#[tauri::command]
pub async fn bisect_start(state: State<'_, AppState>) -> AppResult<BisectStep> {
    ensure_game_closed()?;
    if load_bisect(&state)?.is_some() {
        return Err("Ya hay una búsqueda en curso.".into());
    }
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    let files: Vec<String> = blocking(move || {
        Ok(s4core::disable::list_disabled(&mods)
            .into_iter()
            .map(|(r, _)| r)
            .filter(|r| !r.to_ascii_lowercase().contains(".modshelf-tmp"))
            .collect())
    })
    .await?;
    let b = s4core::bisect::Bisect::new(s4core::bisect::units(files))
        .ok_or("Hacen falta al menos dos mods activos para buscar.")?;
    save_bisect(&state, Some(&b))?;
    let library = match switch_off(&state, Vec::new(), b.off()).await {
        Ok(l) => l,
        Err(e) => {
            save_bisect(&state, None)?;
            return Err(e);
        }
    };
    Ok(BisectStep { status: Some(bisect_dto(&b)), found: None, library })
}

/// `broken`: ¿el problema sigue con esta mitad desactivada?
#[tauri::command]
pub async fn bisect_answer(state: State<'_, AppState>, broken: bool) -> AppResult<BisectStep> {
    let mut b = load_bisect(&state)?.ok_or("No hay ninguna búsqueda en curso.")?;
    let before = b.off();
    let verdict = b.answer(broken);
    let after = if verdict.is_some() { Vec::new() } else { b.off() };
    let library = switch_off(&state, before, after).await?;
    match verdict {
        None => {
            save_bisect(&state, Some(&b))?;
            Ok(BisectStep { status: Some(bisect_dto(&b)), found: None, library })
        }
        Some(v) => {
            save_bisect(&state, None)?;
            let found = match v {
                s4core::bisect::Verdict::Found(f) => f,
                s4core::bisect::Verdict::NotFound => Vec::new(),
            };
            Ok(BisectStep { status: None, found: Some(found), library })
        }
    }
}

/// Termina antes de tiempo: vuelve a activar lo que el asistente desactivó.
#[tauri::command]
pub async fn bisect_stop(state: State<'_, AppState>) -> AppResult<LibraryDto> {
    let b = load_bisect(&state)?.ok_or("No hay ninguna búsqueda en curso.")?;
    let library = switch_off(&state, b.off(), Vec::new()).await?;
    save_bisect(&state, None)?;
    Ok(library)
}
