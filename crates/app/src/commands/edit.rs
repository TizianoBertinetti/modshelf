//! Comandos de edición segura en Mods (quitar ítems, combinar, resolver conflictos, mover y deshacer).

use std::collections::BTreeMap;
use std::path::PathBuf;

use dbpf::ResourceKey;
use serde::Serialize;
use tauri::{Emitter, State};

use crate::dto::type_tag;
use super::history::record_restore;
use super::{base_name, plural};
use crate::error::{blocking, lock, AppResult};
use crate::state::{
    backup_root, clean_file_name, ensure_game_closed, package_paths, parse_key, sims_dir,
    validate_target_in_mods, AppState,
};
use crate::{log, win32};

/// Si Los Sims 4 está abierto (mientras tanto no se escribe nada).
#[tauri::command]
pub fn game_running() -> bool {
    win32::is_game_running()
}

/// Abre el Explorador de Windows con el archivo seleccionado; «.» es la carpeta Mods.
#[tauri::command]
pub fn reveal(state: State<'_, AppState>, rel: String) -> AppResult<()> {
    if rel != "." && !s4core::is_safe_rel_path(&rel) {
        return Err("Ruta no permitida".into());
    }
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    let path = mods.join(&rel);
    // Solo rutas dentro de Mods.
    let canon = path.canonicalize()?;
    if !canon.starts_with(mods.canonicalize()?) {
        return Err("Ruta fuera de Mods".into());
    }
    win32::reveal_in_explorer(&canon)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovalDto {
    pub rel: String,
    pub removed_items: usize,
    pub removed_resources: usize,
    pub kept_shared: usize,
    pub size_before: u64,
    pub size_after: u64,
    pub backup: String,
}

/// Quita ítems de un archivo. `roots` son las claves de sus CASP u OBJD.
#[tauri::command]
pub async fn remove_items(
    state: State<'_, AppState>,
    p: usize,
    roots: Vec<String>,
) -> AppResult<RemovalDto> {
    ensure_game_closed()?;
    let keys: Vec<ResourceKey> = roots
        .iter()
        .map(|r| parse_key(r).ok_or_else(|| format!("Clave inválida: {r}").into()))
        .collect::<AppResult<_>>()?;
    if keys.is_empty() {
        return Err("No hay ítems para quitar.".into());
    }
    let (path, rel) = {
        let lib = lock(&state.library)?;
        let lib = lib.as_ref().ok_or("Todavía no se escaneó Mods")?;
        let f = lib.packages.get(p).ok_or("Archivo desconocido")?;
        (lib.root.join(&f.rel), f.rel.clone())
    };
    // Se sueltan los archivos abiertos para las miniaturas antes de reemplazar nada.
    lock(&state.open)?.clear();
    let backups = backup_root(&state)?;
    let (r, rel) =
        blocking(move || Ok((s4core::edit::remove_items(&path, &rel, &keys, &backups)?, rel)))
            .await?;
    record_restore(
        &state,
        format!("quitar {} de {}", plural(r.removed_items, "ítem", "ítems"), base_name(&rel)),
        &[(rel.clone(), r.backup.clone())],
        &[],
    );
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RandomDto {
    /// Archivos que cambiaron.
    pub rels: Vec<String>,
    /// Partes (colores) que cambiaron en total.
    pub changed: usize,
    /// (archivo, error) de los que quedaron como estaban.
    pub failed: Vec<(String, String)>,
}

fn resolve_group_jobs(
    state: &AppState,
    groups: Vec<RemoveGroup>,
) -> AppResult<Vec<(PathBuf, String, Vec<ResourceKey>)>> {
    let mut jobs = Vec::new();
    let lib = lock(&state.library)?;
    let lib = lib.as_ref().ok_or("Todavía no se escaneó Mods")?;
    for g in groups {
        let keys: Vec<ResourceKey> = g
            .roots
            .iter()
            .map(|r| parse_key(r).ok_or_else(|| format!("Clave inválida: {r}").into()))
            .collect::<AppResult<_>>()?;
        let f = lib.packages.get(g.p).ok_or("Archivo desconocido")?;
        if !keys.is_empty() {
            jobs.push((lib.root.join(&f.rel), f.rel.clone(), keys));
        }
    }
    Ok(jobs)
}

/// Permite o impide usar estas prendas en Sims al azar. Cada grupo: un archivo y las claves de
/// sus CASP. Si un archivo falla, se sigue con los demás; queda un solo cambio en el historial.
#[tauri::command]
pub async fn set_random(state: State<'_, AppState>, groups: Vec<RemoveGroup>, allow: bool) -> AppResult<RandomDto> {
    ensure_game_closed()?;
    let jobs = resolve_group_jobs(&state, groups)?;
    if jobs.is_empty() {
        return Err("No elegiste ninguna prenda.".into());
    }
    lock(&state.open)?.clear();
    let backups = backup_root(&state)?;
    let (moved, items, changed, failed) = blocking(move || {
        let (mut moved, mut items, mut changed, mut failed) = (Vec::new(), 0, 0, Vec::new());
        for (path, rel, keys) in jobs {
            if win32::is_game_running() {
                failed.push((rel, "Se abrió Los Sims 4: se frenó antes de tocar este archivo.".to_string()));
                continue;
            }
            match s4core::edit::set_random(&path, &rel, &keys, allow, &backups) {
                Ok(r) => {
                    items += keys.len();
                    changed += r.changed;
                    moved.push((rel, r.backup));
                }
                Err(e) => failed.push((rel, e.to_string())),
            }
        }
        Ok((moved, items, changed, failed))
    })
    .await?;
    for (rel, e) in &failed {
        log::error(&format!("Sims al azar en {rel}: {e}"));
    }
    let verb = if allow { "permitir" } else { "no usar" };
    record_restore(&state, format!("{verb} en Sims al azar {}", plural(items, "prenda", "prendas")), &moved, &[]);
    Ok(RandomDto { rels: moved.into_iter().map(|(r, _)| r).collect(), changed, failed })
}

#[derive(serde::Deserialize)]
pub struct RemoveGroup {
    /// Archivo (posición en `packages`).
    pub p: usize,
    /// Claves de los CASP u OBJD a quitar de ese archivo.
    pub roots: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkRemovalDto {
    pub done: Vec<RemovalDto>,
    /// (archivo, error) de los que no se pudieron tocar; quedan como estaban.
    pub failed: Vec<(String, String)>,
}

/// Quita ítems de muchos archivos. Cada archivo se trata como `remove_items` (copia completa en
/// Modshelf_Backups antes de reescribirlo); si uno falla, se sigue con los demás. Avisa el
/// avance con el evento `remove-progress` (hechos, total, archivo).
#[tauri::command]
pub async fn remove_items_bulk(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    groups: Vec<RemoveGroup>,
) -> AppResult<BulkRemovalDto> {
    ensure_game_closed()?;
    let jobs = resolve_group_jobs(&state, groups)?;
    if jobs.is_empty() {
        return Err("No hay ítems para quitar.".into());
    }
    lock(&state.open)?.clear();
    let backups = backup_root(&state)?;
    let out = blocking(move || Ok(run_bulk_removal(&app, jobs, &backups))).await?;
    for (rel, e) in &out.failed {
        log::error(&format!("quitar de {rel}: {e}"));
    }
    let moved: Vec<(String, PathBuf)> = out.done.iter().map(|r| (r.rel.clone(), PathBuf::from(&r.backup))).collect();
    let label = format!(
        "quitar {} sin usar de {}",
        plural(out.done.iter().map(|r| r.removed_items).sum(), "ítem", "ítems"),
        plural(out.done.len(), "archivo", "archivos")
    );
    record_restore(&state, label, &moved, &[]);
    Ok(out)
}

fn run_bulk_removal(
    app: &tauri::AppHandle,
    jobs: Vec<(PathBuf, String, Vec<ResourceKey>)>,
    backups: &std::path::Path,
) -> BulkRemovalDto {
    let total = jobs.len();
    let mut out = BulkRemovalDto {
        done: Vec::new(),
        failed: Vec::new(),
    };
    for (i, (path, rel, keys)) in jobs.into_iter().enumerate() {
        let _ = app.emit("remove-progress", (i, total, &rel));
        if win32::is_game_running() {
            out.failed.push((
                rel,
                "Se abrió Los Sims 4: se frenó antes de tocar este archivo.".into(),
            ));
            continue;
        }
        match s4core::edit::remove_items(&path, &rel, &keys, backups) {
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
}

/// Espacio libre (bytes) en el disco de la carpeta Mods, donde van las copias de seguridad.
#[tauri::command]
pub fn free_space(state: State<'_, AppState>) -> AppResult<u64> {
    let dir = sims_dir(&state)?;
    win32::disk_free(&dir).ok_or_else(|| "No se pudo medir el espacio libre.".into())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DupGroupDto {
    /// Índices de archivo (como en `packages`).
    pub files: Vec<usize>,
    pub keys: usize,
    pub types: BTreeMap<String, usize>,
    /// Claves de CASP u OBJD repetidas, para mostrar los ítems (hasta 300).
    pub roots: Vec<String>,
}

/// Claves repetidas entre los archivos que se van a combinar (primero el destino, si existe).
#[tauri::command]
pub async fn plan_merge(
    state: State<'_, AppState>,
    files: Vec<usize>,
) -> AppResult<Vec<DupGroupDto>> {
    let inputs = package_paths(&state, &files)?;
    let paths: Vec<PathBuf> = inputs.into_iter().map(|i| i.path).collect();
    let groups = blocking(move || Ok(s4core::edit::plan_merge(&paths)?)).await?;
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
                roots: g
                    .keys
                    .iter()
                    .filter(|k| k.type_id == dbpf::CASP_TYPE || k.type_id == 0xC0DB_5AE7)
                    .take(300)
                    .map(|k| k.to_string())
                    .collect(),
            }
        })
        .collect())
}

#[derive(serde::Deserialize)]
pub struct WinnerDto {
    pub files: Vec<usize>,
    pub winner: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MergeDto {
    pub rel: String,
    pub resources: usize,
    pub size: u64,
    pub dropped_duplicates: usize,
    pub moved: Vec<(String, String)>,
    pub created: Vec<String>,
}

/// Combina `files` en `existing` (índice de archivo) o en un archivo nuevo `folder\name`.
#[tauri::command]
pub async fn merge_files(
    state: State<'_, AppState>,
    files: Vec<usize>,
    existing: Option<usize>,
    folder: String,
    name: String,
    winners: Vec<WinnerDto>,
) -> AppResult<MergeDto> {
    ensure_game_closed()?;
    let mut order: Vec<usize> = existing.into_iter().collect();
    order.extend(files.iter().copied().filter(|f| Some(*f) != existing));
    let inputs = package_paths(&state, &order)?;
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    let target = resolve_merge_target(&mods, &inputs, existing, &folder, &name)?;
    let w = map_merge_winners(&order, winners)?;
    lock(&state.open)?.clear();
    let backups = backup_root(&state)?;
    let rel = target.rel.clone();
    let count = order.len();
    let r = blocking(move || {
        Ok(s4core::edit::merge(
            &inputs,
            &target,
            existing.is_some(),
            &w,
            &backups,
        )?)
    })
    .await?;
    record_restore(
        &state,
        format!("combinar {} en {}", plural(count, "archivo", "archivos"), base_name(&rel)),
        &r.moved,
        &r.created,
    );
    Ok(MergeDto {
        rel,
        resources: r.resources,
        size: r.size,
        dropped_duplicates: r.dropped_duplicates,
        moved: r
            .moved
            .into_iter()
            .map(|(a, b)| (a, b.display().to_string()))
            .collect(),
        created: r.created,
    })
}

fn resolve_merge_target(
    mods: &std::path::Path,
    inputs: &[s4core::edit::MergeInput],
    existing: Option<usize>,
    folder: &str,
    name: &str,
) -> AppResult<s4core::edit::MergeInput> {
    match existing {
        Some(_) => Ok(inputs[0].clone()),
        None => {
            let folder = folder.trim_matches(['\\', '/']);
            if !folder.is_empty() && !s4core::is_safe_rel_path(folder) {
                return Err("Carpeta no permitida".into());
            }
            let file = clean_file_name(name)?;
            let rel = if folder.is_empty() {
                file
            } else {
                format!("{}\\{file}", folder.replace('/', "\\"))
            };
            let path = validate_target_in_mods(mods, &rel)?;
            Ok(s4core::edit::MergeInput { path, rel })
        }
    }
}

fn map_merge_winners(
    order: &[usize],
    winners: Vec<WinnerDto>,
) -> AppResult<Vec<(Vec<usize>, usize)>> {
    // Los ganadores llegan como índices de archivo; el core usa posiciones en `order`.
    let pos = |p: usize| {
        order
            .iter()
            .position(|&o| o == p)
            .ok_or("Archivo fuera de la combinación")
    };
    let mut w = Vec::new();
    for x in winners {
        let mut fs = x
            .files
            .iter()
            .map(|&f| pos(f).map_err(Into::into))
            .collect::<AppResult<Vec<_>>>()?;
        fs.sort_unstable();
        w.push((fs, pos(x.winner)?));
    }
    Ok(w)
}

#[derive(serde::Deserialize)]
pub struct ResolveChoice {
    /// Índice del conflicto (como en `conflicts`).
    pub conflict: usize,
    /// Archivos del conflicto, para comprobar que el escaneo no cambió.
    pub packages: Vec<usize>,
    /// Archivo que conserva su copia.
    pub winner: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolveDto {
    pub moved: Vec<(String, String)>,
    pub removed_resources: usize,
    pub removed_items: usize,
    pub emptied: Vec<String>,
}

/// Resuelve conflictos: en cada uno, los demás archivos pierden las claves repetidas.
#[tauri::command]
pub async fn resolve_conflicts(
    state: State<'_, AppState>,
    choices: Vec<ResolveChoice>,
) -> AppResult<ResolveDto> {
    ensure_game_closed()?;
    if choices.is_empty() {
        return Err("No hay conflictos elegidos.".into());
    }
    let (kept, files) = collect_conflict_drops(&state, &choices)?;
    lock(&state.open)?.clear();
    let backups = backup_root(&state)?;
    let r = blocking(move || Ok(s4core::edit::drop_keys(&files, &backups)?)).await?;
    let label = match kept {
        Some(name) => format!("resolver conflicto en favor de {name}"),
        None => format!("resolver {} entre merges", plural(choices.len(), "conflicto", "conflictos")),
    };
    record_restore(&state, label, &r.moved, &[]);
    Ok(ResolveDto {
        moved: r
            .moved
            .into_iter()
            .map(|(a, b)| (a, b.display().to_string()))
            .collect(),
        removed_resources: r.removed_resources,
        removed_items: r.removed_items,
        emptied: r.emptied,
    })
}

/// Un archivo y los recursos que hay que sacarle.
type ConflictDrop = (s4core::edit::MergeInput, std::collections::HashSet<ResourceKey>);

fn collect_conflict_drops(
    state: &AppState,
    choices: &[ResolveChoice],
) -> AppResult<(Option<String>, Vec<ConflictDrop>)> {
    // Con un solo conflicto, el historial nombra el archivo que se conservó.
    let mut kept = None;
    let lib = lock(&state.library)?;
    let lib = lib.as_ref().ok_or("Todavía no se escaneó Mods")?;
    if let [c] = choices {
        kept = lib.packages.get(c.winner).map(|f| base_name(&f.rel).to_string());
    }
    let mut per_file: BTreeMap<usize, std::collections::HashSet<ResourceKey>> = BTreeMap::new();
    for c in choices {
        let conf = lib
            .conflicts
            .get(c.conflict)
            .ok_or("Conflicto desconocido")?;
        if conf.packages != c.packages {
            return Err(
                "Los archivos cambiaron desde el último escaneo; volvé a escanear.".into(),
            );
        }
        if !conf.packages.contains(&c.winner) {
            return Err("El archivo elegido no es parte del conflicto.".into());
        }
        for &p in conf.packages.iter().filter(|&&p| p != c.winner) {
            per_file
                .entry(p)
                .or_default()
                .extend(conf.keys.iter().copied());
        }
    }
    let files = per_file
        .into_iter()
        .map(|(p, keys)| {
            let f = &lib.packages[p];
            (
                s4core::edit::MergeInput {
                    path: lib.root.join(&f.rel),
                    rel: f.rel.clone(),
                },
                keys,
            )
        })
        .collect();
    Ok((kept, files))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveDto {
    pub dest_rel: String,
    pub items: usize,
    pub added: usize,
    pub already_there: usize,
    pub source_emptied: bool,
    pub moved: Vec<(String, String)>,
    pub created: Vec<String>,
}

/// Mueve ítems del archivo `p` al archivo `dest`, o los extrae a un archivo nuevo `name`
/// en la misma carpeta que el origen.
#[tauri::command]
pub async fn move_items(
    state: State<'_, AppState>,
    p: usize,
    roots: Vec<String>,
    dest: Option<usize>,
    name: Option<String>,
) -> AppResult<MoveDto> {
    ensure_game_closed()?;
    let keys: Vec<ResourceKey> = roots
        .iter()
        .map(|r| parse_key(r).ok_or_else(|| format!("Clave inválida: {r}").into()))
        .collect::<AppResult<_>>()?;
    if keys.is_empty() {
        return Err("No hay ítems elegidos.".into());
    }
    let src = package_paths(&state, &[p])?.remove(0);
    let (target, exists) = resolve_move_target(&state, &src, dest, name)?;
    lock(&state.open)?.clear();
    let backups = backup_root(&state)?;
    let dest_rel = target.rel.clone();
    let src_rel = src.rel.clone();
    let r = blocking(move || Ok(s4core::edit::move_items(&src, &keys, &target, exists, &backups)?))
        .await?;
    let items = plural(r.items, "ítem", "ítems");
    let label = if exists {
        format!("mover {items} a {}", base_name(&dest_rel))
    } else {
        format!("extraer {items} de {}", base_name(&src_rel))
    };
    record_restore(&state, label, &r.moved, &r.created);
    Ok(MoveDto {
        dest_rel,
        items: r.items,
        added: r.added,
        already_there: r.already_there,
        source_emptied: r.source_emptied,
        moved: r
            .moved
            .into_iter()
            .map(|(a, b)| (a, b.display().to_string()))
            .collect(),
        created: r.created,
    })
}

fn resolve_move_target(
    state: &AppState,
    src: &s4core::edit::MergeInput,
    dest: Option<usize>,
    name: Option<String>,
) -> AppResult<(s4core::edit::MergeInput, bool)> {
    match (dest, name) {
        (Some(d), _) => Ok((package_paths(state, &[d])?.remove(0), true)),
        (None, Some(n)) => {
            let file = clean_file_name(&n)?;
            let rel = match src.rel.rsplit_once('\\') {
                Some((dir, _)) => format!("{dir}\\{file}"),
                None => file,
            };
            let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
            let path = validate_target_in_mods(&mods, &rel)?;
            Ok((s4core::edit::MergeInput { path, rel }, false))
        }
        (None, None) => Err("Falta el destino.".into()),
    }
}
