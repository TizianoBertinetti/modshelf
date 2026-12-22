//! Cuánto ocupan las copias de seguridad y cómo borrarlas a pedido. Nunca se borra nada solo.
//! Cada cambio tiene su carpeta `AAAA-MM-DD_HHMMSS` (o `... (2)`) dentro de `Modshelf_Backups`;
//! cualquier otra cosa que haya ahí (el historial, archivos del usuario) no se toca.

use std::path::Path;

use crate::edit::{stamp_at, unix_now};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    /// Carpetas de copias (una por cambio).
    pub sets: usize,
    pub bytes: u64,
}

/// ¿Es una carpeta de copias creada por Modshelf?
fn is_set_name(name: &str) -> bool {
    let shape = |s: &str| {
        s.len() == 17
            && s.bytes().enumerate().all(|(i, c)| match i {
                4 | 7 => c == b'-',
                10 => c == b'_',
                _ => c.is_ascii_digit(),
            })
    };
    match name.split_once(" (") {
        None => shape(name),
        Some((base, n)) => {
            shape(base) && n.strip_suffix(')').is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
        }
    }
}

/// Bytes de una carpeta, sin seguir enlaces.
fn dir_bytes(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_bytes(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// Las carpetas de copias de `root`: `(nombre, ruta)`.
fn sets(root: &Path) -> Vec<(String, std::path::PathBuf)> {
    let Ok(entries) = std::fs::read_dir(root) else { return Vec::new() };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            is_set_name(&name).then(|| (name, e.path()))
        })
        .collect()
}

pub fn usage(root: &Path) -> Usage {
    sets(root).iter().fold(Usage::default(), |u, (_, p)| Usage { sets: u.sets + 1, bytes: u.bytes + dir_bytes(p) })
}

/// Borra las carpetas de copias de más de `older_than_days` días (0: todas).
/// Devuelve lo que se borró. Las que no se puedan borrar quedan y no se cuentan.
pub fn clean(root: &Path, older_than_days: u32) -> Usage {
    let limit = stamp_at(unix_now().saturating_sub(u64::from(older_than_days) * 86_400));
    let mut out = Usage::default();
    for (name, path) in sets(root) {
        if older_than_days > 0 && name.get(..17).is_none_or(|s| s >= limit.as_str()) {
            continue;
        }
        let bytes = dir_bytes(&path);
        if std::fs::remove_dir_all(&path).is_ok() {
            out.sets += 1;
            out.bytes += bytes;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(root: &Path, name: &str, bytes: usize) {
        std::fs::create_dir_all(root.join(name).join("CC")).unwrap();
        std::fs::write(root.join(name).join("CC").join("a.package"), vec![0u8; bytes]).unwrap();
    }

    #[test]
    fn only_backup_folders_are_counted_and_removed() {
        let d = std::env::temp_dir().join(format!("s4core-copias-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        set(&d, "2020-01-01_120000", 10);
        set(&d, "2020-01-01_120000 (2)", 5);
        set(&d, &crate::edit::stamp(), 7);
        set(&d, "mis cosas", 100);
        set(&d, "2020-01-01_120000 viejo", 100);
        std::fs::write(d.join("historial.json"), b"{}").unwrap();

        assert_eq!(usage(&d), Usage { sets: 3, bytes: 22 });
        assert_eq!(clean(&d, 30), Usage { sets: 2, bytes: 15 });
        assert_eq!(usage(&d), Usage { sets: 1, bytes: 7 });
        assert_eq!(clean(&d, 0), Usage { sets: 1, bytes: 7 });
        assert!(d.join("mis cosas").is_dir() && d.join("2020-01-01_120000 viejo").is_dir());
        assert!(d.join("historial.json").is_file());
        assert_eq!(usage(&d.join("no existe")), Usage::default());
        let _ = std::fs::remove_dir_all(&d);
    }
}
