//! Índice de un `.package`: qué ítems tiene y qué recursos usa cada uno.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use dbpf::{parse_casp, CasPart, IndexEntry, Package, ResourceKey, CASP_TYPE, CAS_THUMB_TYPE};
use serde::{Deserialize, Serialize};

use crate::names::{display_name, guess_creator};

pub const GEOM_TYPE: u32 = 0x015A_1849;
pub const OBJD_TYPE: u32 = 0xC0DB_5AE7;
pub const COBJ_TYPE: u32 = 0x319E_4F1D;
pub const OBJ_THUMB_TYPE: u32 = 0x3C2A_8647;

/// Tipos que no cuentan para conflictos: imágenes y mallas repetidas no cambian qué
/// versión de un ítem usa el juego.
const IGNORED_FOR_CONFLICTS: &[u32] = &[
    CAS_THUMB_TYPE,
    OBJ_THUMB_TYPE,
    0x00B2_D882, // _IMG
    0x3453_CF95, // RLE2
    0x2BC0_4EDF, // LRLE
    0x0166_038C, // NMAP: S4S escribe uno por archivo, siempre con la misma clave
    0x6BF1_5BBE, // S4SB: registro de correcciones de Sims 4 Studio
    0xBA85_6C78, // RLES
    0x2F7D_0004, // PNG
    GEOM_TYPE,
    0x0166_1233, // MODL
    0x01D1_0F34, // MLOD
    0x8EAF_13DE, // _RIG
    0xAC16_FBEC, // RMAP
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Cas,
    Object,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Swatch {
    pub casp: ResourceKey,
    /// Colores ARGB del swatch.
    pub colors: Vec<u32>,
    pub thumbnail: Option<ResourceKey>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub kind: ItemKind,
    /// Nombre interno del primer swatch.
    pub name: String,
    /// Nombre para mostrar.
    pub title: String,
    pub creator: Option<String>,
    pub body_type: i32,
    pub age_gender: u32,
    pub swatches: Vec<Swatch>,
    pub thumbnail: Option<ResourceKey>,
    /// Recursos que usa este ítem (incluye los compartidos).
    pub resource_count: u32,
    /// Recursos que comparte con otro ítem del mismo archivo.
    pub shared_count: u32,
    /// Bytes en disco de sus recursos.
    pub size: u64,
}

impl Item {
    /// Clave del recurso que define al ítem (el CASP u OBJD principal).
    pub fn root_key(&self) -> Option<ResourceKey> {
        self.swatches.first().map(|s| s.casp)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackageIndex {
    pub size: u64,
    pub modified: u64,
    pub resource_count: u32,
    pub items: Vec<Item>,
    /// Recursos que no pertenecen a ningún ítem (tuning, textos, scripts de datos…), por tipo.
    pub loose: BTreeMap<u32, u32>,
    /// Claves que cuentan para detectar conflictos entre archivos.
    pub keys: Vec<ResourceKey>,
    /// CASP que no se pudieron leer.
    pub unreadable: u32,
    pub error: Option<String>,
    /// Solo se leyó el índice del archivo (claves y tipos), todavía no sus ítems.
    pub partial: bool,
}

#[derive(Hash, PartialEq, Eq)]
enum GroupKey {
    Mesh(Vec<ResourceKey>),
    Name(String, i32),
}

struct Builder {
    item: Item,
    resources: Vec<ResourceKey>,
}

/// Lee un `.package` y arma su índice. Nunca falla: los errores quedan en `error`.
pub fn index_package(path: &Path, size: u64, modified: u64) -> PackageIndex {
    let mut out = PackageIndex { size, modified, ..Default::default() };
    if let Err(e) = fill(path, &mut out) {
        out.error = Some(e.to_string());
    }
    out
}

struct Thumbnails {
    cas_best: HashMap<u64, ResourceKey>,
    cas_all: HashMap<u64, Vec<ResourceKey>>,
    obj: HashMap<u64, Vec<ResourceKey>>,
}

fn fill(path: &Path, out: &mut PackageIndex) -> dbpf::Result<Vec<Vec<ResourceKey>>> {
    let mut pkg = Package::open(path)?;
    let entries: Vec<IndexEntry> = pkg.entries().to_vec();
    out.resource_count = entries.len() as u32;
    let sizes: HashMap<ResourceKey, u32> = entries.iter().map(|e| (e.key, e.disk_size)).collect();
    let thumbs = collect_thumbnails(&entries, &sizes);
    let mut builders = index_casps(&mut pkg, &entries, &sizes, &thumbs, out);
    index_objects(&entries, &sizes, &thumbs.obj, &mut builders);
    let (lists, refcount) = finalize_builders(builders, &sizes, out);
    collect_loose_and_keys(&entries, &refcount, out);
    Ok(lists)
}

fn collect_thumbnails(entries: &[IndexEntry], sizes: &HashMap<ResourceKey, u32>) -> Thumbnails {
    // Miniaturas por instancia: la de CAS comparte instancia con su CASP.
    let mut cas_best: HashMap<u64, ResourceKey> = HashMap::new();
    let mut cas_all: HashMap<u64, Vec<ResourceKey>> = HashMap::new();
    let mut obj: HashMap<u64, Vec<ResourceKey>> = HashMap::new();
    for e in entries {
        match e.key.type_id {
            CAS_THUMB_TYPE => {
                cas_all.entry(e.key.instance).or_default().push(e.key);
                // Se prefiere la de mayor tamaño entre los grupos (0x2, 0x102…).
                let slot = cas_best.entry(e.key.instance).or_insert(e.key);
                if sizes[slot] < e.disk_size {
                    *slot = e.key;
                }
            }
            OBJ_THUMB_TYPE => obj.entry(e.key.instance).or_default().push(e.key),
            _ => {}
        }
    }
    Thumbnails { cas_best, cas_all, obj }
}

fn index_casps(
    pkg: &mut Package,
    entries: &[IndexEntry],
    sizes: &HashMap<ResourceKey, u32>,
    thumbs: &Thumbnails,
    out: &mut PackageIndex,
) -> Vec<Builder> {
    let mut groups: HashMap<GroupKey, usize> = HashMap::new();
    let mut builders: Vec<Builder> = Vec::new();

    // En orden de posición en el archivo: en un disco mecánico es lectura casi secuencial.
    let mut casps: Vec<&IndexEntry> = entries.iter().filter(|e| e.key.type_id == CASP_TYPE).collect();
    casps.sort_by_key(|e| e.offset);
    for e in casps {
        let part: CasPart = match pkg.read(e).ok().and_then(|d| parse_casp(&d).ok()) {
            Some(p) => p,
            None => {
                out.unreadable += 1;
                continue;
            }
        };
        let thumb = thumbs.cas_best.get(&e.key.instance).copied();
        let mut meshes: Vec<ResourceKey> =
            part.tgi_list.iter().filter(|k| k.type_id == GEOM_TYPE && sizes.contains_key(k)).copied().collect();
        meshes.sort();
        meshes.dedup();
        let gk = if meshes.is_empty() {
            GroupKey::Name(display_name(&part.name).to_ascii_lowercase(), part.body_type)
        } else {
            GroupKey::Mesh(meshes)
        };
        let swatch = Swatch { casp: e.key, colors: part.swatch_colors.clone(), thumbnail: thumb };
        let mut res: Vec<ResourceKey> = vec![e.key];
        res.extend(part.tgi_list.iter().filter(|k| sizes.contains_key(k)));
        res.extend(thumb);
        // Todas las miniaturas de la instancia (todos los grupos), no solo la elegida.
        res.extend(thumbs.cas_all.get(&e.key.instance).into_iter().flatten());

        match groups.get(&gk) {
            Some(&i) => {
                let b = &mut builders[i];
                if b.item.thumbnail.is_none() {
                    b.item.thumbnail = thumb;
                }
                b.item.age_gender |= part.age_gender;
                b.item.swatches.push(swatch);
                b.resources.extend(res);
            }
            None => {
                groups.insert(gk, builders.len());
                builders.push(Builder {
                    item: Item {
                        kind: ItemKind::Cas,
                        title: display_name(&part.name),
                        creator: guess_creator(&part.name),
                        name: part.name,
                        body_type: part.body_type,
                        age_gender: part.age_gender,
                        swatches: vec![swatch],
                        thumbnail: thumb,
                        resource_count: 0,
                        shared_count: 0,
                        size: 0,
                    },
                    resources: res,
                });
            }
        }
    }
    builders
}

fn index_objects(
    entries: &[IndexEntry],
    sizes: &HashMap<ResourceKey, u32>,
    obj_thumbs: &HashMap<u64, Vec<ResourceKey>>,
    builders: &mut Vec<Builder>,
) {
    // Objetos: OBJD con su COBJ y miniaturas de la misma instancia.
    let cobjs: HashMap<u64, ResourceKey> =
        entries.iter().filter(|c| c.key.type_id == COBJ_TYPE).map(|c| (c.key.instance, c.key)).collect();
    for e in entries.iter().filter(|e| e.key.type_id == OBJD_TYPE) {
        let mut res = vec![e.key];
        res.extend(cobjs.get(&e.key.instance));
        let thumbs = obj_thumbs.get(&e.key.instance).cloned().unwrap_or_default();
        let thumb = thumbs.iter().copied().max_by_key(|k| sizes[k]);
        res.extend(thumbs);
        builders.push(Builder {
            item: Item {
                kind: ItemKind::Object,
                name: format!("{:016X}", e.key.instance),
                title: format!("Objeto {:016X}", e.key.instance),
                creator: None,
                body_type: 0,
                age_gender: 0,
                swatches: vec![Swatch { casp: e.key, colors: Vec::new(), thumbnail: thumb }],
                thumbnail: thumb,
                resource_count: 0,
                shared_count: 0,
                size: 0,
            },
            resources: res,
        });
    }
}

fn finalize_builders(
    mut builders: Vec<Builder>,
    sizes: &HashMap<ResourceKey, u32>,
    out: &mut PackageIndex,
) -> (Vec<Vec<ResourceKey>>, HashMap<ResourceKey, u32>) {
    // Cuántos ítems usan cada recurso.
    let mut refcount: HashMap<ResourceKey, u32> = HashMap::new();
    for b in &mut builders {
        b.resources.sort();
        b.resources.dedup();
        for k in &b.resources {
            *refcount.entry(*k).or_default() += 1;
        }
    }
    for b in &mut builders {
        b.item.resource_count = b.resources.len() as u32;
        b.item.shared_count = b.resources.iter().filter(|k| refcount[k] > 1).count() as u32;
        b.item.size = b.resources.iter().map(|k| sizes[k] as u64).sum();
    }
    let mut lists = Vec::with_capacity(builders.len());
    out.items = builders
        .into_iter()
        .map(|b| {
            lists.push(b.resources);
            b.item
        })
        .collect();
    (lists, refcount)
}

fn collect_loose_and_keys(entries: &[IndexEntry], refcount: &HashMap<ResourceKey, u32>, out: &mut PackageIndex) {
    for e in entries {
        if !refcount.contains_key(&e.key) {
            *out.loose.entry(e.key.type_id).or_default() += 1;
        }
        if !IGNORED_FOR_CONFLICTS.contains(&e.key.type_id) {
            out.keys.push(e.key);
        }
    }
    out.keys.sort();
    out.keys.dedup();
}

/// Lectura rápida: solo la cabecera y el índice del archivo (dos lecturas). Alcanza para
/// listar el archivo, contar sus recursos y detectar conflictos; los ítems quedan para después
/// (`partial` = true). Las claves de conflicto son las mismas que da [`index_package`].
pub fn index_quick(path: &Path, size: u64, modified: u64) -> PackageIndex {
    let mut out = PackageIndex { size, modified, partial: true, ..Default::default() };
    match Package::open(path) {
        Ok(pkg) => {
            let entries = pkg.entries();
            out.resource_count = entries.len() as u32;
            for e in entries {
                *out.loose.entry(e.key.type_id).or_default() += 1;
                if !IGNORED_FOR_CONFLICTS.contains(&e.key.type_id) {
                    out.keys.push(e.key);
                }
            }
            out.keys.sort();
            out.keys.dedup();
        }
        Err(e) => {
            // Si ni el índice se puede leer, no hay nada más que leer después.
            out.error = Some(e.to_string());
            out.partial = false;
        }
    }
    out
}

/// Índice más la lista completa de recursos de cada ítem (en el mismo orden que items).
/// Se usa antes de modificar un archivo; el índice en caché no guarda estas listas.
pub fn index_with_resources(path: &Path) -> dbpf::Result<(PackageIndex, Vec<Vec<ResourceKey>>)> {
    let meta = std::fs::metadata(path)?;
    let mut out = PackageIndex { size: meta.len(), ..Default::default() };
    let lists = fill(path, &mut out)?;
    Ok((out, lists))
}
