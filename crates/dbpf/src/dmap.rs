//! Mapas de deformación (DMAP, tipo `0xDB43E069`): cuánto se mueve cada punto del cuerpo con un
//! slider de cara o de cuerpo, guardado como imagen sobre el segundo juego de UV de las mallas.
//!
//! Cabecera: versión, ancho doble, alto, edad y género, especie (versión 6 en adelante),
//! físico (u8), forma o normales (u8), columnas y filas mínimas y máximas (u32), canal de
//! "bata" (u8: 0 presente, 1 descartado, 2 copia de la piel), en la versión 7 los rangos de
//! valores (mínimo y amplitud, de la piel y, si está, de la bata), el total de bytes y una
//! línea por fila. Cada línea: tamaño (u16), compresión (0 sin, 1 por repetición, 2 vacía),
//! canal de bata (u8, salvo vacía) y los píxeles: 3 bytes (X, Y, Z de la piel) más 3 de la bata
//! si está presente. Por repetición: cantidad de índices (u8), dos tablas de u16 que solo
//! sirven para saltar, y entradas de repetición (u8) + un píxel. Un byte 0x80 es "sin cambio";
//! el resto vale `byte * amplitud / 255 + mínimo`.

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DeformerMap {
    pub age_gender: u32,
    pub physique: u8,
    pub normals: bool,
    /// Ancho y alto del mapa completo (el ancho guardado es el doble).
    pub map_width: u32,
    pub map_height: u32,
    pub min_col: u32,
    pub max_col: u32,
    pub min_row: u32,
    pub max_row: u32,
    /// Desplazamiento de cada píxel del recorte (fila por fila), para piel ajustada y para bata.
    pub skin: Vec<[f32; 3]>,
    pub robe: Vec<[f32; 3]>,
}

struct R<'a> {
    d: &'a [u8],
    i: usize,
}

impl R<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.d.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }
}

fn value(b: u8, min: f32, range: f32) -> f32 {
    if b == 0x80 {
        0.0
    } else {
        b as f32 * range / 255.0 + min
    }
}

pub fn parse_dmap(d: &[u8]) -> Option<DeformerMap> {
    let mut r = R { d, i: 0 };
    let version = r.u32()?;
    let doubled = r.u32()?;
    let height = r.u32()?;
    let age_gender = r.u32()?;
    if version > 5 {
        r.u32()?; // especie
    }
    let physique = r.u8()?;
    let normals = r.u8()? != 0;
    let (min_col, max_col, min_row, max_row) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
    let robe_channel = r.u8()?;
    let (mut skin_range, mut robe_range) = if normals { ((-0.75, 1.5), (-0.75, 1.5)) } else { ((-0.2, 0.4), (-0.2, 0.4)) };
    if version > 6 {
        skin_range = (r.f32()?, r.f32()?);
        robe_range = if robe_channel == 0 { (r.f32()?, r.f32()?) } else { skin_range };
    }
    let total = r.u32()?;
    // Un mapa vacío (sin bytes, o con el recorte al revés) no mueve nada.
    let (width, rows) = match (max_col.checked_sub(min_col), max_row.checked_sub(min_row)) {
        (Some(w), Some(h)) if total != 0 => (w as usize + 1, h as usize + 1),
        _ => (0, 0),
    };
    if width > 4096 || rows > 4096 {
        return None;
    }
    let mut m = DeformerMap {
        age_gender,
        physique,
        normals,
        map_width: doubled / 2,
        map_height: height,
        min_col,
        max_col,
        min_row,
        max_row,
        skin: vec![[0.0; 3]; width * rows],
        robe: vec![[0.0; 3]; width * rows],
    };
    if width == 0 {
        return Some(m);
    }
    for row in 0..rows {
        let start = r.i;
        let size = r.u16()? as usize;
        let compression = r.u8()?;
        let robe = if compression == 2 { 1 } else { r.u8()? };
        let px = if robe == 0 { 6 } else { 3 };
        let mut put = |col: usize, p: &[u8]| {
            let at = row * width + col;
            let s = [0, 1, 2].map(|c| value(p[c], skin_range.0, skin_range.1));
            m.skin[at] = s;
            m.robe[at] = match robe {
                0 => [3, 4, 5].map(|c| value(p[c], robe_range.0, robe_range.1)),
                2 => s,
                _ => [0.0; 3],
            };
        };
        match compression {
            0 => {
                let data = r.take(width * px)?;
                for (col, p) in data.chunks_exact(px).enumerate() {
                    put(col, p);
                }
            }
            1 => {
                let n = r.u8()? as usize;
                r.take(n * 4)?; // tablas para saltar
                let data = r.take(size.checked_sub(5 + 4 * n)?)?;
                let mut col = 0;
                for e in data.chunks_exact(px + 1) {
                    for _ in 0..e[0] {
                        if col < width {
                            put(col, &e[1..]);
                        }
                        col += 1;
                    }
                }
            }
            _ => {}
        }
        // Cada línea dice su tamaño: se sigue desde ahí aunque algo no coincida.
        if compression != 2 {
            r.i = start + size;
        } else {
            r.i = start + size.max(3);
        }
    }
    Some(m)
}

impl DeformerMap {
    /// Desplazamiento para un vértice: `uv` es su segundo juego de UV, `left` si está del lado
    /// negativo de X (el mapa cubre un solo lado y se refleja) y `robe` la mezcla piel/bata
    /// (0 a 1) que trae el vértice.
    pub fn delta(&self, uv: [f32; 2], left: bool, robe: f32) -> Option<[f32; 3]> {
        let x = ((self.map_width as f32 * uv[0]).abs() - self.min_col as f32 - 0.5) as i64;
        let mut y = (self.map_height as f32 * uv[1] - self.min_row as f32 - 0.5) as i64;
        if self.skin.is_empty() {
            return None;
        }
        let (w, h) = ((self.max_col - self.min_col) as i64, (self.max_row - self.min_row) as i64);
        if y > h {
            y = h;
        }
        if x < 0 || x > w || y < 0 {
            return None;
        }
        let at = (y * (w + 1) + x) as usize;
        let (s, r) = (self.skin.get(at)?, self.robe.get(at)?);
        let mut d = [0, 1, 2].map(|c| s[c] * (1.0 - robe) + r[c] * robe);
        if left {
            d[0] = -d[0];
        }
        (d != [0.0; 3]).then_some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_rle_lines_and_mirrors_x() {
        let mut d = Vec::new();
        for v in [5u32, 8, 2, 0x1078] {
            d.extend(v.to_le_bytes());
        }
        d.extend([0, 0]); // físico, forma
        for v in [0u32, 3, 0, 1] {
            d.extend(v.to_le_bytes()); // columnas 0..3, filas 0..1
        }
        d.push(2); // bata: copia
        d.extend(1u32.to_le_bytes());
        // Fila 0 por repetición: 2 sin cambio y 2 con X al máximo (0,2). Tamaño 17.
        d.extend([17, 0, 1, 2, 1, 0, 0, 0, 0, 2, 0x80, 0x80, 0x80, 2, 255, 0x80, 0x80]);
        // Fila 1: vacía.
        d.extend([3, 0, 2]);
        let m = parse_dmap(&d).unwrap();
        assert_eq!(m.map_width, 4);
        assert_eq!(m.skin[0], [0.0; 3]);
        assert!((m.skin[3][0] - 0.2).abs() < 1e-6);
        let right = m.delta([0.9, 0.3], false, 0.0).unwrap();
        let left = m.delta([0.9, 0.3], true, 0.0).unwrap();
        assert!((right[0] - 0.2).abs() < 1e-6 && (left[0] + 0.2).abs() < 1e-6);
        assert_eq!(m.delta([0.1, 0.3], false, 0.0), None);
    }
}

#[cfg(test)]
mod real {
    /// `MODSHELF_DMAPS`: carpeta con mapas extraídos del juego.
    #[test]
    #[ignore]
    fn reads_every_real_map() {
        let dir = std::env::var("MODSHELF_DMAPS").unwrap();
        let (mut ok, mut total, mut moving) = (0, 0, 0);
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            total += 1;
            if let Some(m) = super::parse_dmap(&std::fs::read(e.path()).unwrap()) {
                ok += 1;
                if m.skin.iter().any(|p| *p != [0.0; 3]) {
                    moving += 1;
                }
            }
        }
        eprintln!("{ok} de {total} leídos, {moving} con desplazamientos");
        assert_eq!(ok, total);
    }
}
