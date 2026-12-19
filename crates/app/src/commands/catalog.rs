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

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameItemDto {
    pub title: String,
    pub name: String,
    pub pack: String,
    /// Tipo de prenda (Pelo, Partes de arriba…) y carpeta a la que pertenece (Ropa, Pelo…).
    pub kind: &'static str,
    pub group: &'static str,
    pub ages: Vec<&'static str>,
    pub gender: &'static str,
    pub swatches: Vec<(String, u32)>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameCatalogPage {
    pub total: usize,
    pub items: Vec<GameItemDto>,
    /// Cuántas prendas hay por grupo y por pack (con los filtros de texto aplicados).
    pub groups: Vec<(String, usize)>,
    pub packs: Vec<(String, usize)>,
}

/// La ropa del juego (solo lectura), filtrada y de a páginas. La primera vez arma el catálogo.
#[tauri::command]
pub async fn game_catalog(
    group: String,
    pack: String,
    query: String,
    offset: usize,
    limit: usize,
) -> AppResult<GameCatalogPage> {
    blocking(move || {
        let all = crate::game::game_catalog(crate::state::app_dir().as_deref())
            .map_err(crate::error::AppError::Message)?;
        let q = query.trim().to_lowercase();
        let base: Vec<&crate::game::GameItem> = all
            .iter()
            .filter(|i| q.is_empty() || i.title.to_lowercase().contains(&q) || i.name.to_lowercase().contains(&q))
            .collect();
        let group_of = |i: &crate::game::GameItem| s4core::organize::folder_for_body_type(i.body_type);
        let mut groups: std::collections::BTreeMap<String, usize> = Default::default();
        let mut packs: std::collections::BTreeMap<String, usize> = Default::default();
        for i in &base {
            *groups.entry(group_of(i).to_string()).or_default() += 1;
            if group.is_empty() || group_of(i) == group {
                *packs.entry(i.pack.clone()).or_default() += 1;
            }
        }
        let hits: Vec<&&crate::game::GameItem> = base
            .iter()
            .filter(|i| (group.is_empty() || group_of(i) == group) && (pack.is_empty() || i.pack == pack))
            .collect();
        let items = hits
            .iter()
            .skip(offset)
            .take(limit.clamp(1, 200))
            .map(|i| {
                let (ages, gender) = dbpf::age_gender_labels(i.age_gender);
                GameItemDto {
                    title: i.title.clone(),
                    name: i.name.clone(),
                    pack: i.pack.clone(),
                    kind: dbpf::body_type_name(i.body_type),
                    group: group_of(i),
                    ages,
                    gender,
                    swatches: i.swatches.clone(),
                }
            })
            .collect();
        Ok(GameCatalogPage {
            total: hits.len(),
            items,
            groups: groups.into_iter().collect(),
            packs: packs.into_iter().collect(),
        })
    })
    .await
}
