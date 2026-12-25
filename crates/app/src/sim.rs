//! Un Sim de Tray: de dónde sale cada parte (Mods o el juego) y su piel compuesta.
//!
//! La piel es el atlas de la cabeza (en el juego, la textura de la cabeza trae la piel de todo
//! el cuerpo con ropa interior), recoloreado al tono del Sim, con el maquillaje, los tatuajes,
//! las cejas, los ojos y los detalles de piel encima, en el orden de capa de cada parte.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use dbpf::{CasPart, Image, IndexEntry, Package, ResourceKey, IMG_TYPE, RLE2_TYPE, TONE_TYPE};
use s4core::Library;

pub enum Src {
    /// En Mods: archivo de la biblioteca y clave del CASP.
    Mods(usize, ResourceKey),
    /// En el juego: instancia del CASP.
    Game(u64),
}

pub struct Resolver {
    lib: Library,
    instances: HashMap<u64, Vec<(usize, usize)>>,
    opened: HashMap<usize, (Package, HashMap<ResourceKey, IndexEntry>)>,
    /// SMOD y BOND de Mods: (tipo, instancia) → (archivo, clave).
    shape_keys: Option<HashMap<(u32, u64), (usize, ResourceKey)>>,
    /// Índice de Mods, para no volver a comprobarlo en cada recurso: `lib` no cambia.
    assets: Option<Arc<AssetIndex>>,
}

impl Resolver {
    pub fn new(lib: Library) -> Self {
        let instances = s4core::tray::item_instances(&lib);
        Resolver { lib, instances, opened: HashMap::new(), shape_keys: None, assets: None }
    }

    /// Devuelve la biblioteca y sus prendas por instancia, para no volver a armarlas.
    pub fn into_parts(self) -> (Library, HashMap<u64, Vec<(usize, usize)>>) {
        (self.lib, self.instances)
    }

    /// Primero Mods (gana el CC y los reemplazos por defecto), después el juego.
    pub fn locate(&self, inst: u64) -> Option<Src> {
        if let Some(&(p, i)) = self.instances.get(&inst).and_then(|v| v.first()) {
            let sw = self.lib.packages[p].index.items[i].swatches.iter().find(|s| s.casp.instance == inst)?;
            return Some(Src::Mods(p, sw.casp));
        }
        crate::game::game_index().ok().filter(|g| g.has_part(inst)).map(|_| Src::Game(inst))
    }

    fn read_mods(&mut self, p: usize, key: &ResourceKey) -> Option<Vec<u8>> {
        if !self.opened.contains_key(&p) {
            let path = self.lib.root.join(&self.lib.packages.get(p)?.rel);
            let pkg = Package::open(path).ok()?;
            let map = pkg.entries().iter().map(|e| (e.key, e.clone())).collect();
            if self.opened.len() > 16 {
                self.opened.clear();
            }
            self.opened.insert(p, (pkg, map));
        }
        let (pkg, map) = self.opened.get_mut(&p)?;
        let e = map.get(key)?.clone();
        pkg.read(&e).ok()
    }

    pub fn casp(&mut self, src: &Src) -> Option<CasPart> {
        match src {
            Src::Mods(p, k) => dbpf::parse_casp(&self.read_mods(*p, k)?).ok(),
            Src::Game(inst) => crate::game::game_part(*inst).ok().map(|x| x.0),
        }
    }

    /// Un recurso que usa la parte: en su archivo de Mods, en el juego o en otro archivo de Mods
    /// (los merges de CAS suelen separar el CASP de sus texturas).
    fn resource(&mut self, src: &Src, key: &ResourceKey) -> Option<Vec<u8>> {
        let own = match src {
            Src::Mods(p, _) => self.read_mods(*p, key),
            Src::Game(_) => None,
        };
        own.or_else(|| crate::game::game_asset(key)).or_else(|| {
            let p = *self.assets().exact.get(key)?;
            self.read_mods(p, key)
        })
    }

    /// La textura principal. El CASP la nombra con un tipo, pero el archivo puede traerla en
    /// otro (la piel del juego, por ejemplo, está como LRLE con la misma instancia).
    pub fn diffuse(&mut self, src: &Src, part: &CasPart) -> Option<Image> {
        let k = part.diffuse()?;
        texture_types(k).into_iter().find_map(|k| {
            let d = self.resource(src, &k)?;
            dbpf::decode_texture(k.type_id, &d).ok()
        })
    }

    fn assets(&mut self) -> Arc<AssetIndex> {
        let lib = &self.lib;
        self.assets.get_or_insert_with(|| mods_assets_in(&lib.root, &mod_files(lib))).clone()
    }

    /// Un recurso de cualquier archivo de Mods.
    fn any_mods(&mut self, key: &ResourceKey) -> Option<Vec<u8>> {
        let p = *self.assets().exact.get(key)?;
        self.read_mods(p, key)
    }

    /// Un SMOD o BOND por instancia: en Mods (sliders de CC) o en el juego.
    fn shape_resource(&mut self, ty: u32, inst: u64) -> Option<Vec<u8>> {
        if self.shape_keys.is_none() {
            let mut map = HashMap::new();
            for (p, f) in self.lib.packages.iter().enumerate() {
                for k in f.index.keys.iter().filter(|k| matches!(k.type_id, dbpf::SMOD_TYPE | dbpf::BOND_TYPE | dbpf::DMAP_TYPE)) {
                    map.entry((k.type_id, k.instance)).or_insert((p, *k));
                }
            }
            self.shape_keys = Some(map);
        }
        match self.shape_keys.as_ref()?.get(&(ty, inst)).copied() {
            Some((p, k)) => self.read_mods(p, &k),
            None => crate::game::game_asset(&ResourceKey::new(ty, 0, inst)),
        }
    }

    fn dmap(&mut self, inst: u64) -> Option<Arc<dbpf::DeformerMap>> {
        self.shape_resource(dbpf::DMAP_TYPE, inst).and_then(|d| dbpf::parse_dmap(&d)).map(Arc::new)
    }

    /// Forma del Sim: los sliders de cara y cuerpo (huesos y mapas de deformación) y el físico
    /// (`body`: "yf", "ym", "cu"… para los mapas de cuerpo del juego). Devuelve también cuántos
    /// sliders se pudieron aplicar.
    pub fn sim_shape(&mut self, sim: &s4core::tray::TraySim, body: Option<&str>) -> (crate::pose::Shape, usize) {
        let mut shape = crate::pose::Shape::default();
        let mut applied = 0;
        for &(id, w) in &sim.modifiers {
            let Some(m) = self.shape_resource(dbpf::SMOD_TYPE, id).and_then(|d| dbpf::parse_smod(&d)) else { continue };
            let mut used = false;
            if let Some(b) = m.bone_pose.and_then(|i| self.shape_resource(dbpf::BOND_TYPE, i)).and_then(|d| dbpf::parse_bond(&d)) {
                shape.bones.extend(b.into_iter().map(|d| (d, w)));
                used = true;
            }
            if let Some(map) = m.shape_map.and_then(|i| self.dmap(i)) {
                shape.maps.push((map, w));
                used = true;
            }
            applied += used as usize;
        }
        // Físico: pesado, en forma, delgado, huesudo (los otros valores son embarazo y
        // caderas y cintura, que el juego maneja aparte).
        if let Some(prefix) = body {
            for (i, name) in ["Heavy", "Fit", "Lean", "Bony"].iter().enumerate() {
                let w = sim.physique.get(i).copied().unwrap_or(0.0);
                if w.abs() > 1e-3 {
                    if let Some(map) = self.dmap(crate::pose::fnv64(&format!("{prefix}Body_{name}_Shape"))) {
                        shape.maps.push((map, w));
                    }
                }
            }
        }
        (shape, applied)
    }

    /// El tono de piel: en Mods (por las claves de cada archivo) o en el juego.
    pub fn tone(&mut self, inst: u64) -> Option<dbpf::Tone> {
        let in_mods = self.lib.packages.iter().enumerate().find_map(|(p, f)| {
            f.index.keys.iter().find(|k| k.type_id == TONE_TYPE && k.instance == inst).map(|k| (p, *k))
        });
        let data = match in_mods {
            Some((p, k)) => self.read_mods(p, &k),
            None => crate::game::game_asset(&ResourceKey::new(TONE_TYPE, 0, inst)),
        }?;
        dbpf::parse_tone(&data)
    }
}

/// La clave pedida y la misma instancia con los otros tipos de textura.
pub fn texture_types(k: ResourceKey) -> Vec<ResourceKey> {
    let mut v = vec![k];
    for t in [dbpf::LRLE_TYPE, RLE2_TYPE, IMG_TYPE, 0xB6C8_B6A0] {
        if t != k.type_id {
            v.push(ResourceKey::new(t, k.group, k.instance));
        }
    }
    v
}

/// Dónde está cada textura, modelo y malla de Mods.
#[derive(Default)]
pub struct AssetIndex {
    /// Clave exacta → archivo (posición en `Library::packages`).
    pub exact: HashMap<ResourceKey, usize>,
    /// Tipo e instancia → archivo y clave: para cuando el grupo no coincide (los creadores
    /// suelen cambiarlo, por ejemplo a 0x80000000).
    pub loose: HashMap<(u32, u64), (usize, ResourceKey)>,
}

impl AssetIndex {
    pub fn find(&self, k: &ResourceKey) -> Option<(usize, ResourceKey)> {
        self.exact.get(k).map(|&p| (p, *k)).or_else(|| self.loose.get(&(k.type_id, k.instance)).copied())
    }
}

/// Tipos que el índice de la biblioteca no guarda y que un archivo puede usar de otro:
/// texturas, modelos de objetos (y sus niveles de detalle) y mallas de CAS.
fn is_asset(t: u32) -> bool {
    matches!(t, RLE2_TYPE | IMG_TYPE | dbpf::LRLE_TYPE | 0xB6C8_B6A0 | dbpf::MODL_TYPE | dbpf::MLOD_TYPE | dbpf::GEOM_TYPE)
}

/// Un archivo de Mods: ruta relativa, tamaño y fecha.
pub type ModFile = (String, u64, u64);

/// Los archivos de la biblioteca, en su orden: el índice guarda posiciones en esta lista.
pub fn mod_files(lib: &Library) -> Vec<ModFile> {
    lib.packages.iter().map(|f| (f.rel.clone(), f.index.size, f.index.modified)).collect()
}

/// El índice armado y lo que se leyó de cada archivo, para no volver a abrir los que no cambiaron.
struct ModsAssets {
    root: PathBuf,
    tag: u64,
    index: Arc<AssetIndex>,
    keys: HashMap<ModFile, Arc<[ResourceKey]>>,
}

static MODS_ASSETS: Mutex<Option<ModsAssets>> = Mutex::new(None);

/// El índice de toda la carpeta Mods. Se arma la primera vez que hace falta leyendo solo el
/// índice de cada archivo; si alguno cambió, se movió o se renombró, se abre solo ese.
pub fn mods_assets_in(root: &Path, files: &[ModFile]) -> Arc<AssetIndex> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    files.hash(&mut h);
    let tag = h.finish();
    let mut g = MODS_ASSETS.lock().unwrap();
    let known = match g.take() {
        Some(old) if old.root == root && old.tag == tag => return g.insert(old).index.clone(),
        Some(old) if old.root == root => old.keys,
        _ => HashMap::new(),
    };
    let lists = s4core::in_parallel(files, |file| {
        known.get(file).cloned().or_else(|| {
            let pkg = Package::open(root.join(&file.0)).ok()?;
            Some(pkg.entries().iter().map(|e| e.key).filter(|k| is_asset(k.type_id)).collect())
        })
    });
    let mut index = AssetIndex::default();
    let mut keys = HashMap::with_capacity(files.len());
    for (p, (file, list)) in files.iter().zip(lists).enumerate() {
        // El que no se pudo abrir no se recuerda: quizás otro programa lo tenía tomado
        let Some(list) = list else { continue };
        for k in list.iter() {
            index.exact.insert(*k, p);
            index.loose.entry((k.type_id, k.instance)).or_insert((p, *k));
        }
        keys.insert(file.clone(), list);
    }
    let index = Arc::new(index);
    *g = Some(ModsAssets { root: root.to_path_buf(), tag, index: index.clone(), keys });
    index
}

/// Un recurso de otro archivo de Mods (por clave, o por tipo e instancia si el grupo no está).
pub fn read_mods_asset(root: &Path, files: &[ModFile], k: &ResourceKey) -> Option<Vec<u8>> {
    let (p, key) = mods_assets_in(root, files).find(k)?;
    let mut pkg = Package::open(root.join(&files.get(p)?.0)).ok()?;
    let e = pkg.entries().iter().find(|e| e.key == key)?.clone();
    pkg.read(&e).ok()
}

/// Color promedio de una zona (para saber de qué color es la piel del atlas base).
fn average(img: &Image, x0: u32, y0: u32, x1: u32, y1: u32) -> Option<[f32; 3]> {
    let (mut s, mut n) = ([0f32; 3], 0f32);
    for y in y0..y1.min(img.height) {
        for x in x0..x1.min(img.width) {
            let o = ((y * img.width + x) * 4) as usize;
            if img.rgba[o + 3] > 200 {
                for c in 0..3 {
                    s[c] += img.rgba[o + c] as f32;
                }
                n += 1.0;
            }
        }
    }
    (n > 0.0).then(|| s.map(|v| v / n))
}

fn gray(s: &[u8]) -> bool {
    let (mx, mn) = (s[0].max(s[1]).max(s[2]) as i32, s[0].min(s[1]).min(s[2]) as i32);
    mx - mn < 14
}

fn lum(s: &[u8]) -> f32 {
    0.3 * s[0] as f32 + 0.59 * s[1] as f32 + 0.11 * s[2] as f32
}

/// Pone una capa encima. Lo gris de la capa (los detalles de piel suelen venir en gris para
/// que el juego les ponga el tono) aclara u oscurece la piel en vez de taparla; lo que tiene
/// color (labial, cejas, tatuajes) se pinta encima.
fn over(dst: &mut Image, src: &Image) {
    if dst.width != src.width || dst.height != src.height {
        return;
    }
    let (mut sum, mut n) = (0f32, 0f32);
    for s in src.rgba.as_chunks::<4>().0.iter().filter(|s| s[3] > 200 && gray(*s)) {
        sum += lum(s);
        n += 1.0;
    }
    let mid = if n > 0.0 { (sum / n).max(1.0) } else { 128.0 };
    for (d, s) in dst.rgba.as_chunks_mut::<4>().0.iter_mut().zip(src.rgba.as_chunks::<4>().0.iter()) {
        let a = s[3] as f32 / 255.0;
        if a == 0.0 {
            continue;
        }
        let shade = gray(s).then(|| (lum(s) / mid).clamp(0.0, 1.6));
        for c in 0..3 {
            let top = match shade {
                Some(f) => (d[c] as f32 * f).min(255.0),
                None => s[c] as f32,
            };
            d[c] = (top * a + d[c] as f32 * (1.0 - a)) as u8;
        }
    }
}

/// Lleva una textura al tamaño del atlas (las de piel son 1024x2048 o 2048x4096).
fn fit(img: Image, width: u32) -> Option<Image> {
    let img = dbpf::downscale(img, width);
    (img.width == width && img.height == width * 2).then_some(img)
}

/// Cambia el tamaño (vecino más cercano); los tonos pueden venir más chicos que el atlas.
fn stretch(img: Image, w: u32, h: u32) -> Image {
    let img = dbpf::downscale(img, w);
    if img.width == w && img.height == h {
        return img;
    }
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let o = (((y * img.height / h) * img.width + x * img.width / w) * 4) as usize;
            rgba.extend_from_slice(&img.rgba[o..o + 4]);
        }
    }
    Image { width: w, height: h, rgba }
}

/// Piel compuesta del Sim, de 512x1024. `parts`: (tipo, instancia) del atuendo.
pub fn skin_atlas(r: &mut Resolver, parts: &[(u32, u64)], tone: u64) -> Result<Image, String> {
    const W: u32 = 512;
    let head = parts.iter().find(|p| p.0 == 3).ok_or("El atuendo no tiene cabeza.")?;
    let src = r.locate(head.1).ok_or("No se encontró la cabeza.")?;
    let part = r.casp(&src).ok_or("No se pudo leer la cabeza.")?;
    let img = r.diffuse(&src, &part).ok_or_else(|| {
        let from = if matches!(src, Src::Mods(..)) { "Mods" } else { "el juego" };
        format!("No se pudo leer la piel de la cabeza ({from}, textura {:?}).", part.diffuse().map(|k| k.to_string()))
    })?;
    let (w, h) = (img.width, img.height);
    let detail = fit(img, W).ok_or_else(|| format!("La piel de la cabeza mide {w}x{h} y no se puede usar."))?;

    // El tono: su textura (la base de color de todo el cuerpo) o, si no se encuentra, su color.
    let tone = r.tone(tone);
    let base = tone.as_ref().and_then(|t| {
        let k = ResourceKey::new(RLE2_TYPE, 0, *t.textures.first()?);
        texture_types(k).into_iter().find_map(|k| {
            let d = crate::game::game_asset(&k).or_else(|| r.any_mods(&k))?;
            dbpf::decode_texture(k.type_id, &d).ok().map(|i| stretch(i, W, W * 2))
        })
    });
    let mut atlas = match base {
        Some(img) => img,
        None => {
            // Sin textura: el color de muestra, oscurecido como queda la textura del tono.
            let c = tone.and_then(|t| t.color).unwrap_or(0xFFE0_BAA0);
            let px = [16, 8, 0].map(|s| (((c >> s) & 255) as f32 * 0.6) as u8);
            Image { width: W, height: W * 2, rgba: (0..W * W * 2).flat_map(|_| [px[0], px[1], px[2], 255]).collect() }
        }
    };

    // La textura de la cabeza trae el detalle de la piel (en gris, o con un tono de ejemplo):
    // se mezcla sobre el tono en modo superposición, como en el juego. Donde no cubre (el
    // cuerpo, si la piel viene en otras partes) se usa el gris promedio de la cara.
    let mid = average(&detail, 150, 330, 360, 470).map(|c| (0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]) / 255.0).unwrap_or(0.8);
    for (i, (d, s)) in atlas.rgba.as_chunks_mut::<4>().0.iter_mut().zip(detail.rgba.as_chunks::<4>().0.iter()).enumerate() {
        let (x, y) = (i as u32 % W, i as u32 / W);
        // El ojo y los dientes conservan su color.
        let keep = (x < 56 && (250..312).contains(&y)) || (x > 470 && (250..336).contains(&y));
        let a = s[3] as f32 / 255.0;
        let l = lum(s) / 255.0 * a + mid * (1.0 - a);
        for c in 0..3 {
            let b = d[c] as f32 / 255.0;
            let v = if b < 0.5 { 2.0 * b * l } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - l) };
            d[c] = if keep { (s[c] as f32 * a + v * 255.0 * (1.0 - a)) as u8 } else { (v * 255.0).clamp(0.0, 255.0) as u8 };
        }
        d[3] = 255;
    }

    // Capas sin malla (maquillaje, tatuajes, cejas, ojos, detalles), en su orden.
    let mut layers: Vec<(i32, Image)> = Vec::new();
    for &(bt, inst) in parts {
        if bt == 3 {
            continue;
        }
        let Some(src) = r.locate(inst) else { continue };
        let Some(part) = r.casp(&src) else { continue };
        if !part.best_meshes().is_empty() {
            continue;
        }
        if let Some(img) = r.diffuse(&src, &part).and_then(|i| fit(i, W)) {
            layers.push((part.sort_layer.unwrap_or(0), img));
        }
    }
    layers.sort_by_key(|l| l.0);
    for (_, img) in &layers {
        over(&mut atlas, img);
    }
    Ok(atlas)
}

/// Lee los Sims de una familia de la carpeta Tray por su id.
pub fn household(dir: &Path, id: &str) -> Result<Vec<s4core::tray::TraySim>, String> {
    if !id.chars().all(|c| c.is_ascii_hexdigit()) || id.len() > 16 {
        return Err("Id inválido".into());
    }
    let want = format!("!0x{:0>16}.householdbinary", id.to_ascii_lowercase());
    let file = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(&want))
        .ok_or("Esta entrada no tiene datos de Sims.")?;
    let data = std::fs::read(file.path()).map_err(|e| e.to_string())?;
    s4core::tray::read_household(&data).ok_or_else(|| "No se pudo leer la familia.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_index_follows_moved_files() {
        let root = std::env::temp_dir().join(format!("modshelf-assets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let key = |i| ResourceKey::new(IMG_TYPE, 0, i);
        for (name, i) in [("a.package", 1u64), ("b.package", 2)] {
            let mut w = dbpf::PackageWriter::new();
            w.add(dbpf::RawResource::uncompressed(key(i), vec![i as u8; 4]));
            w.write_to_path(root.join(name)).unwrap();
        }
        let file = |rel: &str| (rel.to_string(), 0, 0);
        let before = [file("a.package"), file("b.package")];
        assert_eq!(read_mods_asset(&root, &before, &key(1)).unwrap(), [1; 4]);
        // Ordenar en carpetas: la misma cantidad de archivos, en otro orden.
        std::fs::rename(root.join("a.package"), root.join("z.package")).unwrap();
        let after = [file("b.package"), file("z.package")];
        assert_eq!(read_mods_asset(&root, &after, &key(1)).unwrap(), [1; 4]);
        assert_eq!(read_mods_asset(&root, &after, &key(2)).unwrap(), [2; 4]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
