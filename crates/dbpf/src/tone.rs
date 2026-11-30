//! Tonos de piel (TONE, tipo `0x0354796A`): las texturas de piel y el color de muestra.
//!
//! Estructura medida sobre tonos reales (versión 11): versión, cantidad de juegos de piel y,
//! por cada uno, textura (u64), superposición (u64) y tres valores f32; después un u32, tono y
//! saturación (u16 cada uno), un u32, las etiquetas (cantidad u32 y 6 bytes cada una) y los
//! colores de muestra (cantidad u8 y ARGB u32).

pub const TONE_TYPE: u32 = 0x0354_796A;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tone {
    pub version: u32,
    /// Texturas de piel de cada juego (instancias; el tipo suele ser RLE2).
    pub textures: Vec<u64>,
    /// Color de muestra en ARGB (el que se ve en CAS).
    pub color: Option<u32>,
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

pub fn parse_tone(d: &[u8]) -> Option<Tone> {
    let version = u32_at(d, 0)?;
    let sets = *d.get(4)? as usize;
    let mut t = Tone { version, ..Default::default() };
    let mut o = 5;
    for _ in 0..sets {
        let tex = u64::from_le_bytes(d.get(o..o + 8)?.try_into().ok()?);
        if tex != 0 {
            t.textures.push(tex);
        }
        o += 28;
    }
    // Lo que sigue: u32, dos u16, u32, etiquetas y colores.
    let tags = u32_at(d, o + 12)? as usize;
    let at = o + 16 + tags * 6;
    if tags < 1000 {
        if let Some(&n) = d.get(at) {
            if (1..=8).contains(&n) {
                t.color = u32_at(d, at + 1);
            }
        }
    }
    // Si la estructura no coincide (otra versión), se busca un color opaco cerca del final.
    if t.color.is_none() {
        t.color = (5..d.len().saturating_sub(4)).rev().find_map(|i| {
            let c = u32_at(d, i + 1)?;
            (d[i] == 1 && c >> 24 == 0xFF).then_some(c)
        });
    }
    Some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().map(|b| u8::from_str_radix(b, 16).unwrap()).collect()
    }

    #[test]
    fn reads_a_real_version_11_tone() {
        // Tono real de 196 bytes (de un CC), recortado después del color.
        let d = hex(
            "0B 00 00 00 03 8E B0 66 0E 89 D8 A4 D0 00 00 00 00 00 00 00 00 00 00 80 3F 00 00 80 3F 33 33 33 \
             3F BD E5 BE 33 25 D2 69 A8 00 00 00 00 00 00 00 00 00 00 80 3F 66 66 E6 3E 33 33 33 3F 5C 75 95 \
             07 AA 6F 9A 9D 90 36 0D 02 8A 7B F0 F4 00 00 80 3F 66 66 E6 3E 33 33 33 3F 00 00 00 00 19 00 0A \
             00 23 00 00 00 0A 00 00 00 45 00 59 00 00 00 6D 00 1E 05 00 00 6D 00 8D 06 00 00 6E 00 B2 05 00 \
             00 6C 00 1C 30 00 00 45 00 4C 00 00 00 45 00 4B 00 00 00 6D 00 A0 08 00 00 66 00 FB 02 00 00 6D \
             00 E7 08 00 00 01 C5 D3 EB FF 00 00 7D 43",
        );
        let t = parse_tone(&d).unwrap();
        assert_eq!(t.version, 11);
        assert_eq!(t.textures, vec![0xD0A4_D889_0E66_B08E, 0xA869_D225_33BE_E5BD, 0x9D9A_6FAA_0795_755C]);
        assert_eq!(t.color, Some(0xFFEB_D3C5));
    }
}
