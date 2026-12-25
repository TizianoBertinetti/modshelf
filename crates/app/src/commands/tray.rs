//! Comandos de Tray (familias, solares y habitaciones) y visor de atuendos CAS.

use std::time::Instant;

use serde::Serialize;
use tauri::State;

use crate::error::{blocking, lock, AppResult};
use crate::sim;
use crate::state::{sims_dir, AppState};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayEntryDto {
    pub id: String,
    pub kind: &'static str,
    pub name: String,
    pub description: String,
    pub creator: String,
    pub sims: Vec<String>,
    pub image: Option<String>,
    pub sim_images: Vec<Option<String>>,
    pub size: u64,
    pub modified: u64,
    pub error: Option<String>,
    /// CC de Mods que usa: (archivo relativo a Mods, clave del ítem).
    pub items: Vec<(String, String)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayDto {
    pub path: String,
    pub exists: bool,
    pub entries: Vec<TrayEntryDto>,
    pub ms: u128,
}

/// Familias, terrenos y habitaciones de la carpeta Tray, con el CC de Mods que usa cada una.
#[tauri::command]
pub async fn load_tray(state: State<'_, AppState>) -> AppResult<TrayDto> {
    let dir = sims_dir(&state)?.join("Tray");
    let lib = lock(&state.library)?
        .clone()
        .ok_or("Todavía no se escaneó Mods")?;
    blocking(move || {
        use s4core::tray;
        let start = Instant::now();
        let exists = dir.is_dir();
        let entries = if exists {
            tray::list_tray(&dir)
        } else {
            Vec::new()
        };
        let instances = tray::item_instances(&lib);
        let finder = tray::RefFinder::new(&instances);
        let refs = s4core::in_parallel(&entries, |e| finder.in_entry(&dir, e));
        let entries = entries
            .into_iter()
            .zip(refs)
            .map(|(e, refs)| {
                let used = tray::items_used(&refs, &instances);
                TrayEntryDto {
                    id: format!("{:016x}", e.id),
                    kind: match e.kind {
                        tray::TrayKind::Household => "household",
                        tray::TrayKind::Lot => "lot",
                        tray::TrayKind::Room => "room",
                        tray::TrayKind::Other(_) => "other",
                    },
                    items: used
                        .into_iter()
                        .filter_map(|(p, i)| {
                            let f = &lib.packages[p];
                            Some((f.rel.clone(), f.index.items[i].root_key()?.to_string()))
                        })
                        .collect(),
                    name: e.name,
                    description: e.description,
                    creator: e.creator,
                    sims: e.sims,
                    image: e.image,
                    sim_images: e.sim_images,
                    size: e.size,
                    modified: e.modified,
                    error: e.error,
                }
            })
            .collect();
        Ok(TrayDto {
            path: dir.display().to_string(),
            exists,
            entries,
            ms: start.elapsed().as_millis(),
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimPartDto {
    pub body_type: u32,
    /// "mods" (está en tu carpeta Mods), "game" (es del juego) o "missing".
    pub source: &'static str,
    pub instance: String,
    /// Para las de Mods: archivo en la biblioteca y clave del CASP.
    pub p: Option<usize>,
    pub key: Option<String>,
    pub name: String,
    /// Piel: cabeza y partes desnudas (se muestran con color parejo).
    pub skin: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimOutfitDto {
    pub name: String,
    pub age: u32,
    pub gender: u32,
    /// Instancia del tono de piel.
    pub skin_tone: String,
    /// Esqueleto para la pose: "au", "cu" o "pu" (sin pose para bebés).
    pub rig: Option<&'static str>,
    /// Forma guardada para las mallas (`/pose/<rig>/<shape>/...`) y cuántos sliders se aplican.
    pub shape: String,
    pub modifiers: usize,
    pub shaped: usize,
    /// Categorías de los atuendos, en orden.
    pub outfits: Vec<u32>,
    pub outfit: usize,
    pub parts: Vec<SimPartDto>,
}

/// Prefijo de los mapas de cuerpo del juego según edad y género.
fn body_prefix(age: u32, gender: u32) -> Option<&'static str> {
    match age {
        1 | 2 | 0x80 => None,
        4 => Some("cu"),
        _ if gender & 0x1000 != 0 => Some("ym"),
        _ => Some("yf"),
    }
}

/// Edad del Sim (banderas de CAS) → esqueleto del juego.
fn rig_prefix(age: u32) -> Option<&'static str> {
    match age {
        1 => None,
        0x80 => Some("iu"),
        2 => Some("pu"),
        4 => Some("cu"),
        _ => Some("au"),
    }
}

/// Partes del atuendo `outfit` (por defecto, el primero diario) de un Sim de una familia de Tray.
#[tauri::command]
pub async fn sim_outfit(
    state: State<'_, AppState>,
    id: String,
    sim: usize,
    outfit: Option<usize>,
) -> AppResult<SimOutfitDto> {
    let dir = sims_dir(&state)?.join("Tray");
    let lib = lock(&state.library)?
        .clone()
        .ok_or("Todavía no se escaneó Mods")?;
    blocking(move || {
        let sims = sim::household(&dir, &id)?;
        let s = sims.get(sim).ok_or("No existe ese Sim.")?;
        let mut resolver = sim::Resolver::new(lib);
        let (body_shape, shaped) = resolver.sim_shape(s, body_prefix(s.age, s.gender));
        let (lib, instances) = resolver.into_parts();
        let shape = format!("{}-{sim}", id.to_ascii_lowercase());
        crate::pose::remember_shape(shape.clone(), body_shape);
        if s.outfits.is_empty() {
            return Err("Este Sim no tiene atuendos guardados.".into());
        }
        let oi = outfit
            .filter(|&o| o < s.outfits.len())
            .unwrap_or_else(|| {
                s.outfits
                    .iter()
                    .position(|o| o.category == 0)
                    .unwrap_or(0)
            });
        let game = crate::game::game_index().ok();
        let parts = s.outfits[oi]
            .parts
            .iter()
            .map(|&(bt, inst)| {
                let mods = instances.get(&inst).and_then(|v| v.first()).and_then(|&(p, i)| {
                    let it = &lib.packages[p].index.items[i];
                    let sw = it.swatches.iter().find(|s| s.casp.instance == inst)?;
                    Some((p, sw.casp, it.title.clone()))
                });
                let (source, p, key, name) = match mods {
                    Some((p, k, name)) => (
                        "mods",
                        Some(p),
                        Some(format!(
                            "{:08X}/{:08X}/{:016X}",
                            k.type_id, k.group, k.instance
                        )),
                        name,
                    ),
                    None => match &game {
                        Some(g) if g.has_part(inst) => {
                            let name = crate::game::game_part(inst)
                                .map(|(c, _, _)| c.name)
                                .unwrap_or_default();
                            ("game", None, None, name)
                        }
                        _ => ("missing", None, None, String::new()),
                    },
                };
                let skin = bt == 3 || name.to_ascii_lowercase().contains("nude");
                SimPartDto {
                    body_type: bt,
                    source,
                    instance: format!("{inst:016X}"),
                    p,
                    key,
                    name,
                    skin,
                }
            })
            .collect();
        Ok(SimOutfitDto {
            name: s.name.clone(),
            age: s.age,
            gender: s.gender,
            skin_tone: format!("{:016X}", s.skin_tone),
            rig: rig_prefix(s.age),
            shape,
            modifiers: s.modifiers.len(),
            shaped,
            outfits: s.outfits.iter().map(|o| o.category).collect(),
            outfit: oi,
            parts,
        })
    })
    .await
}
