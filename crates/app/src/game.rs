//! Archivos del juego instalado: de ahí salen las piezas del cuerpo base (cabeza, torso,
//! piernas y pies desnudos) que se muestran debajo de la ropa en el visor 3D. Solo se leen.

use std::collections::{hash_map::Entry, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

use dbpf::{IndexEntry, Package, ResourceKey, CASP_TYPE};

/// Carpeta de instalación: `MODSHELF_GAME` o la que guarda el instalador en el registro.
pub fn install_dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MODSHELF_GAME") {
        return Some(PathBuf::from(d)).filter(|p| p.is_dir());
    }
    registry_install_dir().filter(|p| p.is_dir())
}

#[cfg(windows)]
fn registry_install_dir() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY};
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, value) = (w("SOFTWARE\\Maxis\\The Sims 4"), w("Install Dir"));
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: búfer y tamaño propios; la API escribe como mucho `size` bytes.
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6432KEY,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if rc != 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(PathBuf::from(String::from_utf16_lossy(&buf[..len]).trim_end_matches(['\\', '/'])))
}

#[cfg(not(windows))]
fn registry_install_dir() -> Option<PathBuf> {
    None
}

/// Paquetes del juego base, los de actualización primero (pisan a los completos).
fn game_packages(dir: &Path) -> Vec<PathBuf> {
    let client = dir.join("Data").join("Client");
    let mut list: Vec<PathBuf> = std::fs::read_dir(&client)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            (n.starts_with("ClientDeltaBuild") || n.starts_with("ClientFullBuild")) && n.ends_with(".package")
        })
        .collect();
    list.sort_by_key(|p| {
        let n = p.file_name().unwrap().to_string_lossy().into_owned();
        (!n.starts_with("ClientDelta"), n)
    });
    list
}

// ---- Índice de partes de CAS de todo el juego (base y packs) ---------------------------

/// Paquetes del juego base y de cada pack (`EPxx`, `GPxx`, `SPxx`, `FPxx`): primero todos los
/// completos y después los de actualización, así al armar el índice los últimos pisan.
fn all_game_packages(dir: &Path) -> Vec<PathBuf> {
    let mut folders = vec![dir.join("Data").join("Client")];
    let mut packs: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            p.is_dir() && n.len() == 4 && ["EP", "GP", "SP", "FP"].iter().any(|x| n.starts_with(x)) && n[2..].chars().all(|c| c.is_ascii_digit())
        })
        .collect();
    packs.sort();
    // Las actualizaciones de cada pack (mallas y partes nuevas o corregidas) van en Delta\<pack>.
    let deltas: Vec<PathBuf> = packs.iter().filter_map(|p| p.file_name().map(|n| dir.join("Delta").join(n))).filter(|p| p.is_dir()).collect();
    folders.extend(packs);
    folders.extend(deltas);
    let mut full = Vec::new();
    let mut delta = Vec::new();
    for f in folders {
        let mut here: Vec<PathBuf> = std::fs::read_dir(&f).into_iter().flatten().flatten().map(|e| e.path()).collect();
        here.sort();
        for p in here {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            if !n.ends_with(".package") {
                continue;
            }
            if n.starts_with("ClientFullBuild") {
                full.push(p);
            } else if n.starts_with("ClientDeltaBuild") {
                delta.push(p);
            }
        }
    }
    full.extend(delta);
    full
}

pub struct GameIndex {
    packages: Vec<PathBuf>,
    /// Instancia de CASP → (paquete, entrada).
    casp: HashMap<u64, (usize, IndexEntry)>,
    /// Mallas y texturas: (clave, paquete), ordenado por clave para buscar rápido sin un mapa grande.
    assets: Vec<(ResourceKey, u16)>,
}

static INDEX: Mutex<Option<Arc<GameIndex>>> = Mutex::new(None);

/// El índice de partes del juego; la primera vez se arma (unos segundos) y queda en memoria.
pub fn game_index() -> Result<Arc<GameIndex>, String> {
    let mut g = INDEX.lock().unwrap();
    if let Some(i) = g.as_ref() {
        return Ok(i.clone());
    }
    let dir = install_dir().ok_or("No se encontró la instalación de Los Sims 4.")?;
    let packages = all_game_packages(&dir);
    if packages.is_empty() {
        return Err("No se encontraron los archivos del juego.".into());
    }
    let mut casp = HashMap::new();
    let mut assets = Vec::new();
    for (i, p) in packages.iter().enumerate() {
        let Ok(pkg) = Package::open(p) else { continue };
        for e in pkg.entries() {
            if e.key.type_id == CASP_TYPE {
                casp.insert(e.key.instance, (i, e.clone()));
            } else if is_asset(e.key.type_id) {
                assets.push((e.key, i as u16));
            }
        }
    }
    // Ordenado por clave y, a igual clave, el último paquete (el que pisa) primero.
    assets.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    assets.dedup_by(|a, b| a.0 == b.0);
    assets.shrink_to_fit();
    let idx = Arc::new(GameIndex { packages, casp, assets });
    *g = Some(idx.clone());
    Ok(idx)
}

impl GameIndex {
    pub fn has_part(&self, inst: u64) -> bool {
        self.casp.contains_key(&inst)
    }

    /// Si el juego trae esa malla o textura (clave exacta).
    pub fn has_asset(&self, key: &ResourceKey) -> bool {
        self.assets.binary_search_by(|a| a.0.cmp(key)).is_ok()
    }
}

/// Paquetes del juego abiertos, con sus mallas y texturas por clave.
type OpenGamePkg = (usize, Package, HashMap<ResourceKey, IndexEntry>);
static OPEN_GAME: Mutex<Vec<OpenGamePkg>> = Mutex::new(Vec::new());

fn is_asset(t: u32) -> bool {
    t == dbpf::GEOM_TYPE || t == dbpf::RLE2_TYPE || t == dbpf::IMG_TYPE || t == CASP_TYPE || t == dbpf::TONE_TYPE || t == dbpf::LRLE_TYPE || t == dbpf::RIG_TYPE || t == dbpf::SMOD_TYPE || t == dbpf::BOND_TYPE || t == dbpf::DMAP_TYPE || t == dbpf::MODL_TYPE || t == dbpf::MLOD_TYPE
}

/// Lee `key` del paquete que lo tiene (según el índice); `near` se prueba primero.
fn read_asset(idx: &GameIndex, near: usize, key: &ResourceKey) -> Option<Vec<u8>> {
    let found = idx.assets.binary_search_by(|a| a.0.cmp(key)).ok().map(|i| idx.assets[i].1 as usize);
    let mut open = OPEN_GAME.lock().unwrap();
    let order: Vec<usize> = match found {
        Some(i) if i != near => vec![near, i],
        _ => vec![near],
    };
    for i in order {
        if !open.iter().any(|o| o.0 == i) {
            let Ok(pkg) = Package::open(&idx.packages[i]) else { continue };
            let map = pkg.entries().iter().filter(|e| is_asset(e.key.type_id)).map(|e| (e.key, e.clone())).collect();
            if open.len() >= 24 {
                open.remove(0);
            }
            open.push((i, pkg, map));
        }
        let o = open.iter_mut().find(|o| o.0 == i).unwrap();
        if let Some(e) = o.2.get(key).cloned() {
            return o.1.read(&e).ok();
        }
    }
    None
}

/// Una malla o textura del juego por su clave (para CC que reusa recursos de EA).
pub fn game_asset(key: &ResourceKey) -> Option<Vec<u8>> {
    let idx = game_index().ok()?;
    let i = idx.assets.binary_search_by(|a| a.0.cmp(key)).ok()?;
    read_asset(&idx, idx.assets[i].1 as usize, key)
}

/// Una parte del juego por su instancia: el CASP leído y el paquete donde está.
pub fn game_part(inst: u64) -> Result<(dbpf::CasPart, usize, Arc<GameIndex>), String> {
    let idx = game_index()?;
    let (pkg, entry) = idx.casp.get(&inst).cloned().ok_or("La parte no está en el juego.")?;
    let data = read_asset(&idx, pkg, &entry.key).ok_or("No se pudo leer la parte del juego.")?;
    let part = dbpf::parse_casp(&data).map_err(|e| e.to_string())?;
    Ok((part, pkg, idx))
}

pub fn game_meshes(inst: u64) -> Result<Vec<dbpf::Mesh>, String> {
    let (part, pkg, idx) = game_part(inst)?;
    let meshes: Vec<dbpf::Mesh> =
        part.best_meshes().iter().filter_map(|k| read_asset(&idx, pkg, k)).filter_map(|d| dbpf::parse_geom(&d).ok()).collect();
    if meshes.is_empty() {
        return Err("Esta parte no tiene malla.".into());
    }
    Ok(meshes)
}

pub fn game_texture(inst: u64) -> Result<dbpf::Image, String> {
    let (part, pkg, idx) = game_part(inst)?;
    let k0 = part.diffuse().ok_or("Sin textura principal.")?;
    let (k, d) = crate::sim::texture_types(k0)
        .into_iter()
        .find_map(|k| read_asset(&idx, pkg, &k).map(|d| (k, d)))
        .ok_or("No se encontró la textura en el juego.")?;
    dbpf::decode_texture(k.type_id, &d).map_err(|e| e.to_string())
}

/// Ids de EA de las piezas desnudas de cada grupo de edad y género.
fn part_instance(set: &str, slot: &str) -> Option<u64> {
    Some(match (set, slot) {
        ("yf", "head") => 0x1B41,
        ("yf", "top") => 0x198C,
        ("yf", "bottom") => 0x1990,
        ("yf", "shoes") => 0x198F,
        ("ym", "head") => 0x229C,
        ("ym", "top") => 0x19A2,
        ("ym", "bottom") => 0x19AE,
        ("ym", "shoes") => 0x19A3,
        ("cu", "head") => 0x6CA8,
        ("cu", "top") => 0x5635,
        ("cu", "bottom") => 0x563A,
        ("cu", "shoes") => 0x5602,
        // Niños pequeños (puHead, puTop_Nude…) y bebés (iuHead, iuTop_Nude…).
        ("pu", "head") => 0x206C9,
        ("pu", "top") => 0x206C7,
        ("pu", "bottom") => 0x206CC,
        ("pu", "shoes") => 0x206D2,
        ("iu", "head") => 0x45580,
        ("iu", "top") => 0x45585,
        ("iu", "bottom") => 0x45587,
        ("iu", "shoes") => 0x45588,
        _ => return None,
    })
}

struct Opened {
    path: PathBuf,
    pkg: Package,
    map: HashMap<ResourceKey, IndexEntry>,
}

/// Busca `key` en los paquetes del juego (abriéndolos de a uno y guardándolos abiertos).
fn find(opened: &mut Vec<Opened>, all: &[PathBuf], key: &ResourceKey) -> Option<Vec<u8>> {
    for o in opened.iter_mut() {
        if let Some(e) = o.map.get(key).cloned() {
            return o.pkg.read(&e).ok();
        }
    }
    for path in all {
        if opened.iter().any(|o| &o.path == path) {
            continue;
        }
        let Ok(pkg) = Package::open(path) else { continue };
        let map: HashMap<ResourceKey, IndexEntry> =
            pkg.entries().iter().filter(|e| e.key.type_id == CASP_TYPE || e.key.type_id == dbpf::GEOM_TYPE).map(|e| (e.key, e.clone())).collect();
        opened.push(Opened { path: path.clone(), pkg, map });
        let o = opened.last_mut().unwrap();
        if let Some(e) = o.map.get(key).cloned() {
            return o.pkg.read(&e).ok();
        }
    }
    None
}

type MeshCache = HashMap<String, Result<Vec<dbpf::Mesh>, String>>;
static CACHE: Mutex<Option<MeshCache>> = Mutex::new(None);

/// Mallas de una pieza del cuerpo base (`set`: yf, ym o cu; `slot`: head, top, bottom o shoes).
/// La primera vez se buscan en el juego; después salen de memoria.
pub fn base_part(set: &str, slot: &str) -> Result<Vec<dbpf::Mesh>, String> {
    let id = format!("{set}/{slot}");
    let mut cache = CACHE.lock().unwrap();
    let cache = cache.get_or_insert_with(HashMap::new);
    if let Some(r) = cache.get(&id) {
        return r.clone();
    }
    let r = (|| {
        let inst = part_instance(set, slot).ok_or("Pieza desconocida")?;
        let dir = install_dir().ok_or("No se encontró la instalación de Los Sims 4.")?;
        let all = game_packages(&dir);
        if all.is_empty() {
            return Err("No se encontraron los archivos del juego.".to_string());
        }
        let mut opened = Vec::new();
        let casp = find(&mut opened, &all, &ResourceKey::new(CASP_TYPE, 0, inst)).ok_or("No se encontró la pieza en el juego.")?;
        let part = dbpf::parse_casp(&casp).map_err(|e| e.to_string())?;
        let meshes: Vec<dbpf::Mesh> = part
            .best_meshes()
            .iter()
            .filter_map(|k| find(&mut opened, &all, k))
            .filter_map(|d| dbpf::parse_geom(&d).ok())
            .collect();
        if meshes.is_empty() {
            return Err("No se pudo leer la malla de la pieza.".to_string());
        }
        Ok(meshes)
    })();
    cache.insert(id, r.clone());
    r
}

// ---- Catálogo de prueba: la ropa del juego, para la pestaña Descargas ------------------

/// Una prenda del juego (todas sus variantes de color). Solo lectura: nunca se copia a Mods.
#[derive(serde::Serialize, serde::Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GameItem {
    pub title: String,
    pub name: String,
    pub body_type: i32,
    pub age_gender: u32,
    /// `Juego base` o el código del pack (`EP01`, `GP04`…).
    pub pack: String,
    /// Instancia de cada CASP (en hex) y su color principal (ARGB).
    pub swatches: Vec<(String, u32)>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CatalogCache {
    version: u32,
    signature: u64,
    items: Vec<GameItem>,
}

const CATALOG_VERSION: u32 = 4;

/// Nombre legible a partir del interno de EA: `cfAcc_EarringsEP01Hearts_GoldAqua` → `Earrings Hearts`.
/// Se saltea el prefijo de edad y tipo, el código de pack y la variante de color.
pub fn ea_title(raw: &str) -> String {
    let parts: Vec<&str> = raw.split('_').filter(|p| !p.is_empty()).collect();
    let core = match parts.len() {
        0 => raw,
        1 => parts[0],
        _ => parts[1],
    };
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = core.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let prev = i.checked_sub(1).map(|j| chars[j]);
        let boundary = c.is_ascii_uppercase() && prev.is_some_and(|p| p.is_ascii_lowercase())
            || c.is_ascii_digit() && prev.is_some_and(|p| p.is_ascii_alphabetic() && !p.is_ascii_uppercase());
        if boundary && !cur.is_empty() {
            words.push(std::mem::take(&mut cur));
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    // Fuera los códigos de pack (EP01, GP04, SP12, FP01) y los números sueltos.
    let is_pack = |w: &str| {
        let b = w.as_bytes();
        b.len() >= 4 && matches!(&w[..2], "EP" | "GP" | "SP" | "FP") && w[2..].chars().all(|c| c.is_ascii_digit())
    };
    let mut out: Vec<String> = Vec::new();
    for w in words {
        let w = w.trim().to_string();
        if w.is_empty() || is_pack(&w) || w.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // `EP01Hearts` quedó junto: separa el código si está al principio.
        let w = if w.len() > 4 && is_pack(&w[..4]) { w[4..].to_string() } else { w };
        out.push(w);
    }
    if out.is_empty() {
        s4core::names::display_name(raw)
    } else {
        out.join(" ")
    }
}

/// Miniaturas de CAS del juego: instancia → (paquete de miniaturas, entrada).
type ThumbIndex = (Vec<PathBuf>, HashMap<u64, (usize, IndexEntry)>);
static THUMBS: Mutex<Option<Arc<ThumbIndex>>> = Mutex::new(None);
static CATALOG: Mutex<Option<Arc<Vec<GameItem>>>> = Mutex::new(None);

fn thumb_packages(dir: &Path) -> Vec<PathBuf> {
    let mut folders = vec![dir.join("Data").join("Client")];
    folders.extend(pack_folders(dir));
    let mut out = Vec::new();
    for f in folders {
        let mut here: Vec<PathBuf> = std::fs::read_dir(&f)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_ascii_lowercase();
                n.starts_with("thumbnails") && n.ends_with(".package")
            })
            .collect();
        here.sort();
        out.extend(here);
    }
    out
}

fn pack_folders(dir: &Path) -> Vec<PathBuf> {
    let mut packs: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            p.is_dir() && n.len() == 4 && ["EP", "GP", "SP", "FP"].iter().any(|x| n.starts_with(x)) && n[2..].chars().all(|c| c.is_ascii_digit())
        })
        .collect();
    packs.sort();
    packs
}

fn thumb_index() -> Result<Arc<ThumbIndex>, String> {
    let mut g = THUMBS.lock().map_err(|_| "Error interno")?;
    if let Some(t) = g.as_ref() {
        return Ok(t.clone());
    }
    let dir = install_dir().ok_or("No se encontró la instalación de Los Sims 4.")?;
    let packages = thumb_packages(&dir);
    let mut map: HashMap<u64, (usize, IndexEntry)> = HashMap::new();
    for (i, p) in packages.iter().enumerate() {
        let Ok(pkg) = Package::open(p) else { continue };
        for e in pkg.entries() {
            if e.key.type_id == dbpf::CAS_THUMB_TYPE {
                // La más grande (hay varios tamaños por instancia).
                let better = map.get(&e.key.instance).is_none_or(|(_, old)| old.disk_size < e.disk_size);
                if better {
                    map.insert(e.key.instance, (i, e.clone()));
                }
            }
        }
    }
    let t = Arc::new((packages, map));
    *g = Some(t.clone());
    Ok(t)
}

/// La miniatura de una prenda del juego por la instancia de su CASP.
pub fn game_thumb(inst: u64) -> Option<Vec<u8>> {
    let t = thumb_index().ok()?;
    let (pkg, entry) = t.1.get(&inst)?.clone();
    // Abiertos entre pedidos: abrir uno lee su índice entero
    static OPEN: LazyLock<Mutex<HashMap<usize, Package>>> = LazyLock::new(Mutex::default);
    let mut open = OPEN.lock().ok()?;
    let package = match open.entry(pkg) {
        Entry::Occupied(e) => e.into_mut(),
        Entry::Vacant(e) => e.insert(Package::open(&t.0[pkg]).ok()?),
    };
    package.read(&entry).ok()
}

/// Firma de la instalación (cantidad, tamaño y fecha de los paquetes): si cambia, se rearma.
fn install_signature(packages: &[PathBuf]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in packages {
        p.hash(&mut h);
        if let Ok(m) = std::fs::metadata(p) {
            m.len().hash(&mut h);
            m.modified().ok().hash(&mut h);
        }
    }
    h.finish()
}

/// Idioma de la instalación: el de la tabla de textos del juego base (`Strings_ENG_US` → `ENG_US`).
fn install_language(dir: &Path) -> Option<String> {
    let mut langs: Vec<String> = std::fs::read_dir(dir.join("Data").join("Client"))
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter_map(|n| n.strip_prefix("Strings_").and_then(|x| x.strip_suffix(".package")).map(str::to_string))
        .collect();
    langs.sort();
    langs.into_iter().next()
}

/// Busca en las tablas de textos del idioma del juego los nombres de estas claves.
fn game_strings(dir: &Path, wanted: &HashSet<u32>) -> HashMap<u32, String> {
    let mut out = HashMap::new();
    let Some(lang) = install_language(dir) else { return out };
    let file = format!("Strings_{lang}.package");
    let mut folders = vec![dir.join("Data").join("Client")];
    folders.extend(pack_folders(dir));
    for f in folders {
        let Ok(mut pkg) = Package::open(f.join(&file)) else { continue };
        let entries: Vec<IndexEntry> = pkg.entries().iter().filter(|e| e.key.type_id == dbpf::STBL_TYPE).cloned().collect();
        for e in entries {
            let Some(table) = pkg.read(&e).ok().and_then(|d| dbpf::parse_stbl(&d)) else { continue };
            for (k, v) in table {
                if wanted.contains(&k) && !v.trim().is_empty() {
                    out.entry(k).or_insert(v);
                }
            }
        }
    }
    out
}

/// La ropa del juego que aparece en el CAS (las partes con miniatura), agrupada por malla.
/// La primera vez tarda (lee cada parte); después sale de la caché en disco.
pub fn game_catalog(cache_dir: Option<&Path>) -> Result<Arc<Vec<GameItem>>, String> {
    // De a uno: si otra llamada ya lo está armando, se espera ese resultado
    static BUILD: Mutex<()> = Mutex::new(());
    let _turn = BUILD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = CATALOG.lock().map_err(|_| "Error interno")?.as_ref() {
        return Ok(c.clone());
    }
    let idx = game_index()?;
    let signature = install_signature(&idx.packages);
    let cache_file = cache_dir.map(|d| d.join("catalogo-juego.bin"));
    let items = match cache_file.as_ref().and_then(|f| cached_catalog(f, signature)) {
        Some(items) => items,
        None => {
            let cache = CatalogCache { version: CATALOG_VERSION, signature, items: build_catalog(&idx, &thumb_index()?.1) };
            if let Some((file, bytes)) = cache_file.zip(bincode::serialize(&cache).ok()) {
                let _ = std::fs::write(file, bytes);
            }
            cache.items
        }
    };
    let items = Arc::new(items);
    *CATALOG.lock().map_err(|_| "Error interno")? = Some(items.clone());
    Ok(items)
}

/// El catálogo guardado, si es de esta versión y de esta instalación del juego.
fn cached_catalog(file: &Path, signature: u64) -> Option<Vec<GameItem>> {
    let cache: CatalogCache = bincode::deserialize(&std::fs::read(file).ok()?).ok()?;
    (cache.version == CATALOG_VERSION && cache.signature == signature).then_some(cache.items)
}

fn build_catalog(idx: &GameIndex, thumbs: &HashMap<u64, (usize, IndexEntry)>) -> Vec<GameItem> {
    // Por paquete y en orden de posición: lectura casi secuencial.
    let mut todo: Vec<&(usize, IndexEntry)> =
        idx.casp.iter().filter(|(inst, _)| thumbs.contains_key(inst)).map(|(_, v)| v).collect();
    todo.sort_by_key(|(p, e)| (*p, e.offset));
    let mut catalog = CatalogBuilder::default();
    let mut cur: Option<(usize, Package)> = None;
    for (pi, e) in todo {
        if cur.as_ref().is_none_or(|c| c.0 != *pi) {
            let Ok(p) = Package::open(&idx.packages[*pi]) else { continue };
            cur = Some((*pi, p));
        }
        let Some((_, pkg)) = cur.as_mut() else { continue };
        let Some(part) = pkg.read(e).ok().and_then(|d| dbpf::parse_casp(&d).ok()) else { continue };
        catalog.add(e.key.instance, part, &idx.packages[*pi]);
    }
    catalog.finish()
}

#[derive(Default)]
struct CatalogBuilder {
    /// Ítem de cada juego de mallas.
    groups: HashMap<Vec<ResourceKey>, usize>,
    items: Vec<GameItem>,
    /// Clave del nombre (STBL) de cada ítem, para buscar los textos del juego al final.
    keys: Vec<u32>,
}

impl CatalogBuilder {
    /// Suma una parte: si comparte las mallas con otra, es una variante de color de ese ítem.
    fn add(&mut self, instance: u64, part: dbpf::CasPart, package: &Path) {
        let swatch = (format!("{instance:016x}"), part.swatch_colors.first().copied().unwrap_or(0));
        let mut meshes = part.best_meshes();
        meshes.sort();
        meshes.dedup();
        if meshes.is_empty() {
            meshes.push(ResourceKey::new(0, part.body_type as u32, instance));
        }
        match self.groups.entry(meshes) {
            Entry::Occupied(i) => {
                let item = &mut self.items[*i.get()];
                item.age_gender |= part.age_gender;
                item.swatches.push(swatch);
            }
            Entry::Vacant(slot) => {
                slot.insert(self.items.len());
                self.keys.push(part.title_key);
                self.items.push(GameItem {
                    title: ea_title(&part.name),
                    name: part.name,
                    body_type: part.body_type,
                    age_gender: part.age_gender,
                    pack: pack_of(package),
                    swatches: vec![swatch],
                });
            }
        }
    }

    fn finish(mut self) -> Vec<GameItem> {
        // El nombre que muestra el CAS, en el idioma de la instalación (si no está, queda el armado del interno).
        if let Some(dir) = install_dir() {
            let wanted: HashSet<u32> = self.keys.iter().copied().filter(|k| *k != 0).collect();
            let names = game_strings(&dir, &wanted);
            for (it, k) in self.items.iter_mut().zip(&self.keys) {
                if let Some(n) = names.get(k) {
                    it.title = n.trim().to_string();
                }
            }
        }
        // Primero el juego base, después los packs en orden; dentro, por nombre.
        self.items.sort_by(|a, b| (a.pack != BASE_GAME, &a.pack, &a.title).cmp(&(b.pack != BASE_GAME, &b.pack, &b.title)));
        self.items
    }
}

const BASE_GAME: &str = "Juego base";

/// El pack sale de la carpeta del paquete (`EP01`, `GP05`…).
fn pack_of(package: &Path) -> String {
    package
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .filter(|n| n.len() == 4 && !n.eq_ignore_ascii_case("Data"))
        .unwrap_or(BASE_GAME)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::ea_title;

    #[test]
    fn ea_title_drops_prefix_pack_and_color() {
        assert_eq!(ea_title("cfAcc_EarringsEP01Hearts_HeartsGoldAqua"), "Earrings Hearts");
        assert_eq!(ea_title("yfBody_DressPleatedTop_Solid"), "Dress Pleated Top");
        assert_eq!(ea_title("ymHair_EP01Mohawk"), "Mohawk");
    }
}

