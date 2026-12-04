//! Texturas LRLE (tipo `0x2BC04EDF`): las usa el juego para la piel y muchas partes de CAS.
//!
//! Cabecera: "LRLE", versión (0 o "V002"), ancho y alto (u16), cantidad de mips, sus
//! desplazamientos y, en V002, una paleta de colores. Los píxeles del primer mip salen en un
//! flujo de órdenes de repetición y vienen en bloques de 4x4 (bloques por fila, filas del
//! bloque de arriba abajo). Cada color se guarda como B, G, R, A.

use crate::texture::{Image, TextureError};

pub const LRLE_TYPE: u32 = 0x2BC0_4EDF;

struct Reader<'a> {
    d: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, TextureError> {
        let b = *self.d.get(self.i).ok_or(TextureError::Truncated)?;
        self.i += 1;
        Ok(b)
    }
    fn take(&mut self, n: usize) -> Result<&[u8], TextureError> {
        let s = self.d.get(self.i..self.i + n).ok_or(TextureError::Truncated)?;
        self.i += n;
        Ok(s)
    }
    /// Número con continuación: `first` son los bits útiles del primer byte (ya sin la orden)
    /// y cada byte siguiente con el bit alto suma 7 bits más.
    fn varint(&mut self, b: u8, skip: u32) -> Result<usize, TextureError> {
        let mut n = ((b & 0x7F) >> skip) as usize;
        let mut shift = 7 - skip;
        let mut cur = b;
        while cur & 0x80 != 0 {
            cur = self.byte()?;
            n += ((cur & 0x7F) as usize) << shift;
            shift += 7;
            if shift > 35 {
                return Err(TextureError::Unsupported("LRLE: largo inválido".into()));
            }
        }
        Ok(n)
    }
}

struct Out {
    px: Vec<[u8; 4]>,
    cap: usize,
}

impl Out {
    fn push(&mut self, c: [u8; 4], n: usize) -> Result<(), TextureError> {
        if self.px.len() + n > self.cap {
            return Err(TextureError::Unsupported("LRLE: más píxeles que la imagen".into()));
        }
        self.px.extend(std::iter::repeat_n(c, n));
        Ok(())
    }
}

fn color(s: &[u8]) -> [u8; 4] {
    [s[2], s[1], s[0], s[3]]
}

pub fn decode_lrle(d: &[u8]) -> Result<Image, TextureError> {
    if d.get(..4) != Some(b"LRLE") {
        return Err(TextureError::Unsupported("no es LRLE".into()));
    }
    let v2 = match d.get(4..8).ok_or(TextureError::Truncated)? {
        [0, 0, 0, 0] => false,
        b"V002" => true,
        _ => return Err(TextureError::Unsupported("versión de LRLE".into())),
    };
    let rd16 = |o: usize| d.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as u32).ok_or(TextureError::Truncated);
    let rd32 = |o: usize| d.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or(TextureError::Truncated);
    let (width, height) = (rd16(8)?, rd16(10)?);
    let mips = rd32(12)? as usize;
    if width == 0 || height == 0 || width > 8192 || height > 8192 || width % 4 != 0 || height % 4 != 0 || mips == 0 || mips > 16 {
        return Err(TextureError::Unsupported(format!("LRLE {width}x{height}")));
    }
    let offsets: Vec<usize> = (0..mips).map(|m| rd32(16 + 4 * m).map(|v| v as usize)).collect::<Result<_, _>>()?;
    let mut start = 16 + 4 * mips;
    let mut palette = Vec::new();
    if v2 {
        let n = rd32(start)? as usize;
        let p = d.get(start + 4..start + 4 + n * 4).ok_or(TextureError::Truncated)?;
        palette = p.as_chunks::<4>().0.iter().map(|s| color(s)).collect();
        start += 4 + n * 4;
    }
    let end = if mips > 1 { start + offsets[1] } else { d.len() };
    let mip = d.get(start + offsets[0]..end.min(d.len())).ok_or(TextureError::Truncated)?;
    let total = (width * height) as usize;
    let mut out = Out { px: Vec::with_capacity(total), cap: total };
    let mut r = Reader { d: mip, i: 0 };
    let res = if v2 { stream_v2(&mut r, &mut out, &palette) } else { stream_v1(&mut r, &mut out) };
    // Si el flujo se corta, queda lo leído (el resto transparente), como hace el juego.
    if res.is_err() && out.px.is_empty() {
        res?;
    }
    out.px.resize(total, [0; 4]);

    // De bloques de 4x4 a filas.
    let mut rgba = vec![0u8; total * 4];
    let per_row = (width / 4) as usize;
    for (p, c) in out.px.iter().enumerate() {
        let (b, q) = (p / 16, p % 16);
        let x = (b % per_row) * 4 + q % 4;
        let y = (b / per_row) * 4 + q / 4;
        let o = (y * width as usize + x) * 4;
        rgba[o..o + 4].copy_from_slice(c);
    }
    Ok(Image { width, height, rgba })
}

fn stream_v2(r: &mut Reader, out: &mut Out, pal: &[[u8; 4]]) -> Result<(), TextureError> {
    let at = |i: usize| pal.get(i).copied().ok_or_else(|| TextureError::Unsupported("LRLE: color fuera de la paleta".into()));
    while r.i < r.d.len() {
        let b = r.byte()?;
        match b & 7 {
            3 | 7 => {
                let n = r.varint(b, 2)?;
                for _ in 0..n {
                    let c = color(r.take(4)?);
                    out.push(c, 1)?;
                }
            }
            6 => {
                let n = r.varint(b, 3)?;
                let c = color(r.take(4)?);
                out.push(c, n)?;
            }
            1 | 5 => {
                let n = r.varint(b, 2)?;
                for _ in 0..n {
                    let first = r.byte()?;
                    let i = r.varint(first, 0)?;
                    out.push(at(i)?, 1)?;
                }
            }
            2 => {
                let n = r.varint(b, 3)?;
                let i = r.byte()? as usize;
                out.push(at(i)?, n)?;
            }
            4 => {
                let n = r.varint(b, 3)?;
                let s = r.take(2)?;
                out.push(at(u16::from_le_bytes([s[0], s[1]]) as usize)?, n)?;
            }
            _ => return Err(TextureError::Unsupported("LRLE: orden desconocida".into())),
        }
    }
    Ok(())
}

fn stream_v1(r: &mut Reader, out: &mut Out) -> Result<(), TextureError> {
    while r.i < r.d.len() {
        let b = r.byte()?;
        match b & 3 {
            1 => {
                for _ in 0..(b >> 2) {
                    let c = color(r.take(4)?);
                    out.push(c, 1)?;
                }
            }
            2 => {
                let n = r.varint(b, 2)?;
                let c = color(r.take(4)?);
                out.push(c, n)?;
            }
            0 => {
                let n = r.varint(b, 2)?;
                out.push([0; 4], n)?;
            }
            _ => {
                // Bloque por planos: primero el byte 0 de todos los píxeles, después el 1…
                let n = (b >> 2) as usize;
                let planes = bytes_rle(r, n * 4)?;
                for i in 0..n {
                    let s = [planes[i], planes[i + n], planes[i + 2 * n], planes[i + 3 * n]];
                    out.push(color(&s), 1)?;
                }
            }
        }
    }
    Ok(())
}

/// Bytes comprimidos por repetición (dentro de los bloques por planos de la versión 0).
fn bytes_rle(r: &mut Reader, len: usize) -> Result<Vec<u8>, TextureError> {
    let mut v = Vec::with_capacity(len);
    while v.len() < len {
        let b = r.byte()?;
        let long = b & 0x80 != 0;
        if b & 1 == 1 {
            let mut n = ((b & 0x7F) >> 1) as usize;
            if long {
                n += (r.byte()? as usize) << 6;
            }
            v.extend_from_slice(r.take(n)?);
        } else {
            let mut n = ((b & 0x7F) >> 2) as usize;
            if long {
                n += (r.byte()? as usize) << 5;
            }
            let value = if b & 2 == 2 { r.byte()? } else { 0 };
            v.extend(std::iter::repeat_n(value, n));
        }
    }
    v.truncate(len);
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(v2: bool, w: u16, h: u16) -> Vec<u8> {
        let mut d = b"LRLE".to_vec();
        d.extend(if v2 { *b"V002" } else { [0; 4] });
        d.extend(w.to_le_bytes());
        d.extend(h.to_le_bytes());
        d.extend(1u32.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        d
    }

    #[test]
    fn v2_palette_and_literal_runs_fill_4x4_blocks() {
        // 8x4: dos bloques. Primero 16 veces el color 0 de la paleta, después 16 literales rojos.
        let mut d = header(true, 8, 4);
        d.extend(1u32.to_le_bytes());
        d.extend([30, 20, 10, 255]); // B G R A
        d.extend([(8 << 3) | 2, 0, (8 << 3) | 2, 0]); // dos veces: repetir 8 el índice 0
        d.extend([(1 << 7) | 6u8, 1]); // 16 repeticiones (4 bits + continuación) de un literal
        d.extend([0, 0, 255, 255]);
        let img = decode_lrle(&d).unwrap();
        assert_eq!((img.width, img.height), (8, 4));
        let px = |x: usize, y: usize| &img.rgba[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
        assert_eq!(px(0, 0), [10, 20, 30, 255]);
        assert_eq!(px(3, 3), [10, 20, 30, 255]);
        assert_eq!(px(4, 0), [255, 0, 0, 255]);
        assert_eq!(px(7, 3), [255, 0, 0, 255]);
    }

    #[test]
    fn v1_runs_and_planes() {
        // 4x4: 15 ceros y un píxel por planos.
        let mut d = header(false, 4, 4);
        d.push(15 << 2); // 15 transparentes
        d.push((1 << 2) | 3); // bloque por planos de 1 píxel
        d.push((4 << 1) | 1); // 4 bytes literales: B G R A
        d.extend([1, 2, 3, 4]);
        let img = decode_lrle(&d).unwrap();
        assert_eq!(&img.rgba[60..64], [3, 2, 1, 4]);
        assert_eq!(&img.rgba[0..4], [0, 0, 0, 0]);
    }
}
