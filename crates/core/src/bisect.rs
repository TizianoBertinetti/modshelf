//! Asistente 50/50: encontrar qué mod causa un problema desactivando la mitad por vez.
//!
//! Lógica pura (sin tocar disco): la app mueve los archivos según [`Bisect::off`].
//! Cada "unidad" es un grupo que se activa o desactiva junto: un mod de juego va con
//! toda su carpeta (script + `.package` que lo acompañan); el resto, archivo por archivo.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Resultado final del asistente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    /// El problema viene de esta unidad (archivos).
    Found(Vec<String>),
    /// Con el sospechoso desactivado el problema seguía: probablemente no es un mod.
    NotFound,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Bisect {
    /// Unidades que todavía pueden ser la culpable.
    pub cand: Vec<Vec<String>>,
    /// Pruebas ya contestadas.
    pub step: u32,
    /// Cantidad de unidades al empezar.
    pub total: usize,
    /// Último paso: se desactiva solo la sospechosa para confirmar.
    pub confirm: bool,
}

/// Agrupa rutas relativas a Mods en unidades. Una carpeta con un `.ts4script` va entera;
/// en la raíz, un script va con los `.package` que empiezan con su mismo nombre.
pub fn units(mut rels: Vec<String>) -> Vec<Vec<String>> {
    rels.sort_by_key(|r| r.to_ascii_lowercase());
    let dir = |r: &str| r.rfind('\\').map(|i| r[..i].to_ascii_lowercase());
    let is_script = |r: &str| r.to_ascii_lowercase().ends_with(".ts4script");
    let script_dirs: std::collections::HashSet<String> =
        rels.iter().filter(|r| is_script(r)).filter_map(|r| dir(r)).collect();
    let pre = crate::organize::name_prefix;
    let root_scripts: std::collections::HashSet<String> =
        rels.iter().filter(|r| is_script(r) && dir(r).is_none()).map(|r| pre(r)).collect();

    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for r in rels {
        let key = match dir(&r) {
            Some(d) => {
                // La carpeta de script más cercana hacia arriba agrupa todo lo de adentro.
                let mut k = None;
                let mut cur = Some(d.as_str());
                while let Some(c) = cur {
                    if script_dirs.contains(c) {
                        k = Some(format!("d:{c}"));
                        break;
                    }
                    cur = c.rfind('\\').map(|i| &c[..i]);
                }
                k.unwrap_or_else(|| format!("f:{}", r.to_ascii_lowercase()))
            }
            None => {
                let p = pre(&r);
                if root_scripts.contains(&p) { format!("s:{p}") } else { format!("f:{}", r.to_ascii_lowercase()) }
            }
        };
        groups.entry(key).or_default().push(r);
    }
    groups.into_values().collect()
}

impl Bisect {
    pub fn new(units: Vec<Vec<String>>) -> Option<Self> {
        if units.len() < 2 {
            return None;
        }
        Some(Self { total: units.len(), cand: units, step: 0, confirm: false })
    }

    /// Archivos que tienen que estar desactivados durante la prueba actual.
    pub fn off(&self) -> Vec<String> {
        if self.confirm {
            return self.cand.first().cloned().unwrap_or_default();
        }
        self.cand[self.cand.len() / 2..].iter().flatten().cloned().collect()
    }

    /// Cuántas pruebas faltan como máximo (incluida la actual y la confirmación).
    pub fn steps_left(&self) -> u32 {
        if self.confirm {
            return 1;
        }
        let n = self.cand.len().max(1) as f64;
        n.log2().ceil() as u32 + 1
    }

    /// `broken`: ¿el problema sigue con la mitad desactivada?
    pub fn answer(&mut self, broken: bool) -> Option<Verdict> {
        self.step += 1;
        if self.confirm {
            return Some(if broken { Verdict::NotFound } else { Verdict::Found(self.cand[0].clone()) });
        }
        let mid = self.cand.len() / 2;
        // Si sigue roto con la segunda mitad apagada, la culpable está en la primera (encendida).
        self.cand = if broken { self.cand[..mid].to_vec() } else { self.cand[mid..].to_vec() };
        if self.cand.len() == 1 {
            self.confirm = true;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(n: usize, culprit: usize) -> (Option<Verdict>, u32) {
        let us: Vec<Vec<String>> = (0..n).map(|i| vec![format!("m{i:03}.package")]).collect();
        let bad = us[culprit][0].clone();
        let mut b = Bisect::new(us).unwrap();
        loop {
            let broken = !b.off().contains(&bad);
            if let Some(v) = b.answer(broken) {
                return (Some(v), b.step);
            }
        }
    }

    #[test]
    fn finds_every_culprit_in_log_steps() {
        for n in [2, 3, 7, 100] {
            for c in 0..n {
                let (v, steps) = run(n, c);
                assert_eq!(v, Some(Verdict::Found(vec![format!("m{c:03}.package")])), "n={n} c={c}");
                assert!(steps <= (n as f64).log2().ceil() as u32 + 1, "n={n} steps={steps}");
            }
        }
    }

    #[test]
    fn not_a_mod_when_problem_stays() {
        let us: Vec<Vec<String>> = (0..5).map(|i| vec![format!("m{i}.package")]).collect();
        let mut b = Bisect::new(us).unwrap();
        let mut v = None;
        while v.is_none() {
            v = b.answer(true);
        }
        assert_eq!(v, Some(Verdict::NotFound));
    }

    #[test]
    fn scripts_stay_with_their_files() {
        let u = units(vec![
            "Scripts X\\a.ts4script".into(),
            "Scripts X\\sub\\a.package".into(),
            "Ropa\\b.package".into(),
            "WW_Main.ts4script".into(),
            "WW_Main_Tuning.package".into(),
            "suelto.package".into(),
        ]);
        assert_eq!(u.len(), 4);
        assert!(u.iter().any(|g| g.len() == 2 && g.iter().all(|r| r.starts_with("Scripts X"))));
        assert!(u.iter().any(|g| g.len() == 2 && g.iter().all(|r| r.starts_with("WW_Main"))));
        // Un mod con su propia carpeta no se mezcla con el script de la carpeta de arriba.
        let u = units(vec!["S\\a.ts4script".into(), "S\\B\\b.ts4script".into(), "S\\B\\b.package".into()]);
        assert_eq!(u.iter().map(Vec::len).collect::<Vec<_>>(), [1, 2]);
    }

    #[test]
    fn announced_steps_only_go_down() {
        assert!(Bisect::new(vec![vec!["solo.package".into()]]).is_none());
        for (n, steps) in [(2, 2), (3, 3), (4, 3), (5, 4), (100, 8)] {
            let us: Vec<Vec<String>> = (0..n).map(|i| vec![format!("m{i:03}.package")]).collect();
            for broken in [true, false] {
                let mut b = Bisect::new(us.clone()).unwrap();
                assert_eq!((b.steps_left(), b.total, b.step), (steps, n, 0));
                loop {
                    let before = b.steps_left();
                    let end = b.answer(broken);
                    if end.is_some() {
                        assert_eq!(before, 1, "la confirmación es la última prueba");
                        break;
                    }
                    assert!(b.steps_left() < before, "n={n}: {} no baja de {before}", b.steps_left());
                }
            }
        }
    }

    #[test]
    fn a_script_in_the_root_only_takes_its_own_files() {
        let u = units(vec!["WW_Main.ts4script".into(), "ww_tuning.package".into(), "Ropa\\WW_b.package".into(), "otro.package".into()]);
        let script = u.iter().find(|g| g.iter().any(|r| r.ends_with(".ts4script"))).unwrap();
        assert!(script.iter().all(|r| r.to_ascii_lowercase().starts_with("ww_")), "{u:?}");
        assert_eq!(u.iter().map(Vec::len).sum::<usize>(), 4, "ningún archivo se pierde ni se repite");
    }
}
