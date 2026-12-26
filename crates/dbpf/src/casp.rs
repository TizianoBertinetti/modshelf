//! Lectura de partes de CAS (CASP, tipo `0x034AEECB`): nombre, tipo de prenda, edad/género,
//! colores de swatch y la lista de recursos que usa (mallas, texturas, miniaturas).
//!
//! Orden de campos tomado del parser de s4pi (Sims4Tools). Las versiones están en decimal
//! salvo las que el original escribe en hexadecimal.

use crate::key::ResourceKey;

pub const CASP_TYPE: u32 = 0x034A_EECB;
/// Miniatura de CAS: comparte la instancia con su CASP.
pub const CAS_THUMB_TYPE: u32 = 0x3C1A_F1F2;

/// Lo que se necesita de una parte de CAS para mostrarla y agrupar sus recursos.
#[derive(Debug, Clone, PartialEq)]
pub struct CasPart {
    pub version: u32,
    pub name: String,
    pub body_type: i32,
    pub age_gender: u32,
    /// Colores de los swatches en ARGB.
    pub swatch_colors: Vec<u32>,
    /// Índice (en `tgi_list`) de la miniatura de variante, si la hay.
    pub thumbnail_index: Option<u8>,
    /// Recursos referenciados: mallas, texturas, mapa de regiones, etc.
    pub tgi_list: Vec<ResourceKey>,
    /// `true` si la lectura terminó justo donde empieza la lista de recursos
    /// (señal de que se entendió bien toda la estructura).
    pub fully_parsed: bool,
    /// Bytes sin leer entre el final de la estructura y la lista de recursos (diagnóstico).
    pub unread_bytes: Option<isize>,
    /// Niveles de detalle: nivel (0 = el más detallado) e índices en `tgi_list` de sus mallas.
    pub lods: Vec<CasLod>,
    /// Índices en `tgi_list` de las texturas (si la estructura se pudo leer hasta ahí).
    pub diffuse_key: Option<u8>,
    pub shadow_key: Option<u8>,
    pub normal_key: Option<u8>,
    pub specular_key: Option<u8>,
    /// Orden de capa al componer texturas sobre la piel (más alto, más arriba).
    pub sort_layer: Option<i32>,
    /// Clave del nombre en las tablas de textos (STBL) del juego.
    pub title_key: u32,
    /// `parmFlags` y su posición en los datos (para editarlos en el lugar).
    pub parm_flags: u8,
    pub parm_flags_offset: Option<usize>,
}

/// Bits de `parmFlags`.
pub const PARM_ALLOW_RANDOM: u8 = 0x04;
pub const PARM_ALLOW_LIVE_RANDOM: u8 = 0x40;

#[derive(Debug, Clone, PartialEq)]
pub struct CasLod {
    pub level: u8,
    pub keys: Vec<u8>,
}

impl CasPart {
    /// Las mallas del nivel de detalle más alto (GEOM), en el orden de la lista.
    pub fn best_meshes(&self) -> Vec<ResourceKey> {
        let best = self.lods.iter().map(|l| l.level).min();
        let from_lod = best.map(|l| self.lod_meshes(l)).unwrap_or_default();
        if !from_lod.is_empty() {
            return from_lod;
        }
        // Sin LOD legible: la primera malla de la lista.
        self.tgi_list.iter().filter(|k| k.type_id == GEOM_TYPE).take(1).copied().collect()
    }

    /// Las mallas (GEOM) de un nivel de detalle concreto; vacío si ese nivel no existe.
    pub fn lod_meshes(&self, level: u8) -> Vec<ResourceKey> {
        self.lods
            .iter()
            .filter(|l| l.level == level)
            .flat_map(|l| l.keys.iter().filter_map(|&k| self.tgi_list.get(k as usize)))
            .filter(|k| k.type_id == GEOM_TYPE)
            .copied()
            .collect()
    }

    /// Niveles de detalle que tienen al menos una malla, de más a menos detallado.
    pub fn lod_levels(&self) -> Vec<u8> {
        let mut v: Vec<u8> = self.lods.iter().map(|l| l.level).filter(|&l| !self.lod_meshes(l).is_empty()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Textura principal (difusa), si se pudo leer cuál es.
    pub fn diffuse(&self) -> Option<ResourceKey> {
        self.key_at(self.diffuse_key)
    }

    /// Textura de relieve (normal map), si se pudo leer cuál es.
    pub fn normal(&self) -> Option<ResourceKey> {
        self.key_at(self.normal_key)
    }

    /// Textura de brillo (specular), si se pudo leer cuál es.
    pub fn specular(&self) -> Option<ResourceKey> {
        self.key_at(self.specular_key)
    }

    fn key_at(&self, idx: Option<u8>) -> Option<ResourceKey> {
        idx.and_then(|k| self.tgi_list.get(k as usize)).copied().filter(|k| k.instance != 0)
    }
}

pub const GEOM_TYPE: u32 = 0x015A_1849;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum CaspError {
    #[error("el CASP se corta en el byte {0}")]
    Truncated(usize),
    #[error("posición de la lista de recursos inválida ({0})")]
    BadTgiOffset(usize),
    #[error("nombre inválido")]
    BadName,
}

struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], CaspError> {
        let s = self.buf.get(self.pos..self.pos + n).ok_or(CaspError::Truncated(self.pos))?;
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, CaspError> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, CaspError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, CaspError> {
        Ok(self.u32()? as i32)
    }
    fn u64(&mut self) -> Result<u64, CaspError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn skip(&mut self, n: usize) -> Result<(), CaspError> {
        self.take(n).map(|_| ())
    }
    /// Longitud en formato 7 bits (como BinaryWriter de .NET), en bytes.
    fn varlen(&mut self) -> Result<usize, CaspError> {
        let mut len = 0usize;
        for shift in (0..35).step_by(7) {
            let b = self.u8()?;
            len |= ((b & 0x7F) as usize) << shift;
            if b & 0x80 == 0 {
                return Ok(len);
            }
        }
        Err(CaspError::BadName)
    }
    /// Texto UTF-16 big-endian con prefijo de longitud en bytes.
    fn be_utf16(&mut self) -> Result<String, CaspError> {
        let len = self.varlen()?;
        if len % 2 != 0 {
            return Err(CaspError::BadName);
        }
        let units: Vec<u16> = self.take(len)?.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
        String::from_utf16(&units).map_err(|_| CaspError::BadName)
    }
}

/// Lee los datos (ya descomprimidos) de un CASP.
pub fn parse_casp(data: &[u8]) -> Result<CasPart, CaspError> {
    let mut r = Reader { buf: data, pos: 0 };
    let version = r.u32()?;
    let tgi_offset = r.u32()? as usize + 8;
    let _preset_count = r.u32()?;
    let name = r.be_utf16()?;

    // La lista de recursos se lee primero: es lo más importante y está en una posición fija.
    let tgi_list = read_tgi_list(data, tgi_offset)?;

    // El resto de la estructura depende de la versión. Si algo falla de acá en adelante,
    // igual se devuelve el nombre y la lista de recursos.
    let mut part = CasPart {
        version,
        name,
        body_type: 0,
        age_gender: 0,
        swatch_colors: Vec::new(),
        thumbnail_index: None,
        tgi_list,
        fully_parsed: false,
        unread_bytes: None,
        lods: Vec::new(),
        diffuse_key: None,
        shadow_key: None,
        normal_key: None,
        specular_key: None,
        sort_layer: None,
        title_key: 0,
        parm_flags: 0,
        parm_flags_offset: None,
    };
    if let Ok(()) = parse_body(&mut r, version, &mut part) {
        part.fully_parsed = r.pos == tgi_offset;
        part.unread_bytes = Some(tgi_offset as isize - r.pos as isize);
    }
    Ok(part)
}

fn read_tgi_list(data: &[u8], offset: usize) -> Result<Vec<ResourceKey>, CaspError> {
    let count = *data.get(offset).ok_or(CaspError::BadTgiOffset(offset))? as usize;
    let mut r = Reader { buf: data, pos: offset + 1 };
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        // Orden "IGT": instancia, grupo, tipo.
        let instance = r.u64().map_err(|_| CaspError::BadTgiOffset(offset))?;
        let group = r.u32().map_err(|_| CaspError::BadTgiOffset(offset))?;
        let type_id = r.u32().map_err(|_| CaspError::BadTgiOffset(offset))?;
        out.push(ResourceKey::new(type_id, group, instance));
    }
    Ok(out)
}

fn parse_body(r: &mut Reader, v: u32, part: &mut CasPart) -> Result<(), CaspError> {
    parse_body_header(r, v, part)?;
    parse_body_extras(r, v, part)?;
    parse_body_textures(r, v, part)
}

fn parse_body_header(r: &mut Reader, v: u32, part: &mut CasPart) -> Result<(), CaspError> {
    r.skip(4)?; // sortPriority (f32)
    r.skip(2)?; // secondarySortIndex
    r.skip(4)?; // propertyID
    r.skip(4)?; // auralMaterialHash
    part.parm_flags_offset = Some(r.pos);
    part.parm_flags = r.u8()?;
    if v >= 39 {
        r.skip(1)?; // parmFlags2
    }
    r.skip(8)?; // excludePartFlags
    if v >= 41 {
        r.skip(8)?; // excludePartFlags2
    }
    r.skip(if v >= 36 { 8 } else { 4 })?; // excludeModifierRegionFlags
    // Campos nuevos que s4pi no documenta; medidos sobre CASP reales.
    if v >= 51 {
        r.skip(14)?;
    } else if v >= 50 {
        r.skip(2)?;
    }
    let flag_count = r.u32()? as usize;
    r.skip(flag_count * if v >= 37 { 6 } else { 4 })?;
    r.skip(4)?; // deprecatedPrice
    part.title_key = r.u32()?;
    r.skip(4)?; // partDescriptionKey
    if v >= 43 {
        r.skip(4)?; // createDescriptionKey
    }
    r.skip(1)?; // uniqueTextureSpace
    part.body_type = r.i32()?;
    r.skip(4)?; // bodySubType
    part.age_gender = r.u32()?;
    if v >= 0x20 {
        r.skip(4)?; // species
    }
    if v >= 34 {
        r.skip(2 + 1 + 9)?; // packID, packFlags, reserved2
    } else {
        let unused2 = r.u8()?;
        if unused2 > 0 {
            r.skip(1)?;
        }
    }
    let swatches = r.u8()? as usize;
    part.swatch_colors = (0..swatches).map(|_| r.u32()).collect::<Result<_, _>>()?;
    r.skip(1)?; // buffResKey
    let thumb = r.u8()?;
    part.thumbnail_index = ((thumb as usize) < part.tgi_list.len()).then_some(thumb);
    Ok(())
}

fn parse_body_extras(r: &mut Reader, v: u32, part: &mut CasPart) -> Result<(), CaspError> {
    if v >= 0x1C {
        r.skip(8)?; // voiceEffectHash
    }
    if v >= 0x1E {
        let used = r.u8()?;
        if used > 0 {
            r.skip(12)?; // materialSet upper/lower/shoes
        }
    }
    if v >= 0x1F {
        r.skip(4)?; // hideForOccultFlags
    }
    if v >= 38 {
        r.skip(8)?; // oppositeGenderPart
    }
    if v >= 39 {
        r.skip(8)?; // fallbackPart
    }
    if v >= 46 {
        r.skip(52)?; // sliders: desde v46 hay 8 bytes más al principio
    } else if v >= 44 {
        r.skip(44)?; // sliders de opacidad, tono, saturación y brillo
    }
    r.skip(1)?; // nakedKey
    r.skip(1)?; // parentKey
    if v >= 46 {
        r.skip(1)?; // sin documentar
    }
    part.sort_layer = Some(r.i32()?);
    let lods = r.u8()? as usize;
    for _ in 0..lods {
        let level = r.u8()?;
        r.skip(4)?; // unused
        let assets = r.u8()? as usize;
        r.skip(assets * 12)?;
        let keys = r.u8()? as usize;
        let keys = r.take(keys)?.to_vec();
        part.lods.push(CasLod { level, keys });
    }
    Ok(())
}

fn parse_body_textures(r: &mut Reader, v: u32, part: &mut CasPart) -> Result<(), CaspError> {
    let slots = r.u8()? as usize;
    r.skip(slots)?;
    part.diffuse_key = Some(r.u8()?);
    part.shadow_key = Some(r.u8()?);
    r.skip(1)?; // compositionMethod
    r.skip(1)?; // regionMapKey
    let overrides = r.u8()? as usize;
    r.skip(overrides * 5)?;
    part.normal_key = Some(r.u8()?);
    part.specular_key = Some(r.u8()?);
    if v >= 0x1B {
        r.skip(4)?; // sharedUVMapSpace
    }
    if v >= 0x1E {
        r.skip(1)?; // emissionMapKey
    }
    if v >= 42 {
        r.skip(1)?; // reservedByte
    }
    // Bytes finales sin documentar.
    if v >= 52 {
        r.skip(2)?;
    } else if v >= 49 {
        r.skip(1)?;
    }
    Ok(())
}

/// Nombre legible del tipo de prenda (`bodyType`) para los valores más comunes.
pub fn body_type_name(body_type: i32) -> &'static str {
    match body_type {
        1 => "Sombreros",
        2 => "Pelo",
        3 => "Cabeza",
        4 => "Rostro",
        5 => "Cuerpo entero",
        6 => "Partes de arriba",
        7 => "Partes de abajo",
        8 => "Calzado",
        10..=11 => "Accesorios",
        12 => "Aros",
        13 => "Anteojos",
        14 => "Collares",
        15 => "Guantes",
        16..=17 => "Pulseras",
        18..=19 => "Anillos",
        20..=22 => "Rostro",
        23 => "Cejas",
        24 => "Ojos",
        25 => "Lápiz labial",
        26 => "Sombra de ojos",
        27 => "Delineador",
        28 => "Rubor",
        29 => "Base",
        30 => "Cejas",
        31 => "Pestañas",
        34 => "Iris",
        35..=37 => "Piercings",
        38..=40 => "Tatuajes",
        41 => "Medias",
        42..=46 => "Maquillaje",
        _ => "Otros",
    }
}

/// Edades (bits bajos de `ageGender`) y género (bits 0x1000/0x2000).
pub fn age_gender_labels(age_gender: u32) -> (Vec<&'static str>, &'static str) {
    const AGES: [(u32, &str); 8] = [
        (0x01, "Bebé"),
        (0x80, "Lactante"),
        (0x02, "Niño pequeño"),
        (0x04, "Niño"),
        (0x08, "Adolescente"),
        (0x10, "Joven adulto"),
        (0x20, "Adulto"),
        (0x40, "Anciano"),
    ];
    let ages = AGES.iter().filter(|(b, _)| age_gender & b != 0).map(|&(_, n)| n).collect();
    let gender = match (age_gender & 0x1000 != 0, age_gender & 0x2000 != 0) {
        (true, true) => "Unisex",
        (true, false) => "Masculino",
        (false, true) => "Femenino",
        _ => "—",
    };
    (ages, gender)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_name_and_tgi_list_of_minimal_casp() {
        // version 0x1B (sin campos nuevos), nombre "Ab", lista de 1 recurso.
        let mut d = Vec::new();
        d.extend_from_slice(&0x1Bu32.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes()); // offset, se completa abajo
        d.extend_from_slice(&0u32.to_le_bytes()); // presets
        d.push(4); // 4 bytes de nombre
        d.extend_from_slice(&[0, b'A', 0, b'b']);
        let tgi = d.len();
        d.push(1);
        d.extend_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
        d.extend_from_slice(&0x8000_0000u32.to_le_bytes());
        d.extend_from_slice(&0x015A_1849u32.to_le_bytes());
        d[4..8].copy_from_slice(&((tgi - 8) as u32).to_le_bytes());
        let p = parse_casp(&d).unwrap();
        assert_eq!(p.name, "Ab");
        assert_eq!(p.tgi_list, vec![ResourceKey::new(0x015A_1849, 0x8000_0000, 0x1122_3344_5566_7788)]);
        assert!(!p.fully_parsed);
    }

    #[test]
    fn lod_levels_and_meshes_by_level() {
        let geom = |i| ResourceKey::new(GEOM_TYPE, 0, i);
        let mut d = Vec::new();
        d.extend_from_slice(&0x1Bu32.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.push(0);
        let tgi = d.len();
        d.push(0);
        d[4..8].copy_from_slice(&((tgi - 8) as u32).to_le_bytes());
        let mut p = parse_casp(&d).unwrap();
        p.tgi_list = vec![geom(1), ResourceKey::new(0x00B2_D882, 0, 9), geom(2), geom(3)];
        p.lods = vec![
            CasLod { level: 2, keys: vec![3] },
            CasLod { level: 0, keys: vec![0, 1] },
            CasLod { level: 1, keys: vec![2] },
            CasLod { level: 3, keys: vec![1] }, // solo una textura: no cuenta como nivel con malla
        ];
        assert_eq!(p.lod_levels(), vec![0, 1, 2]);
        assert_eq!(p.best_meshes(), vec![geom(1)]);
        assert_eq!(p.lod_meshes(1), vec![geom(2)]);
        assert!(p.lod_meshes(3).is_empty());
        assert!(p.lod_meshes(7).is_empty());
    }

    #[test]
    fn long_names_use_multibyte_length() {
        let name: String = "x".repeat(100);
        let mut d = vec![0u8; 12];
        d.extend_from_slice(&[0xC8, 0x01]); // 200 bytes
        for c in name.encode_utf16() {
            d.extend_from_slice(&c.to_be_bytes());
        }
        let tgi = d.len();
        d.push(0);
        d[4..8].copy_from_slice(&((tgi - 8) as u32).to_le_bytes());
        assert_eq!(parse_casp(&d).unwrap().name, name);
    }

    #[test]
    fn age_gender_decodes() {
        // 0x2078: valor real de una prenda femenina de adolescente a anciana.
        let (ages, g) = age_gender_labels(0x2078);
        assert_eq!(ages, vec!["Adolescente", "Joven adulto", "Adulto", "Anciano"]);
        assert_eq!(g, "Femenino");
    }

    /// Un CASP completo de la versión pedida. Los campos que no se leen van con 0xEE, para que
    /// correrse un solo byte se note. `(desde, hasta, bytes)` es la tabla del formato.
    fn sample(v: u32, rare: bool) -> Vec<u8> {
        let mut d = Vec::new();
        let gap = |d: &mut Vec<u8>, sizes: &[(u32, u32, usize)]| {
            for &(from, to, n) in sizes {
                if (from..=to).contains(&v) {
                    d.extend(std::iter::repeat_n(0xEE, n));
                }
            }
        };
        const ALL: u32 = u32::MAX;
        d.extend_from_slice(&v.to_le_bytes());
        d.extend_from_slice(&[0; 8]); // posición de la lista (abajo) y presets
        d.extend_from_slice(&[4, 0, b'A', 0, b'b']);
        gap(&mut d, &[(0, ALL, 14)]); // orden, propiedad y sonido
        d.push(0x44); // parmFlags
        gap(&mut d, &[(39, ALL, 1), (0, ALL, 8), (41, ALL, 8), (0, 35, 4), (36, ALL, 8), (50, 50, 2), (51, ALL, 14)]);
        d.extend_from_slice(&3u32.to_le_bytes()); // etiquetas
        gap(&mut d, &[(0, 36, 3 * 4), (37, ALL, 3 * 6), (0, ALL, 4)]);
        d.extend_from_slice(&0x00C0_FFEEu32.to_le_bytes()); // nombre en las tablas de textos
        gap(&mut d, &[(0, ALL, 4), (43, ALL, 4), (0, ALL, 1)]);
        d.extend_from_slice(&6i32.to_le_bytes()); // tipo de cuerpo
        gap(&mut d, &[(0, ALL, 4)]);
        d.extend_from_slice(&0x2078u32.to_le_bytes()); // edades y género
        gap(&mut d, &[(32, ALL, 4), (34, ALL, 12)]);
        if v < 34 {
            d.push(rare as u8);
            d.extend(rare.then_some(0xEE));
        }
        d.push(2);
        d.extend_from_slice(&0xFF11_2233u32.to_le_bytes());
        d.extend_from_slice(&0xFF44_5566u32.to_le_bytes());
        d.extend_from_slice(&[0xEE, 3]); // buff y miniatura
        gap(&mut d, &[(28, ALL, 8)]);
        if v >= 30 {
            d.push(rare as u8);
            d.extend(std::iter::repeat_n(0xEE, if rare { 12 } else { 0 }));
        }
        gap(&mut d, &[(31, ALL, 4), (38, ALL, 8), (39, ALL, 8), (44, 45, 44), (46, ALL, 52), (0, ALL, 2), (46, ALL, 1)]);
        d.extend_from_slice(&(-7i32).to_le_bytes()); // capa
        d.push(2);
        for (level, assets, keys) in [(1u8, 0u8, &[2u8][..]), (0, 2, &[0, 1][..])] {
            d.push(level);
            gap(&mut d, &[(0, ALL, 4)]);
            d.push(assets);
            gap(&mut d, &[(0, ALL, assets as usize * 12)]);
            d.push(keys.len() as u8);
            d.extend_from_slice(keys);
        }
        d.extend_from_slice(&[2, 0xEE, 0xEE, 3, 4]); // ranuras, difusa y sombra
        gap(&mut d, &[(0, ALL, 2)]);
        d.push(2);
        gap(&mut d, &[(0, ALL, 2 * 5)]);
        d.extend_from_slice(&[5, 6]); // relieve y brillo
        gap(&mut d, &[(27, ALL, 4), (30, ALL, 1), (42, ALL, 1), (49, 51, 1), (52, ALL, 2)]);
        let list = d.len() as u32 - 8;
        d[4..8].copy_from_slice(&list.to_le_bytes());
        let keys = sample_keys();
        d.push(keys.len() as u8);
        for k in keys {
            d.extend_from_slice(&k.instance.to_le_bytes());
            d.extend_from_slice(&k.group.to_le_bytes());
            d.extend_from_slice(&k.type_id.to_le_bytes());
        }
        d
    }

    fn sample_keys() -> Vec<ResourceKey> {
        let texture = 0x00B2_D882;
        [(GEOM_TYPE, 1), (GEOM_TYPE, 2), (GEOM_TYPE, 3), (texture, 4), (texture, 5), (texture, 6), (texture, 0)]
            .map(|(t, i)| ResourceKey::new(t, 0x8000_0000, i))
            .to_vec()
    }

    #[test]
    fn cada_version_se_lee_entera() {
        let keys = sample_keys();
        for v in 26..=53 {
            for rare in [false, true] {
                let d = sample(v, rare);
                let p = parse_casp(&d).unwrap();
                assert!(p.fully_parsed, "v{v}: sobran {:?} bytes", p.unread_bytes);
                assert_eq!(p.unread_bytes, Some(0));
                assert_eq!((p.version, p.name.as_str(), p.body_type, p.age_gender), (v, "Ab", 6, 0x2078), "v{v}");
                assert_eq!((p.title_key, p.sort_layer), (0x00C0_FFEE, Some(-7)), "v{v}");
                assert_eq!(p.swatch_colors, [0xFF11_2233, 0xFF44_5566], "v{v}");
                assert_eq!(p.thumbnail_index, Some(3));
                assert_eq!((p.parm_flags, p.parm_flags_offset.map(|at| d[at])), (0x44, Some(0x44)), "v{v}");
                assert_eq!(
                    p.lods,
                    [CasLod { level: 1, keys: vec![2] }, CasLod { level: 0, keys: vec![0, 1] }],
                    "v{v}"
                );
                assert_eq!(p.best_meshes(), [keys[0], keys[1]]);
                assert_eq!((p.diffuse(), p.normal(), p.shadow_key), (Some(keys[3]), Some(keys[5]), Some(4)), "v{v}");
                assert_eq!(p.specular(), None, "una clave vacía no es una textura");
            }
        }
    }

    #[test]
    fn un_casp_cortado_conserva_lo_leido() {
        let whole = sample(51, false);
        // Se corta la estructura, no la lista: queda el nombre y las mallas, y se avisa que no está completo
        let list = whole.len() - 1 - 16 * sample_keys().len();
        let mut d = whole[..60].to_vec();
        d.extend_from_slice(&whole[list..]);
        d[4..8].copy_from_slice(&(60u32 - 8).to_le_bytes());
        d.truncate(60 + 1 + 16 * sample_keys().len());
        let p = parse_casp(&d).unwrap();
        assert!(!p.fully_parsed);
        assert_eq!((p.name.as_str(), p.tgi_list.len()), ("Ab", 7));
        assert_eq!(p.best_meshes(), [sample_keys()[0]], "sin niveles legibles, la primera malla");
        // Y si se corta la lista, es un error con su posición
        assert_eq!(parse_casp(&whole[..whole.len() - 1]), Err(CaspError::BadTgiOffset(list)));
        assert_eq!(parse_casp(&whole[..6]), Err(CaspError::Truncated(4)));
    }

    #[test]
    fn nombres_de_lo_que_se_ve_en_el_juego() {
        for (t, name) in [(1, "Sombreros"), (2, "Pelo"), (6, "Partes de arriba"), (7, "Partes de abajo"), (8, "Calzado"), (99, "Otros")] {
            assert_eq!(body_type_name(t), name);
        }
        assert_eq!(age_gender_labels(0x1020).1, "Masculino");
        assert_eq!(age_gender_labels(0x3020).1, "Unisex");
        assert_eq!(age_gender_labels(0).1, "—");
    }
}
