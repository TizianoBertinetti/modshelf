//! Carpeta `Tray`: familias, terrenos y habitaciones guardados en la biblioteca del juego.
//!
//! Cada entrada son varios archivos con el mismo id después del `!`:
//! - `.trayitem`: nombre, descripción, creador y (en familias) los nombres de los Sims.
//!   8 bytes de cabecera (4 en cero y el largo) y después un mensaje protobuf.
//! - `.householdbinary` / `.blueprint` / `.room`: los datos; ahí están los ids de las partes
//!   de CAS y de los objetos que usa.
//! - `.hhi` / `.sgi` / `.bpi` / `.rmi`: fotos. 24 bytes de cabecera (los 4 primeros son el
//!   largo) y un JPEG con sus bytes combinados por XOR con una clave fija de 8 bytes.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::{ItemKind, Library};

/// Qué es la entrada, según el campo 2 del `.trayitem`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayKind {
    Household,
    Lot,
    Room,
    Other(u64),
}

#[derive(Debug, Clone)]
pub struct TrayEntry {
    pub id: u64,
    pub kind: TrayKind,
    pub name: String,
    pub description: String,
    pub creator: String,
    /// Nombre y apellido de cada Sim (solo familias).
    pub sims: Vec<String>,
    /// Archivos de la entrada (nombres dentro de la carpeta Tray).
    pub files: Vec<String>,
    /// Foto principal: la más grande de las `.hhi`/`.bpi`/`.rmi`.
    pub image: Option<String>,
    /// Retrato de cada Sim (`.sgi`), en el mismo orden que `sims` (`None` si no tiene).
    /// Los `.sgi` tienen su propio id, que aparece dentro del `.trayitem`; el tipo
    /// `0x000000N3` dice qué Sim es (N = 1 para el primero).
    pub sim_images: Vec<Option<String>>,
    /// Bytes de todos sus archivos y fecha del más nuevo (segundos Unix).
    pub size: u64,
    pub modified: u64,
    pub error: Option<String>,
}

const IMAGE_KEY: [u8; 8] = [0x41, 0x25, 0xE6, 0xCD, 0x47, 0xBA, 0xB2, 0x1A];

/// Convierte una foto de Tray en el JPEG que guarda (con su bloque `ALFA` de transparencia).
pub fn decode_image(data: &[u8]) -> Option<Vec<u8>> {
    let len = u32::from_le_bytes(data.get(..4)?.try_into().ok()?) as usize;
    let body = data.get(24..24 + len)?;
    let out: Vec<u8> = body.iter().enumerate().map(|(i, b)| b ^ IMAGE_KEY[i % 8]).collect();
    out.starts_with(&[0xFF, 0xD8]).then_some(out)
}

// --- protobuf mínimo -------------------------------------------------------------

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for shift in (0..64).step_by(7) {
        let c = *b.get(*i)?;
        *i += 1;
        v |= ((c & 0x7F) as u64) << shift;
        if c < 0x80 {
            return Some(v);
        }
    }
    None
}

enum Value<'a> {
    Int(u64),
    Bytes(&'a [u8]),
}

/// Campos de un mensaje; `None` si los bytes no son un mensaje válido.
fn fields(b: &[u8]) -> Option<Vec<(u64, Value<'_>)>> {
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let key = varint(b, &mut i)?;
        let (field, wire) = (key >> 3, key & 7);
        if field == 0 {
            return None;
        }
        let v = match wire {
            0 => Value::Int(varint(b, &mut i)?),
            1 => {
                let v = u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?);
                i += 8;
                Value::Int(v)
            }
            5 => {
                let v = u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?);
                i += 4;
                Value::Int(v as u64)
            }
            2 => {
                let n = varint(b, &mut i)? as usize;
                let v = b.get(i..i.checked_add(n)?)?;
                i += n;
                Value::Bytes(v)
            }
            _ => return None,
        };
        out.push((field, v));
    }
    Some(out)
}

fn text(v: &Value) -> String {
    match v {
        Value::Bytes(b) => String::from_utf8_lossy(b).into_owned(),
        Value::Int(_) => String::new(),
    }
}

/// Nombres de los Sims en la parte de familia del `.trayitem` (campo 10 → 2 → 2, con 3 y 4).
fn sim_names(meta: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let Some(top) = fields(meta) else { return out };
    for (f, v) in &top {
        let (2, Value::Bytes(hh)) = (f, v) else { continue };
        for (f, v) in fields(hh).unwrap_or_default() {
            let (2, Value::Bytes(sim)) = (f, &v) else { continue };
            let sf = fields(sim).unwrap_or_default();
            let get = |n| sf.iter().find(|(f, _)| *f == n).map(|(_, v)| text(v)).unwrap_or_default();
            let name = format!("{} {}", get(3), get(4)).trim().to_string();
            if !name.is_empty() {
                out.push(name);
            }
        }
    }
    out
}

fn parse_trayitem(data: &[u8], e: &mut TrayEntry) -> Option<()> {
    let body = data.get(8..)?;
    for (f, v) in fields(body)? {
        match (f, &v) {
            (1, Value::Int(id)) => e.id = *id,
            (2, Value::Int(k)) => {
                e.kind = match k {
                    1 => TrayKind::Household,
                    2 => TrayKind::Lot,
                    3 => TrayKind::Room,
                    n => TrayKind::Other(*n),
                }
            }
            (4, _) => e.name = text(&v),
            (5, _) => e.description = text(&v),
            (7, _) => e.creator = text(&v),
            (10, Value::Bytes(meta)) => e.sims = sim_names(meta),
            _ => {}
        }
    }
    Some(())
}

/// `0x00000001!0x000f16279a710ff4.trayitem` → (0x1, 0xf16279a710ff4, "trayitem").
fn split_name(name: &str) -> Option<(u32, u64, String)> {
    let (left, rest) = name.split_once('!')?;
    let (id, ext) = rest.rsplit_once('.')?;
    let t = u32::from_str_radix(left.trim_start_matches("0x"), 16).ok()?;
    let id = u64::from_str_radix(id.trim_start_matches("0x"), 16).ok()?;
    Some((t, id, ext.to_ascii_lowercase()))
}

/// Lee los `.trayitem` de la carpeta y agrupa los archivos de cada entrada. No lee las fotos.
pub fn list_tray(dir: &Path) -> Vec<TrayEntry> {
    struct Found {
        name: String,
        t: u32,
        ext: String,
        size: u64,
        modified: u64,
    }
    let mut groups: BTreeMap<u64, Vec<Found>> = BTreeMap::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((t, id, ext)) = split_name(&name) else { continue };
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        groups.entry(id).or_default().push(Found { name, t, ext, size: meta.len(), modified });
    }
    // Grupos que solo tienen retratos: se asignan después a la familia que los nombra.
    let portraits: Vec<(u64, Vec<(u32, String)>)> = groups
        .iter()
        .filter(|(_, fs)| fs.iter().all(|f| f.ext == "sgi"))
        .map(|(id, fs)| (*id, fs.iter().map(|f| (f.t, f.name.clone())).collect()))
        .collect();
    let mut out = Vec::new();
    for (id, mut files) in groups {
        let Some(item) = files.iter().find(|f| f.ext == "trayitem") else { continue };
        let mut e = TrayEntry {
            id,
            kind: TrayKind::Other(0),
            name: String::new(),
            description: String::new(),
            creator: String::new(),
            sims: Vec::new(),
            files: Vec::new(),
            image: None,
            sim_images: Vec::new(),
            size: files.iter().map(|f| f.size).sum(),
            modified: files.iter().map(|f| f.modified).max().unwrap_or(0),
            error: None,
        };
        let mut own: Vec<(u32, String)> = files.iter().filter(|f| f.ext == "sgi").map(|f| (f.t, f.name.clone())).collect();
        match std::fs::read(dir.join(&item.name)) {
            Ok(data) => {
                if parse_trayitem(&data, &mut e).is_none() {
                    e.error = Some("No se pudo leer el .trayitem".into());
                }
                for (pid, fs) in &portraits {
                    let mut v = Vec::new();
                    put_varint(&mut v, *pid);
                    if contains(&data, &v) || contains(&data, &pid.to_le_bytes()) {
                        own.extend(fs.iter().cloned());
                    }
                }
            }
            Err(err) => e.error = Some(err.to_string()),
        }
        for (t, name) in own {
            let slot = ((t >> 4) as usize).saturating_sub(1);
            // El número sale del nombre del archivo; una familia tiene como mucho 8 Sims
            if slot >= 64 {
                continue;
            }
            if e.sim_images.len() <= slot {
                e.sim_images.resize(slot + 1, None);
            }
            e.sim_images[slot] = Some(name);
        }
        e.image = files
            .iter()
            .filter(|f| matches!(f.ext.as_str(), "hhi" | "bpi" | "rmi"))
            .max_by_key(|f| f.size)
            .map(|f| f.name.clone());
        files.sort_by_key(|f| f.t);
        e.files = files.into_iter().map(|f| f.name).collect();
        out.push(e);
    }
    out
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        out.push(if v == 0 { b } else { b | 0x80 });
        if v == 0 {
            break;
        }
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Busca en los archivos de Tray los ids de los ítems de Mods.
///
/// No hace falta entender todo el formato: se prueba cada posición como entero de 8 bytes y
/// como varint, y solo se guardan los que coinciden con un ítem de Mods. Los ids menores
/// a 2^32 se descartan porque coincidirían por azar.
pub struct RefFinder<'a> {
    wanted: &'a HashMap<u64, Vec<ItemRef>>,
    /// Un bit por cada resto posible: descarta casi todo sin buscar en `wanted`, que se consulta en cada byte.
    sieve: Vec<u64>,
}

const SIEVE_BITS: u32 = 20;

impl<'a> RefFinder<'a> {
    pub fn new(wanted: &'a HashMap<u64, Vec<ItemRef>>) -> Self {
        let mut sieve = vec![0u64; 1 << (SIEVE_BITS - 6)];
        for id in wanted.keys() {
            let slot = Self::slot(*id);
            sieve[slot >> 6] |= 1 << (slot & 63);
        }
        Self { wanted, sieve }
    }

    fn slot(id: u64) -> usize {
        (id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - SIEVE_BITS)) as usize
    }

    fn has(&self, id: u64) -> bool {
        let slot = Self::slot(id);
        id >> 32 != 0 && self.sieve[slot >> 6] >> (slot & 63) & 1 == 1 && self.wanted.contains_key(&id)
    }

    /// Los ids que aparecen en los archivos de datos de la entrada.
    pub fn in_entry(&self, dir: &Path, entry: &TrayEntry) -> Vec<u64> {
        let mut ids = Vec::new();
        for name in &entry.files {
            let lower = name.to_ascii_lowercase();
            if !(lower.ends_with(".householdbinary") || lower.ends_with(".blueprint") || lower.ends_with(".room")) {
                continue;
            }
            let Ok(data) = std::fs::read(dir.join(name)) else { continue };
            self.scan(&data, &mut ids);
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    fn scan(&self, b: &[u8], ids: &mut Vec<u64>) {
        ids.extend(b.windows(8).map(|w| u64::from_le_bytes(w.try_into().unwrap())).filter(|&v| self.has(v)));
        // Un varint de más de 32 bits ocupa cinco bytes o más: los primeros cuatro tienen el bit de «sigue»
        for (i, _) in b.windows(4).enumerate().filter(|(_, w)| w.iter().all(|&c| c >= 0x80)) {
            ids.extend(varint(b, &mut { i }).filter(|&v| self.has(v)));
        }
    }
}

/// Un Sim de una familia guardada, con sus atuendos.
#[derive(Debug, Clone, PartialEq)]
pub struct TraySim {
    pub name: String,
    /// Bits de edad y de género como en los CASP (0x10 joven adulto, 0x1000 masculino…).
    pub age: u32,
    pub gender: u32,
    /// Instancia del tono de piel (TONE), campo 10.
    pub skin_tone: u64,
    /// Modificadores de cara y cuerpo (instancia de SMOD y peso), campo 18 → 3 y 18 → 5.
    pub modifiers: Vec<(u64, f32)>,
    /// Físico: los nueve valores del campo 12 ("0.000,0.350,…").
    pub physique: Vec<f32>,
    pub outfits: Vec<Outfit>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outfit {
    /// 0 diario, 1 formal, 2 deportivo, 3 dormir, 4 fiesta, 5 baño, 6 profesión, 7 situación,
    /// 8 especial, 9 natación, 10 calor, 11 frío (el orden del juego).
    pub category: u32,
    /// (tipo de parte, instancia del CASP).
    pub parts: Vec<(u32, u64)>,
}

fn int_field(fs: &[(u64, Value)], n: u64) -> Option<u64> {
    fs.iter().find_map(|(f, v)| match v {
        Value::Int(x) if *f == n => Some(*x),
        _ => None,
    })
}

fn bytes_field<'a>(fs: &[(u64, Value<'a>)], n: u64) -> Option<&'a [u8]> {
    fs.iter().find_map(|(f, v)| match v {
        Value::Bytes(b) if *f == n => Some(*b),
        _ => None,
    })
}

/// Sims y atuendos de un `.householdbinary`.
///
/// Cabecera (versión de 4 bytes y largo; la versión 2 agrega 8 bytes más); después un
/// protobuf cuyo campo 1 es la familia. Cada Sim (campo 6) tiene nombre (5, 6), género (7),
/// edad (8) y los atuendos en 21 → 1: categoría (2), partes (5 → 1, enteros de 8 bytes
/// seguidos) y tipo de cada parte (7 → 1, varints).
pub fn read_household(data: &[u8]) -> Option<Vec<TraySim>> {
    // Las familias guardadas con versiones viejas del juego tienen la cabecera de 8 bytes.
    let header = if data.get(..4)? == [1, 0, 0, 0] { 8 } else { 16 };
    // Solo el primer campo: después vienen unos bytes que no son protobuf.
    let b = data.get(header..)?;
    let mut i = 0;
    if varint(b, &mut i)? != (1 << 3) | 2 {
        return None;
    }
    let n = varint(b, &mut i)? as usize;
    let hh = fields(b.get(i..i.checked_add(n)?)?)?;
    let mut sims = Vec::new();
    for (f, v) in &hh {
        let (6, Value::Bytes(raw)) = (f, v) else { continue };
        let Some(sf) = fields(raw) else { continue };
        let txt = |n| sf.iter().find(|(f, _)| *f == n).map(|(_, v)| text(v)).unwrap_or_default();
        let mut sim = TraySim {
            name: format!("{} {}", txt(5), txt(6)).trim().to_string(),
            gender: int_field(&sf, 7).unwrap_or(0) as u32,
            age: int_field(&sf, 8).unwrap_or(0) as u32,
            skin_tone: int_field(&sf, 10).unwrap_or(0),
            modifiers: Vec::new(),
            physique: txt(12).split(',').filter_map(|x| x.trim().parse().ok()).collect(),
            outfits: Vec::new(),
        };
        if let Some(fa) = bytes_field(&sf, 18).and_then(fields) {
            for (f, v) in &fa {
                let (3 | 5, Value::Bytes(m)) = (*f, v) else { continue };
                let Some(mf) = fields(m) else { continue };
                if let Some(id) = int_field(&mf, 1) {
                    let w = int_field(&mf, 2).map_or(0.0, |x| f32::from_bits(x as u32));
                    sim.modifiers.push((id, w));
                }
            }
        }
        for (f, g) in &sf {
            let (21, Value::Bytes(g)) = (f, g) else { continue };
            for (f, o) in fields(g).unwrap_or_default() {
                let (1, Value::Bytes(o)) = (f, o) else { continue };
                let Some(of) = fields(o) else { continue };
                let inner = |n| bytes_field(&of, n).and_then(fields).and_then(|x| bytes_field(&x, 1));
                let ids: Vec<u64> = inner(5).unwrap_or(&[]).as_chunks::<8>().0.iter().map(|c| u64::from_le_bytes(*c)).collect();
                let mut types = Vec::new();
                if let Some(b) = inner(7) {
                    let mut i = 0;
                    while i < b.len() {
                        match varint(b, &mut i) {
                            Some(t) => types.push(t as u32),
                            None => break,
                        }
                    }
                }
                if ids.len() == types.len() && !ids.is_empty() {
                    let category = int_field(&of, 2).unwrap_or(0) as u32;
                    sim.outfits.push(Outfit { category, parts: types.into_iter().zip(ids).collect() });
                }
            }
        }
        sims.push(sim);
    }
    Some(sims)
}

/// Ítem de Mods: (archivo en `Library::packages`, posición en sus `items`).
pub type ItemRef = (usize, usize);

/// Para cada instancia de CASP (todos los swatches) y de OBJD, qué ítem es.
pub fn item_instances(lib: &Library) -> HashMap<u64, Vec<ItemRef>> {
    let mut m: HashMap<u64, Vec<ItemRef>> = HashMap::new();
    for (p, f) in lib.packages.iter().enumerate() {
        for (i, it) in f.index.items.iter().enumerate() {
            match it.kind {
                ItemKind::Cas | ItemKind::Object => {
                    for s in &it.swatches {
                        let v = m.entry(s.casp.instance).or_default();
                        if !v.contains(&(p, i)) {
                            v.push((p, i));
                        }
                    }
                }
            }
        }
    }
    m
}

/// Ítems de Mods que usa una entrada de Tray, sin repetir, en orden.
pub fn items_used(refs: &[u64], instances: &HashMap<u64, Vec<ItemRef>>) -> Vec<ItemRef> {
    let mut out: Vec<ItemRef> = refs.iter().filter_map(|r| instances.get(r)).flatten().copied().collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(fields: &[(u64, &[u8])]) -> Vec<u8> {
        let mut out = Vec::new();
        for (f, v) in fields {
            out.push(((f << 3) | 2) as u8);
            out.push(v.len() as u8);
            out.extend_from_slice(v);
        }
        out
    }

    fn field(f: u64, v: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        put_varint(&mut out, (f << 3) | 2);
        put_varint(&mut out, v.len() as u64);
        out.extend_from_slice(v);
        out
    }

    #[test]
    fn reads_outfits_of_a_household() {
        let ids: Vec<u8> = [0x229Cu64, 0xBA3E_4D7B_08FA_6F46].iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut types = Vec::new();
        put_varint(&mut types, 3);
        put_varint(&mut types, 2);
        let mut outfit = vec![0x10, 0x00]; // categoría 0
        outfit.extend(field(5, &field(1, &ids)));
        outfit.extend(field(7, &field(1, &types)));
        let mut sim = field(5, b"Ana");
        sim.extend(field(6, b"Paz"));
        sim.extend([0x38, 0x80, 0x40, 0x40, 0x10]); // género 0x2000, edad 0x10
        sim.extend([0x50, 0xD0, 0x88, 0x8A, 0xAC, 0x02]); // tono 0x25828450 (campo 10)
        sim.extend(field(21, &field(1, &outfit)));
        let hh = field(6, &sim);
        // Cabecera de la versión 2 (16 bytes) y de la versión 1 (8 bytes).
        for mut data in [vec![2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], vec![1, 0, 0, 0, 0, 0, 0, 0]] {
            data.extend(field(1, &hh));
            let sims = read_household(&data).unwrap();
            assert_eq!(sims.len(), 1);
            assert_eq!((sims[0].name.as_str(), sims[0].age, sims[0].gender), ("Ana Paz", 0x10, 0x2000));
            assert_eq!(sims[0].outfits[0].parts, vec![(3, 0x229C), (2, 0xBA3E_4D7B_08FA_6F46)]);
            assert_eq!(sims[0].skin_tone, 0x2582_8450);
        }
    }

    #[test]
    fn reads_trayitem_names_and_refs() {
        let d = std::env::temp_dir().join("s4core-tray");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let sim = msg(&[(3, b"Ana"), (4, b"Paz")]);
        let hh = msg(&[(2, &sim)]);
        let meta = msg(&[(2, &hh)]);
        let mut body = vec![0x08, 0x2A, 0x10, 0x01]; // id 42, familia
        body.extend(msg(&[(4, b"Los Paz"), (7, b"yo"), (10, &meta)]));
        body.push(0x30); // campo 6, varint: el id de los retratos
        put_varint(&mut body, 0xC3D2_D79B);
        let mut item = vec![0, 0, 0, 0];
        item.extend((body.len() as u32).to_le_bytes());
        item.extend(&body);
        std::fs::write(d.join("0x00000001!0x000000000000002a.trayitem"), item).unwrap();
        // Datos: un id de CASP como entero de 8 bytes en medio de otros bytes.
        let mut data = vec![1, 2, 3];
        data.extend(0xDEAD_BEEF_0000_0001u64.to_le_bytes());
        data.extend([9, 9]);
        std::fs::write(d.join("0x00000000!0x000000000000002a.householdbinary"), data).unwrap();
        // Foto: cabecera de 24 bytes y JPEG combinado con la clave.
        let jpeg = b"\xFF\xD8\xFF\xE0fake".to_vec();
        let mut img = (jpeg.len() as u32).to_le_bytes().to_vec();
        img.extend([0u8; 20]);
        img.extend(jpeg.iter().enumerate().map(|(i, b)| b ^ IMAGE_KEY[i % 8]));
        std::fs::write(d.join("0x12345603!0x000000000000002a.hhi"), &img).unwrap();

        std::fs::write(d.join("0x00000013!0x00000000c3d2d79b.sgi"), &img).unwrap();
        // Un número absurdo en el nombre no puede pedir gigas de memoria
        std::fs::write(d.join("0xfffffff3!0x00000000c3d2d79b.sgi"), &img).unwrap();
        let list = list_tray(&d);
        assert_eq!(list.len(), 1);
        let e = &list[0];
        assert_eq!((e.id, e.kind, e.name.as_str(), e.creator.as_str()), (42, TrayKind::Household, "Los Paz", "yo"));
        assert_eq!(e.sims, vec!["Ana Paz".to_string()]);
        assert_eq!(e.files.len(), 3);
        assert_eq!(e.sim_images, vec![Some("0x00000013!0x00000000c3d2d79b.sgi".to_string())]);
        assert_eq!(decode_image(&std::fs::read(d.join(e.image.as_ref().unwrap())).unwrap()).unwrap(), jpeg);
        let wanted = HashMap::from([(0xDEAD_BEEF_0000_0001, vec![(0, 0)]), (0xDEAD_BEEF_0000_0002, vec![(0, 1)])]);
        assert_eq!(RefFinder::new(&wanted).in_entry(&d, e), vec![0xDEAD_BEEF_0000_0001]);
    }

    /// Contra la búsqueda más simple posible, con ids puestos al azar en las dos formas.
    #[test]
    fn encuentra_lo_mismo_que_probar_cada_byte() {
        let mut seed = 9u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let ids: Vec<u64> = (0..300).map(|n| if n % 10 == 0 { next() >> 40 } else { next() >> (n % 25) }).collect();
        let wanted: HashMap<u64, Vec<ItemRef>> = ids.iter().map(|&id| (id, vec![(0, 0)])).collect();
        let mut data = Vec::new();
        for (n, id) in ids.iter().enumerate().take(200) {
            data.extend(next().to_le_bytes().iter().take(n % 8));
            if n % 2 == 0 { data.extend(id.to_le_bytes()) } else { put_varint(&mut data, *id) }
        }
        let mut simple = Vec::new();
        for i in 0..data.len() {
            let whole = data.get(i..i + 8).map(|w| u64::from_le_bytes(w.try_into().unwrap()));
            let mut j = i;
            let small = varint(&data, &mut j).filter(|_| j - i >= 5);
            simple.extend(whole.into_iter().chain(small).filter(|v| v >> 32 != 0 && wanted.contains_key(v)));
        }
        let mut found = Vec::new();
        RefFinder::new(&wanted).scan(&data, &mut found);
        simple.sort_unstable();
        found.sort_unstable();
        assert!(simple.len() > 150);
        assert_eq!(found, simple);
    }
}
