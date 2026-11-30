//! Deformaciones de Sims: modificadores (SMOD, tipo `0xC5F6763E`) y cambios de huesos (BOND,
//! tipo `0x0355E0A6`).
//!
//! Los dos vienen en el contenedor de EA: versión 3, cantidades de claves públicas, externas,
//! de carga diferida y de objetos, las claves (instancia u64, tipo, grupo) y, por objeto,
//! posición y tamaño. El SMOD tiene versión, edad y género, región, etiqueta y las claves del
//! BOND (huesos) y de los mapas de deformación (DMAP). El BOND tiene versión, cantidad y, por
//! hueso, el hash, un desplazamiento, una escala y una rotación (cuaternión).

use crate::rig::{Quat, Vec3};

pub const SMOD_TYPE: u32 = 0xC5F6_763E;
pub const BOND_TYPE: u32 = 0x0355_E0A6;
pub const DMAP_TYPE: u32 = 0xDB43_E069;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SimModifier {
    pub age_gender: u32,
    pub region: u32,
    /// Instancia del BOND con los cambios de huesos.
    pub bone_pose: Option<u64>,
    /// Instancia del mapa de deformación de forma (todavía no se aplica).
    pub shape_map: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoneDelta {
    pub bone: u32,
    pub offset: Vec3,
    /// Escala resultante con el modificador al máximo (1 = sin cambio).
    pub scale: Vec3,
    /// Rotación con el modificador al máximo.
    pub rotation: Quat,
}

fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}

fn f32_at(d: &[u8], o: usize) -> Option<f32> {
    u32_at(d, o).map(f32::from_bits)
}

/// El primer objeto del contenedor: (posición, tamaño).
fn first_object(d: &[u8]) -> Option<&[u8]> {
    if u32_at(d, 0)? != 3 {
        return None;
    }
    let keys: usize = (1..4).map(|i| u32_at(d, i * 4).map(|v| v as usize)).sum::<Option<usize>>()?;
    if keys > 4096 {
        return None;
    }
    let table = 20 + keys * 16;
    let (pos, size) = (u32_at(d, table)? as usize, u32_at(d, table + 4)? as usize);
    d.get(pos..pos.checked_add(size)?)
}

pub fn parse_smod(d: &[u8]) -> Option<SimModifier> {
    let o = first_object(d)?;
    let key = |at: usize, ty: u32| {
        let inst = u64::from_le_bytes(o.get(at..at + 8)?.try_into().ok()?);
        (inst != 0 && u32_at(o, at + 8)? == ty).then_some(inst)
    };
    // Las claves están después de versión, edad y género, región y etiqueta; si la versión
    // agrega campos, se buscan por su tipo.
    let find = |ty: u32| key(16, ty).or_else(|| key(32, ty)).or_else(|| (0..o.len().saturating_sub(16)).step_by(4).find_map(|at| key(at, ty)));
    Some(SimModifier { age_gender: u32_at(o, 4)?, region: u32_at(o, 8)?, bone_pose: find(BOND_TYPE), shape_map: find(DMAP_TYPE) })
}

pub fn parse_bond(d: &[u8]) -> Option<Vec<BoneDelta>> {
    let o = first_object(d)?;
    let count = u32_at(o, 4)? as usize;
    if count > 4096 {
        return None;
    }
    (0..count)
        .map(|i| {
            let e = 8 + i * 44;
            let f = |k: usize| f32_at(o, e + 4 + k * 4);
            let raw_scale = [f(3)?, f(4)?, f(5)?];
            // Hay dos formas: escala absoluta (1 = igual) o solo la diferencia (0 = igual).
            let scale = if raw_scale.iter().all(|&s| s.abs() < 0.5) { raw_scale.map(|s| 1.0 + s) } else { raw_scale };
            let q = [f(6)?, f(7)?, f(8)?, f(9)?];
            let len = q.iter().map(|x| x * x).sum::<f32>().sqrt();
            let rotation = if len < 1e-6 {
                [0.0, 0.0, 0.0, 1.0]
            } else if len < 0.5 {
                // Solo la parte vectorial: se completa la w.
                let w = (1.0 - (q[0] * q[0] + q[1] * q[1] + q[2] * q[2]).min(1.0)).sqrt();
                [q[0], q[1], q[2], w]
            } else {
                q.map(|x| x / len)
            };
            Some(BoneDelta { bone: u32_at(o, e)?, offset: [f(0)?, f(1)?, f(2)?], scale, rotation })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        s.split_whitespace().flat_map(|w| (0..w.len()).step_by(2).map(move |i| u8::from_str_radix(&w[i..i + 2], 16).unwrap())).collect()
    }

    #[test]
    fn reads_a_real_smod_with_bone_pose() {
        let d = hex(
            "03000000 01000000 00000000 01000000 01000000 0a7473c4 f734a103 3e76f6c5 00000000 4f786919 a71c17eb 11aa7c06 00000000 \
             3c000000 44000000 70000000 7e300000 01000000 01000030 0a7473c4 f734a103 a6e05503 00000000 \
             00000000 00000000 00000000 00000000 00000000 00000000 00000000 00000000 \
             00000000 00000000 00000000 00000000",
        );
        let m = parse_smod(&d).unwrap();
        assert_eq!(m.age_gender, 0x307E);
        assert_eq!(m.bone_pose, Some(0x03A1_34F7_C473_740A));
        assert_eq!(m.shape_map, None);
    }

    #[test]
    fn reads_bond_deltas_in_both_forms() {
        let d = hex(
            "03000000 01000000 00000000 00000000 01000000 cf399336 8b302021 a6e05503 00000000 2c000000 34000000 \
             01000000 01000000 b164c925 b05496bb e0b65b3b 0d180222 00000000 00000000 00000000 00000000 00000000 00000000 00000000",
        );
        let b = parse_bond(&d).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].bone, 0x25C9_64B1);
        assert_eq!(b[0].scale, [1.0, 1.0, 1.0]);
        assert_eq!(b[0].rotation, [0.0, 0.0, 0.0, 1.0]);
        assert!((b[0].offset[0] + 0.004_587).abs() < 1e-5);
    }
}

#[cfg(test)]
mod real {
    /// `MODSHELF_SMODS` y `MODSHELF_BONDS`: carpetas con recursos extraídos del juego.
    #[test]
    #[ignore]
    fn reads_every_real_smod_and_bond() {
        let read = |v: &str| std::fs::read_dir(std::env::var(v).unwrap()).unwrap().flatten().map(|e| std::fs::read(e.path()).unwrap()).collect::<Vec<_>>();
        let smods = read("MODSHELF_SMODS");
        let ok = smods.iter().filter_map(|d| super::parse_smod(d)).collect::<Vec<_>>();
        let with_bond = ok.iter().filter(|m| m.bone_pose.is_some()).count();
        let bonds = read("MODSHELF_BONDS");
        let bok = bonds.iter().filter(|d| super::parse_bond(d).is_some()).count();
        eprintln!("SMOD {} de {} ({with_bond} con huesos); BOND {bok} de {}", ok.len(), smods.len(), bonds.len());
        assert_eq!(ok.len(), smods.len());
        assert_eq!(bok, bonds.len());
    }
}
