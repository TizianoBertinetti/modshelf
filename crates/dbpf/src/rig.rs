//! Esqueletos (`_RIG`, tipo `0x8EAF13DE`): huesos con posición y rotación relativas al padre.
//!
//! Estructura medida sobre `auRig` (adultos) y `cuRig` (niños), versión 3.1: versión, subversión,
//! cantidad de huesos y, por hueso, posición (3 f32), rotación (cuaternión x, y, z, w),
//! escala (3 f32), nombre (largo u32 y texto), hueso opuesto, padre (i32), hash del nombre (el
//! que usan las mallas) y banderas. Después vienen las cadenas de IK, que acá no hacen falta.

pub const RIG_TYPE: u32 = 0x8EAF_13DE;

pub type Vec3 = [f32; 3];
/// Cuaternión (x, y, z, w).
pub type Quat = [f32; 4];

#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    pub name: String,
    pub position: Vec3,
    pub rotation: Quat,
    pub parent: Option<usize>,
    pub hash: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rig {
    pub bones: Vec<Bone>,
}

pub fn parse_rig(d: &[u8]) -> Option<Rig> {
    let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let f32_at = |o: usize| u32_at(o).map(f32::from_bits);
    let count = u32_at(8)? as usize;
    if count > 4096 {
        return None;
    }
    let mut o = 12;
    let mut bones = Vec::with_capacity(count);
    for _ in 0..count {
        let v: Vec<f32> = (0..10).map(|i| f32_at(o + i * 4)).collect::<Option<_>>()?;
        o += 40;
        let len = u32_at(o)? as usize;
        let name = String::from_utf8_lossy(d.get(o + 4..o + 4 + len)?).into_owned();
        o += 4 + len;
        let parent = u32_at(o + 4)? as i32;
        let hash = u32_at(o + 8)?;
        o += 16;
        bones.push(Bone {
            name,
            position: [v[0], v[1], v[2]],
            rotation: [v[3], v[4], v[5], v[6]],
            parent: (parent >= 0 && (parent as usize) < count).then_some(parent as usize),
            hash,
        });
    }
    Some(Rig { bones })
}

pub fn qmul(a: Quat, b: Quat) -> Quat {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

pub fn qrot(q: Quat, v: Vec3) -> Vec3 {
    let u = [q[0], q[1], q[2]];
    let cross = |a: Vec3, b: Vec3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cross(u, v).map(|x| 2.0 * x);
    let c = cross(u, t);
    [v[0] + q[3] * t[0] + c[0], v[1] + q[3] * t[1] + c[1], v[2] + q[3] * t[2] + c[2]]
}

/// Rotación de `angle` radianes alrededor de `axis` (normalizado).
pub fn axis_angle(axis: Vec3, angle: f32) -> Quat {
    let (s, c) = (angle / 2.0).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}

impl Rig {
    /// Posición y rotación de cada hueso en el espacio del modelo (pose de reposo).
    pub fn world(&self) -> Vec<(Vec3, Quat)> {
        let mut out: Vec<Option<(Vec3, Quat)>> = vec![None; self.bones.len()];
        fn solve(rig: &Rig, i: usize, out: &mut Vec<Option<(Vec3, Quat)>>, depth: usize) -> (Vec3, Quat) {
            if let Some(w) = out[i] {
                return w;
            }
            let b = &rig.bones[i];
            let w = match b.parent.filter(|_| depth < 256) {
                Some(p) => {
                    let (pp, pq) = solve(rig, p, out, depth + 1);
                    let off = qrot(pq, b.position);
                    ([pp[0] + off[0], pp[1] + off[1], pp[2] + off[2]], qmul(pq, b.rotation))
                }
                None => (b.position, b.rotation),
            };
            out[i] = Some(w);
            w
        }
        (0..self.bones.len()).map(|i| solve(self, i, &mut out, 0)).collect()
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|b| b.name == name)
    }

    /// `i` y todos sus descendientes.
    pub fn subtree(&self, i: usize) -> Vec<usize> {
        (0..self.bones.len())
            .filter(|&j| {
                let mut k = Some(j);
                for _ in 0..256 {
                    match k {
                        Some(x) if x == i => return true,
                        Some(x) => k = self.bones[x].parent,
                        None => return false,
                    }
                }
                false
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bone(d: &mut Vec<u8>, name: &str, pos: Vec3, rot: Quat, parent: i32) {
        for v in pos.iter().chain(rot.iter()).chain([1.0f32, 1.0, 1.0].iter()) {
            d.extend(v.to_le_bytes());
        }
        d.extend((name.len() as u32).to_le_bytes());
        d.extend(name.as_bytes());
        for v in [-1i32, parent, 7, 0] {
            d.extend(v.to_le_bytes());
        }
    }

    #[test]
    fn chains_parent_rotations() {
        let mut d = Vec::new();
        for v in [3u32, 1, 2] {
            d.extend(v.to_le_bytes());
        }
        // Raíz a 1 de altura girada 90° en Z; el hijo a 1 en su X queda en Y del modelo.
        let s = std::f32::consts::FRAC_1_SQRT_2;
        bone(&mut d, "root", [0.0, 1.0, 0.0], [0.0, 0.0, s, s], -1);
        bone(&mut d, "arm", [1.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], 0);
        let rig = parse_rig(&d).unwrap();
        assert_eq!(rig.bones[1].parent, Some(0));
        let w = rig.world();
        assert!((w[1].0[0]).abs() < 1e-5 && (w[1].0[1] - 2.0).abs() < 1e-5);
        assert_eq!(rig.subtree(0), vec![0, 1]);
    }
}
