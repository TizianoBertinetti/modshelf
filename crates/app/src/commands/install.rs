//! Comandos de preparación, ejecución y descarte del instalador de mods.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use dbpf::body_type_name;
use s4core::ItemKind;
use serde::Serialize;
use tauri::State;

use super::history::record_restore;
use super::plural;
use crate::error::{blocking, lock, AppResult};
use crate::state::{backup_root, ensure_game_closed, file_stem_clean, AppState};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRowDto {
    pub id: usize,
    pub source: String,
    pub inner: String,
    pub name: String,
    pub size: u64,
    pub kind: &'static str,
    /// Carpeta sugerida, relativa a Mods (con `\`).
    pub folder: String,
    /// Por qué se sugiere esa carpeta.
    pub reason: String,
    /// Ya hay un archivo con el mismo nombre en Mods: es una actualización.
    pub update: bool,
    pub items: usize,
    pub category: String,
    /// El `.package` no se puede leer: el juego tampoco lo va a cargar.
    pub broken: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPlanDto {
    pub rows: Vec<InstallRowDto>,
    /// Leeme, imágenes y demás que no se instalan.
    pub ignored: Vec<String>,
    pub folders: Vec<String>,
}

/// Prepara lo que se va a instalar y sugiere un destino para cada archivo.
#[tauri::command]
pub async fn prepare_install(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> AppResult<InstallPlanDto> {
    if paths.is_empty() {
        return Err("No hay archivos.".into());
    }
    let inputs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    let staged = stage_inputs(inputs.clone()).await?;
    let infos = index_staged_packages(&staged).await?;

    let lib_guard = lock(&state.library)?;
    let lib = lib_guard.as_ref().ok_or("Todavía no se escaneó Mods")?;
    let hints = InstallHints::from_library(lib);
    let (rows, ignored) = build_install_rows(&staged, &infos, &inputs, &hints);
    let folders = collect_lib_folders(lib);
    drop(lib_guard);
    *lock(&state.staged)? = staged;
    Ok(InstallPlanDto {
        rows,
        ignored,
        folders,
    })
}

async fn stage_inputs(inputs: Vec<PathBuf>) -> AppResult<Vec<s4core::install::Staged>> {
    let staging = crate::state::app_dir()
        .ok_or("Sin carpeta de caché")?
        .join("preparado");
    let _ = std::fs::remove_dir_all(&staging);
    let st = staging.clone();
    blocking(move || {
        s4core::install::stage(&inputs, &st, &s4core::install::Tools::detect()).map_err(|e| {
            // Lo que se llegó a descomprimir puede ocupar varios GB: no queda en el disco.
            let _ = std::fs::remove_dir_all(&st);
            e.into()
        })
    })
    .await
}

async fn index_staged_packages(
    staged: &[s4core::install::Staged],
) -> AppResult<Vec<Option<s4core::PackageIndex>>> {
    // Qué hay en cada .package (para sugerir carpeta).
    let list: Vec<(usize, PathBuf)> = staged
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == s4core::install::FileKind::Package)
        .map(|(i, s)| (i, s.path.clone()))
        .collect();
    let n = staged.len();
    blocking(move || {
        let mut v = vec![None; n];
        for (i, p) in list {
            v[i] = Some(s4core::index_package(&p, 0, 0));
        }
        Ok(v)
    })
    .await
}

fn dir_of(rel: &str) -> String {
    rel.rsplit_once('\\')
        .map_or(String::new(), |(d, _)| d.to_string())
}

struct InstallHints {
    /// Nombre de archivo → carpeta donde ya está (para actualizaciones).
    existing: HashMap<String, String>,
    /// Categoría → carpeta con más ítems de esa categoría.
    by_cat: HashMap<&'static str, BTreeMap<String, usize>>,
}

impl InstallHints {
    fn from_library(lib: &s4core::Library) -> Self {
        let mut existing: HashMap<String, String> = HashMap::new();
        for rel in lib
            .packages
            .iter()
            .map(|p| &p.rel)
            .chain(lib.scripts.iter().map(|s| &s.rel))
        {
            let name = rel.rsplit('\\').next().unwrap_or(rel).to_lowercase();
            existing.entry(name).or_insert_with(|| dir_of(rel));
        }
        let mut by_cat: HashMap<&'static str, BTreeMap<String, usize>> = HashMap::new();
        for p in &lib.packages {
            for it in &p.index.items {
                let cat = if it.kind == ItemKind::Object {
                    "Objetos"
                } else {
                    body_type_name(it.body_type)
                };
                *by_cat
                    .entry(cat)
                    .or_default()
                    .entry(dir_of(&p.rel))
                    .or_default() += 1;
            }
        }
        Self { existing, by_cat }
    }

    fn best_folder(&self, cat: &str) -> Option<String> {
        self.by_cat
            .get(cat)
            .and_then(|m| m.iter().max_by_key(|(_, n)| **n))
            .map(|(f, _)| f.clone())
    }
}

fn dominant_category(info: Option<&s4core::PackageIndex>) -> String {
    let mut cats: BTreeMap<&'static str, usize> = BTreeMap::new();
    for it in info.into_iter().flat_map(|i| &i.items) {
        *cats
            .entry(if it.kind == ItemKind::Object {
                "Objetos"
            } else {
                body_type_name(it.body_type)
            })
            .or_default() += 1;
    }
    cats.iter()
        .max_by_key(|(_, n)| **n)
        .map(|(c, _)| c.to_string())
        .unwrap_or_default()
}

fn suggest_destination(
    name: &str,
    category: &str,
    has_script: bool,
    is_archive: bool,
    own_folder: String,
    hints: &InstallHints,
) -> (String, String, bool) {
    if let Some(f) = hints.existing.get(&name.to_lowercase()) {
        (
            f.clone(),
            "Ya está instalado: se actualiza en el mismo lugar".to_string(),
            true,
        )
    } else if has_script {
        (
            own_folder,
            "Mod con script: va en su propia carpeta, a un nivel de Mods".to_string(),
            false,
        )
    } else if let Some(f) = (!category.is_empty() && category != "Otros")
        .then(|| hints.best_folder(category))
        .flatten()
    {
        (f, format!("Donde tenés más {}", category.to_lowercase()), false)
    } else if is_archive {
        (
            own_folder,
            "En una carpeta con el nombre del comprimido".to_string(),
            false,
        )
    } else {
        (String::new(), "En la carpeta Mods".to_string(), false)
    }
}

fn build_install_rows(
    staged: &[s4core::install::Staged],
    infos: &[Option<s4core::PackageIndex>],
    inputs: &[PathBuf],
    hints: &InstallHints,
) -> (Vec<InstallRowDto>, Vec<String>) {
    let source_has_script: Vec<bool> = (0..inputs.len())
        .map(|i| {
            staged
                .iter()
                .any(|s| s.source == i && s.kind == s4core::install::FileKind::Script)
        })
        .collect();
    let source_name = |i: usize| {
        inputs[i]
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default()
    };

    let mut rows = Vec::new();
    let mut ignored = Vec::new();
    for (id, s) in staged.iter().enumerate() {
        let name = s.inner.rsplit('/').next().unwrap_or(&s.inner).to_string();
        let kind = match s.kind {
            s4core::install::FileKind::Package => "package",
            s4core::install::FileKind::Script => "script",
            s4core::install::FileKind::Other => {
                ignored.push(format!("{} › {}", source_name(s.source), s.inner));
                continue;
            }
        };
        let info = infos[id].as_ref();
        let items = info.map_or(0, |i| i.items.len());
        let category = dominant_category(info);
        let is_archive = !inputs[s.source].is_file() || s.path != inputs[s.source];
        let src_name = source_name(s.source);
        let own_folder = file_stem_clean(&src_name);
        let (folder, reason, update) = suggest_destination(
            &name,
            &category,
            source_has_script[s.source],
            is_archive,
            own_folder,
            hints,
        );
        rows.push(InstallRowDto {
            id,
            source: src_name,
            inner: s.inner.clone(),
            name,
            size: s.size,
            kind,
            folder,
            reason,
            update,
            items,
            category,
            broken: info.is_some_and(|i| i.error.is_some()),
        });
    }
    (rows, ignored)
}

fn collect_lib_folders(lib: &s4core::Library) -> Vec<String> {
    let mut folders: Vec<String> = lib
        .packages
        .iter()
        .map(|p| dir_of(&p.rel))
        .chain(lib.scripts.iter().map(|s| dir_of(&s.rel)))
        .collect();
    folders.sort();
    folders.dedup();
    folders
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallChoice {
    pub id: usize,
    pub folder: String,
    pub name: String,
    /// "replace", "keepBoth" o "skip".
    pub on_existing: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallDto {
    pub created: Vec<String>,
    pub moved: Vec<(String, String)>,
    pub skipped: usize,
    pub bytes: u64,
}

#[tauri::command]
pub async fn run_install(
    state: State<'_, AppState>,
    choices: Vec<InstallChoice>,
) -> AppResult<InstallDto> {
    ensure_game_closed()?;
    let mods = lock(&state.mods)?.clone().ok_or("Sin carpeta Mods")?;
    let items = build_install_items(&lock(&state.staged)?, &choices)?;
    let backups = backup_root(&state)?;
    lock(&state.open)?.clear();
    let r = blocking(move || Ok(s4core::install::install(&mods, &items, &backups)?)).await?;
    record_restore(
        &state,
        format!("instalar {}", plural(r.created.len(), "archivo", "archivos")),
        &r.replaced,
        &r.created,
    );
    discard_install(state);
    Ok(InstallDto {
        created: r.created,
        moved: r
            .replaced
            .into_iter()
            .map(|(a, b)| (a, b.display().to_string()))
            .collect(),
        skipped: r.skipped,
        bytes: r.bytes,
    })
}

fn build_install_items(
    staged: &[s4core::install::Staged],
    choices: &[InstallChoice],
) -> AppResult<Vec<s4core::install::InstallItem>> {
    choices
        .iter()
        .map(|c| {
            let s = staged
                .get(c.id)
                .ok_or("Archivo preparado desconocido; volvé a soltarlo")?;
            let folder = c.folder.trim_matches(['\\', '/']).replace('/', "\\");
            if !folder.is_empty() && !s4core::is_safe_rel_path(&folder) {
                return Err("Carpeta no permitida".into());
            }
            if !s4core::is_safe_file_name(&c.name) {
                return Err("Nombre de archivo no permitido".into());
            }
            Ok(s4core::install::InstallItem {
                from: s.path.clone(),
                folder,
                name: c.name.clone(),
                on_existing: match c.on_existing.as_str() {
                    "replace" => s4core::install::OnExisting::Replace,
                    "skip" => s4core::install::OnExisting::Skip,
                    _ => s4core::install::OnExisting::KeepBoth,
                },
            })
        })
        .collect()
}

/// Borra la carpeta temporal de lo preparado.
#[tauri::command]
pub fn discard_install(state: State<'_, AppState>) {
    if let Ok(mut staged) = lock(&state.staged) {
        staged.clear();
    }
    if let Some(d) = crate::state::app_dir() {
        let _ = std::fs::remove_dir_all(d.join("preparado"));
    }
}
