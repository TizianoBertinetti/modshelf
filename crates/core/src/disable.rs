//! Desactivar mods sin borrarlos: el archivo sale de `Mods` a una carpeta hermana
//! (`Modshelf_Desactivados`), con la misma ruta relativa, así el juego no lo carga.
//! Activarlo lo devuelve a su lugar. Nada se pisa: si el destino existe, falla antes de mover.
//!
//! También: duplicados exactos (mismo contenido byte a byte) para el arreglo en lote.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::Library;

fn rel_in(root: &Path, rel: &str) -> PathBuf {
    rel.split('\\').fold(root.to_path_buf(), |p, s| p.join(s))
}

fn is_mod_file(rel: &str) -> bool {
    let l = rel.to_ascii_lowercase();
    l.ends_with(".package") || l.ends_with(".ts4script")
}

/// Mueve cada `rel` de `from_root` a `to_root`. Todo o nada: si uno falla, vuelve atrás.
fn transfer(from_root: &Path, to_root: &Path, rels: &[String]) -> std::io::Result<()> {
    for r in rels {
        if !is_mod_file(r) {
            return Err(std::io::Error::other(format!("no es un mod: {r}")));
        }
        if !rel_in(from_root, r).is_file() {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("no existe {r}")));
        }
        if rel_in(to_root, r).exists() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("ya existe {r} en el destino")));
        }
    }
    let mut done: Vec<&String> = Vec::new();
    for r in rels {
        let (src, dst) = (rel_in(from_root, r), rel_in(to_root, r));
        let res = dst.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::rename(&src, &dst));
        if let Err(e) = res {
            for d in done.iter().rev() {
                let _ = std::fs::rename(rel_in(to_root, d), rel_in(from_root, d));
            }
            return Err(e);
        }
        done.push(r);
    }
    remove_empty_parents(from_root, rels);
    Ok(())
}

fn remove_empty_parents(root: &Path, rels: &[String]) {
    for r in rels {
        let mut cur = rel_in(root, r).parent().map(Path::to_path_buf);
        while let Some(c) = cur {
            if c == root || !c.starts_with(root) || std::fs::remove_dir(&c).is_err() {
                break;
            }
            cur = c.parent().map(Path::to_path_buf);
        }
    }
}

/// Saca los archivos de `mods` y los guarda en `off_root`.
pub fn disable(mods: &Path, off_root: &Path, rels: &[String]) -> std::io::Result<()> {
    transfer(mods, off_root, rels)
}

/// Devuelve los archivos de `off_root` a `mods`.
pub fn enable(mods: &Path, off_root: &Path, rels: &[String]) -> std::io::Result<()> {
    transfer(off_root, mods, rels)
}

/// Los que todavía se pueden pasar de `from` a `to`: están donde se los dejó y nadie ocupó su lugar.
pub fn movable(from: &Path, to: &Path, rels: Vec<String>) -> Vec<String> {
    rels.into_iter().filter(|r| rel_in(from, r).is_file() && !rel_in(to, r).exists()).collect()
}

/// Los mods desactivados: `(ruta relativa, tamaño)`, ordenados.
pub fn list_disabled(off_root: &Path) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut stack = vec![off_root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let p = e.path();
            if ft.is_dir() {
                stack.push(p);
            } else if let Ok(rel) = p.strip_prefix(off_root) {
                let rel = rel.to_string_lossy().replace('/', "\\");
                if is_mod_file(&rel) {
                    out.push((rel, e.metadata().map_or(0, |m| m.len())));
                }
            }
        }
    }
    out.sort();
    out
}

/// Si dos archivos del mismo tamaño son iguales byte a byte. Corta en la primera diferencia.
fn same_content(a: &Path, b: &Path) -> std::io::Result<bool> {
    let (mut a, mut b) = (std::fs::File::open(a)?, std::fs::File::open(b)?);
    // Bloques grandes: en un disco mecánico, alternar entre los dos archivos cuesta caro.
    let (mut x, mut y) = (Vec::new(), Vec::new());
    loop {
        x.clear();
        y.clear();
        (&mut a).take(BLOCK).read_to_end(&mut x)?;
        (&mut b).take(BLOCK).read_to_end(&mut y)?;
        if x != y {
            return Ok(false);
        }
        if x.is_empty() {
            return Ok(true);
        }
    }
}

const BLOCK: u64 = 4 << 20;
/// Lo que se lee primero de cada archivo: el encabezado y parte del contenido.
const START: u64 = 64 << 10;

/// Grupos de `.package` con el mismo contenido. En cada grupo el primero es el que se queda
/// (el de ruta más corta; a igual largo, el primero en orden), el resto son copias de más.
pub fn exact_duplicates(lib: &Library) -> Vec<Vec<String>> {
    let start = |rel: &str| -> std::io::Result<Vec<u8>> {
        let mut first = Vec::new();
        std::fs::File::open(rel_in(&lib.root, rel))?.take(START).read_to_end(&mut first)?;
        Ok(first)
    };
    let mut by_size: HashMap<u64, Vec<&str>> = HashMap::new();
    for p in &lib.packages {
        if p.index.size > 0 {
            by_size.entry(p.index.size).or_default().push(&p.rel);
        }
    }
    // Mismo tamaño y distinto contenido se separa con un pedacito de cada uno; el que no se puede leer no es copia de nadie
    let mut alike = Vec::new();
    for rels in by_size.into_values().filter(|v| v.len() > 1) {
        let mut by_start: HashMap<Vec<u8>, Vec<&str>> = HashMap::new();
        for r in rels {
            if let Ok(first) = start(r) {
                by_start.entry(first).or_default().push(r);
            }
        }
        alike.extend(by_start.into_values().filter(|v| v.len() > 1));
    }
    let mut groups = Vec::new();
    for rels in alike {
        let mut same: Vec<Vec<String>> = Vec::new();
        for r in rels {
            let path = rel_in(&lib.root, r);
            // Si uno no se puede leer, no se lo da por copia de nadie.
            let equal = |g: &Vec<String>| same_content(&rel_in(&lib.root, &g[0]), &path).unwrap_or(false);
            match same.iter_mut().find(|g| equal(g)) {
                Some(g) => g.push(r.to_string()),
                None => same.push(vec![r.to_string()]),
            }
        }
        for mut g in same.into_iter().filter(|v| v.len() > 1) {
            g.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
            groups.push(g);
        }
    }
    groups.sort();
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PackageFile, PackageIndex};

    #[test]
    fn disable_enable_round_trip_and_list() {
        let base = std::env::temp_dir().join("modshelf-disable-test");
        let _ = std::fs::remove_dir_all(&base);
        let (mods, off) = (base.join("Mods"), base.join("Modshelf_Desactivados"));
        std::fs::create_dir_all(mods.join("Pelo")).unwrap();
        std::fs::write(mods.join("Pelo").join("a.package"), b"A").unwrap();
        let rels = vec!["Pelo\\a.package".to_string()];
        disable(&mods, &off, &rels).unwrap();
        assert!(!mods.join("Pelo").exists());
        assert_eq!(list_disabled(&off), vec![("Pelo\\a.package".to_string(), 1)]);
        assert!(disable(&mods, &off, &rels).is_err(), "ya no está en Mods");
        enable(&mods, &off, &rels).unwrap();
        assert_eq!(std::fs::read(mods.join("Pelo").join("a.package")).unwrap(), b"A");
        assert!(list_disabled(&off).is_empty());
        assert!(disable(&mods, &off, &["x.txt".to_string()]).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn movable_skips_what_the_user_already_moved() {
        let base = std::env::temp_dir().join("modshelf-movable-test");
        let _ = std::fs::remove_dir_all(&base);
        let (mods, off) = (base.join("Mods"), base.join("Off"));
        for d in [&mods, &off] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(off.join("queda.package"), b"1").unwrap();
        std::fs::write(off.join("repetido.package"), b"1").unwrap();
        std::fs::write(mods.join("repetido.package"), b"2").unwrap();
        let all = ["queda", "repetido", "borrado"].map(|n| format!("{n}.package")).to_vec();
        let ok = movable(&off, &mods, all);
        assert_eq!(ok, vec!["queda.package".to_string()]);
        enable(&mods, &off, &ok).unwrap();
        assert_eq!(std::fs::read(mods.join("repetido.package")).unwrap(), b"2");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn finds_exact_duplicates_only() {
        let base = std::env::temp_dir().join("modshelf-dupes-test");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("Copia")).unwrap();
        std::fs::write(base.join("a.package"), b"MISMO").unwrap();
        std::fs::write(base.join("Copia").join("a.package"), b"MISMO").unwrap();
        std::fs::write(base.join("b.package"), b"OTRO!").unwrap();
        let pkg = |rel: &str| PackageFile { rel: rel.into(), index: PackageIndex { size: 5, ..Default::default() } };
        let lib = Library { root: base.clone(), packages: vec![pkg("a.package"), pkg("b.package"), pkg("Copia\\a.package")], ..Default::default() };
        assert_eq!(exact_duplicates(&lib), vec![vec!["a.package".to_string(), "Copia\\a.package".to_string()]]);

        // Grandes, con el mismo principio: la diferencia está al final
        let mut big = vec![7u8; START as usize + 500];
        for (name, last) in [("x1.package", 1), ("x2.package", 2), ("x3.package", 1), ("x4.package", 2)] {
            *big.last_mut().unwrap() = last;
            std::fs::write(base.join(name), &big).unwrap();
        }
        let lib = Library { root: base.clone(), packages: ["x1", "x2", "x3", "x4", "borrado"].map(|n| pkg(&format!("{n}.package"))).to_vec(), ..Default::default() };
        assert_eq!(exact_duplicates(&lib), [["x1.package", "x3.package"], ["x2.package", "x4.package"]].map(|g| g.map(String::from).to_vec()));
        let _ = std::fs::remove_dir_all(&base);
    }
}
