//! Recolores sin su malla: prendas de Mods cuya malla (GEOM) no está ni en su archivo, ni en
//! otro archivo de Mods, ni en el juego. En el juego se ven invisibles o no aparecen. Solo lee.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use dbpf::{IndexEntry, Package, ResourceKey, GEOM_TYPE};
use s4core::ItemKind;
use serde::Serialize;
use tauri::State;

use crate::dto::key_with;
use crate::error::{blocking, lock, AppError, AppResult};
use crate::sim;
use crate::state::AppState;

#[derive(Serialize)]
pub struct NoMesh {
    /// Archivo (posición en la biblioteca) y clave de la parte, como las usa la interfaz.
    pub p: usize,
    pub key: String,
    /// Instancia de la malla que falta (para buscarla por internet o en el creador).
    pub mesh: String,
}

/// Lo que hace falta de cada archivo, copiado para no tener la biblioteca bloqueada.
struct Job {
    p: usize,
    path: PathBuf,
    parts: Vec<ResourceKey>,
}

#[tauri::command]
pub async fn missing_meshes(state: State<'_, AppState>) -> AppResult<Vec<NoMesh>> {
    let (root, files, jobs) = {
        let g = lock(&state.library)?;
        let lib = g.as_ref().ok_or_else(|| AppError::Message("La biblioteca todavía no está cargada.".into()))?;
        let jobs: Vec<Job> = lib
            .packages
            .iter()
            .enumerate()
            .filter_map(|(p, f)| {
                // Una parte por prenda alcanza: los colores de una prenda comparten la malla.
                let parts: Vec<ResourceKey> = f
                    .index
                    .items
                    .iter()
                    .filter(|i| i.kind == ItemKind::Cas)
                    .filter_map(|i| i.swatches.first().map(|s| s.casp))
                    .collect();
                (!parts.is_empty()).then(|| Job { p, path: lib.root.join(&f.rel), parts })
            })
            .collect();
        (lib.root.clone(), sim::mod_files(lib), jobs)
    };
    blocking(move || {
        let game = crate::game::game_index().map_err(AppError::Message)?;
        let mods = sim::mods_assets_in(&root, &files);
        let found = |own: &HashSet<(u32, u64)>, k: &ResourceKey| {
            own.contains(&(k.type_id, k.instance)) || mods.find(k).is_some() || game.has_asset(k)
        };
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        let chunk = jobs.len().div_ceil(threads).max(1);
        let mut out: Vec<NoMesh> = std::thread::scope(|s| {
            let handles: Vec<_> = jobs
                .chunks(chunk)
                .map(|part| {
                    let found = &found;
                    s.spawn(move || {
                        let mut v = Vec::new();
                        for job in part {
                            let Ok(mut pkg) = Package::open(&job.path) else { continue };
                            let entries = by_key(&pkg);
                            let own: HashSet<(u32, u64)> =
                                pkg.entries().iter().filter(|e| e.key.type_id == GEOM_TYPE).map(|e| (e.key.type_id, e.key.instance)).collect();
                            for key in &job.parts {
                                let Some(e) = entries.get(key) else { continue };
                                let Ok(data) = pkg.read(e) else { continue };
                                let Ok(casp) = dbpf::parse_casp(&data) else { continue };
                                let meshes = casp.best_meshes();
                                // Sin malla propia (maquillaje, piel): no es un problema.
                                if meshes.is_empty() {
                                    continue;
                                }
                                // Solo si no está ninguna: con alguna, la prenda igual se ve (aunque le falte
                                // una pieza), y avisar de esas llena la lista de falsas alarmas.
                                if meshes.iter().all(|m| !found(&own, m)) {
                                    v.push(NoMesh { p: job.p, key: key_with(key, b':'), mesh: format!("{:016X}", meshes[0].instance) });
                                }
                            }
                        }
                        v
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        });
        out.sort_by(|a, b| a.p.cmp(&b.p).then(a.key.cmp(&b.key)));
        Ok(out)
    })
    .await
}

/// El índice del archivo por clave. Si una se repite, vale la primera.
fn by_key(pkg: &Package) -> HashMap<ResourceKey, IndexEntry> {
    pkg.entries().iter().rev().map(|e| (e.key, e.clone())).collect()
}

/* ------------------------------ Peso de cada prenda ------------------------------ */

#[derive(Serialize)]
pub struct Weight {
    pub p: usize,
    pub key: String,
    /// Triángulos del nivel de detalle más alto (lo que el juego dibuja de cerca).
    pub tris: u32,
}

/// Caché en disco: `ruta|fecha` → (clave, triángulos) de cada prenda del archivo.
type WeightCache = HashMap<String, Vec<(String, u32)>>;

fn weights_path(root: &std::path::Path) -> Option<PathBuf> {
    Some(crate::state::app_dir()?.join(format!("pesos-{}.json", crate::state::folder_tag(root))))
}

/// Triángulos de cada prenda de Mods. La primera vez lee las mallas (puede tardar unos minutos
/// en un disco mecánico); después sale de la caché y solo se leen los archivos que cambiaron.
#[tauri::command]
pub async fn mesh_weights(state: State<'_, AppState>) -> AppResult<Vec<Weight>> {
    let (root, jobs) = {
        let g = lock(&state.library)?;
        let lib = g.as_ref().ok_or_else(|| AppError::Message("La biblioteca todavía no está cargada.".into()))?;
        let jobs: Vec<(Job, String)> = lib
            .packages
            .iter()
            .enumerate()
            .filter_map(|(p, f)| {
                let parts: Vec<ResourceKey> = f.index.items.iter().filter(|i| i.kind == ItemKind::Cas).filter_map(|i| i.swatches.first().map(|s| s.casp)).collect();
                (!parts.is_empty()).then(|| (Job { p, path: lib.root.join(&f.rel), parts }, format!("{}|{}", f.rel, f.index.modified)))
            })
            .collect();
        (lib.root.clone(), jobs)
    };
    blocking(move || {
        let path = weights_path(&root);
        let mut cache: WeightCache = path.as_ref().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let todo: Vec<&(Job, String)> = jobs.iter().filter(|(_, tag)| !cache.contains_key(tag)).collect();
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        let chunk = todo.len().div_ceil(threads).max(1);
        let fresh: Vec<(String, Vec<(String, u32)>)> = std::thread::scope(|s| {
            let handles: Vec<_> = todo
                .chunks(chunk)
                .map(|part| {
                    s.spawn(move || {
                        let mut v = Vec::new();
                        for (job, tag) in part {
                            let mut list = Vec::new();
                            if let Ok(mut pkg) = Package::open(&job.path) {
                                let entries = by_key(&pkg);
                                let meshes: HashMap<u64, IndexEntry> =
                                    pkg.entries().iter().rev().filter(|e| e.key.type_id == GEOM_TYPE).map(|e| (e.key.instance, e.clone())).collect();
                                for key in &job.parts {
                                    let tris = (|| {
                                        let casp = dbpf::parse_casp(&pkg.read(entries.get(key)?).ok()?).ok()?;
                                        let mut t = 0u32;
                                        for m in casp.best_meshes() {
                                            // Solo las mallas del propio archivo: las de otro creador o del
                                            // juego ya cuentan en su archivo (o no son de este CC).
                                            let Some(g) = meshes.get(&m.instance).filter(|_| m.type_id == GEOM_TYPE) else { continue };
                                            if let Some(n) = pkg.read(g).ok().and_then(|d| dbpf::geom_triangles(&d).ok()) {
                                                t += n as u32;
                                            }
                                        }
                                        Some(t)
                                    })();
                                    if let Some(t) = tris.filter(|&t| t > 0) {
                                        list.push((key_with(key, b':'), t));
                                    }
                                }
                            }
                            v.push((tag.clone(), list));
                        }
                        v
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        });
        let changed = !fresh.is_empty();
        cache.extend(fresh);
        // Quitar lo de archivos que ya no están o cambiaron.
        let live: HashSet<&str> = jobs.iter().map(|(_, t)| t.as_str()).collect();
        cache.retain(|k, _| live.contains(k.as_str()));
        if changed {
            if let (Some(p), Ok(b)) = (&path, serde_json::to_vec(&cache)) {
                if let Some(dir) = p.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(p, b);
            }
        }
        let mut out = Vec::new();
        for (job, tag) in &jobs {
            for (key, tris) in cache.get(tag).into_iter().flatten() {
                out.push(Weight { p: job.p, key: key.clone(), tris: *tris });
            }
        }
        Ok(out)
    })
    .await
}
