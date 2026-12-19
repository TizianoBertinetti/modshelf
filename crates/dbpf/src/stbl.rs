//! Tablas de textos (STBL): los nombres y descripciones que muestra el juego, por idioma.
//!
//! Formato (versión 5): `"STBL"`, versión u16, comprimido u8, cantidad u64, 2 bytes
//! reservados, largo total u32; después cada entrada: clave u32, flags u8, largo u16, UTF-8.

pub const STBL_TYPE: u32 = 0x220557DA;

/// Lee una tabla de textos (datos ya descomprimidos). Devuelve `(clave, texto)`.
/// Si la tabla está cortada, devuelve lo que se pudo leer.
pub fn parse_stbl(data: &[u8]) -> Option<Vec<(u32, String)>> {
    if data.len() < 21 || &data[..4] != b"STBL" {
        return None;
    }
    let version = u16::from_le_bytes([data[4], data[5]]);
    if version != 5 {
        return None;
    }
    let count = u64::from_le_bytes(data[7..15].try_into().ok()?);
    let mut pos = 21;
    let mut out = Vec::with_capacity(count.min(1 << 20) as usize);
    for _ in 0..count {
        let Some(head) = data.get(pos..pos + 7) else { break };
        let key = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
        let len = u16::from_le_bytes([head[5], head[6]]) as usize;
        pos += 7;
        let Some(bytes) = data.get(pos..pos + len) else { break };
        out.push((key, String::from_utf8_lossy(bytes).into_owned()));
        pos += len;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_entries() {
        let mut d = b"STBL".to_vec();
        d.extend(5u16.to_le_bytes());
        d.push(0);
        d.extend(2u64.to_le_bytes());
        d.extend([0, 0]);
        d.extend(0u32.to_le_bytes());
        for (k, s) in [(0xAABBCCDDu32, "Vestido plisado"), (7, "Ñandú")] {
            d.extend(k.to_le_bytes());
            d.push(0);
            d.extend((s.len() as u16).to_le_bytes());
            d.extend(s.as_bytes());
        }
        let t = parse_stbl(&d).unwrap();
        assert_eq!(t, vec![(0xAABBCCDD, "Vestido plisado".to_string()), (7, "Ñandú".to_string())]);
        assert!(parse_stbl(b"NOPE").is_none());
    }
}
