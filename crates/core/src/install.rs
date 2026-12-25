//! Instalar mods: preparar lo que el usuario soltó (archivos comprimidos, `.package`,
//! `.ts4script`, carpetas) en una carpeta temporal fuera de Mods, y después copiar cada
//! archivo a su destino con copia de seguridad de lo que se reemplace.

use std::path::{Component, Path, PathBuf};

use crate::edit::{EditError, EditResult};

/// Límite de lo que se descomprime de un solo archivo (contra archivos comprimidos maliciosos).
const MAX_UNPACKED: u64 = 8 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FileKind {
    Package,
    Script,
    /// Leeme, imágenes, etc.: no se instalan.
    Other,
}

impl FileKind {
    pub fn of(name: &str) -> Self {
        let n = name.to_ascii_lowercase();
        if n.ends_with(".package") {
            Self::Package
        } else if n.ends_with(".ts4script") {
            Self::Script
        } else {
            Self::Other
        }
    }
}

/// Un archivo listo para instalar.
#[derive(Debug, Clone)]
pub struct Staged {
    /// Índice de la entrada original (archivo comprimido, carpeta o archivo suelto).
    pub source: usize,
    /// Dónde está ahora (en la carpeta temporal, o el original si era suelto).
    pub path: PathBuf,
    /// Ruta dentro del comprimido o carpeta, con `/`.
    pub inner: String,
    pub size: u64,
    pub kind: FileKind,
}

/// Programas externos para formatos que no se leen directamente.
#[derive(Debug, Clone, Default)]
pub struct Tools {
    /// `UnRAR.exe` o `WinRAR.exe`.
    pub unrar: Option<PathBuf>,
    /// `WinRAR.exe` o `7z.exe` (para `.7z`).
    pub seven: Option<PathBuf>,
}

impl Tools {
    /// Busca WinRAR y 7-Zip en las ubicaciones habituales.
    pub fn detect() -> Self {
        let pf: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"]
            .iter()
            .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
            .collect();
        let find = |rel: &str| pf.iter().map(|p| p.join(rel)).find(|p| p.is_file());
        let winrar = find("WinRAR\\WinRAR.exe");
        Tools {
            unrar: find("WinRAR\\UnRAR.exe").or_else(|| winrar.clone()),
            seven: find("7-Zip\\7z.exe").or(winrar),
        }
    }
}

fn other(msg: impl Into<String>) -> EditError {
    EditError::Io(std::io::Error::other(msg.into()))
}

/// Nombres de dispositivos reservados de Windows (insensible a mayúsculas y extensión).
pub fn is_reserved_windows_name(name: &str) -> bool {
    let stem = name.trim_end_matches([' ', '.']).split('.').next().unwrap_or("").trim_end_matches(' ');
    matches!(
        stem.to_ascii_uppercase().as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// Comprueba que un nombre de archivo o carpeta individual sea seguro en Windows.
pub fn is_safe_file_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." || name.ends_with(['.', ' ']) {
        return false;
    }
    if name.chars().any(|c| r#"<>:"/\|?*"#.contains(c) || c.is_control()) {
        return false;
    }
    !is_reserved_windows_name(name)
}

/// Comprueba que una ruta relativa (separada por `/` o `\`) sea segura dentro de una raíz.
pub fn is_safe_rel_path(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with(['/', '\\']) || rel.ends_with(['/', '\\']) || rel.contains(':') {
        return false;
    }
    rel.split(['/', '\\']).all(is_safe_file_name)
}

/// Ruta segura dentro de `base`: sin `..`, sin raíz, sin unidad ni nombres reservados.
fn safe_join(base: &Path, inner: &str) -> Option<PathBuf> {
    let mut out = base.to_path_buf();
    let mut any = false;
    for c in Path::new(&inner.replace('\\', "/")).components() {
        match c {
            Component::Normal(p) => {
                let seg = p.to_str()?;
                if !is_safe_file_name(seg) {
                    return None;
                }
                out.push(p);
                any = true;
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    any.then_some(out)
}

fn unzip(archive: &Path, dest: &Path) -> EditResult<()> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).map_err(|e| other(format!("zip inválido: {e}")))?;
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| other(format!("zip inválido: {e}")))?;
        if entry.is_symlink() {
            return Err(other(format!("el comprimido contiene un enlace no permitido: {}", entry.name())));
        }
        if entry.is_dir() {
            continue;
        }
        let Some(out) = safe_join(dest, entry.name()) else {
            return Err(other(format!("el comprimido tiene una ruta no permitida: {}", entry.name())));
        };
        total = total.checked_add(entry.size()).ok_or_else(|| other("el comprimido ocupa demasiado al descomprimirlo"))?;
        if total > MAX_UNPACKED {
            return Err(other("el comprimido ocupa demasiado al descomprimirlo"));
        }
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut f = std::fs::File::create(&out)?;
        // El tamaño lo declara el comprimido: si trae más que eso, se corta ahí.
        let declared = entry.size();
        if std::io::copy(&mut std::io::Read::take(&mut entry, declared + 1), &mut f)? > declared {
            return Err(other("el comprimido está dañado: un archivo ocupa más de lo que dice"));
        }
    }
    Ok(())
}

fn run_tool(exe: &Path, archive: &Path, dest: &Path) -> EditResult<()> {
    let abs_archive = if archive.is_relative() { std::env::current_dir()?.join(archive) } else { archive.to_path_buf() };
    let name = exe.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let mut cmd = std::process::Command::new(exe);
    if name == "7z.exe" {
        cmd.arg("x").arg("-y").arg(format!("-o{}", dest.display())).arg("--").arg(&abs_archive);
    } else {
        // UnRAR / WinRAR: x, sin preguntar, sin ventana; `--` corta opciones; destino termina en barra.
        cmd.args(["x", "-y", "-ibck", "-inul", "--"]).arg(&abs_archive).arg(format!("{}\\", dest.display()));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let status = cmd.status()?;
    if !status.success() {
        return Err(other(format!("no se pudo descomprimir {} (código {:?})", archive.display(), status.code())));
    }
    Ok(())
}

fn walk(root: &Path, dir: &Path, source: usize, out: &mut Vec<Staged>) -> std::io::Result<()> {
    let mut children: Vec<_> = std::fs::read_dir(dir)?.filter_map(|e| e.ok()).collect();
    children.sort_by_key(|e| e.file_name());
    for c in children {
        let path = c.path();
        let meta = std::fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("enlace simbólico no permitido: {}", path.display()),
            ));
        }
        if meta.is_dir() {
            walk(root, &path, source, out)?;
        } else {
            let inner = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            let kind = FileKind::of(&inner);
            out.push(Staged { source, path, inner, size: meta.len(), kind });
        }
    }
    Ok(())
}

/// Prepara las entradas: descomprime en `staging` y lista todo lo que hay.
/// Los `.package` y `.ts4script` sueltos no se copian: se usan desde donde están.
pub fn stage(inputs: &[PathBuf], staging: &Path, tools: &Tools) -> EditResult<Vec<Staged>> {
    std::fs::create_dir_all(staging)?;
    let mut out = Vec::new();
    for (i, input) in inputs.iter().enumerate() {
        if input.is_dir() {
            walk(input, input, i, &mut out)?;
            continue;
        }
        let name = input.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let lower = name.to_ascii_lowercase();
        let ext = lower.rsplit_once('.').map_or("", |(_, ext)| ext);
        if matches!(ext, "zip" | "rar" | "7z") {
            let dest = staging.join(format!("{i}"));
            stage_archive(input, ext, &dest, i, tools, &mut out)?;
        } else {
            let size = std::fs::metadata(input)?.len();
            out.push(Staged { source: i, path: input.clone(), inner: name.clone(), size, kind: FileKind::of(&name) });
        }
    }
    Ok(out)
}

fn stage_archive(
    input: &Path,
    ext: &str,
    dest: &Path,
    source: usize,
    tools: &Tools,
    out: &mut Vec<Staged>,
) -> EditResult<()> {
    std::fs::create_dir_all(dest)?;
    match ext {
        "zip" => unzip(input, dest)?,
        "rar" => run_tool(tools.unrar.as_deref().ok_or_else(|| other("Para abrir .rar hace falta WinRAR instalado."))?, input, dest)?,
        _ => run_tool(tools.seven.as_deref().ok_or_else(|| other("Para abrir .7z hace falta WinRAR o 7-Zip instalado."))?, input, dest)?,
    }
    // Las herramientas externas ya controlan las rutas, pero se comprueba igual.
    let canon = dest.canonicalize()?;
    let mut found = Vec::new();
    walk(dest, dest, source, &mut found)?;
    let mut total = 0u64;
    for f in &found {
        total = total.checked_add(f.size).ok_or_else(|| other("el comprimido ocupa demasiado al descomprimirlo"))?;
        if total > MAX_UNPACKED {
            return Err(other("el comprimido ocupa demasiado al descomprimirlo"));
        }
        if !f.path.canonicalize()?.starts_with(&canon) {
            return Err(other("el comprimido tiene una ruta no permitida"));
        }
    }
    out.extend(found);
    Ok(())
}

/// Qué hacer si el destino ya existe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnExisting {
    /// El que estaba va a la copia de seguridad (actualizar un mod).
    Replace,
    /// Se instala con otro nombre: `nombre (2).package`.
    KeepBoth,
    Skip,
}

#[derive(Debug, Clone)]
pub struct InstallItem {
    pub from: PathBuf,
    /// Carpeta destino relativa a Mods (vacía = Mods).
    pub folder: String,
    pub name: String,
    pub on_existing: OnExisting,
}

#[derive(Debug, Clone, Default)]
pub struct InstallOutcome {
    pub created: Vec<String>,
    /// Reemplazados: (ruta relativa, copia de seguridad).
    pub replaced: Vec<(String, PathBuf)>,
    pub skipped: usize,
    pub bytes: u64,
}

fn rel_join(folder: &str, name: &str) -> String {
    let f = folder.trim_matches(['\\', '/']).replace('/', "\\");
    if f.is_empty() {
        name.to_string()
    } else {
        format!("{f}\\{name}")
    }
}

/// Profundidad de una carpeta relativa a Mods (`""` = 0, `"A"` = 1, `"A\\B"` = 2).
pub fn depth(folder: &str) -> usize {
    folder.split(['\\', '/']).filter(|s| !s.is_empty()).count()
}

struct ResolvedDest {
    rel: String,
    target: PathBuf,
    replace: bool,
}

/// Copia cada archivo a su destino. Si algo falla, se deshace lo hecho.
pub fn install(mods: &Path, items: &[InstallItem], backup_root: &Path) -> EditResult<InstallOutcome> {
    validate_install_items(mods, items)?;
    let mut out = InstallOutcome::default();
    let mut dir: Option<PathBuf> = None;
    for it in items {
        let Some(dest) = resolve_destination(mods, it, &out.created) else {
            out.skipped += 1;
            continue;
        };
        match copy_into_mods(&it.from, &dest, backup_root, &mut dir, &mut out.replaced) {
            Ok(n) => {
                out.bytes += n;
                out.created.push(dest.rel);
            }
            Err(e) => {
                let _ = crate::edit::undo_change(mods, &out.replaced, &out.created, backup_root);
                return Err(e.into());
            }
        }
    }
    Ok(out)
}

fn validate_install_items(mods: &Path, items: &[InstallItem]) -> EditResult<()> {
    for it in items {
        if !is_safe_file_name(&it.name) {
            return Err(other(format!("nombre no permitido: {}", it.name)));
        }
        if !it.folder.is_empty() && (!is_safe_rel_path(&it.folder) || safe_join(mods, &it.folder).is_none()) {
            return Err(other(format!("carpeta no permitida: {}", it.folder)));
        }
        // Ni enlaces en el camino: escribirían fuera de Mods.
        crate::history::target(mods, &rel_join(&it.folder, &it.name))?;
        if FileKind::of(&it.name) == FileKind::Script && depth(&it.folder) > crate::SCRIPT_MAX_DEPTH {
            return Err(other(format!("{}: el juego no carga scripts a más de {} carpeta dentro de Mods", it.name, crate::SCRIPT_MAX_DEPTH)));
        }
    }
    Ok(())
}

fn resolve_destination(mods: &Path, it: &InstallItem, created: &[String]) -> Option<ResolvedDest> {
    let mut rel = rel_join(&it.folder, &it.name);
    let mut target = mods.join(&rel);
    let mut replace = false;
    if target.exists() {
        // Dos archivos de la misma tanda con el mismo destino: el segundo no reemplaza al
        // primero, porque lo que se guarda en la copia tiene que ser lo que ya estaba en Mods.
        let lower = rel.to_lowercase();
        let on_existing = match it.on_existing {
            OnExisting::Replace if created.iter().any(|c| c.to_lowercase() == lower) => OnExisting::KeepBoth,
            other => other,
        };
        match on_existing {
            OnExisting::Skip => return None,
            OnExisting::KeepBoth => {
                // Sin extensión no se agrega el punto: Windows no acepta nombres que terminen así.
                let (stem, ext) = it.name.rfind('.').map_or((it.name.as_str(), ""), |dot| it.name.split_at(dot));
                let mut n = 2;
                while target.exists() {
                    rel = rel_join(&it.folder, &format!("{stem} ({n}){ext}"));
                    target = mods.join(&rel);
                    n += 1;
                }
            }
            OnExisting::Replace => replace = true,
        }
    }
    Some(ResolvedDest { rel, target, replace })
}

fn copy_into_mods(
    from: &Path,
    dest: &ResolvedDest,
    backup_root: &Path,
    dir: &mut Option<PathBuf>,
    replaced: &mut Vec<(String, PathBuf)>,
) -> std::io::Result<u64> {
    // El nuevo se arma completo al lado y recién entonces sale el original.
    let mut tmp = dest.target.as_os_str().to_owned();
    tmp.push(".modshelf-tmp");
    let tmp = PathBuf::from(tmp);
    let step = (|| -> std::io::Result<u64> {
        if let Some(d) = dest.target.parent() {
            std::fs::create_dir_all(d)?;
        }
        let n = std::fs::copy(from, &tmp)?;
        if dest.replace {
            let d = dir.get_or_insert_with(|| crate::edit::new_backup_dir(backup_root));
            let b = crate::edit::rel_in(d, &dest.rel);
            crate::edit::move_file(&dest.target, &b)?;
            replaced.push((dest.rel.clone(), b));
        }
        std::fs::rename(&tmp, &dest.target)?;
        Ok(n)
    })();
    if step.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    step
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join("s4core-install").join(name);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in files {
            z.start_file(*name, opts).unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
    }

    #[test]
    fn stages_zip_and_loose_files() {
        let d = dir("stage");
        let zip_path = d.join("MiMod.zip");
        make_zip(&zip_path, &[("MiMod/MiMod.ts4script", b"py"), ("MiMod/MiMod.package", b"DBPF"), ("LEEME.txt", b"hola")]);
        let loose = d.join("Pelo.package");
        std::fs::write(&loose, b"DBPF").unwrap();
        let s = stage(&[zip_path, loose.clone()], &d.join("staging"), &Tools::default()).unwrap();
        let mut got: Vec<(usize, &str, FileKind)> = s.iter().map(|x| (x.source, x.inner.as_str(), x.kind)).collect();
        got.sort();
        assert_eq!(
            got,
            vec![
                (0, "LEEME.txt", FileKind::Other),
                (0, "MiMod/MiMod.package", FileKind::Package),
                (0, "MiMod/MiMod.ts4script", FileKind::Script),
                (1, "Pelo.package", FileKind::Package),
            ]
        );
        assert_eq!(s.iter().find(|x| x.source == 1).unwrap().path, loose);
    }

    #[test]
    fn zip_slip_is_refused() {
        let d = dir("slip");
        let zip_path = d.join("malo.zip");
        make_zip(&zip_path, &[("../../fuera.package", b"x")]);
        assert!(stage(&[zip_path], &d.join("staging"), &Tools::default()).is_err());
        assert!(!d.join("fuera.package").exists());
    }

    #[test]
    fn install_replaces_keeps_both_and_undo_restores() {
        let d = dir("install");
        let mods = d.join("Mods");
        std::fs::create_dir_all(mods.join("CC")).unwrap();
        std::fs::write(mods.join("CC").join("Viejo.package"), b"version 1").unwrap();
        std::fs::write(mods.join("CC").join("Dos.package"), b"otro").unwrap();
        let src = d.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("Viejo.package"), b"version 2").unwrap();
        std::fs::write(src.join("Dos.package"), b"nuevo").unwrap();
        std::fs::write(src.join("Mod.ts4script"), b"py").unwrap();
        let items = vec![
            InstallItem { from: src.join("Viejo.package"), folder: "CC".into(), name: "Viejo.package".into(), on_existing: OnExisting::Replace },
            InstallItem { from: src.join("Dos.package"), folder: "CC".into(), name: "Dos.package".into(), on_existing: OnExisting::KeepBoth },
            InstallItem { from: src.join("Mod.ts4script"), folder: "Mod".into(), name: "Mod.ts4script".into(), on_existing: OnExisting::Replace },
        ];
        let r = install(&mods, &items, &d.join("bk")).unwrap();
        assert_eq!(std::fs::read(mods.join("CC/Viejo.package")).unwrap(), b"version 2");
        assert_eq!(std::fs::read(mods.join("CC/Dos (2).package")).unwrap(), b"nuevo");
        // Un archivo sin extensión también puede quedar al lado del que ya estaba
        std::fs::write(mods.join("CC/LEEME"), b"viejo").unwrap();
        let no_ext = [InstallItem { from: src.join("Dos.package"), folder: "CC".into(), name: "LEEME".into(), on_existing: OnExisting::KeepBoth }];
        install(&mods, &no_ext, &d.join("bk")).unwrap();
        assert_eq!(std::fs::read(mods.join("CC/LEEME (2)")).unwrap(), b"nuevo");
        assert_eq!(r.created.len(), 3);
        assert_eq!(r.replaced.len(), 1);
        crate::edit::undo_change(&mods, &r.replaced, &r.created, &d.join("bk")).unwrap();
        assert_eq!(std::fs::read(mods.join("CC/Viejo.package")).unwrap(), b"version 1");
        assert!(!mods.join("CC/Dos (2).package").exists());
        assert!(!mods.join("Mod/Mod.ts4script").exists());
        assert_eq!(std::fs::read(mods.join("CC/Dos.package")).unwrap(), b"otro");
        assert!(!mods.join("Mod").exists()); // la carpeta creada se borra al deshacer
        assert!(mods.join("CC").exists());
    }

    #[test]
    fn same_destination_twice_never_loses_the_original() {
        let d = dir("twice");
        let mods = d.join("Mods");
        std::fs::create_dir_all(mods.join("CC")).unwrap();
        std::fs::write(mods.join("CC/x.package"), b"ORIGINAL").unwrap();
        let mut items = Vec::new();
        for (sub, name, data) in [("a", "x.package", "v1"), ("b", "X.package", "v2")] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
            std::fs::write(d.join(sub).join(name), data).unwrap();
            items.push(InstallItem { from: d.join(sub).join(name), folder: "CC".into(), name: name.into(), on_existing: OnExisting::Replace });
        }
        let r = install(&mods, &items, &d.join("bk")).unwrap();
        assert_eq!(std::fs::read(mods.join("CC/x.package")).unwrap(), b"v1");
        assert_eq!(std::fs::read(mods.join("CC/X (2).package")).unwrap(), b"v2");
        assert_eq!(r.created, [r"CC\x.package", r"CC\X (2).package"]);
        assert_eq!(r.replaced.len(), 1);
        assert_eq!(std::fs::read(&r.replaced[0].1).unwrap(), b"ORIGINAL");
        crate::edit::undo_change(&mods, &r.replaced, &r.created, &d.join("bk")).unwrap();
        assert_eq!(std::fs::read(mods.join("CC/x.package")).unwrap(), b"ORIGINAL");
        assert!(!mods.join("CC/X (2).package").exists());
    }

    #[test]
    fn a_failed_replacement_never_moves_the_original() {
        let d = dir("failed_replace");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("x.package"), b"ORIGINAL").unwrap();
        let item = |from: PathBuf| InstallItem { from, folder: String::new(), name: "x.package".into(), on_existing: OnExisting::Replace };

        // El nuevo no se puede leer: el original ni se movió (no hay carpeta de copias).
        assert!(install(&mods, &[item(d.join("no-esta.package"))], &d.join("bk")).is_err());
        assert_eq!(std::fs::read(mods.join("x.package")).unwrap(), b"ORIGINAL");
        assert!(!d.join("bk").exists());

        // El original está tomado por otro programa: no queda el temporal en Mods.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            std::fs::write(d.join("nuevo.package"), b"v2").unwrap();
            let held = std::fs::OpenOptions::new().read(true).share_mode(1 | 2).open(mods.join("x.package")).unwrap();
            assert!(install(&mods, &[item(d.join("nuevo.package"))], &d.join("bk")).is_err());
            drop(held);
            assert_eq!(std::fs::read(mods.join("x.package")).unwrap(), b"ORIGINAL");
            assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 1);
        }
    }

    #[cfg(windows)]
    #[test]
    fn links_inside_mods_are_refused() {
        let d = dir("links");
        let (mods, outside) = (d.join("Mods"), d.join("Afuera"));
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(d.join("x.package"), b"nuevo").unwrap();
        // Una junction se crea sin permisos de administrador.
        let ok = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(mods.join("CC")).arg(&outside).output().unwrap();
        assert!(ok.status.success());
        let item = InstallItem { from: d.join("x.package"), folder: "CC".into(), name: "x.package".into(), on_existing: OnExisting::Replace };
        assert!(install(&mods, &[item], &d.join("bk")).is_err());
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
        std::fs::remove_dir(mods.join("CC")).unwrap();
    }

    #[test]
    fn deep_scripts_are_refused() {
        let d = dir("deep");
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(d.join("m.ts4script"), b"py").unwrap();
        let items = vec![InstallItem { from: d.join("m.ts4script"), folder: "A\\B".into(), name: "m.ts4script".into(), on_existing: OnExisting::Skip }];
        assert!(install(&mods, &items, &d.join("bk")).is_err());
        assert!(!mods.join("A").exists());
    }

    #[test]
    fn reserved_windows_names_are_rejected() {
        for bad in ["CON.package", "nul", "AUX.ts4script", "com1.package", "LPT9", "con .package"] {
            assert!(is_reserved_windows_name(bad), "should reject {bad}");
            assert!(!is_safe_file_name(bad), "should reject {bad}");
        }
        assert!(is_safe_file_name("Pelo_Largo (2).package"));
        assert!(!is_safe_file_name("malo."));
        assert!(!is_safe_file_name("malo "));
    }

    #[test]
    fn traversal_and_bad_rel_paths_are_rejected() {
        for bad in ["../x.package", "a/../../b.package", r"C:\x.package", "a:b.package", "a//b.package", "/abs.package", "CON\\x.package"] {
            assert!(!is_safe_rel_path(bad), "should reject {bad}");
        }
        assert!(is_safe_rel_path(r"10a Personal CAS\1 Female Clothing\Mod.package"));
        assert!(safe_join(Path::new("C:\\Mods"), "CON.package").is_none());
        assert!(safe_join(Path::new("C:\\Mods"), "a\\..\\b.package").is_none());
    }
}
