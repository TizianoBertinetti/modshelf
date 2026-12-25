//! Pose natural para los Sims de Tray: las mallas vienen con los brazos abiertos (pose de
//! referencia); se bajan los brazos girando cada hueso del brazo alrededor de su articulación y
//! moviendo cada vértice según el peso de sus huesos, como hace el juego al animar.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use dbpf::{axis_angle, qmul, qrot, BoneDelta, DeformerMap, Mesh, Quat, ResourceKey, Rig, Vec3, RIG_TYPE};

pub fn fnv64(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.to_ascii_lowercase().bytes() {
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
        h ^= b as u64;
    }
    h
}

/// Forma de un Sim: cambios de huesos y mapas de deformación, cada uno con su peso.
#[derive(Default)]
pub struct Shape {
    pub bones: Vec<(BoneDelta, f32)>,
    pub maps: Vec<(Arc<DeformerMap>, f32)>,
}

/// Forma de cada Sim abierto (`<familia>-<sim>`), para las mallas que se piden después.
static SHAPES: Mutex<Vec<(String, Arc<Shape>)>> = Mutex::new(Vec::new());

pub fn remember_shape(key: String, shape: Shape) {
    let mut g = SHAPES.lock().unwrap();
    g.retain(|s| s.0 != key);
    if g.len() >= 32 {
        g.remove(0);
    }
    g.push((key, Arc::new(shape)));
}

pub fn shape(key: &str) -> Option<Arc<Shape>> {
    SHAPES.lock().unwrap().iter().find(|s| s.0 == key).map(|s| s.1.clone())
}

static RIGS: Mutex<Vec<(String, Arc<Rig>)>> = Mutex::new(Vec::new());

/// El esqueleto del juego para un grupo de edad: "au" (adolescentes a ancianos), "cu" (niños),
/// "pu" (niños pequeños), "iu" (bebés).
pub fn rig(prefix: &str) -> Option<Arc<Rig>> {
    if !matches!(prefix, "au" | "cu" | "pu" | "iu") {
        return None;
    }
    let mut g = RIGS.lock().unwrap();
    if let Some((_, r)) = g.iter().find(|r| r.0 == prefix) {
        return Some(r.clone());
    }
    let key = ResourceKey::new(RIG_TYPE, 0, fnv64(&format!("{prefix}Rig")));
    let rig = Arc::new(dbpf::parse_rig(&crate::game::game_asset(&key)?)?);
    g.push((prefix.to_string(), rig.clone()));
    Some(rig)
}

/// Transformación rígida: v → q·v + t.
#[derive(Clone, Copy)]
struct Xf {
    q: Quat,
    t: Vec3,
}

impl Xf {
    fn around(q: Quat, pivot: Vec3) -> Xf {
        let r = qrot(q, pivot);
        Xf { q, t: [pivot[0] - r[0], pivot[1] - r[1], pivot[2] - r[2]] }
    }
    fn apply(&self, v: Vec3) -> Vec3 {
        let r = qrot(self.q, v);
        [r[0] + self.t[0], r[1] + self.t[1], r[2] + self.t[2]]
    }
    /// Primero `inner`, después `self`.
    fn then(self, inner: Xf) -> Xf {
        let t = self.apply(inner.t);
        Xf { q: qmul(self.q, inner.q), t }
    }
}

fn norm(v: Vec3) -> Vec3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
    v.map(|x| x / l)
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Giro que lleva la dirección `from` a `to` (`amount` = fracción del ángulo).
fn turn(from: Vec3, to: Vec3, amount: f32) -> Quat {
    let axis = cross(from, to);
    if dot(axis, axis) < 1e-10 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    axis_angle(norm(axis), dot(from, to).clamp(-1.0, 1.0).acos() * amount)
}

/// Poses que el visor puede mostrar (todas parten de la pose de referencia, con brazos abiertos).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    /// Brazos caídos al costado, como parado en el juego.
    Relax,
    /// Manos en la cintura.
    Hips,
    /// Un brazo arriba saludando, el otro relajado.
    Wave,
}

impl Pose {
    pub fn from_name(n: &str) -> Option<Pose> {
        match n {
            "relax" => Some(Pose::Relax),
            "jarra" => Some(Pose::Hips),
            "saludo" => Some(Pose::Wave),
            _ => None,
        }
    }
}

fn conj(q: Quat) -> Quat {
    [-q[0], -q[1], -q[2], q[3]]
}

/// Movimiento de cada hueso (por hash) para la pose pedida.
fn arm_pose(rig: &Rig, pose: Pose) -> HashMap<u32, Xf> {
    let world = rig.world();
    let mut out = HashMap::new();
    for side in ["L", "R"] {
        let (Some(ua), Some(fa)) = (rig.find(&format!("b__{side}_UpperArm__")), rig.find(&format!("b__{side}_Forearm__"))) else {
            continue;
        };
        let (shoulder, elbow) = (world[ua].0, world[fa].0);
        let hand = rig.find(&format!("b__{side}_Hand__")).map(|h| world[h].0).unwrap_or(elbow);
        let arm = norm(sub(elbow, shoulder));
        let fore = norm(sub(hand, elbow));
        // Hacia afuera del cuerpo en este lado (+1 o -1 en x).
        let sx = if arm[0] >= 0.0 { 1.0 } else { -1.0 };
        let relax_up = norm([arm[0] * 0.2, -1.0, arm[2] * 0.2]);
        // Dirección final del brazo y del antebrazo (en el mundo); `None` = doblado suave hacia adelante.
        let (up_dir, fore_dir): (Vec3, Option<Vec3>) = match (pose, side) {
            (Pose::Hips, _) => (norm([sx * 0.62, -0.72, -0.32]), Some(norm([-sx * 0.55, -0.5, 0.12]))),
            (Pose::Wave, "R") => (norm([sx * 0.85, 0.42, 0.12]), Some(norm([sx * 0.12, 1.0, 0.18]))),
            _ => (relax_up, None),
        };
        let q_shoulder = turn(arm, up_dir, 1.0);
        let q_elbow = match fore_dir {
            // El antebrazo, ya girado con el hombro, tiene que terminar mirando a `f`:
            // se calcula el giro en la pose de referencia deshaciendo el del hombro.
            Some(f) => turn(fore, qrot(conj(q_shoulder), f), 1.0),
            None => {
                let bent = norm([fore[0], fore[1], fore[2] + 0.35 * (fore[0].abs() + fore[1].abs())]);
                turn(fore, bent, 1.0)
            }
        };

        let s = Xf::around(q_shoulder, shoulder);
        let e = s.then(Xf::around(q_elbow, elbow));
        let half = Xf::around(turn(arm, up_dir, 0.5), shoulder);
        let forearm: Vec<usize> = rig.subtree(fa);
        for b in rig.subtree(ua) {
            let name = &rig.bones[b].name;
            let x = if forearm.contains(&b) {
                e
            } else if name.contains("ShoulderTwist") {
                half
            } else {
                s
            };
            out.insert(rig.bones[b].hash, x);
        }
    }
    out
}

/// Baja los brazos de las mallas que traen huesos (las que no, quedan como están).
pub fn natural_pose(meshes: &mut [Mesh], rig: &Rig, pose: Pose) {
    let pose = arm_pose(rig, pose);
    for m in meshes.iter_mut() {
        if m.bones.len() != m.positions.len() || m.bone_hashes.is_empty() {
            continue;
        }
        let per_bone: Vec<Option<Xf>> = m.bone_hashes.iter().map(|h| pose.get(h).copied()).collect();
        if per_bone.iter().all(|x| x.is_none()) {
            continue;
        }
        for v in 0..m.positions.len() {
            let (p, n) = (m.positions[v], m.normals[v]);
            let (mut np, mut nn, mut moved) = ([0f32; 3], [0f32; 3], 0f32);
            for k in 0..4 {
                let w = m.weights[v][k];
                if w <= 0.0 {
                    continue;
                }
                if let Some(Some(x)) = per_bone.get(m.bones[v][k] as usize) {
                    let (a, b) = (x.apply(p), qrot(x.q, n));
                    for c in 0..3 {
                        np[c] += w * a[c];
                        nn[c] += w * b[c];
                    }
                    moved += w;
                }
            }
            if moved > 0.0 {
                let rest = 1.0 - moved.min(1.0);
                m.positions[v] = [0, 1, 2].map(|c| np[c] + rest * p[c]);
                m.normals[v] = norm([0, 1, 2].map(|c| nn[c] + rest * n[c]));
            }
        }
    }
}

/// Matriz afín 3x4 (filas): rotación y escala, y la traslación en la última columna.
type Affine = [[f32; 4]; 3];

fn affine(q: Quat, t: Vec3, s: Vec3) -> Affine {
    let [x, y, z, w] = q;
    let r = [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ];
    [0, 1, 2].map(|i| [r[i][0] * s[0], r[i][1] * s[1], r[i][2] * s[2], t[i]])
}

fn mul(a: &Affine, b: &Affine) -> Affine {
    [0, 1, 2].map(|i| {
        let mut row = [0f32; 4];
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..3).map(|k| a[i][k] * b[k][j]).sum::<f32>() + if j == 3 { a[i][3] } else { 0.0 };
        }
        row
    })
}

/// Inversa de una matriz rígida (rotación y traslación, sin escala).
fn rigid_inverse(a: &Affine) -> Affine {
    let t = [a[0][3], a[1][3], a[2][3]];
    [0, 1, 2].map(|i| {
        let r = [a[0][i], a[1][i], a[2][i]];
        [r[0], r[1], r[2], -(r[0] * t[0] + r[1] * t[1] + r[2] * t[2])]
    })
}

fn point(a: &Affine, v: Vec3) -> Vec3 {
    [0, 1, 2].map(|i| a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2] + a[i][3])
}

fn dir(a: &Affine, v: Vec3) -> Vec3 {
    [0, 1, 2].map(|i| a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2])
}

/// Cambio total de un hueso: desplazamiento, escala y rotación (en el espacio del padre).
struct Local {
    offset: Vec3,
    scale: Vec3,
    rotation: Quat,
}

fn slerp_identity(q: Quat, t: f32) -> Quat {
    let q = if q[3] < 0.0 { q.map(|x| -x) } else { q };
    let angle = 2.0 * q[3].clamp(-1.0, 1.0).acos();
    let s = (1.0 - q[3] * q[3]).max(0.0).sqrt();
    if s < 1e-6 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    axis_angle([q[0] / s, q[1] / s, q[2] / s], angle * t)
}

fn locals(deltas: &[(BoneDelta, f32)]) -> HashMap<u32, Local> {
    let mut out: HashMap<u32, Local> = HashMap::new();
    for (d, w) in deltas {
        let l = out.entry(d.bone).or_insert(Local { offset: [0.0; 3], scale: [1.0; 3], rotation: [0.0, 0.0, 0.0, 1.0] });
        for c in 0..3 {
            l.offset[c] += d.offset[c] * w;
            l.scale[c] *= (1.0 + (d.scale[c] - 1.0) * w).max(0.05);
        }
        l.rotation = qmul(l.rotation, slerp_identity(d.rotation, *w));
    }
    out
}

/// El esqueleto con los cambios de los sliders (sin escala), para ubicar las articulaciones.
fn shaped_rig(rig: &Rig, locals: &HashMap<u32, Local>) -> Rig {
    let mut r = rig.clone();
    for b in &mut r.bones {
        if let Some(l) = locals.get(&b.hash) {
            b.position = [0, 1, 2].map(|c| b.position[c] + l.offset[c]);
            b.rotation = qmul(b.rotation, l.rotation);
        }
    }
    r
}

/// Matriz de cada hueso (por hash) que lleva la malla de la pose de referencia a la forma del Sim.
fn skin_matrices(rig: &Rig, locals: &HashMap<u32, Local>) -> HashMap<u32, Affine> {
    let n = rig.bones.len();
    let mut bind: Vec<Option<Affine>> = vec![None; n];
    let mut posed: Vec<Option<Affine>> = vec![None; n];
    fn solve(rig: &Rig, locals: &HashMap<u32, Local>, i: usize, bind: &mut [Option<Affine>], posed: &mut [Option<Affine>], depth: usize) {
        if bind[i].is_some() {
            return;
        }
        let b = &rig.bones[i];
        let l0 = affine(b.rotation, b.position, [1.0; 3]);
        let l1 = match locals.get(&b.hash) {
            Some(l) => affine(qmul(b.rotation, l.rotation), [0, 1, 2].map(|c| b.position[c] + l.offset[c]), l.scale),
            None => l0,
        };
        match b.parent.filter(|_| depth < 256) {
            Some(p) => {
                solve(rig, locals, p, bind, posed, depth + 1);
                let (bp, pp) = (bind[p].unwrap_or(l0), posed[p].unwrap_or(l1));
                bind[i] = Some(mul(&bp, &l0));
                posed[i] = Some(mul(&pp, &l1));
            }
            None => {
                bind[i] = Some(l0);
                posed[i] = Some(l1);
            }
        }
    }
    for i in 0..n {
        solve(rig, locals, i, &mut bind, &mut posed, 0);
    }
    (0..n)
        .filter_map(|i| {
            let m = mul(posed[i].as_ref()?, &rigid_inverse(bind[i].as_ref()?));
            let changed = (0..3).any(|r| (0..4).any(|c| (m[r][c] - if r == c { 1.0 } else { 0.0 }).abs() > 1e-6));
            changed.then_some((rig.bones[i].hash, m))
        })
        .collect()
}

/// Mapas de deformación: cada vértice se corre lo que diga el mapa en su segundo UV, según su
/// etiqueta (cuánto lo afecta y la mezcla entre piel ajustada y ropa suelta).
fn apply_maps(meshes: &mut [Mesh], maps: &[(Arc<DeformerMap>, f32)]) {
    for m in meshes.iter_mut() {
        if m.uv1.len() != m.positions.len() || m.tags.len() != m.positions.len() {
            continue;
        }
        let original: Vec<bool> = m.positions.iter().map(|p| p[0] < 0.0).collect();
        for (map, w) in maps.iter().filter(|(map, _)| !map.normals) {
            for v in 0..m.positions.len() {
                let tag = m.tags[v];
                let amount = (((tag >> 8) & 0xFF) as f32 / 64.0).min(1.0);
                if amount == 0.0 {
                    continue;
                }
                if let Some(d) = map.delta(m.uv1[v], original[v], (tag & 0x3F) as f32 / 63.0) {
                    for c in 0..3 {
                        m.positions[v][c] -= d[c] * w * amount;
                    }
                }
            }
        }
    }
}

/// Forma del Sim (mapas de deformación y huesos de los sliders de cara y cuerpo) y, si
/// `lower_arms`, la pose natural.
pub fn shape_and_pose(meshes: &mut [Mesh], rig: &Rig, shape: &Shape, pose: Option<Pose>) {
    apply_maps(meshes, &shape.maps);
    let locals = locals(&shape.bones);
    if !locals.is_empty() {
        let mats = skin_matrices(rig, &locals);
        for m in meshes.iter_mut() {
            if m.bones.len() != m.positions.len() || m.bone_hashes.is_empty() {
                continue;
            }
            let per_bone: Vec<Option<&Affine>> = m.bone_hashes.iter().map(|h| mats.get(h)).collect();
            if per_bone.iter().all(|x| x.is_none()) {
                continue;
            }
            for v in 0..m.positions.len() {
                let (p, n) = (m.positions[v], m.normals[v]);
                let (mut np, mut nn, mut moved) = ([0f32; 3], [0f32; 3], 0f32);
                for k in 0..4 {
                    let w = m.weights[v][k];
                    if let (true, Some(Some(x))) = (w > 0.0, per_bone.get(m.bones[v][k] as usize)) {
                        let (a, b) = (point(x, p), dir(x, n));
                        for c in 0..3 {
                            np[c] += w * a[c];
                            nn[c] += w * b[c];
                        }
                        moved += w;
                    }
                }
                if moved > 0.0 {
                    let rest = 1.0 - moved.min(1.0);
                    m.positions[v] = [0, 1, 2].map(|c| np[c] + rest * p[c]);
                    m.normals[v] = norm([0, 1, 2].map(|c| nn[c] + rest * n[c]));
                }
            }
        }
    }
    if let Some(p) = pose {
        natural_pose(meshes, &shaped_rig(rig, &locals), p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dbpf::Bone;

    fn bone(name: &str, position: Vec3, parent: Option<usize>, hash: u32) -> Bone {
        Bone { name: name.into(), position, rotation: [0.0, 0.0, 0.0, 1.0], parent, hash }
    }

    fn mesh(points: &[Vec3], bone: u8, hashes: Vec<u32>) -> Mesh {
        Mesh {
            uv1: vec![],
            tags: vec![],
            positions: points.to_vec(),
            normals: vec![[0.0, 0.0, 1.0]; points.len()],
            uvs: vec![[0.0; 2]; points.len()],
            indices: vec![],
            bones: vec![[bone, 0, 0, 0]; points.len()],
            weights: vec![[1.0, 0.0, 0.0, 0.0]; points.len()],
            bone_hashes: hashes,
        }
    }

    #[test]
    fn bone_offsets_and_scales_follow_the_slider_weight() {
        let rig = Rig { bones: vec![bone("root", [0.0, 0.0, 0.0], None, 10), bone("nose", [0.0, 1.0, 0.0], Some(0), 20)] };
        // Nariz: se corre 0,2 hacia adelante y se agranda al doble, con el slider a la mitad.
        let d = BoneDelta { bone: 20, offset: [0.0, 0.0, 0.2], scale: [2.0; 3], rotation: [0.0, 0.0, 0.0, 1.0] };
        let mut ms = vec![mesh(&[[0.0, 1.1, 0.0]], 1, vec![10, 20]), mesh(&[[0.0, 0.5, 0.0]], 0, vec![10, 20])];
        shape_and_pose(&mut ms, &rig, &Shape { bones: vec![(d, 0.5)], maps: vec![] }, None);
        let p = ms[0].positions[0];
        assert!((p[2] - 0.1).abs() < 1e-5, "{p:?}");
        assert!((p[1] - 1.15).abs() < 1e-5, "{p:?}");
        assert_eq!(ms[1].positions[0], [0.0, 0.5, 0.0]);
    }

    #[test]
    fn lowering_the_arms_moves_the_hand_down() {
        let rig = Rig {
            bones: vec![
                bone("root", [0.0, 0.0, 0.0], None, 10),
                bone("b__L_UpperArm__", [0.2, 1.4, 0.0], Some(0), 20),
                bone("b__L_Forearm__", [0.3, -0.2, 0.0], Some(1), 30),
            ],
        };
        let mut ms = vec![mesh(&[[0.7, 1.0, 0.0]], 2, vec![10, 20, 30])];
        shape_and_pose(&mut ms, &rig, &Shape::default(), Some(Pose::Relax));
        let p = ms[0].positions[0];
        assert!(p[1] < 1.0 && p[0] < 0.7, "{p:?}");
    }
    #[test]
    fn waving_raises_the_hand_above_the_shoulder() {
        let rig = Rig {
            bones: vec![
                bone("root", [0.0, 0.0, 0.0], None, 10),
                bone("b__R_UpperArm__", [-0.2, 1.4, 0.0], Some(0), 20),
                bone("b__R_Forearm__", [-0.3, -0.2, 0.0], Some(1), 30),
            ],
        };
        let mut ms = vec![mesh(&[[-0.7, 1.0, 0.0]], 2, vec![10, 20, 30])];
        shape_and_pose(&mut ms, &rig, &Shape::default(), Some(Pose::Wave));
        let p = ms[0].positions[0];
        assert!(p[1] > 1.4, "la mano tiene que quedar arriba del hombro: {p:?}");
    }
}

#[cfg(test)]
mod bodies {
    /// Con el juego instalado: los cuerpos base y esqueletos de cada edad.
    #[test]
    #[ignore]
    fn base_bodies_and_rigs_of_every_age() {
        for set in ["yf", "ym", "cu", "pu", "iu"] {
            let parts: Vec<String> = ["head", "top", "bottom", "shoes"]
                .iter()
                .map(|slot| match crate::game::base_part(set, slot) {
                    Ok(m) => format!("{slot} {} vértices", m.iter().map(|x| x.positions.len()).sum::<usize>()),
                    Err(e) => panic!("{set} {slot}: {e}"),
                })
                .collect();
            eprintln!("{set}: {}", parts.join(", "));
        }
        for r in ["au", "cu", "pu", "iu"] {
            let bones = super::rig(r).unwrap_or_else(|| panic!("falta el esqueleto {r}")).bones.len();
            eprintln!("esqueleto {r}: {bones}");
        }
    }
}
