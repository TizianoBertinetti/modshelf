//! `s4mod`: inspección de archivos `.package` desde la terminal.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};
use dbpf::{
    age_gender_labels, body_type_name, parse_casp, type_by_tag, type_info, CasPart, Compression, Package, ResourceKey,
    CASP_TYPE, CAS_THUMB_TYPE,
};

#[derive(Parser)]
#[command(name = "s4mod", version, about = "Herramientas para mods de Los Sims 4")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Resumen de un .package: cantidad de recursos, tipos y compresión.
    Info { file: PathBuf },
    /// Lista los recursos de un .package.
    List {
        file: PathBuf,
        /// Mostrar solo un tipo (etiqueta como CASP o número hexadecimal como 034AEECB).
        #[arg(short, long)]
        r#type: Option<String>,
    },
    /// Extrae (descomprimidos) los recursos de un tipo a una carpeta.
    Extract {
        file: PathBuf,
        /// Tipo a extraer (etiqueta o id hexadecimal).
        #[arg(short, long)]
        r#type: String,
        /// Carpeta de destino.
        #[arg(short, long)]
        out: PathBuf,
        /// Máximo de recursos a extraer.
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Lee (y descomprime) todos los recursos de los .package de una carpeta o archivo.
    Verify {
        paths: Vec<PathBuf>,
        /// Solo leer cabecera e índice, sin descomprimir los recursos.
        #[arg(long)]
        index_only: bool,
    },
    /// Lee las partes de CAS (CASP) y muestra nombre, tipo, swatches y recursos que usan.
    Items {
        paths: Vec<PathBuf>,
        /// Cuántos ítems mostrar por archivo (0 = solo el resumen).
        #[arg(long, default_value_t = 15)]
        show: usize,
    },
    /// Escanea la carpeta Mods: ítems por archivo, conflictos y scripts mal ubicados.
    Scan {
        mods: PathBuf,
        /// Archivo de caché (se crea si no existe).
        #[arg(long)]
        cache: Option<PathBuf>,
        /// Archivos que se leen a la vez (por defecto, según los núcleos).
        #[arg(long)]
        workers: Option<usize>,
    },
    /// Decodifica una textura (por clave TTTTTTTT:GGGGGGGG:IIIIIIIIIIIIIIII) y la guarda como PNG.
    Tex { file: PathBuf, key: String, out: PathBuf },
    /// Busca partes de CAS por nombre en uno o más archivos (por ejemplo, los del juego).
    FindCasp {
        paths: Vec<PathBuf>,
        /// Texto a buscar en el nombre (sin distinguir mayúsculas). Se puede repetir.
        #[arg(long = "name")]
        names: Vec<String>,
    },
    /// Prueba la lectura 3D: malla y textura principal de los primeros CASP de un archivo.
    Render {
        file: PathBuf,
        #[arg(long, default_value_t = 5)]
        limit: usize,
        /// Carpeta donde guardar las texturas como PNG.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Solo los CASP cuyo nombre contiene este texto.
        #[arg(long)]
        name: Option<String>,
    },
    /// Familias, terrenos y habitaciones de la carpeta Tray, con el CC de Mods que usa cada una.
    Tray {
        tray: PathBuf,
        mods: PathBuf,
        /// Caché del escaneo de Mods.
        #[arg(long)]
        cache: Option<PathBuf>,
        /// Ítems a mostrar por entrada.
        #[arg(long, default_value_t = 5)]
        show: usize,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Info { file } => info(&file),
        Command::List { file, r#type } => list(&file, r#type.as_deref()),
        Command::Extract { file, r#type, out, limit } => extract(&file, &r#type, &out, limit),
        Command::Verify { paths, index_only } => verify(&paths, index_only),
        Command::Items { paths, show } => items(&paths, show),
        Command::Scan { mods, cache, workers } => scan(&mods, cache.as_deref(), workers),
        Command::Tray { tray, mods, cache, show } => tray_cmd(&tray, &mods, cache.as_deref(), show),
        Command::Render { file, limit, out, name } => render_cmd(&file, limit, out.as_deref(), name.as_deref()),
        Command::FindCasp { paths, names } => find_casp(&paths, &names),
        Command::Tex { file, key, out } => tex_cmd(&file, &key, &out),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn type_label(type_id: u32) -> String {
    match type_info(type_id) {
        Some(t) => t.tag.to_string(),
        None => format!("{type_id:08X}"),
    }
}

fn human(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = bytes as f64;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", UNITS[unit])
    }
}

fn info(file: &Path) -> dbpf::Result<ExitCode> {
    let pkg = Package::open(file)?;
    let entries = pkg.entries();
    println!("Archivo:   {}", file.display());
    println!("Tamaño:    {}", human(pkg.file_len()));
    println!("Recursos:  {}", entries.len());

    let mut by_type: BTreeMap<u32, (usize, u64)> = BTreeMap::new();
    let mut by_comp: BTreeMap<&str, usize> = BTreeMap::new();
    for e in entries {
        let slot = by_type.entry(e.key.type_id).or_default();
        slot.0 += 1;
        slot.1 += e.disk_size as u64;
        *by_comp.entry(e.compression.label()).or_default() += 1;
    }

    println!("\nCompresión:");
    for (label, n) in &by_comp {
        println!("  {label:<11} {n:>7}");
    }

    let mut types: Vec<_> = by_type.into_iter().collect();
    types.sort_by_key(|t| std::cmp::Reverse(t.1 .1));
    println!("\n{:<10} {:<34} {:>8} {:>11}", "Tipo", "Descripción", "Cant.", "Tamaño");
    for (type_id, (count, size)) in types {
        let (tag, name) = match type_info(type_id) {
            Some(t) => (t.tag.to_string(), t.name),
            None => (format!("{type_id:08X}"), "(desconocido)"),
        };
        println!("{tag:<10} {name:<34} {count:>8} {:>11}", human(size));
    }
    Ok(ExitCode::SUCCESS)
}

/// Acepta una etiqueta conocida (`CASP`) o un id de 8 dígitos hexadecimales (`034AEECB`).
fn parse_type_filter(filter: &str) -> Option<u32> {
    let hex = filter.trim_start_matches("0x").trim_start_matches("0X");
    if hex.len() == 8 {
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            return Some(v);
        }
    }
    type_by_tag(filter)
}

fn list(file: &Path, type_filter: Option<&str>) -> dbpf::Result<ExitCode> {
    let wanted = match type_filter {
        Some(f) => match parse_type_filter(f) {
            Some(id) => Some(id),
            None => {
                eprintln!("tipo desconocido: {f}");
                return Ok(ExitCode::FAILURE);
            }
        },
        None => None,
    };
    let pkg = Package::open(file)?;
    println!(
        "{:<6} {:<35} {:<10} {:>11} {:>11}",
        "Tipo", "Clave (T:G:I)", "Compr.", "En disco", "Real"
    );
    let mut shown = 0;
    for e in pkg.entries() {
        if wanted.is_some_and(|w| w != e.key.type_id) {
            continue;
        }
        shown += 1;
        println!(
            "{:<6} {:<35} {:<10} {:>11} {:>11}",
            type_label(e.key.type_id),
            e.key.to_string(),
            e.compression.label(),
            human(e.disk_size as u64),
            human(e.mem_size as u64)
        );
    }
    println!("\n{shown} recursos");
    Ok(ExitCode::SUCCESS)
}

fn extract(file: &Path, type_filter: &str, out: &Path, limit: usize) -> dbpf::Result<ExitCode> {
    let Some(wanted) = parse_type_filter(type_filter) else {
        eprintln!("tipo desconocido: {type_filter}");
        return Ok(ExitCode::FAILURE);
    };
    std::fs::create_dir_all(out)?;
    let mut pkg = Package::open(file)?;
    let entries: Vec<_> = pkg
        .entries()
        .iter()
        .filter(|e| e.key.type_id == wanted)
        .take(limit)
        .cloned()
        .collect();
    for e in &entries {
        let data = pkg.read(e)?;
        let name = e.key.to_string().replace(':', "_") + ".bin";
        std::fs::write(out.join(&name), data)?;
    }
    println!("{} recursos extraídos en {}", entries.len(), out.display());
    Ok(ExitCode::SUCCESS)
}

fn collect_packages(path: &Path, out: &mut Vec<PathBuf>) {
    if path.is_dir() {
        let Ok(read) = std::fs::read_dir(path) else {
            eprintln!("no se pudo leer la carpeta {}", path.display());
            return;
        };
        let mut children: Vec<_> = read.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        children.sort();
        for child in children {
            collect_packages(&child, out);
        }
    } else if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("package"))
    {
        out.push(path.to_path_buf());
    }
}

fn verify(paths: &[PathBuf], index_only: bool) -> dbpf::Result<ExitCode> {
    let mut files = Vec::new();
    for p in paths {
        collect_packages(p, &mut files);
    }
    let start = Instant::now();
    let (mut ok_files, mut bad_files, mut resources, mut bytes) = (0usize, 0usize, 0usize, 0u64);
    let mut comp_counts: BTreeMap<&str, usize> = BTreeMap::new();

    for file in &files {
        let result = (|| -> dbpf::Result<()> {
            let mut pkg = Package::open(file)?;
            bytes += pkg.file_len();
            let entries = pkg.entries().to_vec();
            for e in &entries {
                *comp_counts.entry(e.compression.label()).or_default() += 1;
                if !index_only && e.compression != Compression::Deleted {
                    pkg.read(e).map_err(|err| {
                        dbpf::Error::BadIndex(format!("recurso {}: {err}", e.key))
                    })?;
                }
            }
            resources += entries.len();
            Ok(())
        })();
        match result {
            Ok(()) => ok_files += 1,
            Err(e) => {
                bad_files += 1;
                println!("FALLA  {}\n       {e}", file.display());
            }
        }
    }

    println!(
        "\n{} archivos ({}), {} recursos, en {:.1}s",
        files.len(),
        human(bytes),
        resources,
        start.elapsed().as_secs_f64()
    );
    println!("Correctos: {ok_files}   Con errores: {bad_files}");
    let comp: Vec<String> = comp_counts.iter().map(|(k, v)| format!("{k}={v}")).collect();
    println!("Compresión: {}", comp.join(", "));
    Ok(if bad_files == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}

#[derive(Default)]
struct ItemStats {
    casps: usize,
    errors: usize,
    fully_parsed: usize,
    refs: usize,
    refs_known_type: usize,
    refs_in_package: usize,
    with_thumb: usize,
    versions: BTreeMap<u32, (usize, usize)>,
    /// (versión, bytes sin leer) → cantidad.
    gaps: BTreeMap<(u32, isize), usize>,
    first_errors: Vec<String>,
}

fn items(paths: &[PathBuf], show: usize) -> dbpf::Result<ExitCode> {
    let mut files = Vec::new();
    for p in paths {
        collect_packages(p, &mut files);
    }
    let start = Instant::now();
    let mut st = ItemStats::default();
    for file in &files {
        match Package::open(file) {
            Ok(pkg) => st.read_package(file, pkg, show),
            Err(e) => println!("FALLA  {}: {e}", file.display()),
        }
    }
    println!("\n{} archivos, {} CASP en {:.1}s", files.len(), st.casps, start.elapsed().as_secs_f64());
    st.print();
    Ok(ExitCode::SUCCESS)
}

impl ItemStats {
    /// Lee las piezas de CAS de un archivo; las primeras `show` se detallan en pantalla.
    fn read_package(&mut self, file: &Path, mut pkg: Package, show: usize) {
        let keys: HashSet<ResourceKey> = pkg.entries().iter().map(|e| e.key).collect();
        let of_type = |t: u32| pkg.entries().iter().filter(move |e| e.key.type_id == t);
        let thumbs: HashSet<u64> = of_type(CAS_THUMB_TYPE).map(|e| e.key.instance).collect();
        let casps: Vec<_> = of_type(CASP_TYPE).cloned().collect();
        if casps.is_empty() {
            return;
        }
        if show > 0 {
            println!("\n{} ({} CASP)", file.display(), casps.len());
        }
        let mut shown = 0;
        for e in &casps {
            self.casps += 1;
            match pkg.read(e).map_err(|x| x.to_string()).and_then(|d| parse_casp(&d).map_err(|x| x.to_string())) {
                Ok(part) => {
                    let has_thumb = thumbs.contains(&e.key.instance);
                    self.count(&part, &keys, has_thumb);
                    if shown < show {
                        shown += 1;
                        print_part(&part, has_thumb);
                    }
                }
                Err(err) => {
                    self.errors += 1;
                    if self.first_errors.len() < 10 {
                        self.first_errors.push(format!("{} {}: {err}", file.display(), e.key));
                    }
                }
            }
        }
    }

    fn count(&mut self, part: &CasPart, in_package: &HashSet<ResourceKey>, has_thumb: bool) {
        if let Some(gap) = part.unread_bytes {
            *self.gaps.entry((part.version, gap)).or_default() += 1;
        }
        let complete = usize::from(part.fully_parsed);
        let version = self.versions.entry(part.version).or_default();
        version.0 += 1;
        version.1 += complete;
        self.fully_parsed += complete;
        self.with_thumb += usize::from(has_thumb);
        self.refs += part.tgi_list.len();
        self.refs_known_type += part.tgi_list.iter().filter(|k| type_info(k.type_id).is_some()).count();
        self.refs_in_package += part.tgi_list.iter().filter(|k| in_package.contains(k)).count();
    }

    fn print(&self) {
        let pct = |a: usize, b: usize| if b == 0 { 0.0 } else { a as f64 * 100.0 / b as f64 };
        println!("  Con error:          {}", self.errors);
        println!("  Leídos completos:   {} ({:.1}%)", self.fully_parsed, pct(self.fully_parsed, self.casps));
        println!("  Con miniatura:      {} ({:.1}%)", self.with_thumb, pct(self.with_thumb, self.casps));
        println!("  Referencias:        {}", self.refs);
        println!("    de tipo conocido: {:.1}%", pct(self.refs_known_type, self.refs));
        println!("    en el mismo archivo: {:.1}%", pct(self.refs_in_package, self.refs));
        println!("  Versiones (total / completos):");
        for (ver, (n, ok)) in &self.versions {
            println!("    v{ver:<4} {n:>7} / {ok:>7}");
        }
        println!("  Bytes sin leer por versión (los 20 casos más comunes):");
        let mut gaps: Vec<_> = self.gaps.iter().collect();
        gaps.sort_by_key(|g| std::cmp::Reverse(*g.1));
        for ((ver, gap), n) in gaps.into_iter().take(20) {
            println!("    v{ver:<4} {gap:>6} bytes  ×{n}");
        }
        for e in &self.first_errors {
            println!("  ERROR {e}");
        }
    }
}

fn print_part(part: &CasPart, has_thumb: bool) {
    let (ages, gender) = age_gender_labels(part.age_gender);
    let refs: Vec<String> = part.tgi_list.iter().map(|k| type_label(k.type_id)).collect();
    println!(
        "  {:<48} {:<17} {:<10} sw={:<3} v{} {} {}\n      edades: {}  refs: {}",
        part.name,
        body_type_name(part.body_type),
        gender,
        part.swatch_colors.len(),
        part.version,
        if part.fully_parsed { "ok" } else { "PARCIAL" },
        if has_thumb { "miniatura" } else { "sin miniatura" },
        ages.join(", "),
        refs.join(" ")
    );
}

fn scan(mods: &Path, cache: Option<&Path>, workers: Option<usize>) -> dbpf::Result<ExitCode> {
    use s4core::ItemKind;
    let start = Instant::now();
    let last = std::sync::atomic::AtomicUsize::new(0);
    let lib = s4core::scan_with(mods, cache, workers.unwrap_or_else(s4core::default_workers), &|done, total| {
        // Un aviso cada 10%.
        let step = done * 10 / total.max(1);
        if last.fetch_max(step, std::sync::atomic::Ordering::Relaxed) < step {
            eprint!("\r  {done}/{total}");
        }
    });
    eprintln!();
    let items: Vec<_> = lib.packages.iter().flat_map(|p| &p.index.items).collect();
    let cas = items.iter().filter(|i| i.kind == ItemKind::Cas).count();
    let swatches: usize = items.iter().filter(|i| i.kind == ItemKind::Cas).map(|i| i.swatches.len()).sum();
    let thumbs = items.iter().filter(|i| i.thumbnail.is_some()).count();
    let errors: Vec<_> = lib.packages.iter().filter(|p| p.index.error.is_some()).collect();
    println!(
        "{} archivos .package ({} leídos, el resto de la caché) en {:.1}s",
        lib.packages.len(),
        lib.reindexed,
        start.elapsed().as_secs_f64()
    );
    if let Some(e) = &lib.cache_error {
        println!("No se pudo guardar la caché: {e}");
    }
    println!("Ítems de CAS: {cas} ({swatches} swatches)   Objetos: {}", items.len() - cas);
    println!("Con miniatura: {thumbs} ({:.1}%)", thumbs as f64 * 100.0 / items.len().max(1) as f64);
    let loose: usize = lib.packages.iter().flat_map(|p| p.index.loose.values()).map(|&n| n as usize).sum();
    println!("Recursos sueltos (tuning, textos, etc.): {loose}");

    let mut cats: BTreeMap<&str, usize> = BTreeMap::new();
    for i in items.iter().filter(|i| i.kind == ItemKind::Cas) {
        *cats.entry(body_type_name(i.body_type)).or_default() += 1;
    }
    let mut cats: Vec<_> = cats.into_iter().collect();
    cats.sort_by_key(|c| std::cmp::Reverse(c.1));
    println!("Categorías: {}", cats.iter().map(|(c, n)| format!("{c} {n}")).collect::<Vec<_>>().join(", "));

    let keys: usize = lib.conflicts.iter().map(|c| c.keys.len()).sum();
    println!("\nConflictos: {} grupos de archivos, {keys} claves", lib.conflicts.len());
    let mut worst: Vec<_> = lib.conflicts.iter().collect();
    worst.sort_by_key(|c| std::cmp::Reverse(c.keys.len()));
    for c in worst.iter().take(8) {
        let mut types: BTreeMap<String, usize> = BTreeMap::new();
        for k in &c.keys {
            *types.entry(type_label(k.type_id)).or_default() += 1;
        }
        println!("  {} claves ({})", c.keys.len(), types.iter().map(|(t, n)| format!("{t} {n}")).collect::<Vec<_>>().join(", "));
        for &p in &c.packages {
            println!("      {}", lib.packages[p].rel);
        }
    }

    let deep: Vec<_> = lib.scripts.iter().filter(|s| s.depth > s4core::SCRIPT_MAX_DEPTH).collect();
    println!("\nScripts: {} ({} demasiado profundos)", lib.scripts.len(), deep.len());
    for s in deep.iter().take(10) {
        println!("  {} (nivel {})", s.rel, s.depth);
    }
    for p in errors.iter().take(10) {
        println!("ERROR {}: {}", p.rel, p.index.error.as_deref().unwrap_or(""));
    }
    Ok(ExitCode::SUCCESS)
}
fn tray_cmd(tray: &Path, mods: &Path, cache: Option<&Path>, show: usize) -> dbpf::Result<ExitCode> {
    use s4core::tray;
    let t = Instant::now();
    let lib = s4core::scan(mods, cache, &|_, _| {});
    let scan_ms = t.elapsed().as_millis();
    let t = Instant::now();
    let entries = tray::list_tray(tray);
    let instances = tray::item_instances(&lib);
    let finder = tray::RefFinder::new(&instances);
    let mut used_any = std::collections::HashSet::new();
    let mut with_cc = 0;
    for e in &entries {
        let refs = finder.in_entry(tray, e);
        let used = tray::items_used(&refs, &instances);
        if !used.is_empty() {
            with_cc += 1;
        }
        used_any.extend(used.iter().copied());
        println!("{:<32} {:?}, {} Sims, {} ítems de CC{}", e.name, e.kind, e.sims.len(), used.len(), e.error.as_deref().map(|x| format!(" (error: {x})")).unwrap_or_default());
        for &(p, i) in used.iter().take(show) {
            let it = &lib.packages[p].index.items[i];
            println!("    {} — {}", it.title, lib.packages[p].rel);
        }
    }
    let total: usize = lib.packages.iter().map(|p| p.index.items.len()).sum();
    println!(
        "\n{} entradas ({} con CC). {} de {} ítems de Mods aparecen en alguna. Escaneo {} ms, Tray {} ms.",
        entries.len(),
        with_cc,
        used_any.len(),
        total,
        scan_ms,
        t.elapsed().as_millis()
    );
    Ok(ExitCode::SUCCESS)
}
fn render_cmd(file: &Path, limit: usize, out: Option<&Path>, filter: Option<&str>) -> dbpf::Result<ExitCode> {
    let mut pkg = dbpf::Package::open(file)?;
    let entries: Vec<dbpf::IndexEntry> = pkg.entries().to_vec();
    let by_key: std::collections::HashMap<dbpf::ResourceKey, dbpf::IndexEntry> = entries.iter().map(|e| (e.key, e.clone())).collect();
    let (mut ok_mesh, mut ok_tex, mut total) = (0, 0, 0);
    for e in entries.iter().filter(|e| e.key.type_id == dbpf::CASP_TYPE) {
        let Ok(part) = pkg.read(e).map_err(|_| ()).and_then(|d| dbpf::parse_casp(&d).map_err(|_| ())) else { continue };
        if filter.is_some_and(|f| !part.name.to_ascii_lowercase().contains(&f.to_ascii_lowercase())) {
            continue;
        }
        total += 1;
        if total <= limit {
            let tex: Vec<String> = part.tgi_list.iter().enumerate().filter(|(_, k)| k.type_id != dbpf::GEOM_TYPE).map(|(i, k)| format!("{i}:{:08X}", k.type_id)).collect();
            println!("  v{} difusa {:?} sombra {:?} normal {:?} especular {:?} completo {} lista [{}]", part.version, part.diffuse_key, part.shadow_key, part.normal_key, part.specular_key, part.fully_parsed, tex.join(" "));
        }
        let show = total <= limit;
        let t = Instant::now();
        let meshes = part.best_meshes();
        let mut tris = 0;
        let mut verts = 0;
        let mut mesh_err = None;
        for k in &meshes {
            match by_key.get(k).map(|x| pkg.read(x)) {
                Some(Ok(d)) => match dbpf::parse_geom(&d) {
                    Ok(m) => {
                        verts += m.positions.len();
                        tris += m.indices.len() / 3;
                    }
                    Err(err) => mesh_err = Some(err.to_string()),
                },
                _ => mesh_err = Some(format!("malla {k} no está en el archivo")),
            }
        }
        if mesh_err.is_none() && !meshes.is_empty() {
            ok_mesh += 1;
        }
        let tex = part.diffuse().map(|k| match by_key.get(&k).map(|x| pkg.read(x)) {
            Some(Ok(d)) => dbpf::decode_texture(k.type_id, &d).map_err(|e| format!("{k}: {e}")),
            _ => Err(format!("{k} no está en el archivo")),
        });
        if let Some(Ok(img)) = &tex {
            ok_tex += 1;
            if let (Some(dir), true) = (out, show) {
                std::fs::create_dir_all(dir)?;
                let name: String = part.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).take(60).collect();
                std::fs::write(dir.join(format!("{total:03}_{name}.png")), dbpf::encode_png(img))?;
            }
        }
        if show {
            println!(
                "{} (v{}): {} LOD, {} malla(s), {} vértices, {} triángulos{} | textura: {} | {} ms",
                part.name,
                part.version,
                part.lods.len(),
                meshes.len(),
                verts,
                tris,
                mesh_err.map(|e| format!(" ERROR {e}")).unwrap_or_default(),
                match &tex {
                    Some(Ok(i)) => format!("{}x{}", i.width, i.height),
                    Some(Err(e)) => format!("ERROR {e}"),
                    None => "ninguna".into(),
                },
                t.elapsed().as_millis()
            );
        }
    }
    println!("\n{total} CASP: {ok_mesh} con malla legible, {ok_tex} con textura legible.");
    Ok(ExitCode::SUCCESS)
}

fn find_casp(paths: &[PathBuf], names: &[String]) -> dbpf::Result<ExitCode> {
    let wanted: Vec<String> = names.iter().map(|n| n.to_ascii_lowercase()).collect();
    let t = Instant::now();
    let mut seen = 0usize;
    for path in paths {
        let Ok(mut pkg) = dbpf::Package::open(path) else { continue };
        let casps: Vec<dbpf::IndexEntry> = pkg.entries().iter().filter(|e| e.key.type_id == dbpf::CASP_TYPE).cloned().collect();
        let mut casps = casps;
        casps.sort_by_key(|e| e.offset);
        for e in casps {
            seen += 1;
            let Ok(part) = pkg.read(&e).map_err(|_| ()).and_then(|d| dbpf::parse_casp(&d).map_err(|_| ())) else { continue };
            let lower = part.name.to_ascii_lowercase();
            if wanted.iter().any(|w| lower.contains(w.as_str())) {
                println!(
                    "{}\t{}\tbody {}\tedad/género {:#06X}\tmallas {}\ttextura {}\t{}",
                    part.name,
                    e.key,
                    part.body_type,
                    part.age_gender,
                    part.best_meshes().len(),
                    part.diffuse().map(|k| k.to_string()).unwrap_or_default(),
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
            }
        }
    }
    eprintln!("{seen} CASP revisados en {} s", t.elapsed().as_secs());
    Ok(ExitCode::SUCCESS)
}
fn tex_cmd(file: &Path, key: &str, out: &Path) -> dbpf::Result<ExitCode> {
    let k: Vec<u64> = key.split([':', '/']).filter_map(|x| u64::from_str_radix(x, 16).ok()).collect();
    if k.len() != 3 {
        println!("clave inválida");
        return Ok(ExitCode::FAILURE);
    }
    let key = dbpf::ResourceKey::new(k[0] as u32, k[1] as u32, k[2]);
    let mut pkg = dbpf::Package::open(file)?;
    let e = pkg.entries().iter().find(|e| e.key == key).cloned();
    match e.map(|e| pkg.read(&e)) {
        Some(Ok(d)) => {
            println!("{} bytes, empieza {:02X?}", d.len(), &d[..16.min(d.len())]);
            match dbpf::decode_texture(key.type_id, &d) {
                Ok(img) => {
                    std::fs::write(out, dbpf::encode_png(&dbpf::downscale(img, 512)))?;
                    println!("guardada");
                }
                Err(e) => println!("no se pudo: {e}"),
            }
        }
        _ => println!("no está"),
    }
    Ok(ExitCode::SUCCESS)
}
