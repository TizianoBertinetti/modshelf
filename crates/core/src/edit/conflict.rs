//! Resolución de conflictos: sacar claves repetidas de varios `.package`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use dbpf::{copy_filtered, Package, ResourceKey};

use crate::index::index_with_resources;

use super::{move_file, new_backup_dir, rel_in, tmp_path, EditResult, MergeInput};

/// Resultado de sacar claves repetidas de varios archivos.
#[derive(Debug, Clone)]
pub struct DropOutcome {
    /// Archivos reescritos o sacados de Mods: (ruta relativa, copia del original).
    pub moved: Vec<(String, PathBuf)>,
    pub removed_resources: usize,
    pub removed_items: usize,
    /// Archivos que quedaron vacíos y salieron de Mods.
    pub emptied: Vec<String>,
}

struct PreparedDrop {
    input: MergeInput,
    tmp: PathBuf,
    remaining: usize,
}

fn cleanup_prepared(prepared: &[PreparedDrop]) {
    for p in prepared {
        let _ = std::fs::remove_file(&p.tmp);
    }
}

/// Qué recursos salen de un archivo al sacarle `keys`: esas claves, y además los recursos
/// de los ítems definidos por esas claves que ningún otro ítem del archivo usa.
fn plan_drop(path: &Path, keys: &HashSet<ResourceKey>) -> EditResult<(HashSet<ResourceKey>, usize)> {
    let (index, lists) = index_with_resources(path)?;
    let (mut gone, mut kept) = (HashSet::new(), HashSet::new());
    let mut items = 0;
    for (item, res) in index.items.iter().zip(&lists) {
        // Si solo algunos colores están repetidos, el ítem se queda con los que no están en ningún otro lado
        if !item.swatches.is_empty() && item.swatches.iter().all(|s| keys.contains(&s.casp)) {
            items += 1;
            gone.extend(res.iter().copied());
        } else {
            kept.extend(res.iter().copied());
        }
    }
    gone.retain(|k| !kept.contains(k));
    // Las claves repetidas salen aunque otro ítem de este archivo las use: el juego las
    // sigue encontrando en el archivo que se conserva.
    let pkg = Package::open(path)?;
    gone.extend(pkg.entries().iter().map(|e| e.key).filter(|k| keys.contains(k)));
    Ok((gone, items))
}

/// Saca de cada archivo sus claves. Todos los cambios se preparan antes de mover nada;
/// si uno falla, no se toca ningún archivo.
pub fn drop_keys(files: &[(MergeInput, HashSet<ResourceKey>)], backup_root: &Path) -> EditResult<DropOutcome> {
    let (prepared, removed_resources, removed_items) = prepare_drop_files(files)?;
    let (moved, emptied) = commit_drop_files(&prepared, backup_root)?;
    Ok(DropOutcome { moved, removed_resources, removed_items, emptied })
}

fn prepare_drop_files(
    files: &[(MergeInput, HashSet<ResourceKey>)],
) -> EditResult<(Vec<PreparedDrop>, usize, usize)> {
    let mut prepared: Vec<PreparedDrop> = Vec::new();
    let (mut removed_resources, mut removed_items) = (0, 0);
    for (input, keys) in files {
        let step = (|| -> EditResult<PreparedDrop> {
            let (gone, items) = plan_drop(&input.path, keys)?;
            removed_resources += gone.len();
            removed_items += items;
            let tmp = tmp_path(&input.path);
            let mut pkg = Package::open(&input.path)?;
            let remaining = copy_filtered(&mut pkg, |e| !gone.contains(&e.key), &tmp).inspect_err(|_| {
                let _ = std::fs::remove_file(&tmp); // quedó a medio escribir
            })?;
            Ok(PreparedDrop { input: input.clone(), tmp, remaining })
        })();
        match step {
            Ok(p) => prepared.push(p),
            Err(e) => {
                cleanup_prepared(&prepared);
                return Err(e);
            }
        }
    }
    Ok((prepared, removed_resources, removed_items))
}

/// Los archivos cambiados, cada uno con su copia, y los que quedaron vacíos.
type CommittedDrops = (Vec<(String, PathBuf)>, Vec<String>);

fn commit_drop_files(
    prepared: &[PreparedDrop],
    backup_root: &Path,
) -> EditResult<CommittedDrops> {
    let dir = new_backup_dir(backup_root);
    let mut moved: Vec<(String, PathBuf)> = Vec::new();
    let mut emptied = Vec::new();
    let rollback = |moved: &[(String, PathBuf)]| {
        for (rel, b) in moved {
            if let Some(p) = prepared.iter().find(|p| &p.input.rel == rel) {
                let _ = std::fs::remove_file(&p.input.path);
                let _ = move_file(b, &p.input.path);
            }
        }
        cleanup_prepared(prepared);
    };
    for p in prepared {
        let b = rel_in(&dir, &p.input.rel);
        if let Err(e) = move_file(&p.input.path, &b) {
            rollback(&moved);
            return Err(e.into());
        }
        moved.push((p.input.rel.clone(), b));
        let placed = if p.remaining == 0 {
            emptied.push(p.input.rel.clone());
            std::fs::remove_file(&p.tmp)
        } else {
            std::fs::rename(&p.tmp, &p.input.path)
        };
        if let Err(e) = placed {
            rollback(&moved);
            return Err(e.into());
        }
    }
    Ok((moved, emptied))
}
