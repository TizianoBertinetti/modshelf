//! Compresión de recursos: zlib y RefPack (el formato "interno" de EA, también llamado QFS).

use std::io::Read;

use crate::error::{Error, Result};

/// Tipo de compresión de un recurso, según el índice del `.package`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Compression {
    None,
    Zlib,
    /// RefPack / QFS.
    Internal,
    /// Recurso "streamable": en la práctica, también RefPack.
    Streamable,
    /// Entrada marcada como borrada; no tiene datos válidos.
    Deleted,
}

impl Compression {
    pub fn from_u16(value: u16) -> Result<Self> {
        Ok(match value {
            0x0000 => Self::None,
            0x5A42 => Self::Zlib,
            0xFFFF => Self::Internal,
            0xFFFE => Self::Streamable,
            0xFFE0 => Self::Deleted,
            other => return Err(Error::UnknownCompression(other)),
        })
    }

    pub fn to_u16(self) -> u16 {
        match self {
            Self::None => 0x0000,
            Self::Zlib => 0x5A42,
            Self::Internal => 0xFFFF,
            Self::Streamable => 0xFFFE,
            Self::Deleted => 0xFFE0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "ninguna",
            Self::Zlib => "zlib",
            Self::Internal => "refpack",
            Self::Streamable => "streamable",
            Self::Deleted => "borrado",
        }
    }
}

/// Ningún recurso del juego se acerca: más que esto es un archivo dañado o hecho para agotar la memoria.
const MAX_RESOURCE: u64 = 512 * 1024 * 1024;

/// Descomprime `data` y comprueba que el resultado mida `expected_len` bytes.
pub fn decompress(data: &[u8], compression: Compression, expected_len: u64) -> Result<Vec<u8>> {
    if compression != Compression::Deleted && expected_len > MAX_RESOURCE {
        return Err(Error::BadCompressedData(format!("dice ocupar {expected_len} bytes")));
    }
    let out = match compression {
        Compression::None => data.to_vec(),
        Compression::Deleted => return Ok(Vec::new()),
        // Algunas herramientas marcan el tipo equivocado: se decide por los primeros bytes.
        Compression::Zlib | Compression::Internal | Compression::Streamable => {
            let as_refpack = looks_like_refpack(data)
                || (!looks_like_zlib(data) && compression != Compression::Zlib);
            if as_refpack {
                refpack_decompress(data, expected_len)?
            } else {
                zlib_decompress(data, expected_len)?
            }
        }
    };
    if out.len() as u64 != expected_len {
        return Err(Error::SizeMismatch {
            expected: expected_len,
            actual: out.len() as u64,
        });
    }
    Ok(out)
}

/// Memoria a reservar para `expected` bytes descomprimidos. El tamaño lo dice el archivo, así que se
/// limita a lo que `data` puede dar de verdad (zlib llega a 1032:1 y RefPack a menos).
fn capacity_for(expected: usize, data: &[u8]) -> usize {
    expected.min(data.len().saturating_mul(1032))
}

fn looks_like_zlib(data: &[u8]) -> bool {
    data.len() >= 2 && data[0] & 0x0F == 8 && (u16::from(data[0]) << 8 | u16::from(data[1])) % 31 == 0
}

fn looks_like_refpack(data: &[u8]) -> bool {
    data.len() >= 5 && data[1] == 0xFB && data[0] & 0x3E == 0x10
}

/// Descompresión zlib tolerante: hay mods (y merges hechos con herramientas viejas)
/// cuyo flujo termina sin el bloque final ni la suma de control. El juego los acepta
/// igual, así que se aceptan si producen exactamente el tamaño esperado.
fn zlib_decompress(data: &[u8], expected_len: u64) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(capacity_for(expected_len as usize, data));
    // Nunca se lee más de lo que el índice declara (un byte extra alcanza para notar que no coincide).
    match flate2::read::ZlibDecoder::new(data).take(expected_len + 1).read_to_end(&mut out) {
        Ok(_) => Ok(out),
        // Flujo truncado, pero con todo el contenido.
        Err(_) if out.len() as u64 == expected_len => Ok(out),
        Err(e) => Err(Error::BadCompressedData(format!("zlib: {e}"))),
    }
}

/// Comprime con zlib (lo que usan las herramientas actuales para recursos nuevos).
pub fn zlib_compress(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(data).expect("escribir en memoria no falla");
    enc.finish().expect("escribir en memoria no falla")
}

fn bad(msg: &str) -> Error {
    Error::BadCompressedData(format!("refpack: {msg}"))
}

/// Descompresor RefPack.
///
/// Cabecera: `[flags][0xFB][tamaño descomprimido, big-endian, 3 o 4 bytes]`.
/// Si `flags & 0x80` los tamaños ocupan 4 bytes; si `flags & 0x01`, antes del tamaño
/// descomprimido viene el comprimido (que se ignora).
fn refpack_decompress(src: &[u8], expected_len: u64) -> Result<Vec<u8>> {
    if src.len() < 5 || src[1] != 0xFB {
        return Err(bad("cabecera inválida"));
    }
    let flags = src[0];
    let size_len = if flags & 0x80 != 0 { 4 } else { 3 };
    let mut pos = 2;
    if flags & 0x01 != 0 {
        pos += size_len;
    }
    let size_bytes = src.get(pos..pos + size_len).ok_or_else(|| bad("cabecera cortada"))?;
    let out_len = size_bytes.iter().fold(0usize, |acc, &b| (acc << 8) | b as usize);
    pos += size_len;
    // Antes de descomprimir: la cabecera puede pedir hasta 4 GB
    if out_len as u64 != expected_len {
        return Err(Error::SizeMismatch { expected: expected_len, actual: out_len as u64 });
    }

    let mut out: Vec<u8> = Vec::with_capacity(capacity_for(out_len, src));
    loop {
        let b0 = *src.get(pos).ok_or_else(|| bad("datos cortados"))? as usize;
        let byte = |i: usize| src.get(pos + i).map(|&b| b as usize).ok_or_else(|| bad("datos cortados"));

        let (literal, copy_len, offset, used, last) = match b0 {
            0x00..=0x7F => {
                let b1 = byte(1)?;
                (b0 & 0x03, ((b0 & 0x1C) >> 2) + 3, ((b0 & 0x60) << 3) + b1 + 1, 2, false)
            }
            0x80..=0xBF => {
                let (b1, b2) = (byte(1)?, byte(2)?);
                ((b1 >> 6) & 0x03, (b0 & 0x3F) + 4, ((b1 & 0x3F) << 8) + b2 + 1, 3, false)
            }
            0xC0..=0xDF => {
                let (b1, b2, b3) = (byte(1)?, byte(2)?, byte(3)?);
                (
                    b0 & 0x03,
                    ((b0 & 0x0C) << 6) + b3 + 5,
                    ((b0 & 0x10) << 12) + (b1 << 8) + b2 + 1,
                    4,
                    false,
                )
            }
            0xE0..=0xFB => (((b0 & 0x1F) << 2) + 4, 0, 0, 1, false),
            _ => (b0 & 0x03, 0, 0, 1, true),
        };
        pos += used;

        let lit = src.get(pos..pos + literal).ok_or_else(|| bad("literal fuera de rango"))?;
        out.extend_from_slice(lit);
        pos += literal;

        if copy_len > 0 {
            if offset > out.len() {
                return Err(bad("referencia hacia atrás fuera de rango"));
            }
            let start = out.len() - offset;
            // Copia byte a byte: el origen y el destino pueden solaparse.
            for i in 0..copy_len {
                let b = out[start + i];
                out.push(b);
            }
        }
        if last || out.len() >= out_len {
            break;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zlib_roundtrip() {
        let data = b"hola hola hola hola sims sims sims".repeat(20);
        let packed = zlib_compress(&data);
        assert!(packed.len() < data.len());
        assert_eq!(decompress(&packed, Compression::Zlib, data.len() as u64).unwrap(), data);
    }

    #[test]
    fn size_mismatch_is_reported() {
        let packed = zlib_compress(b"abc");
        assert!(matches!(
            decompress(&packed, Compression::Zlib, 4),
            Err(Error::SizeMismatch { expected: 4, actual: 3 })
        ));
    }

    #[test]
    fn zlib_without_trailer_is_accepted_when_complete() {
        let data = b"tuning xml de un mod cualquiera ".repeat(30);
        let packed = zlib_compress(&data);
        // Sin la suma adler32 (4 bytes) del final.
        let truncated = &packed[..packed.len() - 4];
        assert_eq!(decompress(truncated, Compression::Zlib, data.len() as u64).unwrap(), data);
    }

    #[test]
    fn zlib_truncated_mid_content_still_fails() {
        let data: Vec<u8> = (0..4000u32).map(|i| (i * 7919 % 251) as u8).collect();
        let packed = zlib_compress(&data);
        assert!(decompress(&packed[..packed.len() / 2], Compression::Zlib, data.len() as u64).is_err());
    }

    #[test]
    fn zlib_mislabeled_as_refpack_is_detected() {
        let data = b"imagen DST que alguien marco mal ".repeat(10);
        let packed = zlib_compress(&data);
        assert_eq!(decompress(&packed, Compression::Internal, data.len() as u64).unwrap(), data);
    }

    #[test]
    fn refpack_literals_and_backref() {
        // "abcd" como literal (0xE0 = 4 literales), luego copia de 3 bytes con
        // distancia 4 (b0 = 0x00: 0 literales, len 3, offset ((0)<<3)+b1+1 con b1 = 3),
        // y fin de flujo sin literales (0xFC).
        let src = [0x10, 0xFB, 0x00, 0x00, 0x07, 0xE0, b'a', b'b', b'c', b'd', 0x00, 0x03, 0xFC];
        let out = decompress(&src, Compression::Internal, 7).unwrap();
        assert_eq!(out, b"abcdabc");
    }

    #[test]
    fn refpack_overlapping_copy() {
        // "ab" + copia de 6 bytes a distancia 2 => "abababab".
        // b0 = 0x0E: literales = 2, len = ((0x0C)>>2)+3 = 6, offset = b1 + 1 con b1 = 1.
        let src = [0x10, 0xFB, 0x00, 0x00, 0x08, 0x0E, 0x01, b'a', b'b', 0xFC];
        let out = decompress(&src, Compression::Internal, 8).unwrap();
        assert_eq!(out, b"abababab");
    }

    #[test]
    fn declared_sizes_do_not_reserve_memory() {
        assert_eq!(capacity_for(u32::MAX as usize, &[0; 10]), 10_320);
        assert_eq!(capacity_for(500, &[0; 10]), 500);
        // Un recurso que se infla más de lo declarado se corta en el primer byte de más.
        let packed = zlib_compress(&[0u8; 1 << 20]);
        assert!(matches!(
            decompress(&packed, Compression::Zlib, 100),
            Err(Error::SizeMismatch { expected: 100, actual: 101 })
        ));
    }

    #[test]
    fn refpack_stops_before_inflating_more_than_declared() {
        // Dice 16 MB en su cabecera y 7 en el índice del archivo.
        let src = [0x10, 0xFB, 0xFF, 0xFF, 0xFF, 0xE0, b'a', b'b', b'c', b'd', 0x00, 0x03, 0xFC];
        assert!(matches!(
            decompress(&src, Compression::Internal, 7),
            Err(Error::SizeMismatch { expected: 7, actual: 0xFF_FFFF })
        ));
    }

    #[test]
    fn refpack_rejects_bad_header() {
        assert!(decompress(&[0x10, 0x00, 0, 0, 1, 0xFC], Compression::Internal, 1).is_err());
    }

    /// Una orden de RefPack: letras nuevas y copia de `len` bytes desde `offset` atrás, con la orden
    /// más corta que la admite: 0DDRRRPP D, 10RRRRRR PPDDDDDD D o 110DRRPP D D R.
    fn refpack_copy(src: &mut Vec<u8>, plain: &mut Vec<u8>, literals: &[u8], len: usize, offset: usize) -> u8 {
        let (p, d) = (literals.len(), offset - 1);
        assert!(p <= 3);
        let kind = if (3..=10).contains(&len) && d < 1 << 10 {
            src.extend([(d >> 8 << 5 | (len - 3) << 2 | p) as u8, d as u8]);
            1
        } else if (4..=67).contains(&len) && d < 1 << 14 {
            src.extend([(0x80 | (len - 4)) as u8, (p << 6 | d >> 8) as u8, d as u8]);
            2
        } else {
            let r = len - 5;
            src.extend([(0xC0 | d >> 16 << 4 | r >> 8 << 2 | p) as u8, (d >> 8) as u8, d as u8, r as u8]);
            3
        };
        src.extend(literals);
        plain.extend(literals);
        for _ in 0..len {
            plain.push(plain[plain.len() - offset]);
        }
        kind
    }

    #[test]
    fn refpack_understands_every_command_up_to_its_limits() {
        let (mut src, mut plain) = (Vec::new(), Vec::new());
        // 131 KB que no se repiten, en tramos de 112 (lo máximo por orden), para poder copiar de lejos
        let mut seed = 7u32;
        for _ in 0..1171 {
            let noise: Vec<u8> = std::iter::repeat_with(|| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .take(112)
            .collect();
            src.extend([0xFB]);
            src.extend(&noise);
            plain.extend(&noise);
        }
        let mut kinds = [0; 4];
        let literals = [0xA1, 0xB2, 0xC3];
        for (i, &len) in [3, 4, 10, 11, 67, 68, 260, 261, 517, 1028].iter().enumerate() {
            for (j, &offset) in [1, 2, 256, 257, 1024, 1025, 16_384, 16_385, 65_536, 65_537, 131_072].iter().enumerate() {
                // Una copia de 3 o 4 bytes desde muy lejos no se puede escribir en este formato
                if (len == 3 && offset > 1024) || (len == 4 && offset > 16_384) {
                    continue;
                }
                kinds[refpack_copy(&mut src, &mut plain, &literals[..(i + j) % 4], len, offset) as usize] += 1;
            }
        }
        assert!(kinds[1..].iter().all(|&n| n > 10), "{kinds:?}");
        src.extend([0xFE, b'f', b'i']); // el final también puede traer letras
        plain.extend(b"fi");

        let size = (plain.len() as u32).to_be_bytes();
        // Con y sin el tamaño comprimido, y con tamaños de 3 o 4 bytes
        for header in [
            [&[0x10, 0xFB][..], &size[1..]].concat(),
            [&[0x11, 0xFB, 9, 9, 9][..], &size[1..]].concat(),
            [&[0x90, 0xFB][..], &size[..]].concat(),
            [&[0x91, 0xFB, 9, 9, 9, 9][..], &size[..]].concat(),
        ] {
            let packed = [&header[..], &src[..]].concat();
            for kind in [Compression::Internal, Compression::Streamable, Compression::Zlib] {
                assert!(decompress(&packed, kind, plain.len() as u64).unwrap() == plain, "{:x?} {kind:?}", &header[..2]);
            }
            let cut = decompress(&packed[..packed.len() - 1], Compression::Internal, plain.len() as u64);
            assert!(matches!(cut, Err(Error::BadCompressedData(_))));
        }
    }

    #[test]
    fn refpack_never_reads_before_the_start() {
        // Copiar desde el primer byte se puede; desde uno antes, no
        let ok = [0x10, 0xFB, 0, 0, 5, 0x02, 0x01, b'a', b'b', 0xFC];
        assert_eq!(decompress(&ok, Compression::Internal, 5).unwrap(), b"ababa");
        let before = [0x10, 0xFB, 0, 0, 5, 0x02, 0x02, b'a', b'b', 0xFC];
        assert!(matches!(decompress(&before, Compression::Internal, 5), Err(Error::BadCompressedData(_))));
    }

    #[test]
    fn huge_or_deleted_resources() {
        assert!(matches!(decompress(&[], Compression::None, MAX_RESOURCE + 1), Err(Error::BadCompressedData(_))));
        assert!(matches!(decompress(&[], Compression::None, MAX_RESOURCE), Err(Error::SizeMismatch { .. })));
        assert_eq!(MAX_RESOURCE, 536_870_912);
        // Lo borrado no tiene datos, diga lo que diga su tamaño
        assert_eq!(decompress(&[1, 2], Compression::Deleted, u64::MAX).unwrap(), b"");
        // Zlib dañado: no alcanza con que haya salido algo
        let mut broken = zlib_compress(&[7; 5000]);
        let n = broken.len();
        broken.truncate(n / 2);
        assert!(decompress(&broken, Compression::Zlib, 5000).is_err());
    }
}
