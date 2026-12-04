//! Archivos del juego instalado: de ahí salen las piezas del cuerpo base (cabeza, torso,
//! piernas y pies desnudos) que se muestran debajo de la ropa en el visor 3D. Solo se leen.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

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
    folders.extend(packs);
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
