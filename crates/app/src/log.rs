//! Registro local de errores (`datos\modshelf.log`) para poder diagnosticar fallas. No se manda a
//! ningún lado. Las rutas personales se reemplazan **antes** de escribir, así el archivo y el
//! diagnóstico que se copia no llevan el nombre de usuario ni carpetas de la PC.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::state::{app_dir, default_mods};

const MAX_BYTES: u64 = 256 * 1024;
const MAX_LINE: usize = 600;

pub fn path() -> Option<PathBuf> {
    Some(app_dir()?.join("modshelf.log"))
}

/// Carpetas conocidas y con qué se las nombra, de la más específica a la más general.
fn roots() -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    let mut add = |p: Option<PathBuf>, name: &'static str| {
        if let Some(p) = p.filter(|p| p.parent().is_some()) {
            out.push((p.to_string_lossy().into_owned(), name));
        }
    };
    add(default_mods().and_then(|m| m.parent().map(Path::to_path_buf)), "<Sims4>");
    add(app_dir(), "<datos>");
    add(Some(std::env::temp_dir()), "<temp>");
    add(dirs::home_dir(), "<usuario>");
    out.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
    out
}

/// Reemplaza en `text` cada aparición de `what` sin distinguir mayúsculas (ASCII) ni el sentido de las barras.
fn replace_path(text: &str, what: &str, with: &str) -> String {
    let fold = |s: &str| s.to_ascii_lowercase().replace('\\', "/");
    let (hay, needle) = (fold(text), fold(what.trim_end_matches(['\\', '/'])));
    if needle.is_empty() {
        return text.to_string();
    }
    let (mut out, mut from) = (String::new(), 0);
    while let Some(i) = hay[from..].find(&needle) {
        out.push_str(&text[from..from + i]);
        out.push_str(with);
        from += i + needle.len();
    }
    out.push_str(&text[from..]);
    out
}

/// Posición de la primera ruta absoluta (`C:\...`, `C:/...` o `\\servidor\...`).
fn absolute_path_at(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let sep = |c: u8| c == b'\\' || c == b'/';
    (0..b.len()).find(|&i| {
        let drive = b[i].is_ascii_alphabetic()
            && b.get(i + 1) == Some(&b':')
            && b.get(i + 2).is_some_and(|&c| sep(c))
            && (i == 0 || !b[i - 1].is_ascii_alphanumeric());
        let unc = b[i] == b'\\' && b.get(i + 1) == Some(&b'\\') && b.get(i + 2).is_some_and(|&c| !sep(c));
        drive || unc
    })
}

/// Saca de un mensaje las carpetas conocidas y cualquier otra ruta absoluta.
pub fn sanitize(msg: &str, roots: &[(String, &str)]) -> String {
    let mut s = msg.replace(['\r', '\n'], " ").replace("\\\\?\\UNC\\", "\\\\").replace("\\\\?\\", "");
    for (p, name) in roots {
        s = replace_path(&s, p, name);
    }
    // Lo que quede: un nombre de Windows puede tener espacios, paréntesis, comas y apóstrofos, así que
    // solo se corta donde seguro terminó la ruta. Ante la duda se tapa hasta el final de la línea.
    let mut out = String::new();
    let mut rest = s.as_str();
    while let Some(i) = absolute_path_at(rest) {
        out.push_str(&rest[..i]);
        out.push_str("<ruta>");
        let tail = &rest[i + 2..];
        // Ni `"`, ni `|`, ni `:` pueden ser parte de un nombre; `»` solo cierra si la ruta iba entre «».
        let end = ["\"", "|", ": ", " (os error"]
            .into_iter()
            .chain(rest[..i].ends_with('«').then_some("»"))
            .filter_map(|p| tail.find(p))
            .min()
            .unwrap_or(tail.len());
        rest = &tail[end..];
    }
    out.push_str(rest);
    out.chars().take(MAX_LINE).collect()
}

fn append(file: &Path, line: &str) {
    if std::fs::metadata(file).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = std::fs::rename(file, file.with_extension("log.1"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(f, "{line}");
    }
}

fn write(level: &str, msg: &str) {
    // Las pruebas no escriben en el registro de la app instalada.
    if cfg!(test) {
        return;
    }
    if let Some(file) = path() {
        append(&file, &format!("{} {level} {}", s4core::edit::stamp(), sanitize(msg, &roots())));
    }
}

pub fn info(msg: &str) {
    write("INFO", msg);
}

pub fn error(msg: &str) {
    write("ERROR", msg);
}

/// Las últimas `n` líneas del registro.
pub fn tail(n: usize) -> Vec<String> {
    let text = path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
}

/// Los pánicos quedan en el registro (la app no tiene consola).
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write("PANIC", &info.to_string());
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn personal_paths_never_reach_the_log() {
        let roots = vec![
            (r"C:\Users\Ana Gómez\Documents\Electronic Arts\The Sims 4".to_string(), "<Sims4>"),
            (r"C:\Users\Ana Gómez".to_string(), "<usuario>"),
        ];
        let got = sanitize(r"falta la copia C:\Users\Ana Gómez\Documents\Electronic Arts\The Sims 4\Modshelf_Backups\x.package", &roots);
        assert_eq!(got, r"falta la copia <Sims4>\Modshelf_Backups\x.package");
        // Otras mayúsculas, barras al revés y el prefijo de rutas largas.
        let got = sanitize(r"no se pudo abrir \\?\c:/users/ana gómez/Desktop/y.zip", &roots);
        assert_eq!(got, "no se pudo abrir <usuario>/Desktop/y.zip");
        // Rutas que no son ninguna carpeta conocida.
        assert_eq!(sanitize(r"no existe D:\Juegos de Pepe\Mods\a.package: denegado", &roots), "no existe <ruta>: denegado");
        assert_eq!(sanitize(r#"mal "\\nas\pepe\Mods" (os error 5)"#, &roots), r#"mal "<ruta>" (os error 5)"#);
        // Paréntesis, comas, punto y coma, apóstrofos y «» dentro del nombre no dejan pasar nada.
        for name in [r"D:\CC (Ana Pérez)\x.package", r"D:\CC, de Ana Pérez\x", r"D:\Ana's Pérez\x", r"D:\CC; Pérez «a»\x"] {
            assert_eq!(sanitize(&format!("falla {name}"), &roots), "falla <ruta>", "{name}");
        }
        assert_eq!(sanitize(r"mal D:\CC (Ana)\x (os error 3)", &roots), "mal <ruta> (os error 3)");
        assert_eq!(sanitize(r"se deshizo «D:\Ana, B\x» pero", &roots), "se deshizo «<ruta>» pero");
        assert_eq!(sanitize(r"ruta \\?\UNC\nas\pepe\Mods", &roots), "ruta <ruta>");
        assert_eq!(sanitize("dos\nlíneas y sin rutas: CC\\a.package", &roots), "dos líneas y sin rutas: CC\\a.package");
    }

    #[test]
    fn the_log_rotates_instead_of_growing_forever() {
        let d = std::env::temp_dir().join(format!("modshelf-log-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let file = d.join("modshelf.log");
        std::fs::write(&file, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        append(&file, "nuevo");
        assert_eq!(std::fs::read_to_string(&file).unwrap().trim(), "nuevo");
        assert!(d.join("modshelf.log.1").is_file());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
