//! Mallas de CAS (GEOM, tipo `0x015A1849`): vértices, normales, coordenadas de textura y triángulos.
//!
//! Estructura según s4pi (GEOM.cs): cabecera, material MTNF opcional, formato de vértice
//! (uso, tipo y tamaño de cada elemento), los vértices y la lista de triángulos. Para animar:
//! los huesos de cada vértice (uso 4, índices en la lista de huesos de la malla) con su peso
//! (uso 5) y esa lista de hashes de huesos, que está justo antes del bloque de claves.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Hasta 4 huesos por vértice (índices en `bone_hashes`) y su peso.
    pub bones: Vec<[u8; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub bone_hashes: Vec<u32>,
    /// Segundo juego de UV (donde se leen los mapas de deformación) y la etiqueta de cada
    /// vértice (bits 0-5: mezcla piel/bata; bits 8-15: cuánto lo mueven los mapas).
    pub uv1: Vec<[f32; 2]>,
    pub tags: Vec<u32>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum GeomError {
    #[error("no es una malla GEOM")]
    NotGeom,
    #[error("la malla se corta en el byte {0}")]
    Truncated(usize),
    #[error("formato de malla no soportado: {0}")]
    Unsupported(String),
}

struct R<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> R<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], GeomError> {
        let s = self.b.get(self.p..self.p.checked_add(n).ok_or(GeomError::Truncated(self.p))?).ok_or(GeomError::Truncated(self.p))?;
        self.p += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, GeomError> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, GeomError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
}

/// En el juego, la GEOM viene dentro de un contenedor RCOL: versión, cantidades de recursos
/// internos y externos, sus claves (16 bytes cada una) y la posición y tamaño de cada parte.
fn unwrap_rcol(data: &[u8]) -> Option<&[u8]> {
    let u = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let external = u(12)?;
    let internal = u(16)?;
    if internal == 0 || internal > 64 || external > 1024 {
        return None;
    }
    let table = 20 + (internal + external) * 16;
    (0..internal).find_map(|i| {
        let (off, size) = (u(table + i * 8)?, u(table + i * 8 + 4)?);
        let chunk = data.get(off..off.checked_add(size)?)?;
        chunk.starts_with(b"GEOM").then_some(chunk)
    })
}

pub fn parse_geom(data: &[u8]) -> Result<Mesh, GeomError> {
    let data = geom_part(data)?;
    let mut r = R { b: data, p: 0 };
    let tgi_start = skip_to_vertices(&mut r)?;
    let (verts, fmt) = read_vertex_format(&mut r)?;
    let (mut m, has_n, has_uv) = decode_vertices(&mut r, verts, &fmt)?;
    if m.positions.len() != verts {
        return Err(GeomError::Unsupported("vértices sin posición".into()));
    }
    read_indices(&mut r, &mut m)?;
    finalize_mesh(&mut m, data, tgi_start, verts, has_n, has_uv)?;
    Ok(m)
}

/// Cuántos triángulos tiene la malla, sin decodificar los vértices.
pub fn geom_triangles(data: &[u8]) -> Result<usize, GeomError> {
    let mut r = R { b: geom_part(data)?, p: 0 };
    skip_to_vertices(&mut r)?;
    let (verts, fmt) = read_vertex_format(&mut r)?;
    r.take(verts * fmt.iter().map(|f| f.1).sum::<usize>())?;
    let groups = r.u32()? as usize;
    let mut indices = 0;
    for _ in 0..groups.min(16) {
        let per = r.u8()? as usize;
        let count = r.u32()? as usize;
        if !matches!(per, 2 | 4) {
            return Err(GeomError::Unsupported(format!("índices de {per} bytes")));
        }
        r.take(count * per)?;
        indices += count;
    }
    Ok(indices / 3)
}

fn geom_part(data: &[u8]) -> Result<&[u8], GeomError> {
    if data.starts_with(b"GEOM") { Ok(data) } else { unwrap_rcol(data).ok_or(GeomError::NotGeom) }
}

/// Pasa el encabezado y devuelve dónde empieza el bloque de claves.
fn skip_to_vertices(r: &mut R) -> Result<usize, GeomError> {
    if r.take(4)? != b"GEOM" {
        return Err(GeomError::NotGeom);
    }
    let _version = r.u32()?;
    let tgi_start = r.u32()? as usize + 12;
    let _tgi_size = r.u32()?;
    let shader = r.u32()?;
    if shader != 0 {
        let len = r.u32()? as usize;
        r.take(len)?; // MTNF
    }
    let _merge_group = r.u32()?;
    let _sort_order = r.u32()?;
    Ok(tgi_start)
}

fn read_vertex_format(r: &mut R) -> Result<(usize, Vec<(u32, usize)>), GeomError> {
    let verts = r.u32()? as usize;
    let formats = r.u32()? as usize;
    if formats > 32 || verts > 2_000_000 {
        return Err(GeomError::Unsupported(format!("{formats} elementos por vértice, {verts} vértices")));
    }
    let mut fmt = Vec::with_capacity(formats);
    for _ in 0..formats {
        let usage = r.u32()?;
        let _data_type = r.u32()?;
        let size = r.u8()? as usize;
        fmt.push((usage, size));
    }
    Ok((verts, fmt))
}

/// `N` números seguidos. Quien llama ya comprobó el tamaño.
fn floats<const N: usize>(e: &[u8]) -> [f32; N] {
    std::array::from_fn(|i| f32::from_le_bytes(e[i * 4..i * 4 + 4].try_into().unwrap()))
}

fn decode_vertices(r: &mut R, verts: usize, fmt: &[(u32, usize)]) -> Result<(Mesh, bool, bool), GeomError> {
    let stride: usize = fmt.iter().map(|f| f.1).sum();
    let block = r.take(verts * stride)?;
    let mut m = Mesh::default();
    // El tope es lo que hay en el archivo: una cantidad inventada no reserva de más
    let expected = verts.min(block.len());
    m.positions.reserve(expected);
    m.normals.reserve(expected);
    m.uvs.reserve(expected);
    let (mut has_n, mut has_uv) = (false, false);
    for v in block.chunks_exact(stride.max(1)).take(verts) {
        let mut o = 0;
        let mut uv_sets = 0;
        for &(usage, size) in fmt {
            let e = &v[o..o + size];
            match (usage, size) {
                (1, 12) => {
                    m.positions.push(floats(e));
                }
                (2, 12) => {
                    m.normals.push(floats(e));
                    has_n = true;
                }
                // Puede haber varios juegos de UV: el primero es el de la textura, el segundo el de
                // las formas del cuerpo y los demás no se usan.
                (3, 8) => {
                    match uv_sets {
                        0 => m.uvs.push(floats(e)),
                        1 => m.uv1.push(floats(e)),
                        _ => {}
                    }
                    uv_sets += 1;
                    has_uv = true;
                }
                (7, 4) => m.tags.push(u32::from_le_bytes(e.try_into().unwrap())),
                (4, 4) => m.bones.push([e[0], e[1], e[2], e[3]]),
                (5, 16) => m.weights.push(floats(e)),
                (5, 4) => m.weights.push([e[0], e[1], e[2], e[3]].map(|x| x as f32 / 255.0)),
                _ => {}
            }
            o += size;
        }
    }
    Ok((m, has_n, has_uv))
}

fn read_indices(r: &mut R, m: &mut Mesh) -> Result<(), GeomError> {
    let groups = r.u32()? as usize;
    for _ in 0..groups.min(16) {
        let per = r.u8()? as usize;
        let count = r.u32()? as usize;
        let idx = r.take(count * per)?;
        match per {
            2 => m.indices.extend(idx.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c) as u32)),
            4 => m.indices.extend(idx.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c))),
            n => return Err(GeomError::Unsupported(format!("índices de {n} bytes"))),
        }
    }
    Ok(())
}

fn finalize_mesh(
    m: &mut Mesh,
    data: &[u8],
    tgi_start: usize,
    verts: usize,
    has_n: bool,
    has_uv: bool,
) -> Result<(), GeomError> {
    if m.indices.iter().any(|&i| i as usize >= verts) {
        return Err(GeomError::Unsupported("triángulos fuera de rango".into()));
    }
    if m.uv1.len() != verts || m.tags.len() != verts {
        m.uv1.clear();
        m.tags.clear();
    }
    if m.bones.len() != verts || m.weights.len() != verts {
        m.bones.clear();
        m.weights.clear();
    } else {
        m.bone_hashes = bone_hashes(data, tgi_start, &m.bones);
        if m.bone_hashes.is_empty() {
            m.bones.clear();
            m.weights.clear();
        }
    }
    if !has_uv {
        m.uvs = vec![[0.0, 0.0]; verts];
    }
    if !has_n {
        m.normals = smooth_normals(m);
    }
    Ok(())
}

/// La lista de huesos (cantidad y hashes u32) termina donde empieza el bloque de claves (en la
/// versión 15 sigue un u32 más, en cero): se busca la cantidad que encaja y alcanza para todos
/// los índices que usan los vértices.
fn bone_hashes(data: &[u8], tgi_start: usize, bones: &[[u8; 4]]) -> Vec<u32> {
    let need = bones.iter().flatten().map(|&b| b as usize + 1).max().unwrap_or(0);
    let u = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    for gap in [0, 4] {
        let Some(end) = tgi_start.checked_sub(gap) else { continue };
        if gap > 0 && u(end) != Some(0) {
            continue;
        }
        for n in need.max(1)..=256 {
            let Some(at) = end.checked_sub(4 * (n + 1)) else { break };
            if u(at) == Some(n as u32) {
                return (0..n).filter_map(|i| u(at + 4 + 4 * i)).collect();
            }
        }
    }
    Vec::new()
}

/// Normales calculadas a partir de los triángulos, para mallas que no las traen.
pub(crate) fn smooth_normals(m: &Mesh) -> Vec<[f32; 3]> {
    let mut n = vec![[0.0f32; 3]; m.positions.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        let (pa, pb, pc) = (m.positions[a], m.positions[b], m.positions[c]);
        let u = [pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]];
        let v = [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]];
        let f = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        for i in [a, b, c] {
            for k in 0..3 {
                n[i][k] += f[k];
            }
        }
    }
    for v in &mut n {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
        v.iter_mut().for_each(|x| *x /= l);
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un triángulo con posición, normal y UV, como lo escribe Sims 4 Studio.
    pub fn triangle() -> Vec<u8> {
        triangle_with(&[(3, 1, 8)], |p| vec![p[0], p[1]])
    }

    /// Igual, con otros datos por vértice después de la posición y la normal.
    fn triangle_with(extra: &[(u32, u32, u8)], values: impl Fn([f32; 3]) -> Vec<f32>) -> Vec<u8> {
        let mut d = b"GEOM".to_vec();
        for v in [14u32, 0, 0, 0, 0, 0, 3, 2 + extra.len() as u32] {
            d.extend(v.to_le_bytes()); // versión, tgi, tgi, shader 0, merge, sort, 3 vértices, formatos
        }
        for &(usage, ty, size) in [(1u32, 1u32, 12u8), (2, 1, 12)].iter().chain(extra) {
            d.extend(usage.to_le_bytes());
            d.extend(ty.to_le_bytes());
            d.push(size);
        }
        let verts = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        for p in verts {
            for x in p.iter().chain([0.0f32, 0.0, 1.0].iter()).chain(values(p).iter()) {
                d.extend(x.to_le_bytes());
            }
        }
        d.extend(1u32.to_le_bytes());
        d.push(2);
        d.extend(3u32.to_le_bytes());
        for i in [0u16, 1, 2] {
            d.extend(i.to_le_bytes());
        }
        d
    }

    #[test]
    fn reads_a_triangle() {
        let m = parse_geom(&triangle()).unwrap();
        assert_eq!(geom_triangles(&triangle()), Ok(1));
        // Cortado en cualquier punto antes de los índices, da error en vez de un número inventado
        let whole = triangle();
        assert!((0..whole.len()).all(|n| geom_triangles(&whole[..n]).is_err() || parse_geom(&whole[..n]).is_ok()));
        assert_eq!(geom_triangles(b"DDS 1234"), Err(GeomError::NotGeom));
        assert_eq!(m.positions.len(), 3);
        assert_eq!(m.indices, vec![0, 1, 2]);
        assert_eq!(m.uvs[1], [1.0, 0.0]);
        assert_eq!(m.normals[0], [0.0, 0.0, 1.0]);
    }

    /// Algunas mallas traen tres juegos de UV: el tercero no puede hacer perder el segundo ni las
    /// marcas, que son los que aplican la forma del cuerpo.
    #[test]
    fn a_third_uv_set_does_not_drop_the_second() {
        let tag = f32::from_bits(7);
        let data = triangle_with(&[(3, 1, 8), (3, 1, 8), (3, 1, 8), (7, 3, 4)], |p| vec![p[0], p[1], 0.5, 0.25, 9.0, 9.0, tag]);
        let m = parse_geom(&data).unwrap();
        assert_eq!(m.uvs[1], [1.0, 0.0]);
        assert_eq!(m.uv1, vec![[0.5, 0.25]; 3]);
        assert_eq!(m.tags, vec![7; 3]);
    }

    #[test]
    fn reads_geom_inside_rcol() {
        let g = triangle();
        let mut d = Vec::new();
        for v in [3u32, 0, 0, 0, 1] {
            d.extend(v.to_le_bytes());
        }
        d.extend([0u8; 16]); // clave del recurso interno
        d.extend(44u32.to_le_bytes());
        d.extend((g.len() as u32).to_le_bytes());
        d.extend(&g);
        assert_eq!(parse_geom(&d).unwrap().indices, vec![0, 1, 2]);
    }

    #[test]
    fn rejects_other_data() {
        assert_eq!(parse_geom(b"DDS 1234"), Err(GeomError::NotGeom));
        let mut t = triangle();
        t.truncate(t.len() - 3);
        assert!(matches!(parse_geom(&t), Err(GeomError::Truncated(_))));
    }
}
