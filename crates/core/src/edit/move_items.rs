//! Mover ítems entre archivos `.package` o extraerlos a uno nuevo.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use dbpf::{copy_filtered, Package, ResourceKey};

use super::{move_file, new_backup_dir, rel_in, select_items, tmp_path, EditError, EditResult, MergeInput, Selection};

#[derive(Debug, Clone)]
pub struct MoveOutcome {
    pub items: usize,
    /// Recursos que entraron al destino.
    pub added: usize,
    /// Recursos que el destino ya tenía (se dejó su copia).
    pub already_there: usize,
    /// Si el origen quedó vacío y salió de Mods.
    pub source_emptied: bool,
    pub moved: Vec<(String, PathBuf)>,
    pub created: Vec<String>,
}

struct MovePaths<'a> {
    src: &'a MergeInput,
    dest: &'a MergeInput,
    src_tmp: &'a Path,
    dest_tmp: &'a Path,
    dest_exists: bool,
}

impl MovePaths<'_> {
    fn cleanup(&self) {
        let _ = std::fs::remove_file(self.src_tmp);
        let _ = std::fs::remove_file(self.dest_tmp);
    }
}

/// Mueve ítems de `src` a `dest`. Si `dest_exists`, se reescribe con los recursos nuevos al
/// final (si ya tenía una clave, se queda la suya); si no, se crea con solo esos ítems
/// (eso es "extraer"). Del origen salen los recursos que ningún ítem que queda usa.
pub fn move_items(
    src: &MergeInput,
    roots: &[ResourceKey],
    dest: &MergeInput,
    dest_exists: bool,
    backup_root: &Path,
) -> EditResult<MoveOutcome> {
    let other = |msg: &str| EditError::Io(std::io::Error::other(msg.to_string()));
    if src.path == dest.path {
        return Err(other("el origen y el destino son el mismo archivo"));
    }
    if !dest_exists && dest.path.exists() {
        return Err(other("ya existe un archivo con ese nombre en la carpeta"));
    }
    let sel = select_items(&src.path, roots)?;

    let (src_tmp, dest_tmp) = (tmp_path(&src.path), tmp_path(&dest.path));
    let paths = MovePaths { src, dest, src_tmp: &src_tmp, dest_tmp: &dest_tmp, dest_exists };
    let (added, already_there, remaining) = match write_move_packages(&paths, &sel) {
        Ok(x) => x,
        Err(e) => {
            paths.cleanup();
            return Err(e);
        }
    };

    let moved = commit_move(&paths, remaining, backup_root)?;
    Ok(MoveOutcome {
        items: sel.items,
        added,
        already_there,
        source_emptied: remaining == 0,
        moved,
        created: if dest_exists { Vec::new() } else { vec![dest.rel.clone()] },
    })
}

fn write_move_packages(paths: &MovePaths, sel: &Selection) -> EditResult<(usize, usize, usize)> {
    if let Some(dir) = paths.dest.path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut w = dbpf::StreamWriter::create(paths.dest_tmp)?;
    let mut have = HashSet::new();
    if paths.dest_exists {
        let mut d = Package::open(&paths.dest.path)?;
        let entries = d.entries().to_vec();
        for e in entries.iter().filter(|e| e.compression != dbpf::Compression::Deleted) {
            if have.insert(e.key) {
                w.copy_from(&mut d, e)?;
            }
        }
    }
    let mut s = Package::open(&paths.src.path)?;
    let entries = s.entries().to_vec();
    let (mut added, mut already) = (0, 0);
    for e in entries.iter().filter(|e| e.compression != dbpf::Compression::Deleted && sel.all.contains(&e.key)) {
        if have.insert(e.key) {
            w.copy_from(&mut s, e)?;
            added += 1;
        } else {
            already += 1;
        }
    }
    w.finish()?;
    let remaining = copy_filtered(&mut s, |e| !sel.gone.contains(&e.key), paths.src_tmp)?;
    Ok((added, already, remaining))
}

fn commit_move(paths: &MovePaths, remaining: usize, backup_root: &Path) -> EditResult<Vec<(String, PathBuf)>> {
    let dir = new_backup_dir(backup_root);
    let mut moved: Vec<(String, PathBuf)> = Vec::new();
    let mut targets = vec![paths.src];
    if paths.dest_exists {
        targets.push(paths.dest);
    }
    let rollback = |moved: &[(String, PathBuf)]| {
        for (rel, b) in moved {
            if let Some(t) = [paths.src, paths.dest].into_iter().find(|t| &t.rel == rel) {
                let _ = std::fs::remove_file(&t.path);
                let _ = move_file(b, &t.path);
            }
        }
        if !paths.dest_exists {
            let _ = std::fs::remove_file(&paths.dest.path);
        }
        paths.cleanup();
    };
    for t in &targets {
        let b = rel_in(&dir, &t.rel);
        if let Err(e) = move_file(&t.path, &b) {
            rollback(&moved);
            return Err(e.into());
        }
        moved.push((t.rel.clone(), b));
    }
    let place = (|| -> std::io::Result<()> {
        std::fs::rename(paths.dest_tmp, &paths.dest.path)?;
        if remaining == 0 {
            std::fs::remove_file(paths.src_tmp)
        } else {
            std::fs::rename(paths.src_tmp, &paths.src.path)
        }
    })();
    if let Err(e) = place {
        rollback(&moved);
        return Err(e.into());
    }
    Ok(moved)
}
