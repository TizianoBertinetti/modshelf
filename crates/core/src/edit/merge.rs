//! Combinar varios `.package` en uno, resolviendo claves repetidas.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use dbpf::{Package, ResourceKey};

use super::{move_file, new_backup_dir, rel_in, tmp_path, EditError, EditResult};

/// Claves que están en más de un archivo de los que se van a combinar, agrupadas por
/// el conjunto de archivos que las tienen (índices en la lista de entrada).
#[derive(Debug, Clone, PartialEq)]
pub struct DupGroup {
    pub files: Vec<usize>,
    pub keys: Vec<ResourceKey>,
}

/// Archivo que participa en una combinación.
#[derive(Debug, Clone)]
pub struct MergeInput {
    pub path: PathBuf,
    /// Relativa a Mods.
    pub rel: String,
}

#[derive(Debug, Clone)]
pub struct MergeOutcome {
    pub resources: usize,
    pub size: u64,
    /// Copias de recursos repetidos que no entraron.
    pub dropped_duplicates: usize,
    /// Archivos que salieron de Mods: (ruta relativa, copia de seguridad).
    pub moved: Vec<(String, PathBuf)>,
    /// Archivo nuevo creado (ruta relativa), si el destino no existía.
    pub created: Vec<String>,
}

/// Lee solo los índices y devuelve las claves repetidas entre archivos.
pub fn plan_merge(inputs: &[PathBuf]) -> EditResult<Vec<DupGroup>> {
    let mut owners: HashMap<ResourceKey, Vec<usize>> = HashMap::new();
    for (i, path) in inputs.iter().enumerate() {
        let pkg = Package::open(path)?;
        for e in pkg.entries().iter().filter(|e| e.compression != dbpf::Compression::Deleted) {
            let v = owners.entry(e.key).or_default();
            if v.last() != Some(&i) {
                v.push(i);
            }
        }
    }
    let mut groups: BTreeMap<Vec<usize>, Vec<ResourceKey>> = BTreeMap::new();
    for (k, files) in owners {
        if files.len() > 1 {
            groups.entry(files).or_default().push(k);
        }
    }
    Ok(groups
        .into_iter()
        .map(|(files, mut keys)| {
            keys.sort();
            DupGroup { files, keys }
        })
        .collect())
}

/// Combina `inputs` en `target`. Si `target_exists`, `inputs[0]` es el destino y se reescribe;
/// si no, se crea. Cuando una clave está en varios archivos, gana el elegido en `winners`
/// para ese grupo de archivos (como lo devolvió [`plan_merge`]) o, si no se eligió, el primero.
/// Todos los archivos de entrada salen de Mods a la carpeta de copias.
pub fn merge(
    inputs: &[MergeInput],
    target: &MergeInput,
    target_exists: bool,
    winners: &[(Vec<usize>, usize)],
    backup_root: &Path,
) -> EditResult<MergeOutcome> {
    validate_merge_inputs(inputs, target, target_exists)?;
    let (owner, dropped) = resolve_merge_owners(inputs, winners)?;

    if let Some(dir) = target.path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = tmp_path(&target.path);
    let resources = match write_merged_package(inputs, &owner, &tmp) {
        Ok(n) => n,
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    };

    let moved = commit_merge(inputs, target, &tmp, backup_root)?;
    let size = std::fs::metadata(&target.path)?.len();
    Ok(MergeOutcome {
        resources,
        size,
        dropped_duplicates: dropped,
        moved,
        created: if target_exists { Vec::new() } else { vec![target.rel.clone()] },
    })
}

fn merge_err(msg: &str) -> EditError {
    EditError::Io(std::io::Error::other(msg.to_string()))
}

fn validate_merge_inputs(inputs: &[MergeInput], target: &MergeInput, target_exists: bool) -> EditResult<()> {
    if inputs.len() < 2 {
        return Err(merge_err("hacen falta al menos dos archivos para combinar"));
    }
    let unique: HashSet<&Path> = inputs.iter().map(|i| i.path.as_path()).collect();
    if unique.len() != inputs.len() {
        return Err(merge_err("un archivo aparece dos veces"));
    }
    if target_exists && inputs[0].path != target.path {
        return Err(merge_err("el destino tiene que ser el primer archivo"));
    }
    if !target_exists && target.path.exists() {
        return Err(merge_err("ya existe un archivo con ese nombre en la carpeta"));
    }
    Ok(())
}

fn resolve_merge_owners(
    inputs: &[MergeInput],
    winners: &[(Vec<usize>, usize)],
) -> EditResult<(HashMap<ResourceKey, usize>, usize)> {
    let groups = plan_merge(&inputs.iter().map(|i| i.path.clone()).collect::<Vec<_>>())?;
    let mut owner: HashMap<ResourceKey, usize> = HashMap::new();
    let mut dropped = 0;
    for g in &groups {
        let w = winners.iter().find(|(files, _)| files == &g.files).map_or(g.files[0], |(_, w)| *w);
        if !g.files.contains(&w) {
            return Err(merge_err("la versión elegida no está entre los archivos del grupo"));
        }
        for k in &g.keys {
            owner.insert(*k, w);
        }
        dropped += g.keys.len() * (g.files.len() - 1);
    }
    Ok((owner, dropped))
}

fn write_merged_package(
    inputs: &[MergeInput],
    owner: &HashMap<ResourceKey, usize>,
    tmp: &Path,
) -> EditResult<usize> {
    let mut w = dbpf::StreamWriter::create(tmp)?;
    let mut seen = HashSet::new();
    for (i, input) in inputs.iter().enumerate() {
        let mut pkg = Package::open(&input.path)?;
        let entries = pkg.entries().to_vec();
        for e in entries.iter().filter(|e| e.compression != dbpf::Compression::Deleted) {
            if owner.get(&e.key).is_some_and(|&o| o != i) || !seen.insert(e.key) {
                continue;
            }
            w.copy_from(&mut pkg, e)?;
        }
    }
    Ok(w.finish()?)
}

fn commit_merge(
    inputs: &[MergeInput],
    target: &MergeInput,
    tmp: &Path,
    backup_root: &Path,
) -> EditResult<Vec<(String, PathBuf)>> {
    // Los originales salen de Mods. Si algo falla, todo vuelve a su lugar.
    let dir = new_backup_dir(backup_root);
    let mut moved: Vec<(String, PathBuf)> = Vec::new();
    let rollback = |moved: &[(String, PathBuf)]| {
        for (rel, b) in moved {
            if let Some(inp) = inputs.iter().find(|i| &i.rel == rel) {
                let _ = move_file(b, &inp.path);
            }
        }
        let _ = std::fs::remove_file(tmp);
    };
    for inp in inputs {
        let b = rel_in(&dir, &inp.rel);
        if let Err(e) = move_file(&inp.path, &b) {
            rollback(&moved);
            return Err(e.into());
        }
        moved.push((inp.rel.clone(), b));
    }
    if let Err(e) = std::fs::rename(tmp, &target.path) {
        rollback(&moved);
        return Err(e.into());
    }
    Ok(moved)
}
