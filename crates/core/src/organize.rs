//! Orden sugerido para la carpeta `Mods`: una carpeta por tipo (Ropa, Pelo, Construir y
//! comprar…) y, si se pide, una subcarpeta por creador.
//!
//! Solo cambia de lugar archivos `.package` dentro de `Mods`: el contenido no se toca y nada
//! se pisa (si el destino existe se usa otro nombre). Cada movimiento se puede deshacer con
//! [`undo`]. Los scripts y los `.package` que viven junto a un script no se mueven, porque el
//! juego solo lee scripts hasta [`crate::SCRIPT_MAX_DEPTH`] carpetas y suelen ir en pareja.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{ItemKind, Library};

/// Un archivo que cambia de lugar (rutas relativas a `Mods`, con `\`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub moves: Vec<Move>,
    /// Cuántos archivos van a cada carpeta nueva (por carpeta de primer nivel).
    pub by_folder: BTreeMap<String, usize>,
    /// Ya están en la carpeta que les toca.
    pub already: usize,
    /// Quedan donde están porque van junto a un script.
    pub kept_scripts: usize,
    /// Todavía no se leyeron sus ítems: no se sabe qué son.
    pub kept_pending: usize,
    /// Dañados o ilegibles.
    pub kept_error: usize,
    /// Ya están en una carpeta del usuario y no se pidió reordenarlas.
    pub kept_folders: usize,
}

/// Carpeta de primer nivel según el tipo de prenda del CAS.
pub fn folder_for_body_type(body_type: i32) -> &'static str {
    match body_type {
        2 => "Pelo",
        5..=8 | 41 => "Ropa",
        1 | 10..=19 | 35..=37 => "Accesorios",
        3 | 4 | 20..=34 | 38..=40 | 42..=46 => "Maquillaje y piel",
        _ => "Otros CC",
    }
}

pub const OBJECTS_FOLDER: &str = "Construir y comprar";
pub const NO_ITEMS_FOLDER: &str = "Mods de juego";

/// Nombre de carpeta seguro para Windows, o `None` si no sirve.
fn safe_folder(name: &str) -> Option<String> {
    let s: String = name
        .chars()
        .filter(|c| !r#"<>:"/\|?*"#.contains(*c) && !c.is_control())
        .collect();
    let s = s.trim().trim_matches(['.', ' ']).to_string();
    let s: String = s.chars().take(40).collect();
    let s = s.trim().to_string();
    (!s.is_empty() && !crate::is_reserved_windows_name(&s)).then_some(s)
}

/// Propone dónde va cada archivo. No toca el disco salvo para ver si un destino ya existe.
/// Sin `include_folders` solo se ordenan los archivos sueltos en la raíz de Mods: las carpetas
/// que el usuario ya armó se respetan.
pub fn plan(lib: &Library, by_creator: bool, include_folders: bool) -> Plan {
    let mut out = Plan::default();
    let script_dirs: HashSet<String> = lib
        .scripts
        .iter()
        .map(|s| parent_of(&s.rel).to_ascii_lowercase())
        .collect();
    // Scripts sueltos en la raíz: un .package suelto con el mismo prefijo (`Creador_…`) es su pareja.
    let root_script_prefixes: HashSet<String> = lib
        .scripts
        .iter()
        .filter(|s| !s.rel.contains('\\'))
        .map(|s| name_prefix(&s.rel))
        .collect();
    let mut taken: HashSet<String> = lib.packages.iter().map(|p| p.rel.to_ascii_lowercase()).collect();
    for p in &lib.packages {
        let ix = &p.index;
        if ix.error.is_some() {
            out.kept_error += 1;
            continue;
        }
        if ix.partial {
            out.kept_pending += 1;
            continue;
        }
        let dir = parent_of(&p.rel).to_ascii_lowercase();
        if !dir.is_empty() && !include_folders {
            out.kept_folders += 1;
            continue;
        }
        let paired_at_root = dir.is_empty() && root_script_prefixes.contains(&name_prefix(&p.rel));
        if paired_at_root || (!dir.is_empty() && script_dirs.contains(&dir)) {
            out.kept_scripts += 1;
            continue;
        }
        // La carpeta que más ítems tiene en el archivo.
        let mut votes: HashMap<&'static str, usize> = HashMap::new();
        let mut creators: HashMap<&str, usize> = HashMap::new();
        for it in &ix.items {
            let f = match it.kind {
                ItemKind::Object => OBJECTS_FOLDER,
                ItemKind::Cas => folder_for_body_type(it.body_type),
            };
            *votes.entry(f).or_default() += 1;
            if let Some(c) = it.creator.as_deref() {
                *creators.entry(c).or_default() += 1;
            }
        }
        let top = votes
            .into_iter()
            .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
            .map_or(NO_ITEMS_FOLDER, |(f, _)| f);
        let first = p.rel.split('\\').next().unwrap_or("");
        if p.rel.contains('\\') && first.eq_ignore_ascii_case(top) {
            out.already += 1;
            continue;
        }
        let mut folder = top.to_string();
        if by_creator {
            let best = creators
                .into_iter()
                .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)))
                .and_then(|(c, _)| safe_folder(c));
            if let Some(c) = best {
                folder = format!("{folder}\\{c}");
            }
        }
        let file = p.rel.rsplit('\\').next().unwrap_or(&p.rel);
        let to = free_name(&lib.root, &folder, file, &mut taken);
        *out.by_folder.entry(top.to_string()).or_default() += 1;
        out.moves.push(Move { from: p.rel.clone(), to });
    }
    out
}

/// Primer tramo del nombre (hasta `_`, `-` o espacio), en minúsculas: `TURBODRIVER_WW.package` → `turbodriver`.
pub(crate) fn name_prefix(rel: &str) -> String {
    let file = rel.rsplit('\\').next().unwrap_or(rel);
    file.split(['_', '-', ' ', '.']).next().unwrap_or(file).to_ascii_lowercase()
}

fn parent_of(rel: &str) -> &str {
    rel.rsplit_once('\\').map_or("", |(d, _)| d)
}

/// `carpeta\archivo.package`, o `archivo (2).package` si ya hay uno con ese nombre.
fn free_name(root: &Path, folder: &str, file: &str, taken: &mut HashSet<String>) -> String {
    let (stem, ext) = file.rsplit_once('.').unwrap_or((file, "package"));
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") };
        let rel = format!("{folder}\\{name}");
        let key = rel.to_ascii_lowercase();
        if !taken.contains(&key) && !root.join(&rel).exists() {
            taken.insert(key);
            return rel;
        }
        n += 1;
    }
}

fn rel_in(root: &Path, rel: &str) -> std::path::PathBuf {
    rel.split('\\').fold(root.to_path_buf(), |p, s| p.join(s))
}

/// Mueve cada archivo. Si uno falla, vuelve atrás los que ya se movieron y no deja nada a medias.
pub fn apply(mods: &Path, moves: &[Move]) -> std::io::Result<()> {
    for m in moves {
        if !rel_in(mods, &m.from).is_file() {
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("ya no existe {}", m.from)));
        }
        if rel_in(mods, &m.to).exists() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("ya existe {}", m.to)));
        }
    }
    let mut done: Vec<&Move> = Vec::new();
    for m in moves {
        let (src, dst) = (rel_in(mods, &m.from), rel_in(mods, &m.to));
        let r = dst
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::rename(&src, &dst));
        if let Err(e) = r {
            for d in done.iter().rev() {
                let _ = std::fs::rename(rel_in(mods, &d.to), rel_in(mods, &d.from));
            }
            remove_empty_dirs(mods, done.iter().map(|d| d.to.as_str()));
            return Err(e);
        }
        done.push(m);
    }
    remove_empty_dirs(mods, moves.iter().map(|m| m.from.as_str()));
    Ok(())
}

/// Devuelve cada archivo a su lugar de antes. Se saltea el que ya no está donde se dejó.
/// Devuelve cuántos volvieron. Si uno falla, los que ya habían vuelto quedan como estaban.
pub fn undo(mods: &Path, moves: &[Move]) -> std::io::Result<usize> {
    let mut done: Vec<&Move> = Vec::new();
    for m in moves.iter().rev() {
        let (now, before) = (rel_in(mods, &m.to), rel_in(mods, &m.from));
        if !now.is_file() || before.exists() {
            continue;
        }
        let r = before.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::rename(&now, &before));
        if let Err(e) = r {
            for d in done.iter().rev() {
                let _ = std::fs::rename(rel_in(mods, &d.from), rel_in(mods, &d.to));
            }
            remove_empty_dirs(mods, moves.iter().map(|m| m.from.as_str()));
            return Err(e);
        }
        done.push(m);
    }
    remove_empty_dirs(mods, moves.iter().map(|m| m.to.as_str()));
    Ok(done.len())
}

/// Borra las carpetas que quedaron vacías (solo si están vacías), sin salir de `mods`.
fn remove_empty_dirs<'a>(mods: &Path, rels: impl Iterator<Item = &'a str>) {
    let mut dirs: Vec<std::path::PathBuf> = rels.filter_map(|r| rel_in(mods, r).parent().map(Path::to_path_buf)).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    dirs.dedup();
    for d in dirs {
        let mut cur = Some(d);
        while let Some(c) = cur {
            if c == mods || !c.starts_with(mods) || std::fs::remove_dir(&c).is_err() {
                break;
            }
            cur = c.parent().map(Path::to_path_buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Item, PackageFile, PackageIndex, ScriptFile};

    fn item(kind: ItemKind, bt: i32, creator: &str) -> Item {
        Item {
            kind,
            name: String::new(),
            title: String::new(),
            creator: (!creator.is_empty()).then(|| creator.to_string()),
            body_type: bt,
            age_gender: 0,
            swatches: Vec::new(),
            thumbnail: None,
            resource_count: 1,
            shared_count: 0,
            size: 1,
        }
    }
    fn pkg(rel: &str, items: Vec<Item>) -> PackageFile {
        PackageFile { rel: rel.into(), index: PackageIndex { items, ..Default::default() } }
    }

    #[test]
    fn plans_by_type_and_creator_and_keeps_script_folders() {
        let root = std::env::temp_dir().join("modshelf-organize-plan");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let lib = Library {
            root: root.clone(),
            packages: vec![
                pkg("pelo1.package", vec![item(ItemKind::Cas, 2, "Anto")]),
                pkg("Nueva carpeta\\remera.package", vec![item(ItemKind::Cas, 6, "Sim: Lab")]),
                pkg("sillon.package", vec![item(ItemKind::Object, 0, "")]),
                pkg("Pelo\\ya.package", vec![item(ItemKind::Cas, 2, "")]),
                pkg("MCCC\\mc_cmd.package", vec![]),
                pkg("tuning.package", vec![]),
                pkg("TURBODRIVER_WW_Tuning.package", vec![]),
            ],
            scripts: vec![
                ScriptFile { rel: "MCCC\\mc_cmd.ts4script".into(), size: 1, depth: 1 },
                ScriptFile { rel: "TURBODRIVER_WW_Scripts.ts4script".into(), size: 1, depth: 0 },
            ],
            ..Default::default()
        };
        let p = plan(&lib, true, true);
        let to: Vec<(&str, &str)> = p.moves.iter().map(|m| (m.from.as_str(), m.to.as_str())).collect();
        assert_eq!(
            to,
            vec![
                ("pelo1.package", "Pelo\\Anto\\pelo1.package"),
                ("Nueva carpeta\\remera.package", "Ropa\\Sim Lab\\remera.package"),
                ("sillon.package", "Construir y comprar\\sillon.package"),
                ("tuning.package", "Mods de juego\\tuning.package"),
            ]
        );
        assert_eq!((p.already, p.kept_scripts), (1, 2));
        // Por defecto solo los sueltos en la raíz.
        let only_root = plan(&lib, true, false);
        assert_eq!(only_root.moves.len(), 3);
        assert_eq!(only_root.kept_folders, 3);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn a_failed_undo_leaves_everything_as_it_was() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = std::env::temp_dir().join("modshelf-organize-undo-fail");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Pelo")).unwrap();
        let moves: Vec<Move> = ["a", "b"].iter().map(|n| Move { from: format!("Vieja\\{n}.package"), to: format!("Pelo\\{n}.package") }).collect();
        for n in ["a", "b"] {
            std::fs::write(root.join("Pelo").join(format!("{n}.package")), n).unwrap();
        }
        // Otro programa tiene abierto el segundo que se devuelve
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(root.join("Pelo").join("a.package")).unwrap();
        assert!(undo(&root, &moves).is_err());
        assert!(root.join("Pelo").join("b.package").is_file(), "el que ya había vuelto se deja donde estaba");
        assert!(!root.join("Vieja").exists());
        drop(held);
        assert_eq!(undo(&root, &moves).unwrap(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn apply_moves_avoids_clobbering_and_undo_restores() {
        let root = std::env::temp_dir().join("modshelf-organize-apply");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Vieja")).unwrap();
        std::fs::create_dir_all(root.join("Pelo")).unwrap();
        std::fs::write(root.join("Vieja").join("a.package"), b"A").unwrap();
        std::fs::write(root.join("Pelo").join("a.package"), b"OTRO").unwrap();
        let lib = Library {
            root: root.clone(),
            packages: vec![pkg("Vieja\\a.package", vec![item(ItemKind::Cas, 2, "")]), pkg("Pelo\\a.package", vec![item(ItemKind::Cas, 2, "")])],
            ..Default::default()
        };
        let p = plan(&lib, false, true);
        assert_eq!(p.moves, vec![Move { from: "Vieja\\a.package".into(), to: "Pelo\\a (2).package".into() }]);
        apply(&root, &p.moves).unwrap();
        assert_eq!(std::fs::read(root.join("Pelo").join("a (2).package")).unwrap(), b"A");
        assert_eq!(std::fs::read(root.join("Pelo").join("a.package")).unwrap(), b"OTRO");
        assert!(!root.join("Vieja").exists(), "la carpeta vacía se borra");
        assert_eq!(undo(&root, &p.moves).unwrap(), 1);
        assert_eq!(std::fs::read(root.join("Vieja").join("a.package")).unwrap(), b"A");
        assert!(!root.join("Pelo").join("a (2).package").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
