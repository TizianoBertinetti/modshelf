//! Modelos de objetos (MODL, tipo `0x01661233`): mallas de Comprar y Construir.
//!
//! Vienen en un contenedor RCOL con varias partes: MODL (los niveles de detalle), MLOD (las
//! mallas de un nivel), VRTF (formato de vértice), VBUF (vértices), IBUF (índices) y MATD
//! (material, con la textura principal). Las referencias entre partes son u32: los 4 bits altos
//! dicen el tipo (0 pública, 1 privada, 3 recurso externo) y el resto es el índice + 1.
//!
//! Formato según la documentación pública de la comunidad (s4pi), comprobado con objetos reales:
//! posiciones en Short4 (el cuarto valor es el divisor) o Float3, UV en Short2 por la escala
//! `UVScales` del material, e índices de 16 o 32 bits, a veces guardados como diferencias.

use crate::geom::Mesh;
use crate::key::ResourceKey;

pub const MODL_TYPE: u32 = 0x0166_1233;
pub const MLOD_TYPE: u32 = 0x01D1_0F34;

/// Parámetros del material (hash del nombre).
const DIFFUSE_MAP: u32 = 0x6CC0_FD85;
const UV_SCALES: u32 = 0x4205_20E9;

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o.checked_add(4)?)?.try_into().ok()?))
}

fn key_at(d: &[u8], o: usize) -> Option<ResourceKey> {
    let inst = u64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?);
    Some(ResourceKey::new(u32_at(d, o + 8)?, u32_at(d, o + 12)?, inst))
}

pub struct Rcol<'a> {
    public: usize,
    chunks: Vec<&'a [u8]>,
    pub externals: Vec<ResourceKey>,
}

pub fn parse_rcol(d: &[u8]) -> Option<Rcol<'_>> {
    let public = u32_at(d, 4)? as usize;
    let ext = u32_at(d, 12)? as usize;
    let n = u32_at(d, 16)? as usize;
    if n > 4096 || ext > 4096 {
        return None;
    }
    let mut o = 20 + n * 16;
    let externals = (0..ext).map(|i| key_at(d, o + i * 16)).collect::<Option<Vec<_>>>()?;
    o += ext * 16;
    let chunks = (0..n)
        .map(|i| {
            let (pos, len) = (u32_at(d, o + i * 8)? as usize, u32_at(d, o + i * 8 + 4)? as usize);
            d.get(pos..pos.checked_add(len)?)
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Rcol { public, chunks, externals })
}

pub enum Ref {
    Chunk(usize),
    External(ResourceKey),
}

impl Rcol<'_> {
    pub fn reference(&self, raw: u32) -> Option<Ref> {
        if raw == 0 {
            return None;
        }
        let idx = (raw & 0x0FFF_FFFF).checked_sub(1)? as usize;
        match raw >> 28 {
            0 => Some(Ref::Chunk(idx)),
            1 => Some(Ref::Chunk(idx + self.public)),
            3 => self.externals.get(idx).copied().map(Ref::External),
            _ => None,
        }
    }

    fn chunk(&self, raw: u32) -> Option<&[u8]> {
        match self.reference(raw)? {
            Ref::Chunk(i) => self.chunks.get(i).copied(),
            Ref::External(_) => None,
        }
    }

    fn find(&self, tag: &[u8; 4]) -> Option<&[u8]> {
        self.chunks.iter().copied().find(|c| c.starts_with(tag))
    }

    /// El nivel de detalle más alto del modelo: una parte de este RCOL o un MLOD aparte.
    pub fn best_lod(&self) -> Option<Ref> {
        let m = self.find(b"MODL")?;
        let version = u32_at(m, 4)?;
        let count = u32_at(m, 8)? as usize;
        let mut p = 12 + 24;
        if (0x102..0x300).contains(&version) {
            p += 4 + 24 * u32_at(m, p)? as usize + 8;
        } else if version >= 0x300 {
            p += 20;
        }
        let lods: Vec<(u32, u32)> = (0..count.min(64)).filter_map(|i| Some((u32_at(m, p + i * 20)?, u32_at(m, p + i * 20 + 8)?))).collect();
        // Detalle alto (0), medio (1), bajo (2); los de sombra suman 0x10000.
        let (raw, _) = lods.iter().filter(|l| l.1 < 0x10000).min_by_key(|l| l.1).or(lods.first())?;
        self.reference(*raw)
    }

    /// El MLOD de este RCOL (cuando el nivel de detalle es un recurso aparte).
    pub fn own_mlod(&self) -> Option<usize> {
        self.chunks.iter().position(|c| c.starts_with(b"MLOD"))
    }
}

/// Una malla de objeto con la clave de su textura principal.
pub struct ObjectMesh {
    pub mesh: Mesh,
    pub diffuse: Option<ResourceKey>,
}

/// Hash FNV-32 del texto en minúsculas (así nombra el juego las variantes de material).
pub fn fnv32(s: &str) -> u32 {
    let mut h: u32 = 0x811C_9DC5;
    for b in s.to_ascii_lowercase().bytes() {
        h = h.wrapping_mul(0x0100_0193);
        h ^= b as u32;
    }
    h
}

/// Las entradas de un conjunto de materiales (MTST): (material, estado, variante).
fn mtst_entries(c: &[u8]) -> Vec<(u32, u32, u32)> {
    let count = u32_at(c, 16).unwrap_or(0).min(1024) as usize;
    let size = if 20 + count * 12 <= c.len() { 12 } else { 8 };
    (0..count)
        .filter_map(|i| {
            let o = 20 + i * size;
            Some((u32_at(c, o)?, u32_at(c, o + 4)?, if size == 12 { u32_at(c, o + 8)? } else { 0 }))
        })
        .collect()
}

/// Material: la textura principal y la escala de las UV. Puede ser un MATD o un conjunto MTST:
/// una lista de (material, estado, variante); cada color del objeto (cada OBJD) dice su variante
/// y cada estado (sucio, quemado, encendido…, el hash FNV-32 de su nombre; 0 es el normal) tiene
/// su material.
fn material(rcol: &Rcol, raw: u32, depth: u32, variant: Option<u32>, state: u32) -> (Option<ResourceKey>, [f32; 2]) {
    let none = (None, [1.0 / 32767.0; 2]);
    let Some(c) = rcol.chunk(raw) else { return none };
    if c.starts_with(b"MTST") && depth < 2 {
        let entries = mtst_entries(c);
        let first = |f: &dyn Fn(&(u32, u32, u32)) -> bool| entries.iter().filter(|e| f(e)).map(|e| material(rcol, e.0, depth + 1, None, 0)).find(|m| m.0.is_some());
        // La variante del objeto en el estado pedido, en el normal (0) y en cualquiera.
        if let Some(v) = variant {
            for s in [Some(state), Some(0), None] {
                if let Some(m) = first(&|e| e.2 == v && s.is_none_or(|s| e.1 == s)) {
                    return m;
                }
            }
        }
        // Sin variante: el estado pedido en cualquier variante.
        if state != 0 {
            if let Some(m) = first(&|e| e.1 == state) {
                return m;
            }
        }
        // Si no: el por defecto o el primero de la lista que tenga textura.
        let default = u32_at(c, 12).filter(|&r| r != 0).map(|r| material(rcol, r, depth + 1, None, 0));
        if let Some(m) = default.filter(|m| m.0.is_some()) {
            return m;
        }
        return (16..c.len().saturating_sub(3))
            .step_by(4)
            .filter_map(|o| u32_at(c, o))
            .filter(|&r| r >> 28 <= 1 && r & 0x0FFF_FFFF != 0 && rcol.chunk(r).is_some_and(|x| x.starts_with(b"MATD")))
            .map(|r| material(rcol, r, depth + 1, None, 0))
            .find(|m| m.0.is_some())
            .unwrap_or(none);
    }
    if !c.starts_with(b"MATD") {
        return none;
    }
    let Some(version) = u32_at(c, 4) else { return none };
    let m = 20 + if version >= 0x103 { 8 } else { 0 };
    let Some(mtrl) = c.get(m..) else { return none };
    let count = u32_at(mtrl, 12).unwrap_or(0).min(256) as usize;
    let (mut diffuse, mut scale) = none;
    for i in 0..count {
        let h = 16 + i * 16;
        let (Some(field), Some(kind), Some(n), Some(at)) = (u32_at(mtrl, h), u32_at(mtrl, h + 4), u32_at(mtrl, h + 8), u32_at(mtrl, h + 12)) else { break };
        let at = at as usize;
        match (field, kind) {
            (DIFFUSE_MAP, 4) | (DIFFUSE_MAP, 0x1_0004) => diffuse = key_at(mtrl, at),
            (UV_SCALES, 1) if n >= 2 => {
                if let (Some(a), Some(b)) = (u32_at(mtrl, at), u32_at(mtrl, at + 4)) {
                    let (a, b) = (f32::from_bits(a), f32::from_bits(b));
                    if a != 0.0 && b != 0.0 {
                        scale = [a, b];
                    }
                }
            }
            _ => {}
        }
    }
    (diffuse, scale)
}

fn indices(ibuf: &[u8]) -> Option<Vec<u32>> {
    if !ibuf.starts_with(b"IBUF") {
        return None;
    }
    let flags = u32_at(ibuf, 8)?;
    let body = ibuf.get(16..)?;
    let mut v: Vec<u32> = if flags & 2 != 0 {
        body.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect()
    } else {
        body.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c) as u32).collect()
    };
    if flags & 1 != 0 {
        let mut cur: u32 = 0;
        for x in &mut v {
            cur = cur.wrapping_add(*x);
            *x = if flags & 2 != 0 { cur } else { cur & 0xFFFF };
        }
    }
    Some(v)
}

fn i16_at(b: &[u8], o: usize) -> f32 {
    i16::from_le_bytes([b[o], b[o + 1]]) as f32
}

fn f32_at(b: &[u8], o: usize) -> f32 {
    f32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

/// Los campos de cada malla de un MLOD que es lista de triángulos.
fn mlod_meshes(rcol: &Rcol, mlod: usize) -> Vec<Vec<u32>> {
    let Some(m) = rcol.chunks.get(mlod).copied().filter(|c| c.starts_with(b"MLOD")) else { return Vec::new() };
    let count = u32_at(m, 8).unwrap_or(0).min(256) as usize;
    let mut out = Vec::new();
    let mut p = 12;
    for _ in 0..count {
        let Some(size) = u32_at(m, p) else { break };
        let q = p + 4;
        p = q + size as usize;
        let f: Vec<u32> = (0..12).filter_map(|i| u32_at(m, q + i * 4)).collect();
        if f.len() == 12 && f[5] & 0xFF == 3 {
            out.push(f); // solo listas de triángulos
        }
    }
    out
}

/// Las mallas de un MLOD (parte `mlod` de `rcol`), con la variante de material del objeto
/// (`fnv32` de su propiedad "materialVariant"), si tiene, y el estado (0 el normal).
pub fn object_meshes(rcol: &Rcol, mlod: usize, variant: Option<u32>, state: u32) -> Vec<ObjectMesh> {
    mlod_meshes(rcol, mlod)
        .into_iter()
        .filter_map(|f| {
            let (mat, vrtf, vbuf, ibuf) = (f[1], f[2], f[3], f[4]);
            let (stream, start_index, min_vertex, verts, prims) = (f[6] as usize, f[8] as usize, f[9] as usize, f[10] as usize, f[11] as usize);
            decode(rcol, vrtf, vbuf, ibuf, mat, variant, state, stream, start_index, min_vertex, verts, prims)
        })
        .collect()
}

/// Los estados del objeto que cambian alguna textura (el normal, 0, primero; vacío si no hay
/// otros), sin leer los vértices.
pub fn object_states(rcol: &Rcol, mlod: usize, variant: Option<u32>) -> Vec<u32> {
    let mats: Vec<u32> = mlod_meshes(rcol, mlod).iter().map(|f| f[1]).collect();
    let textures = |s: u32| mats.iter().map(|&m| material(rcol, m, 0, variant, s).0).collect::<Vec<_>>();
    let mut all: Vec<u32> = Vec::new();
    for &m in &mats {
        let Some(c) = rcol.chunk(m).filter(|c| c.starts_with(b"MTST")) else { continue };
        for e in mtst_entries(c) {
            if e.1 != 0 && !all.contains(&e.1) {
                all.push(e.1);
            }
        }
    }
    let normal = textures(0);
    let mut out: Vec<u32> = all.into_iter().filter(|&s| textures(s) != normal).collect();
    if !out.is_empty() {
        out.insert(0, 0);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn decode(rcol: &Rcol, vrtf: u32, vbuf: u32, ibuf: u32, mat: u32, variant: Option<u32>, state: u32, stream: usize, start_index: usize, min_vertex: usize, verts: usize, prims: usize) -> Option<ObjectMesh> {
    let (fmt, vb, ib) = (rcol.chunk(vrtf)?, rcol.chunk(vbuf)?, rcol.chunk(ibuf)?);
    if !fmt.starts_with(b"VRTF") || !vb.starts_with(b"VBUF") || verts == 0 || verts > 1_000_000 {
        return None;
    }
    let stride = u32_at(fmt, 8)? as usize;
    let n = u32_at(fmt, 12)? as usize;
    let extended = u32_at(fmt, 16)? != 0;
    let el_size = if extended { 16 } else { 4 };
    let elements: Vec<(u32, u32, u32, usize)> = (0..n.min(16))
        .filter_map(|i| {
            let o = 20 + i * el_size;
            if extended {
                Some((u32_at(fmt, o)?, u32_at(fmt, o + 4)?, u32_at(fmt, o + 8)?, u32_at(fmt, o + 12)? as usize))
            } else {
                let e = fmt.get(o..o + 4)?;
                Some((e[0] as u32, e[1] as u32, e[2] as u32, e[3] as usize))
            }
        })
        .collect();
    let (diffuse, uv_scale) = material(rcol, mat, 0, variant, state);
    let body = vb.get(16..)?;
    let mut mesh = Mesh::default();
    for v in 0..verts {
        let base = stream + v * stride;
        let vert = body.get(base..base + stride)?;
        let (mut pos, mut uv) = (None, None);
        for &(usage, index, format, off) in &elements {
            match (usage, format) {
                (0, 2) if off + 12 <= stride => pos = Some([f32_at(vert, off), f32_at(vert, off + 4), f32_at(vert, off + 8)]),
                (0, 7) | (0, 12) if off + 8 <= stride => {
                    let w = u16::from_le_bytes([vert[off + 6], vert[off + 7]]);
                    let w = if w == 0 { if format == 7 { 32767.0 } else { 511.0 } } else { w as f32 };
                    pos = Some([i16_at(vert, off) / w, i16_at(vert, off + 2) / w, i16_at(vert, off + 4) / w]);
                }
                (2, 6) if index == 0 && off + 4 <= stride => uv = Some([i16_at(vert, off) * uv_scale[0], i16_at(vert, off + 2) * uv_scale[1]]),
                (2, 1) if index == 0 && off + 8 <= stride => uv = Some([f32_at(vert, off), f32_at(vert, off + 4)]),
                (2, 7) if index == 0 && off + 8 <= stride => uv = Some([i16_at(vert, off) / 32767.0, i16_at(vert, off + 2) / 32767.0]),
                _ => {}
            }
        }
        mesh.positions.push(pos?);
        mesh.uvs.push(uv.unwrap_or([0.0, 0.0]));
    }
    let all = indices(ib)?;
    let tri = all.get(start_index..start_index.checked_add(prims * 3)?)?;
    // Los índices van desde el inicio de la malla; si no entran, son desde el vértice mínimo.
    let shift = if tri.iter().all(|&i| (i as usize) < verts) { 0 } else { min_vertex as u32 };
    mesh.indices = tri.iter().map(|&i| i.wrapping_sub(shift)).collect();
    if mesh.indices.iter().any(|&i| i as usize >= verts) {
        return None;
    }
    mesh.normals = crate::geom::smooth_normals(&mesh);
    Some(ObjectMesh { mesh, diffuse })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un RCOL con un MODL que apunta a su MLOD, y un cuadrado (2 triángulos).
    fn sample() -> Vec<u8> {
        let mut parts: Vec<Vec<u8>> = Vec::new();
        let mut modl = b"MODL".to_vec();
        for v in [0x100u32, 1] {
            modl.extend(v.to_le_bytes());
        }
        modl.extend([0u8; 24]);
        for v in [2u32, 0, 0, 0, 0] {
            modl.extend(v.to_le_bytes()); // LOD alto → parte 2 (MLOD)
        }
        parts.push(modl);
        let mut mlod = b"MLOD".to_vec();
        for v in [0x202u32, 1, 48, 0x1234, 0, 3, 4, 5, 3, 0, 0, 0, 0, 4, 2] {
            mlod.extend(v.to_le_bytes());
        }
        parts.push(mlod);
        let mut vrtf = b"VRTF".to_vec();
        for v in [2u32, 12, 2, 0] {
            vrtf.extend(v.to_le_bytes());
        }
        vrtf.extend([0, 0, 7, 0, 2, 0, 6, 8]);
        parts.push(vrtf);
        let mut vbuf = b"VBUF".to_vec();
        vbuf.extend([0u8; 12]);
        for (x, y) in [(0i16, 0i16), (100, 0), (100, 100), (0, 100)] {
            for s in [x, y, 0, 100, x, y] {
                vbuf.extend(s.to_le_bytes());
            }
        }
        parts.push(vbuf);
        let mut ibuf = b"IBUF".to_vec();
        for v in [2u32, 1, 0] {
            ibuf.extend(v.to_le_bytes()); // diferencias, 16 bits
        }
        for i in [0i16, 1, 1, -2, 2, 1] {
            ibuf.extend(i.to_le_bytes()); // 0 1 2 0 2 3
        }
        parts.push(ibuf);
        let n = parts.len();
        let mut d = Vec::new();
        for v in [3u32, n as u32, 0, 0, n as u32] {
            d.extend(v.to_le_bytes());
        }
        d.extend(vec![0u8; n * 16]);
        let mut pos = d.len() + n * 8;
        for p in &parts {
            d.extend((pos as u32).to_le_bytes());
            d.extend((p.len() as u32).to_le_bytes());
            pos += p.len();
        }
        for p in &parts {
            d.extend(p);
        }
        d
    }

    #[test]
    fn reads_a_model_square() {
        let d = sample();
        let r = parse_rcol(&d).unwrap();
        let Some(Ref::Chunk(i)) = r.best_lod() else { panic!("sin LOD") };
        let ms = object_meshes(&r, i, None, 0);
        assert_eq!(ms.len(), 1);
        let m = &ms[0].mesh;
        assert_eq!(m.indices, vec![0, 1, 2, 0, 2, 3]);
        assert_eq!(m.positions[2], [1.0, 1.0, 0.0]);
        assert!((m.uvs[2][0] - 100.0 / 32767.0).abs() < 1e-6);
    }
}

#[cfg(test)]
mod real {
    /// `MODSHELF_MODLS`: carpeta con modelos extraídos (MODL).
    #[test]
    #[ignore]
    fn reads_real_models() {
        let dir = std::env::var("MODSHELF_MODLS").unwrap();
        let (mut total, mut inside, mut outside, mut with_meshes, mut tris, mut with_tex) = (0, 0, 0, 0, 0, 0);
        for e in std::fs::read_dir(dir).unwrap().flatten().take(3000) {
            let d = std::fs::read(e.path()).unwrap();
            total += 1;
            let Some(r) = super::parse_rcol(&d) else { continue };
            match r.best_lod() {
                Some(super::Ref::Chunk(i)) => {
                    inside += 1;
                    let ms = super::object_meshes(&r, i, None, 0);
                    if !ms.is_empty() {
                        with_meshes += 1;
                        tris += ms.iter().map(|m| m.mesh.indices.len() / 3).sum::<usize>();
                        with_tex += ms.iter().any(|m| m.diffuse.is_some()) as usize;
                    }
                }
                Some(super::Ref::External(_)) => outside += 1,
                None => {}
            }
        }
        eprintln!("{total} modelos: {inside} con el detalle adentro ({with_meshes} con mallas, {with_tex} con textura, {tris} triángulos), {outside} con el detalle aparte");
    }
}

#[cfg(test)]
mod states_survey {
    /// `MODSHELF_DIR`: cuenta los estados de los conjuntos de materiales (MTST) de los .package
    /// de una carpeta (recorre subcarpetas) y prueba nombres para cada hash.
    #[test]
    #[ignore]
    fn survey() {
        fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out)
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("package")) {
                    out.push(p)
                }
            }
        }
        let mut files = Vec::new();
        for d in std::env::var("MODSHELF_DIR").unwrap().split(';') {
            walk(std::path::Path::new(d), &mut files);
        }
        let mut counts: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
        let mut models = 0;
        for f in files {
            let Ok(mut pkg) = crate::Package::open(&f) else { continue };
            let es: Vec<_> = pkg.entries().iter().filter(|e| e.key.type_id == super::MODL_TYPE).cloned().collect();
            for e in es {
                let Ok(d) = pkg.read(&e) else { continue };
                let Some(r) = super::parse_rcol(&d) else { continue };
                for c in r.chunks.iter().filter(|c| c.starts_with(b"MTST")) {
                    models += 1;
                    let count = super::u32_at(c, 16).unwrap_or(0).min(1024) as usize;
                    let size = if 20 + count * 12 <= c.len() { 12 } else { 8 };
                    for i in 0..count {
                        if let Some(s) = super::u32_at(c, 20 + i * size + 4) {
                            *counts.entry(s).or_default() += 1;
                        }
                    }
                }
            }
        }
        let names = "default normal clean dirty burnt burned broken fixed on off lit unlit lightson lightsoff open closed opened wet dry frozen new used empty full glow glowing night day snow snowy rain spring summer fall autumn winter christmas holiday active inactive powered unpowered damaged repaired rusty stained moldy spoiled fresh ruined destroyed puddle dust dusty grimy filthy messy neat tidy sparkle sparkly on_state off_state lighton lightoff burning fire smoke smoking cooking cooked raw rotten base upgrade upgraded mirrored hidden visible shadow ghost lit_on lit_off nightlight daylight fireon fireoff";
        let known: std::collections::HashMap<u32, &str> = names.split(' ').map(|n| (super::fnv32(n), n)).collect();
        let mut v: Vec<_> = counts.into_iter().collect();
        v.sort_by_key(|a| std::cmp::Reverse(a.1));
        eprintln!("{models} conjuntos de materiales");
        for (s, n) in v.iter().take(40) {
            eprintln!("{s:08X} {n:6} {}", known.get(s).copied().unwrap_or("?"));
        }
    }
}

#[cfg(test)]
mod variants {
    /// `MODSHELF_MODL`: un MODL real con conjunto de materiales (MTST) y su variante.
    #[test]
    #[ignore]
    fn each_variant_picks_its_own_texture() {
        let d = std::fs::read(std::env::var("MODSHELF_MODL").unwrap()).unwrap();
        let r = super::parse_rcol(&d).unwrap();
        let i = r.own_mlod().unwrap();
        let base: Vec<_> = super::object_meshes(&r, i, None, 0).iter().map(|m| m.diffuse).collect();
        let v = super::fnv32(&std::env::var("MODSHELF_VARIANT").unwrap());
        let picked: Vec<_> = super::object_meshes(&r, i, Some(v), 0).iter().map(|m| m.diffuse).collect();
        eprintln!("sin variante {base:?}\ncon variante {picked:?}");
        assert!(picked.iter().all(|d| d.is_some()));
    }
}
