//! Texturas de Los Sims 4 a RGBA de 8 bits (solo el nivel de detalle más grande).
//!
//! - DDS común (`_IMG`): DXT1, DXT3, DXT5 o 32 bits sin comprimir.
//! - DST (`_IMG` con código `DST1`/`DST5`): DXT con los bloques "barajados" por partes
//!   (todos los colores primero, después todos los índices…). Se reordenan y se lee como DXT.
//! - RLE2 (`0x3453CF95`): DXT5 comprimido por tramos: bloques transparentes, opacos o
//!   traslúcidos, cada parte del bloque tomada de su propia sección del archivo.
//!
//! Orden de las secciones tomado de s4pi (DSTResource y RLEResource).

pub const RLE2_TYPE: u32 = 0x3453_CF95;
pub const IMG_TYPE: u32 = 0x00B2_D882;

#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// RGBA, fila por fila, de arriba hacia abajo.
    pub rgba: Vec<u8>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum TextureError {
    #[error("textura cortada")]
    Truncated,
    #[error("formato de textura no soportado: {0}")]
    Unsupported(String),
}

fn u16_at(b: &[u8], o: usize) -> Result<u16, TextureError> {
    Ok(u16::from_le_bytes(b.get(o..o + 2).ok_or(TextureError::Truncated)?.try_into().unwrap()))
}
fn u32_at(b: &[u8], o: usize) -> Result<u32, TextureError> {
    Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or(TextureError::Truncated)?.try_into().unwrap()))
}

/// Algunos materiales no nombran la imagen sino una lista de texturas (`CBTR`, versión u32,
/// cantidad u32 y, por textura, instancia u64, tipo u32 y grupo u32): la misma imagen en varias
/// calidades, de mayor a menor. Devuelve las claves sin repetir, en orden.
pub fn texture_refs(data: &[u8]) -> Option<Vec<crate::ResourceKey>> {
    if !data.starts_with(b"CBTR") {
        return None;
    }
    let count = u32_at(data, 8).ok()? as usize;
    let mut out: Vec<crate::ResourceKey> = Vec::new();
    for i in 0..count.min(64) {
        let o = 12 + i * 16;
        let inst = u64::from_le_bytes(data.get(o..o + 8)?.try_into().ok()?);
        let k = crate::ResourceKey::new(u32_at(data, o + 8).ok()?, u32_at(data, o + 12).ok()?, inst);
        if !out.contains(&k) {
            out.push(k);
        }
    }
    Some(out)
}

/// Decodifica una textura según su tipo de recurso (y su contenido).
pub fn decode_texture(type_id: u32, data: &[u8]) -> Result<Image, TextureError> {
    if data.starts_with(b"DDS ") {
        return decode_dds(data);
    }
    if data.starts_with(b"LRLE") {
        return crate::lrle::decode_lrle(data);
    }
    if type_id == RLE2_TYPE || data.get(4..8) == Some(b"RLE2") {
        return decode_rle2(data);
    }
    Err(TextureError::Unsupported(format!("{:08X}", type_id)))
}

fn decode_dds(d: &[u8]) -> Result<Image, TextureError> {
    let height = u32_at(d, 12)?;
    let width = u32_at(d, 16)?;
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        return Err(TextureError::Unsupported(format!("{width}x{height}")));
    }
    let pf_flags = u32_at(d, 80)?;
    let fourcc = d.get(84..88).ok_or(TextureError::Truncated)?;
    let body = d.get(128..).ok_or(TextureError::Truncated)?;
    let blocks = (width.div_ceil(4) * height.div_ceil(4)) as usize;
    match fourcc {
        b"DXT1" => dxt(body, width, height, 8, decode_bc1),
        b"DXT3" => dxt(body, width, height, 16, decode_bc2),
        b"DXT5" => dxt(body, width, height, 16, decode_bc3),
        b"DST1" => dxt(&unshuffle(body, 8), width, height, 8, decode_bc1),
        b"DST5" => dxt(&unshuffle(body, 16), width, height, 16, decode_bc3),
        _ if pf_flags & 0x40 != 0 => {
            // Sin comprimir (RGB con máscaras).
            let bits = u32_at(d, 88)? as usize;
            let masks = [u32_at(d, 92)?, u32_at(d, 96)?, u32_at(d, 100)?, if pf_flags & 1 != 0 { u32_at(d, 104)? } else { 0 }];
            let bpp = bits / 8;
            if !(bpp == 3 || bpp == 4) {
                return Err(TextureError::Unsupported(format!("{bits} bits")));
            }
            let n = (width * height) as usize;
            let src = body.get(..n * bpp).ok_or(TextureError::Truncated)?;
            let mut rgba = Vec::with_capacity(n * 4);
            for px in src.chunks_exact(bpp) {
                let v = if bpp == 4 { u32::from_le_bytes(px.try_into().unwrap()) } else { px[0] as u32 | (px[1] as u32) << 8 | (px[2] as u32) << 16 };
                for m in masks {
                    rgba.push(if m == 0 { 255 } else { ((v & m) >> m.trailing_zeros()) as u8 });
                }
            }
            let _ = blocks;
            Ok(Image { width, height, rgba })
        }
        other => Err(TextureError::Unsupported(String::from_utf8_lossy(other).into_owned())),
    }
}

/// DST: deshace el barajado de todos los bloques (todos los niveles de detalle juntos).
fn unshuffle(body: &[u8], block: usize) -> Vec<u8> {
    let count = body.len() / block;
    let mut out = Vec::with_capacity(count * block);
    if block == 8 {
        let (c, i) = (0, count * 4);
        for n in 0..count {
            out.extend_from_slice(&body[c + n * 4..c + n * 4 + 4]);
            out.extend_from_slice(&body[i + n * 4..i + n * 4 + 4]);
        }
    } else {
        // En el archivo van primero todos los extremos de alfa, después los de color, los índices
        // de alfa y los de color (comprobado con texturas reales: así los bloques vecinos quedan
        // parecidos, como en una imagen de verdad).
        let o0 = 0; // extremos de alfa (2 bytes)
        let o1 = o0 + count * 2; // extremos de color (4)
        let o2 = o1 + count * 4; // índices de alfa (6)
        let o3 = o2 + count * 6; // índices de color (4)
        for n in 0..count {
            out.extend_from_slice(&body[o0 + n * 2..o0 + n * 2 + 2]);
            out.extend_from_slice(&body[o2 + n * 6..o2 + n * 6 + 6]);
            out.extend_from_slice(&body[o1 + n * 4..o1 + n * 4 + 4]);
            out.extend_from_slice(&body[o3 + n * 4..o3 + n * 4 + 4]);
        }
    }
    out
}

fn decode_rle2(d: &[u8]) -> Result<Image, TextureError> {
    if d.get(0..4) != Some(b"DXT5") {
        return Err(TextureError::Unsupported("RLE que no es DXT5".into()));
    }
    let width = u16_at(d, 8)? as u32;
    let height = u16_at(d, 10)? as u32;
    let mips = u16_at(d, 12)? as usize;
    if mips == 0 || width == 0 || height == 0 {
        return Err(TextureError::Truncated);
    }
    if width > 8192 || height > 8192 {
        return Err(TextureError::Unsupported(format!("{width}x{height}")));
    }
    // Cabecera de cada nivel: comandos, y las secciones 2, 3, 0 y 1.
    let mip = |i: usize, f: usize| -> Result<usize, TextureError> { Ok(u32_at(d, 16 + i * 20 + f * 4)? as usize) };
    let (cmd_start, mut o2, mut o3, mut o0, mut o1) = (mip(0, 0)?, mip(0, 1)?, mip(0, 2)?, mip(0, 3)?, mip(0, 4)?);
    let cmd_end = if mips > 1 { mip(1, 0)? } else { mip(0, 1)? };
    const OPAQUE_ALPHA: [u8; 8] = [0x00, 0x05, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF];
    const CLEAR_BLOCK: [u8; 16] = [0x00, 0x05, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let want = (width.div_ceil(4) * height.div_ceil(4)) as usize * 16;
    let mut dxt5 = Vec::with_capacity(want);
    let get = |o: usize, n: usize| d.get(o..o + n).ok_or(TextureError::Truncated);
    let mut c = cmd_start;
    while c + 2 <= cmd_end && dxt5.len() < want {
        let cmd = u16_at(d, c)?;
        c += 2;
        let (op, count) = (cmd & 3, (cmd >> 2) as usize);
        for _ in 0..count {
            match op {
                0 => dxt5.extend_from_slice(&CLEAR_BLOCK),
                1 => {
                    dxt5.extend_from_slice(get(o0, 2)?);
                    dxt5.extend_from_slice(get(o1, 6)?);
                    dxt5.extend_from_slice(get(o2, 4)?);
                    dxt5.extend_from_slice(get(o3, 4)?);
                    o0 += 2;
                    o1 += 6;
                    o2 += 4;
                    o3 += 4;
                }
                2 => {
                    dxt5.extend_from_slice(&OPAQUE_ALPHA);
                    dxt5.extend_from_slice(get(o2, 4)?);
                    dxt5.extend_from_slice(get(o3, 4)?);
                    o2 += 4;
                    o3 += 4;
                }
                _ => return Err(TextureError::Unsupported("comando RLE desconocido".into())),
            }
        }
    }
    if dxt5.len() < want {
        return Err(TextureError::Truncated);
    }
    dxt(&dxt5, width, height, 16, decode_bc3)
}

fn dxt(body: &[u8], width: u32, height: u32, block: usize, f: fn(&[u8], &mut [[u8; 4]; 16])) -> Result<Image, TextureError> {
    let (bw, bh) = (width.div_ceil(4) as usize, height.div_ceil(4) as usize);
    let need = bw * bh * block;
    let body = body.get(..need).ok_or(TextureError::Truncated)?;
    let (w, h) = (width as usize, height as usize);
    let mut rgba = vec![0u8; w * h * 4];
    let mut px = [[0u8; 4]; 16];
    for (n, b) in body.chunks_exact(block).enumerate() {
        f(b, &mut px);
        let (bx, by) = ((n % bw) * 4, (n / bw) * 4);
        for (i, p) in px.iter().enumerate() {
            let (x, y) = (bx + i % 4, by + i / 4);
            if x < w && y < h {
                let o = (y * w + x) * 4;
                rgba[o..o + 4].copy_from_slice(p);
            }
        }
    }
    Ok(Image { width, height, rgba })
}

fn rgb565(c: u16) -> [u8; 3] {
    let r = ((c >> 11) & 31) as u32;
    let g = ((c >> 5) & 63) as u32;
    let b = (c & 31) as u32;
    [(r * 255 / 31) as u8, (g * 255 / 63) as u8, (b * 255 / 31) as u8]
}

fn color_block(b: &[u8], out: &mut [[u8; 4]; 16], force_four: bool) {
    let c0 = u16::from_le_bytes([b[0], b[1]]);
    let c1 = u16::from_le_bytes([b[2], b[3]]);
    let (a, z) = (rgb565(c0), rgb565(c1));
    let mix = |p: u32, q: u32, d: u32| -> [u8; 4] {
        [
            ((a[0] as u32 * p + z[0] as u32 * q) / d) as u8,
            ((a[1] as u32 * p + z[1] as u32 * q) / d) as u8,
            ((a[2] as u32 * p + z[2] as u32 * q) / d) as u8,
            255,
        ]
    };
    let pal = if c0 > c1 || force_four {
        [[a[0], a[1], a[2], 255], [z[0], z[1], z[2], 255], mix(2, 1, 3), mix(1, 2, 3)]
    } else {
        [[a[0], a[1], a[2], 255], [z[0], z[1], z[2], 255], mix(1, 1, 2), [0, 0, 0, 0]]
    };
    let idx = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    for (i, p) in out.iter_mut().enumerate() {
        *p = pal[((idx >> (2 * i)) & 3) as usize];
    }
}

fn decode_bc1(b: &[u8], out: &mut [[u8; 4]; 16]) {
    color_block(b, out, false);
}

fn decode_bc2(b: &[u8], out: &mut [[u8; 4]; 16]) {
    color_block(&b[8..16], out, true);
    for (i, p) in out.iter_mut().enumerate() {
        let nib = (b[i / 2] >> (4 * (i % 2))) & 15;
        p[3] = nib * 17;
    }
}

fn decode_bc3(b: &[u8], out: &mut [[u8; 4]; 16]) {
    color_block(&b[8..16], out, true);
    let (a0, a1) = (b[0] as u32, b[1] as u32);
    let mut pal = [a0, a1, 0, 0, 0, 0, 0, 0];
    if a0 > a1 {
        for i in 1..7 {
            pal[i + 1] = ((7 - i as u32) * a0 + i as u32 * a1) / 7;
        }
    } else {
        for i in 1..5 {
            pal[i + 1] = ((5 - i as u32) * a0 + i as u32 * a1) / 5;
        }
        pal[6] = 0;
        pal[7] = 255;
    }
    let bits = b[2..8].iter().enumerate().fold(0u64, |acc, (i, &x)| acc | (x as u64) << (8 * i));
    for (i, p) in out.iter_mut().enumerate() {
        p[3] = pal[((bits >> (3 * i)) & 7) as usize] as u8;
    }
}

/// Achica a la mitad (promedio de 2x2) hasta que el ancho no pase de `max_width`.
pub fn downscale(mut img: Image, max_width: u32) -> Image {
    while img.width > max_width && img.width >= 2 && img.height >= 2 {
        let (w, h) = ((img.width / 2) as usize, (img.height / 2) as usize);
        let sw = img.width as usize;
        let mut out = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                for c in 0..4 {
                    let s = |dx: usize, dy: usize| img.rgba[((2 * y + dy) * sw + 2 * x + dx) * 4 + c] as u32;
                    out[(y * w + x) * 4 + c] = ((s(0, 0) + s(1, 0) + s(0, 1) + s(1, 1)) / 4) as u8;
                }
            }
        }
        img = Image { width: w as u32, height: h as u32, rgba: out };
    }
    img
}

/// PNG RGBA sin filtro (para mostrar o guardar una textura).
pub fn encode_png(img: &Image) -> Vec<u8> {
    use std::io::Write;
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    let chunk = |out: &mut Vec<u8>, tag: &[u8], data: &[u8]| {
        out.extend((data.len() as u32).to_be_bytes());
        let mut td = tag.to_vec();
        td.extend_from_slice(data);
        out.extend(&td);
        out.extend(crc(&td).to_be_bytes());
    };
    let mut raw = Vec::with_capacity(img.rgba.len() + img.height as usize);
    for row in img.rgba.chunks_exact(img.width as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    z.write_all(&raw).unwrap();
    let idat = z.finish().unwrap();
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(img.width.to_be_bytes());
    ihdr.extend(img.height.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_texture_lists() {
        let mut d = b"CBTR".to_vec();
        d.extend(1u32.to_le_bytes());
        d.extend(3u32.to_le_bytes());
        for inst in [0xC88D_D1DF_2BD3_7D3Fu64, 0x1143_538C_ED91_3D5C, 0xC88D_D1DF_2BD3_7D3F] {
            d.extend(inst.to_le_bytes());
            d.extend(0x00B2_D882u32.to_le_bytes());
            d.extend(0u32.to_le_bytes());
        }
        let k = texture_refs(&d).unwrap();
        assert_eq!(k.len(), 2);
        assert_eq!((k[0].type_id, k[0].instance), (0x00B2_D882, 0xC88D_D1DF_2BD3_7D3F));
        assert!(texture_refs(b"DDS ").is_none());
    }

    #[test]
    fn downscale_and_png() {
        let img = Image { width: 4, height: 2, rgba: [10u8, 20, 30, 255].repeat(8) };
        let s = downscale(img, 2);
        assert_eq!((s.width, s.height), (2, 1));
        assert_eq!(&s.rgba[0..4], &[10, 20, 30, 255]);
        assert!(encode_png(&s).starts_with(b"\x89PNG"));
    }

    fn dds_header(w: u32, h: u32, fourcc: &[u8; 4]) -> Vec<u8> {
        let mut d = vec![0u8; 128];
        d[0..4].copy_from_slice(b"DDS ");
        d[12..16].copy_from_slice(&h.to_le_bytes());
        d[16..20].copy_from_slice(&w.to_le_bytes());
        d[80..84].copy_from_slice(&4u32.to_le_bytes());
        d[84..88].copy_from_slice(fourcc);
        d
    }

    /// Bloque DXT5 de un rojo puro con alfa 255.
    fn red_block() -> [u8; 16] {
        [0xFF, 0x00, 0, 0, 0, 0, 0, 0, 0x00, 0xF8, 0x00, 0xF8, 0, 0, 0, 0]
    }

    #[test]
    fn dxt5_dds_decodes() {
        let mut d = dds_header(4, 4, b"DXT5");
        d.extend(red_block());
        let img = decode_texture(IMG_TYPE, &d).unwrap();
        assert_eq!((img.width, img.height), (4, 4));
        assert_eq!(&img.rgba[0..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn dst5_is_unshuffled() {
        // Dos bloques: rojo opaco y rojo transparente, barajados por secciones: extremos de
        // alfa, extremos de color, índices de alfa e índices de color.
        let a = red_block();
        let mut b = red_block();
        b[0] = 0;
        let mut d = dds_header(8, 4, b"DST5");
        d.extend([a[0], a[1], b[0], b[1]]);
        d.extend(&a[8..12]);
        d.extend(&b[8..12]);
        d.extend(&a[2..8]);
        d.extend(&b[2..8]);
        d.extend(&a[12..16]);
        d.extend(&b[12..16]);
        let img = decode_texture(IMG_TYPE, &d).unwrap();
        assert_eq!(&img.rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(img.rgba[4 * 4 + 3], 0, "el segundo bloque es transparente");
    }

    #[test]
    fn rle2_rejects_absurd_dimensions() {
        let mut d = b"DXT5RLE2".to_vec();
        d.extend([0xFF; 4]);
        d.extend(1u16.to_le_bytes());
        d.resize(64, 0);
        assert!(matches!(decode_texture(RLE2_TYPE, &d), Err(TextureError::Unsupported(_))));
    }

    #[test]
    fn rle2_opaque_and_clear_runs() {
        // 8x4: un bloque opaco (rojo) y uno transparente.
        let mut d = b"DXT5RLE2".to_vec();
        d.extend(8u16.to_le_bytes());
        d.extend(4u16.to_le_bytes());
        d.extend(1u16.to_le_bytes());
        d.extend(0u16.to_le_bytes());
        let header_end = 16 + 20;
        let cmd = header_end;
        let o2 = cmd + 4; // dos comandos de 2 bytes
        let o3 = o2 + 4;
        for v in [cmd, o2, o3, o3 + 4, o3 + 4] {
            d.extend((v as u32).to_le_bytes());
        }
        d.extend(((1u16 << 2) | 2).to_le_bytes()); // 1 bloque opaco
        d.extend((1u16 << 2).to_le_bytes()); // 1 bloque transparente
        d.extend([0x00, 0xF8, 0x00, 0xF8]); // color
        d.extend([0, 0, 0, 0]); // índices
        let img = decode_texture(RLE2_TYPE, &d).unwrap();
        assert_eq!(&img.rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(img.rgba[4 * 4 + 3], 0);
    }
}
