//! Historial de cambios en disco (`Modshelf_Backups\historial.json`), para poder deshacer también
//! después de cerrar la app. El archivo se trata como entrada no confiable: antes de mover nada,
//! cada ruta se valida y canonicaliza dentro de Mods, Desactivados o las copias.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::organize::{self, Move};

const FILE: &str = "historial.json";
/// Cambios que se recuerdan de cada carpeta Mods; las copias de los más viejos siguen en disco.
const LIMIT: usize = 200;

/// Las tres carpetas entre las que un cambio puede mover archivos.
#[derive(Debug, Clone)]
pub struct Folders {
    pub mods: PathBuf,
    pub off: PathBuf,
    pub backups: PathBuf,
}

/// Activar (`on`) o desactivar estos archivos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Toggle {
    pub rels: Vec<String>,
    pub on: bool,
}

/// Cómo se deshace un cambio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    /// Devolver copias a Mods y sacar lo creado. `restores`: (ruta en Mods, copia relativa a las copias).
    Restore { restores: Vec<(String, String)>, created: Vec<String> },
    /// Devolver archivos ordenados a su carpeta de antes.
    Organize { moves: Vec<Move> },
    /// Pasos para volver a dejar activos y desactivados como estaban.
    Enabled { steps: Vec<Toggle> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub label: String,
    /// Segundos desde 1970.
    pub time: u64,
    #[serde(default)]
    pub undone: bool,
    /// Carpeta Mods en la que se hizo: las copias pueden ser compartidas entre carpetas hermanas.
    #[serde(default)]
    pub mods: String,
    /// Cómo dejó el cambio cada archivo que se reescribiría al deshacer: `(ruta, tamaño y fecha)`,
    /// o `None` si lo sacó de Mods.
    #[serde(default)]
    pub left: Vec<(String, Option<Stamp>)>,
    pub action: Action,
}

/// Tamaño y fecha de modificación (nanosegundos desde 1970).
pub type Stamp = (u64, u64);

fn file_stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((meta.len(), modified.as_nanos() as u64))
}

impl Entry {
    fn belongs_to(&self, mods: &Path) -> bool {
        self.mods.to_lowercase() == mods.to_string_lossy().to_lowercase()
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct History {
    /// Del más viejo al más nuevo.
    pub entries: Vec<Entry>,
    next_id: u64,
}

/// Lo que cambió en Mods al deshacer, para actualizar la biblioteca.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Undone {
    pub label: String,
    /// Archivos a volver a leer.
    pub rels: Vec<String>,
    /// Archivos que solo cambiaron de lugar.
    pub renamed: Vec<Move>,
    /// Archivos ordenados que ya no estaban y se saltearon.
    pub skipped: usize,
}

fn fail(msg: impl Into<String>) -> std::io::Error {
    std::io::Error::other(msg.into())
}

/// Copia `full` (dentro de `backups`) como ruta relativa, para guardarla en el historial.
pub fn relative_backup(backups: &Path, full: &Path) -> Option<String> {
    let rel = full.strip_prefix(backups).ok()?.to_str()?.replace('/', "\\");
    crate::is_safe_rel_path(&rel).then_some(rel)
}

fn join(root: &Path, rel: &str) -> PathBuf {
    rel.split(['\\', '/']).fold(root.to_path_buf(), |p, s| p.join(s))
}

/// `rel` dentro de `root`, sin `..`, nombres reservados ni enlaces en el camino.
pub(crate) fn target(root: &Path, rel: &str) -> std::io::Result<PathBuf> {
    let bad = || fail(format!("ruta no permitida: {rel}"));
    if !crate::is_safe_rel_path(rel) {
        return Err(bad());
    }
    let mut cur = root.to_path_buf();
    let mut real_root = None;
    for seg in rel.split(['\\', '/']) {
        cur.push(seg);
        if let Ok(meta) = std::fs::symlink_metadata(&cur) {
            let real_root = match &real_root {
                Some(r) => r,
                None => real_root.insert(root.canonicalize()?),
            };
            if meta.file_type().is_symlink() || !cur.canonicalize()?.starts_with(real_root) {
                return Err(bad());
            }
        }
    }
    Ok(cur)
}

fn mod_file(rel: &str) -> bool {
    let l = rel.to_ascii_lowercase();
    l.ends_with(".package") || l.ends_with(".ts4script")
}

/// La copia existe, es un archivo común y está dentro de la carpeta de copias.
fn backup_file(backups: &Path, rel: &str) -> std::io::Result<PathBuf> {
    let path = target(backups, rel)?;
    if !path.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, format!("falta la copia {rel}")));
    }
    path.canonicalize()
}

impl History {
    /// Sin archivo: historial vacío. Si el archivo está dañado se lo aparta (no se pisa).
    pub fn load(backups: &Path) -> std::io::Result<Self> {
        let path = backups.join(FILE);
        let data = match std::fs::read(&path) {
            Ok(d) => d,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        match serde_json::from_slice(&data) {
            Ok(h) => Ok(h),
            Err(_) => {
                std::fs::rename(&path, backups.join(format!("historial-dañado-{}.json", crate::edit::stamp())))?;
                Ok(Self::default())
            }
        }
    }

    /// Escribe al lado y reemplaza: un corte a mitad de camino no deja el historial a medias.
    pub fn save(&self, backups: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(backups)?;
        let data = serde_json::to_vec(self).map_err(|e| fail(e.to_string()))?;
        crate::write_atomic(&backups.join(FILE), &data)
    }

    /// Anota un cambio recién hecho en `mods`.
    pub fn push(&mut self, label: String, mods: &Path, action: Action) -> u64 {
        self.next_id += 1;
        let left = match &action {
            Action::Restore { restores, created } => restores
                .iter()
                .map(|(rel, _)| rel)
                .chain(created)
                .map(|rel| (rel.clone(), file_stamp(&join(mods, rel))))
                .collect(),
            // Ordenar y activar solo mueven archivos: al deshacer no se reescribe nada.
            _ => Vec::new(),
        };
        self.entries.push(Entry {
            id: self.next_id,
            label,
            time: crate::edit::unix_now(),
            undone: false,
            mods: mods.to_string_lossy().into_owned(),
            left,
            action,
        });
        // El tope es por carpeta: usar una de prueba no le saca historial a la principal.
        let mut extra = self.in_folder(mods).count().saturating_sub(LIMIT);
        self.entries.retain(|e| {
            let drop = extra > 0 && e.belongs_to(mods);
            extra -= usize::from(drop);
            !drop
        });
        self.next_id
    }

    /// Los cambios hechos en esa carpeta Mods, del más viejo al más nuevo.
    pub fn in_folder<'a>(&'a self, mods: &'a Path) -> impl DoubleEndedIterator<Item = &'a Entry> {
        self.entries.iter().filter(move |e| e.belongs_to(mods))
    }

    /// El cambio que toca deshacer: el más nuevo de esa carpeta que no se deshizo.
    fn top(&self, mods: &Path) -> Option<usize> {
        self.entries.iter().rposition(|e| !e.undone && e.belongs_to(mods))
    }

    /// Cuántos archivos ya no están como los dejó el cambio `id` (actualizados, borrados o
    /// repuestos por fuera). Deshacerlo pisaría eso, así que antes hay que avisar.
    pub fn changed_files(&self, id: u64, mods: &Path) -> usize {
        self.in_folder(mods)
            .find(|e| e.id == id)
            .map_or(0, |e| e.left.iter().filter(|(rel, stamp)| file_stamp(&join(mods, rel)) != *stamp).count())
    }

    /// Saca una entrada que no se puede o no se quiere deshacer. No toca ningún archivo.
    pub fn discard(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        before != self.entries.len()
    }

    /// Saca los cambios sin deshacer cuyas copias ya no están (después de limpiarlas).
    pub fn prune(&mut self, backups: &Path) {
        self.entries.retain(|e| e.undone || available(&e.action, backups));
    }

    /// Deshace el cambio `id`, que tiene que ser el último sin deshacer. Se marca como deshecho
    /// solo si salió bien: si falla, queda para reintentar. No guarda: eso lo hace quien llama.
    pub fn undo(&mut self, id: u64, folders: &Folders) -> std::io::Result<Undone> {
        let i = self.top(&folders.mods).ok_or_else(|| fail("no hay nada para deshacer"))?;
        if self.entries[i].id != id {
            return Err(fail("hay cambios más nuevos: deshacelos primero"));
        }
        let mut out = run(&self.entries[i].action, folders)?;
        out.label = self.entries[i].label.clone();
        self.entries[i].undone = true;
        Ok(out)
    }
}

/// Si las copias que hacen falta para deshacer todavía están.
pub fn available(action: &Action, backups: &Path) -> bool {
    match action {
        Action::Restore { restores, .. } => restores.iter().all(|(_, b)| backup_file(backups, b).is_ok()),
        _ => true,
    }
}

fn run(action: &Action, f: &Folders) -> std::io::Result<Undone> {
    match action {
        Action::Restore { restores, created } => {
            let mut list = Vec::new();
            for (rel, b) in restores {
                if !mod_file(rel) {
                    return Err(fail(format!("ruta no permitida: {rel}")));
                }
                target(&f.mods, rel)?;
                list.push((rel.clone(), backup_file(&f.backups, b)?));
            }
            for rel in created {
                if !mod_file(rel) {
                    return Err(fail(format!("ruta no permitida: {rel}")));
                }
                target(&f.mods, rel)?;
            }
            crate::edit::undo_change(&f.mods, &list, created, &f.backups).map_err(|e| fail(e.to_string()))?;
            let mut rels: Vec<String> = list.into_iter().map(|(r, _)| r).chain(created.iter().cloned()).collect();
            rels.sort();
            rels.dedup();
            Ok(Undone { rels, ..Default::default() })
        }
        Action::Organize { moves } => undo_moves(moves, f),
        Action::Enabled { steps } => {
            std::fs::create_dir_all(&f.off)?;
            for r in steps.iter().flat_map(|s| &s.rels) {
                target(&f.mods, r)?;
                target(&f.off, r)?;
            }
            let apply = |s: &Toggle, on: bool| {
                if on {
                    crate::disable::enable(&f.mods, &f.off, &s.rels)
                } else {
                    crate::disable::disable(&f.mods, &f.off, &s.rels)
                }
            };
            for (i, step) in steps.iter().enumerate() {
                if let Err(e) = apply(step, step.on) {
                    for done in steps[..i].iter().rev() {
                        let _ = apply(done, !done.on);
                    }
                    return Err(e);
                }
            }
            Ok(Undone { rels: steps.iter().flat_map(|s| s.rels.iter().cloned()).collect(), ..Default::default() })
        }
    }
}

fn undo_moves(moves: &[Move], f: &Folders) -> std::io::Result<Undone> {
    let (mut pending, mut blocked, mut skipped) = (Vec::new(), 0usize, 0usize);
    for m in moves {
        if !mod_file(&m.from) || !mod_file(&m.to) {
            return Err(fail("ruta no permitida"));
        }
        target(&f.mods, &m.from)?;
        target(&f.mods, &m.to)?;
        match (join(&f.mods, &m.to).is_file(), join(&f.mods, &m.from).exists()) {
            (true, false) => pending.push(m.clone()),
            (true, true) => blocked += 1,
            // Ya estaba de vuelta (por ejemplo, un intento anterior que se cortó).
            (false, true) => {}
            (false, false) => skipped += 1,
        }
    }
    if blocked > 0 {
        return Err(fail(format!(
            "en la carpeta de antes hay otro archivo con el mismo nombre ({blocked} en total): no se movió nada"
        )));
    }
    if !moves.is_empty() && skipped == moves.len() {
        return Err(fail("los archivos ya no están donde quedaron: no hay nada para devolver"));
    }
    organize::undo(&f.mods, &pending)?;
    let renamed = pending.into_iter().map(|m| Move { from: m.to, to: m.from }).collect();
    Ok(Undone { renamed, skipped, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_per_folder() {
        let (main, test) = (Path::new("C:\\Sims\\Mods"), Path::new("C:\\Prueba\\Mods"));
        let action = || Action::Organize { moves: Vec::new() };
        let mut h = History::default();
        let first = h.push("principal".into(), main, action());
        for _ in 0..LIMIT + 5 {
            h.push("prueba".into(), test, action());
        }
        assert_eq!(h.in_folder(main).map(|e| e.id).collect::<Vec<_>>(), [first]);
        assert_eq!(h.in_folder(test).count(), LIMIT);
        assert_eq!(h.in_folder(test).next().unwrap().id, first + 6); // se van los más viejos
    }

    fn folders(name: &str) -> Folders {
        let d = std::env::temp_dir().join(format!("s4core-historial-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = Folders { mods: d.join("Mods"), off: d.join("Off"), backups: d.join("Copias") };
        std::fs::create_dir_all(&f.mods).unwrap();
        f
    }

    fn write(path: PathBuf, data: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }

    fn read(path: PathBuf) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    fn restore_action() -> Action {
        Action::Restore { restores: vec![("a.package".into(), "2026-01-01_000000\\a.package".into())], created: vec![] }
    }

    #[test]
    fn undo_works_after_reloading_from_disk() {
        let f = folders("recarga");
        write(f.mods.join("a.package"), "nuevo");
        write(f.backups.join("2026-01-01_000000").join("a.package"), "viejo");
        let mut h = History::load(&f.backups).unwrap();
        let id = h.push("quitar 1 ítem".into(), &f.mods, restore_action());
        h.save(&f.backups).unwrap();
        drop(h);

        // «Otra vez abierta»: todo sale del disco.
        let mut h = History::load(&f.backups).unwrap();
        assert_eq!(h.entries.len(), 1);
        let out = h.undo(id, &f).unwrap();
        assert_eq!((out.label.as_str(), out.rels.as_slice()), ("quitar 1 ítem", &["a.package".to_string()][..]));
        assert_eq!(read(f.mods.join("a.package")), "viejo");
        assert!(h.entries[0].undone);
        assert!(h.undo(id, &f).is_err(), "no se deshace dos veces");
    }

    #[test]
    fn a_failed_undo_keeps_the_entry() {
        let f = folders("falla");
        write(f.mods.join("a.package"), "nuevo");
        let mut h = History::default();
        let id = h.push("x".into(), &f.mods, restore_action());
        assert!(!available(&h.entries[0].action, &f.backups));
        assert!(h.undo(id, &f).is_err(), "falta la copia");
        assert!(!h.entries[0].undone);
        assert_eq!(read(f.mods.join("a.package")), "nuevo");
        write(f.backups.join("2026-01-01_000000").join("a.package"), "viejo");
        h.undo(id, &f).unwrap();
        assert_eq!(read(f.mods.join("a.package")), "viejo");
    }

    #[test]
    fn only_the_newest_change_can_be_undone_until_discarded() {
        let f = folders("orden");
        let mut h = History::default();
        let old = h.push("viejo".into(), &f.mods, Action::Enabled { steps: vec![] });
        let new = h.push("nuevo".into(), &f.mods, Action::Enabled { steps: vec![] });
        assert!(h.undo(old, &f).is_err());
        assert!(h.discard(new));
        assert!(h.undo(old, &f).is_ok());
    }

    #[test]
    fn tampered_paths_are_refused() {
        let mut f = folders("rutas");
        // A otra profundidad que Mods: así una ruta con ..\\ apunta a dos lugares distintos y solo la frena la validación
        f.off = f.backups.parent().unwrap().join("x").join("Off");
        write(f.off.parent().unwrap().join("otra.package"), "otra");
        write(f.mods.join("a.package"), "de Mods");
        write(f.mods.parent().unwrap().join("fuera.package"), "afuera");
        write(f.backups.join("2026-01-01_000000").join("a.package"), "viejo");
        for action in [
            Action::Restore { restores: vec![("..\\fuera.package".into(), "2026-01-01_000000\\a.package".into())], created: vec![] },
            Action::Restore { restores: vec![("a.package".into(), "..\\fuera.package".into())], created: vec![] },
            Action::Restore { restores: vec![], created: vec!["..\\fuera.package".into()] },
            Action::Restore { restores: vec![], created: vec!["C:\\Windows\\x.package".into()] },
            Action::Organize { moves: vec![Move { from: "..\\x.package".into(), to: "a.package".into() }] },
            Action::Enabled { steps: vec![Toggle { rels: vec!["..\\otra.package".into()], on: false }] },
        ] {
            let mut h = History::default();
            let id = h.push("x".into(), &f.mods, action.clone());
            assert!(h.undo(id, &f).is_err(), "{action:?}");
        }
        assert_eq!(read(f.mods.parent().unwrap().join("fuera.package")), "afuera");
        assert_eq!(read(f.off.parent().unwrap().join("otra.package")), "otra");
        assert_eq!(read(f.mods.join("a.package")), "de Mods");
        assert!(relative_backup(&f.backups, &f.mods.join("a.package")).is_none());
        assert_eq!(relative_backup(&f.backups, &f.backups.join("x").join("a.package")).as_deref(), Some("x\\a.package"));
    }

    #[test]
    fn a_damaged_file_is_set_aside() {
        let f = folders("roto");
        write(f.backups.join(FILE), "{no es json");
        assert!(History::load(&f.backups).unwrap().entries.is_empty());
        assert!(!f.backups.join(FILE).exists());
        assert_eq!(std::fs::read_dir(&f.backups).unwrap().count(), 1);
    }

    #[test]
    fn organize_undo_reports_conflicts_and_keeps_the_entry() {
        let f = folders("ordenar");
        write(f.mods.join("Pelo").join("a.package"), "movido");
        write(f.mods.join("a.package"), "otro");
        let mut h = History::default();
        let id = h.push("ordenar".into(), &f.mods, Action::Organize { moves: vec![Move { from: "a.package".into(), to: "Pelo\\a.package".into() }] });
        assert!(h.undo(id, &f).is_err());
        assert!(!h.entries[0].undone);
        std::fs::remove_file(f.mods.join("a.package")).unwrap();
        let out = h.undo(id, &f).unwrap();
        assert_eq!(out.renamed, vec![Move { from: "Pelo\\a.package".into(), to: "a.package".into() }]);
        assert_eq!(read(f.mods.join("a.package")), "movido");
    }

    #[test]
    fn enabled_undo_is_all_or_nothing() {
        let f = folders("activos");
        write(f.off.join("a.package"), "a");
        let steps = |second: &str| {
            Action::Enabled {
                steps: vec![
                    Toggle { rels: vec!["a.package".into()], on: true },
                    Toggle { rels: vec![second.into()], on: false },
                ],
            }
        };
        let mut h = History::default();
        let id = h.push("x".into(), &f.mods, steps("no-esta.package"));
        assert!(h.undo(id, &f).is_err());
        assert!(f.off.join("a.package").is_file() && !f.mods.join("a.package").exists());
        h.discard(id);
        write(f.mods.join("b.package"), "b");
        let id = h.push("y".into(), &f.mods, steps("b.package"));
        h.undo(id, &f).unwrap();
        assert!(f.mods.join("a.package").is_file() && f.off.join("b.package").is_file());
    }

    #[test]
    fn each_mods_folder_has_its_own_history() {
        let f = folders("hermanas");
        let other = Folders { mods: f.mods.with_file_name("Mods prueba"), ..f.clone() };
        write(f.mods.join("a.package"), "nuevo");
        write(other.mods.join("a.package"), "de la otra");
        write(f.backups.join("2026-01-01_000000").join("a.package"), "viejo");
        let mut h = History::default();
        let id = h.push("x".into(), &f.mods, restore_action());
        assert_eq!(h.in_folder(&other.mods).count(), 0);
        assert!(h.undo(id, &other).is_err());
        assert_eq!(read(other.mods.join("a.package")), "de la otra");
        // Un cambio en la otra carpeta no traba el de esta.
        h.push("y".into(), &other.mods, Action::Enabled { steps: vec![] });
        h.undo(id, &f).unwrap();
        assert_eq!(read(f.mods.join("a.package")), "viejo");
    }

    #[test]
    fn files_changed_outside_are_noticed() {
        let f = folders("cambiados");
        write(f.mods.join("a.package"), "como lo dejó");
        let mut h = History::default();
        // «b» es un archivo que el cambio sacó de Mods.
        let action = Action::Restore {
            restores: vec![("b.package".into(), "x\\b.package".into())],
            created: vec!["a.package".into()],
        };
        let id = h.push("x".into(), &f.mods, action);
        assert_eq!(h.changed_files(id, &f.mods), 0);
        write(f.mods.join("a.package"), "versión nueva del creador");
        assert_eq!(h.changed_files(id, &f.mods), 1);
        write(f.mods.join("b.package"), "repuesto a mano");
        assert_eq!(h.changed_files(id, &f.mods), 2);
    }

    #[test]
    fn pruning_drops_only_entries_without_their_backups() {
        let f = folders("poda");
        let mut h = History::default();
        h.push("sin copia".into(), &f.mods, restore_action());
        h.push("sin copias que necesitar".into(), &f.mods, Action::Enabled { steps: vec![] });
        h.prune(&f.backups);
        assert_eq!(h.entries.iter().map(|e| e.label.as_str()).collect::<Vec<_>>(), ["sin copias que necesitar"]);
    }
}
