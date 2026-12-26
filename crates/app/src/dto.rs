//! DTOs principales de la biblioteca y conversión en memoria desde `s4core::Library`.

use std::collections::{BTreeMap, HashMap};

use dbpf::{age_gender_labels, body_type_name, type_info, ResourceKey};
use s4core::{Conflict, Item, ItemKind, Library, PackageFile};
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

/// Arma las columnas ítem por ítem.
struct ItemsBuilder<'a> {
    cols: ItemCols,
    creators: Dict<String>,
    cats: Dict<&'static str>,
    genders: Dict<&'static str>,
    age_sets: Dict<Vec<&'static str>>,
    key_tgs: Dict<String>,
    thumb_tgs: Dict<String>,
    in_conflict: HashMap<ResourceKey, &'a [usize]>,
    /// Ítems de cada clave raíz en conflicto, para enlazarlos.
    item_of_key: HashMap<(usize, ResourceKey), usize>,
}

impl<'a> ItemsBuilder<'a> {
    fn new(lib: &'a Library) -> Self {
        ItemsBuilder {
            cols: ItemCols::default(),
            creators: Dict::new(),
            cats: Dict::new(),
            genders: Dict::new(),
            age_sets: Dict::new(),
            key_tgs: Dict::new(),
            thumb_tgs: Dict::new(),
            in_conflict: lib.conflict_map(),
            item_of_key: HashMap::new(),
        }
    }

    fn push(&mut self, package: usize, it: &Item) {
        let obj = it.kind == ItemKind::Object;
        let (ages, gender) = age_gender_labels(it.age_gender);
        self.push_conflicts(package, it);
        self.push_titles(it, obj);
        self.push_keys(it);
        let cols = &mut self.cols;
        cols.p.push(package as u32);
        cols.obj.push(obj as u8);
        cols.creator
            .push(self.creators.id(it.creator.clone().unwrap_or_default()));
        cols.cat.push(self.cats.id(if obj {
            "Objetos"
        } else {
            body_type_name(it.body_type)
        }));
        cols.gender
            .push(self.genders.id(if obj { "—" } else { gender }));
        cols.ages
            .push(self.age_sets.id(if obj { Vec::new() } else { ages }));
        cols.sw.push(it.swatches.len() as u32);
        cols.colors.push(sample_colors(it));
        cols.size.push(it.size);
        cols.res.push(it.resource_count);
        cols.shared.push(it.shared_count);
    }

    /// Solo hace falta saber el ítem de las claves que están en conflicto.
    fn push_conflicts(&mut self, package: usize, it: &Item) {
        let id = self.cols.p.len();
        let mut conflict = false;
        for s in &it.swatches {
            if self.in_conflict.contains_key(&s.casp) {
                self.item_of_key.insert((package, s.casp), id);
                conflict = true;
            }
        }
        if conflict {
            self.cols.conflicts.push(id as u32);
        }
    }

    /// El título va vacío si se puede deducir del nombre.
    fn push_titles(&mut self, it: &Item, obj: bool) {
        let same =
            it.title == it.name || (obj && it.title.strip_prefix("Objeto ") == Some(&it.name));
        self.cols.name.push(it.name.clone());
        self.cols.title.push(if same {
            String::new()
        } else {
            it.title.clone()
        });
    }

    /// Las claves van partidas: tipo y grupo se repiten mucho, y la instancia de la miniatura suele ser la del ítem.
    fn push_keys(&mut self, it: &Item) {
        let key = it
            .root_key()
            .map(|k| key_with(&k, b':'))
            .unwrap_or_default();
        let (group, inst) = key.split_at(key.len().saturating_sub(INSTANCE_DIGITS));
        self.cols
            .key_tg
            .push(self.key_tgs.id(group.trim_end_matches(':').to_string()));
        self.cols.key_inst.push(inst.to_string());

        let thumb = it.thumbnail.as_ref().map(key_str);
        let (group, thumb_inst) = match &thumb {
            Some(t) => {
                let (group, thumb_inst) = t.split_at(t.len() - INSTANCE_DIGITS);
                let group = self.thumb_tgs.id(group.trim_end_matches('/').to_string());
                (group as i32, if thumb_inst == inst { "" } else { thumb_inst })
            }
            None => (-1, ""),
        };
        self.cols.thumb_tg.push(group);
        self.cols.thumb_inst.push(thumb_inst.to_string());
    }

    fn conflict(&self, c: &Conflict) -> ConflictDto {
        let mut types = BTreeMap::new();
        let mut items = Vec::new();
        for k in &c.keys {
            *types.entry(type_tag(k.type_id)).or_default() += 1;
            items.extend(
                c.packages
                    .iter()
                    .filter_map(|&p| self.item_of_key.get(&(p, *k))),
            );
        }
        items.sort_unstable();
        items.dedup();
        ConflictDto {
            packages: c.packages.clone(),
            keys: c.keys.len(),
            types,
            items,
            sample: c.keys.iter().take(20).map(|k| k.to_string()).collect(),
        }
    }

    fn finish(self) -> ItemCols {
        ItemCols {
            creators: self.creators.list,
            cats: self.cats.list,
            genders: self.genders.list,
            age_sets: self.age_sets.list,
            key_tgs: self.key_tgs.list,
            thumb_tgs: self.thumb_tgs.list,
            ..self.cols
        }
    }
}

/// Dígitos de la instancia al final de una clave escrita.
const INSTANCE_DIGITS: usize = 16;

/// El primer color de cada variante, hasta doce.
fn sample_colors(it: &Item) -> Vec<u32> {
    let mut colors: Vec<u32> = it
        .swatches
        .iter()
        .filter_map(|s| s.colors.first())
        .map(|&c| c & 0x00FF_FFFF)
        .collect();
    colors.dedup();
    colors.truncate(12);
    colors
}

fn package_dto(p: &PackageFile) -> PackageDto {
    PackageDto {
        rel: p.rel.clone(),
        size: p.index.size,
        modified: p.index.modified,
        resources: p.index.resource_count,
        items: p.index.items.len() as u32,
        loose: p.index.loose.values().sum(),
        unreadable: p.index.unreadable,
        error: p.index.error.clone(),
        partial: p.index.partial,
    }
}

pub fn to_dto(lib: &Library, scan_ms: u128) -> LibraryDto {
    let mut items = ItemsBuilder::new(lib);
    for (package, p) in lib.packages.iter().enumerate() {
        for it in &p.index.items {
            items.push(package, it);
        }
    }
    let conflicts = lib.conflicts.iter().map(|c| items.conflict(c)).collect();
    let partial = || lib.packages.iter().filter(|p| p.index.partial);
    LibraryDto {
        mods_path: lib.root.display().to_string(),
        packages: lib.packages.iter().map(package_dto).collect(),
        items: items.finish(),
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
        pending: partial().count(),
        pending_bytes: partial().map(|p| p.index.size).sum(),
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
