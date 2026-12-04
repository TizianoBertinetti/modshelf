//! DTOs principales de la biblioteca y conversión en memoria desde `s4core::Library`.

use std::collections::{BTreeMap, HashMap};

use dbpf::{age_gender_labels, body_type_name, type_info, ResourceKey};
use s4core::{ItemKind, Library};
use serde::Serialize;

use crate::win32;

pub fn key_str(k: &ResourceKey) -> String {
    key_with(k, b'/')
}

/// `TTTTTTTT<sep>GGGGGGGG<sep>IIIIIIIIIIIIIIII` en hexadecimal, sin pasar por `format!` (se arma
/// una por ítem al abrir la biblioteca: unas 90.000 veces).
pub fn key_with(k: &ResourceKey, sep: u8) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    fn put(out: &mut Vec<u8>, v: u64, digits: u32) {
        for i in (0..digits).rev() {
            out.push(HEX[((v >> (i * 4)) & 0xF) as usize]);
        }
    }
    let mut out = Vec::with_capacity(34);
    put(&mut out, k.type_id as u64, 8);
    out.push(sep);
    put(&mut out, k.group as u64, 8);
    out.push(sep);
    put(&mut out, k.instance, 16);
    String::from_utf8(out).unwrap_or_default()
}

pub fn type_tag(t: u32) -> String {
    type_info(t).map_or_else(|| format!("{t:08X}"), |i| i.tag.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageDto {
    pub rel: String,
    pub size: u64,
    pub modified: u64,
    pub resources: u32,
    pub items: u32,
    pub loose: u32,
    pub unreadable: u32,
    pub error: Option<String>,
    /// Todavía no se leyeron sus ítems.
    pub partial: bool,
}

/// Valores repetidos (creadores, categorías…): se manda la lista una vez y cada ítem lleva el índice.
struct Dict<T> {
    list: Vec<T>,
    map: HashMap<T, u32>,
}

impl<T: std::hash::Hash + Eq + Clone> Dict<T> {
    fn new() -> Self {
        Dict {
            list: Vec::new(),
            map: HashMap::new(),
        }
    }

    fn id(&mut self, v: T) -> u32 {
        if let Some(&i) = self.map.get(&v) {
            return i;
        }
        let i = self.list.len() as u32;
        self.list.push(v.clone());
        self.map.insert(v, i);
        i
    }
}

/// Los ítems por columnas: una lista por campo, en el mismo orden. Así no se repiten los
/// nombres de los campos en cada uno de los ~45.000 ítems, y los textos repetidos van una vez.
/// La interfaz los vuelve a armar (`unpackItems`).
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ItemCols {
    /// Archivo de la biblioteca.
    pub p: Vec<u32>,
    /// 1 si es un objeto, 0 si es CAS.
    pub obj: Vec<u8>,
    pub name: Vec<String>,
    /// Vacío si es igual al nombre (o, en objetos, a "Objeto " + nombre).
    pub title: Vec<String>,
    /// Índices en `creators`, `cats`, `genders` y `ageSets`.
    pub creator: Vec<u32>,
    pub creators: Vec<String>,
    pub cat: Vec<u32>,
    pub cats: Vec<&'static str>,
    pub gender: Vec<u32>,
    pub genders: Vec<&'static str>,
    pub ages: Vec<u32>,
    pub age_sets: Vec<Vec<&'static str>>,
    pub sw: Vec<u32>,
    /// Colores de los swatches como RGB (número).
    pub colors: Vec<Vec<u32>>,
    pub size: Vec<u64>,
    pub res: Vec<u32>,
    pub shared: Vec<u32>,
    /// Clave del ítem: tipo y grupo (`TTTTTTTT:GGGGGGGG`, índice en `keyTg`) e instancia.
    pub key_tg: Vec<u32>,
    pub key_tgs: Vec<String>,
    pub key_inst: Vec<String>,
    /// Miniatura: tipo y grupo (`TTTTTTTT/GGGGGGGG`, índice en `thumbTgs`, o -1 si no hay) e
    /// instancia (vacía si es la misma del ítem).
    pub thumb_tg: Vec<i32>,
    pub thumb_tgs: Vec<String>,
    pub thumb_inst: Vec<String>,
    /// Ítems con algún conflicto (índices).
    pub conflicts: Vec<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictDto {
    pub packages: Vec<usize>,
    pub keys: usize,
    pub types: BTreeMap<String, usize>,
    /// Ítems afectados (índices en `items`).
    pub items: Vec<usize>,
    /// Hasta 20 claves de ejemplo.
    pub sample: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptDto {
    pub rel: String,
    pub size: u64,
    pub depth: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDto {
    pub mods_path: String,
    pub packages: Vec<PackageDto>,
    pub items: ItemCols,
    pub conflicts: Vec<ConflictDto>,
    pub scripts: Vec<ScriptDto>,
    pub script_max_depth: usize,
    pub reindexed: usize,
    pub scan_ms: u128,
    /// true si Mods está en un disco mecánico.
    pub hdd: Option<bool>,
    /// Archivos a los que les faltan los ítems, y cuánto pesan.
    pub pending: usize,
    pub pending_bytes: u64,
}

pub fn to_dto(lib: &Library, scan_ms: u128) -> LibraryDto {
    let conflict_map = lib.conflict_map();
    let mut items = ItemCols::default();
    let (mut creators, mut cats, mut genders, mut age_sets) =
        (Dict::new(), Dict::new(), Dict::new(), Dict::new());
    let (mut key_tgs, mut thumb_tgs) = (Dict::new(), Dict::new());
    // Ítems de cada clave raíz, para enlazar conflictos con ítems.
    let mut item_of_key: HashMap<(usize, ResourceKey), usize> = HashMap::new();
    for (pi, p) in lib.packages.iter().enumerate() {
        for it in &p.index.items {
            let id = items.p.len();
            let mut conflict = false;
            // Solo hace falta saber el ítem de las claves que están en conflicto.
            for s in &it.swatches {
                if conflict_map.contains_key(&s.casp) {
                    item_of_key.insert((pi, s.casp), id);
                    conflict = true;
                }
            }
            let obj = it.kind == ItemKind::Object;
            let (ages, gender) = age_gender_labels(it.age_gender);
            let mut colors: Vec<u32> = it
                .swatches
                .iter()
                .filter_map(|s| s.colors.first())
                .map(|&c| c & 0x00FF_FFFF)
                .collect();
            colors.dedup();
            colors.truncate(12);
            items.p.push(pi as u32);
            items.obj.push(obj as u8);
            let same_title = it.title == it.name
                || (obj && it.title.strip_prefix("Objeto ") == Some(&it.name));
            items.name.push(it.name.clone());
            items.title.push(if same_title {
                String::new()
            } else {
                it.title.clone()
            });
            items.creator.push(creators.id(it.creator.clone().unwrap_or_default()));
            items.cat.push(cats.id(if obj {
                "Objetos"
            } else {
                body_type_name(it.body_type)
            }));
            items.gender.push(genders.id(if obj { "—" } else { gender }));
            items
                .ages
                .push(age_sets.id(if obj { Vec::new() } else { ages }));
            items.sw.push(it.swatches.len() as u32);
            items.colors.push(colors);
            items.size.push(it.size);
            items.res.push(it.resource_count);
            items.shared.push(it.shared_count);
            let key = it.root_key().map(|k| key_with(&k, b':')).unwrap_or_default();
            let (tg, inst) = key.split_at(key.len().saturating_sub(16));
            items
                .key_tg
                .push(key_tgs.id(tg.trim_end_matches(':').to_string()));
            items.key_inst.push(inst.to_string());
            match it.thumbnail.as_ref().map(key_str) {
                Some(t) => {
                    let (tg, ti) = t.split_at(t.len() - 16);
                    items
                        .thumb_tg
                        .push(thumb_tgs.id(tg.trim_end_matches('/').to_string()) as i32);
                    items.thumb_inst.push(if ti == inst {
                        String::new()
                    } else {
                        ti.to_string()
                    });
                }
                None => {
                    items.thumb_tg.push(-1);
                    items.thumb_inst.push(String::new());
                }
            }
            if conflict {
                items.conflicts.push(id as u32);
            }
        }
    }
    items.creators = creators.list;
    items.cats = cats.list;
    items.genders = genders.list;
    items.age_sets = age_sets.list;
    items.key_tgs = key_tgs.list;
    items.thumb_tgs = thumb_tgs.list;
    let conflicts = lib
        .conflicts
        .iter()
        .map(|c| {
            let mut types = BTreeMap::new();
            let mut its = Vec::new();
            for k in &c.keys {
                *types.entry(type_tag(k.type_id)).or_default() += 1;
                for &p in &c.packages {
                    if let Some(&i) = item_of_key.get(&(p, *k)) {
                        its.push(i);
                    }
                }
            }
            its.sort_unstable();
            its.dedup();
            ConflictDto {
                packages: c.packages.clone(),
                keys: c.keys.len(),
                types,
                items: its,
                sample: c.keys.iter().take(20).map(|k| k.to_string()).collect(),
            }
        })
        .collect();
    LibraryDto {
        mods_path: lib.root.display().to_string(),
        packages: lib
            .packages
            .iter()
            .map(|p| PackageDto {
                rel: p.rel.clone(),
                size: p.index.size,
                modified: p.index.modified,
                resources: p.index.resource_count,
                items: p.index.items.len() as u32,
                loose: p.index.loose.values().sum(),
                unreadable: p.index.unreadable,
                error: p.index.error.clone(),
                partial: p.index.partial,
            })
            .collect(),
        items,
        conflicts,
        scripts: lib
            .scripts
            .iter()
            .map(|s| ScriptDto {
                rel: s.rel.clone(),
                size: s.size,
                depth: s.depth,
            })
            .collect(),
        script_max_depth: s4core::SCRIPT_MAX_DEPTH,
        reindexed: lib.reindexed,
        scan_ms,
        hdd: win32::seek_penalty(&lib.root),
        pending: lib.packages.iter().filter(|p| p.index.partial).count(),
        pending_bytes: lib
            .packages
            .iter()
            .filter(|p| p.index.partial)
            .map(|p| p.index.size)
            .sum(),
    }
}

#[cfg(test)]
mod key_text {
    #[test]
    fn fast_key_text_matches_display() {
        let k = dbpf::ResourceKey::new(0x0354_796A, 0x8000_0000, 0x0012_ABCD_EF34_5678);
        assert_eq!(super::key_with(&k, b':'), k.to_string());
        assert_eq!(super::key_str(&k), "0354796A/80000000/0012ABCDEF345678");
    }
}
