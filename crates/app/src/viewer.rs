//! Datos para el visor 3D: `http://cas3d.localhost/<qué>/<archivo>/<tipo>/<grupo>/<instancia>`.
//!
//! - `swatches`: JSON con los CASP de cada swatch del ítem (la clave es la del ítem).
//! - `mesh`: mallas del nivel de detalle más alto del CASP, en binario:
//!   `SVM1`, cantidad de mallas y, por malla, vértices, índices, posiciones, normales, UV e índices.
//! - `tex`: la textura principal del CASP como PNG (achicada a 1024 de ancho como mucho).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::SystemTime;

use dbpf::{IndexEntry, Package, ResourceKey};
use s4core::Item;
use tauri::http::{Request, Response};

fn reply_with_origin(status: u16, mime: &str, body: Vec<u8>, origin: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Access-Control-Allow-Origin", origin)
        .header("Cache-Control", "no-store")
        .body(body)
        .unwrap()
}

struct Opened {
    path: PathBuf,
    modified: Option<SystemTime>,
    pkg: Package,
    map: HashMap<ResourceKey, IndexEntry>,
}

impl Opened {
    fn open(path: &PathBuf) -> Option<Self> {
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let pkg = Package::open(path).ok()?;
        let map = pkg.entries().iter().map(|e| (e.key, e.clone())).collect();
        Some(Opened { path: path.clone(), modified, pkg, map })
    }
    fn read(&mut self, k: &ResourceKey) -> Option<Vec<u8>> {
        let e = self.map.get(k)?.clone();
        self.pkg.read(&e).ok()
    }
    /// Por tipo e instancia, con cualquier grupo (los creadores suelen dejar el grupo de las
    /// texturas en 0x80000000 aunque el material las nombre con 0).
    fn read_any_group(&mut self, k: &ResourceKey) -> Option<Vec<u8>> {
        if let Some(d) = self.read(k) {
            return Some(d);
        }
        let e = self.map.values().find(|e| e.key.type_id == k.type_id && e.key.instance == k.instance)?.clone();
        self.pkg.read(&e).ok()
    }
    fn casp(&mut self, k: &ResourceKey) -> Result<dbpf::CasPart, &'static str> {
        let d = self.read(k).ok_or("No se encontró la parte de CAS en el archivo.")?;
        dbpf::parse_casp(&d).map_err(|_| "No se pudo leer la parte de CAS.")
    }
}

fn encode(meshes: &[dbpf::Mesh]) -> Vec<u8> {
    let mut out = b"SVM1".to_vec();
    out.extend((meshes.len() as u32).to_le_bytes());
    for m in meshes {
        out.extend((m.positions.len() as u32).to_le_bytes());
        out.extend((m.indices.len() as u32).to_le_bytes());
        for v in m.positions.iter().flatten().chain(m.normals.iter().flatten()) {
            out.extend(v.to_le_bytes());
        }
        for v in m.uvs.iter().flatten() {
            out.extend(v.to_le_bytes());
        }
        for v in &m.indices {
            out.extend(v.to_le_bytes());
        }
    }
    out
}

/// La clave del modelo de un objeto. El OBJD es una tabla de propiedades (versión u16, posición
/// de la tabla u32; cantidad u16 y, por propiedad, id y posición); las que son listas de claves
/// guardan la cantidad de u32 y, por clave, la instancia en dos mitades, el tipo y el grupo. Se
/// busca la primera clave de tipo MODL en cualquiera de ellas (el id de la propiedad varía).
fn objd_model(d: &[u8]) -> Option<ResourceKey> {
    let u = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let table = u(2)? as usize;
    let count = u16::from_le_bytes(d.get(table..table + 2)?.try_into().ok()?) as usize;
    (0..count.min(256)).find_map(|i| {
        let at = u(table + 2 + i * 8 + 4)? as usize;
        let words = u(at)? as usize;
        if words == 0 || !words.is_multiple_of(4) || words > 64 {
            return None;
        }
        (0..words / 4).find_map(|k| {
            let o = at + 4 + k * 16;
            (u(o + 8)? == dbpf::MODL_TYPE).then_some(())?;
            Some(ResourceKey::new(dbpf::MODL_TYPE, u(o + 12)?, ((u(o)? as u64) << 32) | u(o + 4)? as u64))
        })
    })
}

/// La variante de material del objeto (propiedad 0xECD5A95F, texto con su largo u32 delante),
/// como hash: así elige su color en el conjunto de materiales del modelo.
fn objd_variant(d: &[u8]) -> Option<u32> {
    let u = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let table = u(2)? as usize;
    let count = u16::from_le_bytes(d.get(table..table + 2)?.try_into().ok()?) as usize;
    let at = (0..count.min(256)).find_map(|i| (u(table + 2 + i * 8)? == 0xECD5_A95F).then(|| u(table + 6 + i * 8)).flatten())? as usize;
    let len = u(at)? as usize;
    let text = std::str::from_utf8(d.get(at + 4..at + 4 + len)?).ok()?;
    (!text.is_empty()).then(|| dbpf::fnv32(text))
}

/// Un recurso que el archivo no trae: primero en otro archivo de Mods (gana el CC y los
/// reemplazos), después en el juego.
pub type Other<'a> = &'a dyn Fn(&ResourceKey) -> Option<Vec<u8>>;

fn elsewhere(other: Other, k: &ResourceKey) -> Option<Vec<u8>> {
    other(k).or_else(|| crate::game::game_asset(k))
}

/// Una textura como PNG: del archivo (con cualquier grupo si `any_group`), de otro archivo de
/// Mods o del juego. Si es una lista de texturas (`CBTR`), se usa la primera que se encuentre
/// (la de mayor calidad).
fn texture_png(o: &mut Opened, other: Other, k: ResourceKey, any_group: bool) -> Result<Vec<u8>, String> {
    let mut find = |k: ResourceKey| {
        let types = crate::sim::texture_types(k);
        types
            .iter()
            .find_map(|k| if any_group { o.read_any_group(k) } else { o.read(k) }.map(|d| (*k, d)))
            .or_else(|| types.iter().find_map(|k| elsewhere(other, k).map(|d| (*k, d))))
    };
    let (mut k, mut d) = find(k).ok_or("No se encontró la textura ni en Mods ni en el juego.")?;
    if let Some(list) = dbpf::texture_refs(&d) {
        (k, d) = list.into_iter().find_map(&mut find).ok_or("No se encontró la textura ni en Mods ni en el juego.")?;
    }
    let img = dbpf::decode_texture(k.type_id, &d).map_err(|e| format!("No se pudo leer la textura: {e}"))?;
    Ok(dbpf::encode_png(&dbpf::downscale(img, 1024)))
}

/// El modelo de un objeto (el nivel de detalle más alto), del archivo, de otro archivo de Mods o
/// del juego: llama a `f` con el contenedor, la parte con las mallas y la variante de material.
fn with_object_model<T>(o: &mut Opened, objd: &ResourceKey, other: Other, f: impl FnOnce(&dbpf::Rcol, usize, Option<u32>) -> T) -> Result<T, String> {
    let d = o.read(objd).ok_or("No se encontró el objeto en el archivo.")?;
    let only_model = || {
        let mut m = o.map.keys().filter(|k| k.type_id == dbpf::MODL_TYPE);
        let first = m.next().copied();
        first.filter(|_| m.next().is_none())
    };
    let key = objd_model(&d).or_else(only_model).ok_or("Este objeto no tiene modelo 3D: es un objeto invisible que usa un mod de juego (para acciones, carreras o ajustes).")?;
    let variant = objd_variant(&d);
    let data = o.read_any_group(&key).or_else(|| elsewhere(other, &key)).ok_or("No se encontró el modelo ni en Mods ni en el juego.")?;
    let rcol = dbpf::parse_rcol(&data).ok_or("No se pudo leer el modelo.")?;
    match rcol.best_lod().ok_or("El modelo no tiene niveles de detalle.")? {
        dbpf::Ref::Chunk(i) => Ok(f(&rcol, i, variant)),
        dbpf::Ref::External(k) => {
            let lod = o.read_any_group(&k).or_else(|| elsewhere(other, &k)).ok_or("No se encontró el detalle del modelo ni en Mods ni en el juego.")?;
            let r = dbpf::parse_rcol(&lod).ok_or("No se pudo leer el detalle del modelo.")?;
            let i = r.own_mlod().ok_or("El modelo tiene un formato que todavía no se puede leer.")?;
            Ok(f(&r, i, variant))
        }
    }
}

/// Nombre en pantalla de un estado de material (hash FNV-32 de su nombre en inglés). Los que no
/// se conocen se muestran numerados.
fn state_name(s: u32) -> Option<&'static str> {
    const NAMES: &[(&str, &str)] = &[
        ("normal", "Normal"),
        ("burnt", "Quemado"),
        ("dirty", "Sucio"),
        ("broken", "Roto"),
        ("wet", "Mojado"),
        ("dry", "Seco"),
        ("on", "Encendido"),
        ("off", "Apagado"),
        ("lit", "Encendido"),
        ("unlit", "Apagado"),
        ("cooked", "Cocido"),
        ("raw", "Crudo"),
        ("plain", "Simple"),
        ("glass", "Vidrio"),
    ];
    if s == 0 {
        return Some("Normal");
    }
    NAMES.iter().find(|(n, _)| dbpf::fnv32(n) == s).map(|(_, es)| *es)
}

/// Mallas del modelo de un objeto en un estado de sus materiales (0 el normal).
fn object_model(o: &mut Opened, objd: &ResourceKey, other: Other, state: u32) -> Result<Vec<dbpf::ObjectMesh>, String> {
    let meshes = with_object_model(o, objd, other, |r, i, v| dbpf::object_meshes(r, i, v, state))?;
    if meshes.is_empty() {
        return Err("El modelo tiene un formato que todavía no se puede leer.".into());
    }
    Ok(meshes)
}

/// La textura de cada malla del modelo. El visor pide las mallas y después cada textura por separado:
/// se recuerda la del último objeto para no volver a decodificarlo entero por cada una.
fn object_textures(o: &mut Opened, route: &ItemRoute, other: Other) -> Result<Vec<Option<ResourceKey>>, String> {
    let shown = ShownObject::of(o, route);
    if let Some((last, textures)) = &*LAST_OBJECT.lock().unwrap_or_else(|e| e.into_inner()) {
        if *last == shown {
            return Ok(textures.clone());
        }
    }
    let textures: Vec<_> = object_model(o, &route.key, other, route.state)?.iter().map(|m| m.diffuse).collect();
    remember_textures(shown, textures.clone());
    Ok(textures)
}

#[derive(PartialEq)]
struct ShownObject {
    path: PathBuf,
    modified: Option<SystemTime>,
    key: ResourceKey,
    state: u32,
}

impl ShownObject {
    fn of(o: &Opened, route: &ItemRoute) -> Self {
        ShownObject { path: o.path.clone(), modified: o.modified, key: route.key, state: route.state }
    }
}

static LAST_OBJECT: Mutex<Option<(ShownObject, Vec<Option<ResourceKey>>)>> = Mutex::new(None);

fn remember_textures(shown: ShownObject, textures: Vec<Option<ResourceKey>>) {
    *LAST_OBJECT.lock().unwrap_or_else(|e| e.into_inner()) = Some((shown, textures));
}

fn fail_with_origin(msg: &str, origin: &str) -> Response<Vec<u8>> {
    reply_with_origin(404, "text/plain; charset=utf-8", msg.as_bytes().to_vec(), origin)
}

struct PoseConfig {
    rig: Option<std::sync::Arc<dbpf::Rig>>,
    shape: Option<std::sync::Arc<crate::pose::Shape>>,
    kind: crate::pose::Pose,
}

impl PoseConfig {
    fn encode(&self, mut m: Vec<dbpf::Mesh>) -> Vec<u8> {
        if let Some(r) = &self.rig {
            let none = crate::pose::Shape::default();
            crate::pose::shape_and_pose(&mut m, r, self.shape.as_deref().unwrap_or(&none), Some(self.kind));
        }
        encode(&m)
    }
}

fn parse_pose_prefix(parts: &mut Vec<&str>) -> Result<PoseConfig, &'static str> {
    // `/pose/<au|cu|pu>/<forma>/...`: mallas de un Sim con su forma de cara y cuerpo
    // (la que guardó `sim_outfit`, o `-`) y los brazos bajos.
    // `<rig>` puede llevar la pose: `au~jarra`, `au~saludo` (sin nada, brazos relajados).
    let (want_pose, shape, kind) = match parts[..] {
        ["pose", rig, shape, ..] => {
            parts.drain(..3);
            let (rig, kind) = rig.split_once('~').unwrap_or((rig, "relax"));
            let kind = crate::pose::Pose::from_name(kind).ok_or("Pose desconocida.")?;
            (Some(rig), crate::pose::shape(shape), kind)
        }
        _ => (None, None, crate::pose::Pose::Relax),
    };
    let rig = want_pose.and_then(crate::pose::rig);
    if want_pose.is_some() && rig.is_none() {
        return Err("No se encontró el esqueleto del juego.");
    }
    Ok(PoseConfig { rig, shape, kind })
}

struct ItemRoute<'a> {
    what: &'a str,
    p: usize,
    key: ResourceKey,
    state: u32,
}

fn parse_item_route<'a>(parts: &[&'a str]) -> Option<ItemRoute<'a>> {
    // Los objetos aceptan al final el estado de los materiales (hexadecimal; 0 el normal).
    let (what, p, t, g, i, state) = match parts {
        [w, p, t, g, i] => (*w, *p, *t, *g, *i, "0"),
        [w, p, t, g, i, s] => (*w, *p, *t, *g, *i, *s),
        _ => return None,
    };
    let state = u32::from_str_radix(state, 16).ok()?;
    let p = p.parse::<usize>().ok()?;
    let t = u32::from_str_radix(t, 16).ok()?;
    let g = u32::from_str_radix(g, 16).ok()?;
    let i = u64::from_str_radix(i, 16).ok()?;
    Some(ItemRoute { what, p, key: ResourceKey::new(t, g, i), state })
}

fn handle_game_route(parts: &[&str], pose: &PoseConfig, origin: &str) -> Option<Response<Vec<u8>>> {
    // Cuerpo base del juego: /base/<yf|ym|cu>/<head|top|bottom|shoes>
    if let ["base", set, slot] = parts {
        return Some(match crate::game::base_part(set, slot) {
            Ok(m) => reply_with_origin(200, "application/octet-stream", pose.encode(m), origin),
            Err(e) => fail_with_origin(&e, origin),
        });
    }
    // Partes del juego por instancia: /gmesh/<instancia> y /gtex/<instancia>.
    if let [what @ ("gmesh" | "gtex"), inst] = parts {
        let Ok(inst) = u64::from_str_radix(inst, 16) else {
            return Some(fail_with_origin("Pedido inválido.", origin));
        };
        return Some(if *what == "gmesh" {
            match crate::game::game_meshes(inst) {
                Ok(m) => reply_with_origin(200, "application/octet-stream", pose.encode(m), origin),
                Err(e) => fail_with_origin(&e, origin),
            }
        } else {
            match crate::game::game_texture(inst) {
                Ok(img) => reply_with_origin(200, "image/png", dbpf::encode_png(&dbpf::downscale(img, 1024)), origin),
                Err(e) => fail_with_origin(&e, origin),
            }
        });
    }
    None
}

fn handle_swatches(items: &[Item], key: ResourceKey, origin: &str) -> Response<Vec<u8>> {
    let Some(item) = items.iter().find(|it| it.root_key() == Some(key)) else {
        return fail_with_origin("No se encontró el ítem.", origin);
    };
    let sw: Vec<serde_json::Value> = item
        .swatches
        .iter()
        .map(|s| {
            serde_json::json!({
                "key": format!("{:08X}/{:08X}/{:016X}", s.casp.type_id, s.casp.group, s.casp.instance),
                "color": s.colors.first().map(|c| format!("#{:06X}", c & 0xFF_FFFF)),
            })
        })
        .collect();
    let body = serde_json::json!({ "swatches": sw, "ageGender": item.age_gender, "bodyType": item.body_type });
    reply_with_origin(200, "application/json", serde_json::to_vec(&body).unwrap(), origin)
}

fn handle_object_route(
    o: &mut Opened,
    route: &ItemRoute,
    other: Other,
    pose: &PoseConfig,
    origin: &str,
) -> Option<Response<Vec<u8>>> {
    // Objetos: `osw` (los OBJD del archivo que usan el mismo modelo: los colores del objeto).
    if route.what == "osw" {
        let Some(d) = o.read(&route.key) else {
            return Some(fail_with_origin("No se encontró el objeto en el archivo.", origin));
        };
        let Some(model) = objd_model(&d) else {
            return Some(reply_with_origin(200, "application/json", b"[]".to_vec(), origin));
        };
        let objds: Vec<ResourceKey> = o.map.keys().filter(|k| k.type_id == route.key.type_id).copied().collect();
        let mut same: Vec<String> = objds
            .into_iter()
            .filter(|k| o.read(k).and_then(|d| objd_model(&d)) == Some(model))
            .map(|k| format!("{:08X}:{:08X}:{:016X}", k.type_id, k.group, k.instance))
            .collect();
        same.sort();
        return Some(reply_with_origin(200, "application/json", serde_json::to_vec(&same).unwrap(), origin));
    }
    // Objetos: `ost` (los estados que cambian alguna textura, con su nombre en pantalla).
    if route.what == "ost" {
        return Some(match with_object_model(o, &route.key, other, dbpf::object_states) {
            Ok(states) => {
                let mut unknown = 0;
                let list: Vec<serde_json::Value> = states
                    .iter()
                    .map(|&s| {
                        let name = state_name(s).map(String::from).unwrap_or_else(|| {
                            unknown += 1;
                            format!("Estado {}", unknown + 1)
                        });
                        serde_json::json!({ "state": format!("{s:08X}"), "name": name })
                    })
                    .collect();
                reply_with_origin(200, "application/json", serde_json::to_vec(&list).unwrap(), origin)
            }
            Err(e) => fail_with_origin(&e, origin),
        });
    }
    // Objetos: `obj` (mallas del modelo) y `otex<n>` (textura de la malla n), con la clave del OBJD.
    if route.what == "obj" {
        return Some(match object_model(o, &route.key, other, route.state) {
            Ok(meshes) => {
                remember_textures(ShownObject::of(o, route), meshes.iter().map(|m| m.diffuse).collect());
                let meshes = pose.encode(meshes.into_iter().map(|m| m.mesh).collect());
                reply_with_origin(200, "application/octet-stream", meshes, origin)
            }
            Err(e) => fail_with_origin(&e, origin),
        });
    }
    if let Some(n) = route.what.strip_prefix("otex") {
        let textures = match object_textures(o, route, other) {
            Ok(t) => t,
            Err(e) => return Some(fail_with_origin(&e, origin)),
        };
        let Some(k) = n.parse::<usize>().ok().and_then(|n| *textures.get(n)?) else {
            return Some(fail_with_origin("Esta malla no tiene textura.", origin));
        };
        return Some(match texture_png(o, other, k, true) {
            Ok(png) => reply_with_origin(200, "image/png", png, origin),
            Err(e) => fail_with_origin(&e, origin),
        });
    }
    None
}

fn handle_casp_mesh(
    o: &mut Opened,
    casp: &dbpf::CasPart,
    state: u32,
    other: Other,
    pose: &PoseConfig,
    origin: &str,
) -> Response<Vec<u8>> {
    // El sexto tramo, si viene, es el nivel de detalle pedido (0 = el más detallado).
    let keys = match u8::try_from(state) {
        Ok(l) if l > 0 => casp.lod_meshes(l),
        _ => casp.best_meshes(),
    };
    if keys.is_empty() {
        return fail_with_origin("Esta parte no tiene malla propia (por ejemplo, maquillaje o detalles de piel).", origin);
    }
    let mut meshes = Vec::new();
    let mut missing = 0;
    for k in keys {
        // Si no está en el archivo, puede ser una malla del juego que el CC reusa.
        match o.read(&k).or_else(|| elsewhere(other, &k)).map(|d| dbpf::parse_geom(&d)) {
            Some(Ok(m)) => meshes.push(m),
            Some(Err(_)) => return fail_with_origin("La malla tiene un formato que todavía no se puede leer.", origin),
            None => missing += 1,
        }
    }
    if meshes.is_empty() {
        return fail_with_origin(
            if missing > 0 {
                "No se encontró la malla ni en Mods ni en el juego."
            } else {
                "No hay mallas para mostrar."
            },
            origin,
        );
    }
    reply_with_origin(200, "application/octet-stream", pose.encode(meshes), origin)
}

fn handle_casp_route(
    o: &mut Opened,
    route: &ItemRoute,
    other: Other,
    pose: &PoseConfig,
    origin: &str,
) -> Response<Vec<u8>> {
    let casp = match o.casp(&route.key) {
        Ok(c) => c,
        Err(e) => return fail_with_origin(e, origin),
    };
    match route.what {
        // Niveles de detalle disponibles (0 = el más detallado) y qué texturas extra hay.
        "lods" => {
            let body = serde_json::json!({
                "lods": casp.lod_levels(),
                "normal": casp.normal().is_some(),
                "specular": casp.specular().is_some(),
            });
            reply_with_origin(200, "application/json", serde_json::to_vec(&body).unwrap_or_default(), origin)
        }
        "mesh" => handle_casp_mesh(o, &casp, route.state, other, pose, origin),
        "tex" | "ntex" | "stex" => {
            let (k, none) = match route.what {
                "ntex" => (casp.normal(), "Esta prenda no trae textura de relieve."),
                "stex" => (casp.specular(), "Esta prenda no trae textura de brillo."),
                _ => (casp.diffuse(), "Sin textura principal."),
            };
            let Some(k) = k else { return fail_with_origin(none, origin) };
            match texture_png(o, other, k, route.what != "tex") {
                Ok(png) => reply_with_origin(200, "image/png", png, origin),
                Err(e) => fail_with_origin(&e, origin),
            }
        }
        _ => fail_with_origin("Pedido inválido.", origin),
    }
}

/// `lookup(p)`: ruta del archivo `p` de la biblioteca y sus ítems.
/// `other(k)`: un recurso de otro archivo de Mods.
pub fn handle(lookup: impl Fn(usize) -> Option<(PathBuf, Vec<Item>)>, other: Other, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let origin = crate::cors_origin(req);
    let mut parts: Vec<&str> = req.uri().path().trim_matches('/').split('/').collect();
    let pose = match parse_pose_prefix(&mut parts) {
        Ok(p) => p,
        Err(e) => return fail_with_origin(e, origin),
    };
    if let Some(resp) = handle_game_route(&parts, &pose, origin) {
        return resp;
    }
    let Some(route) = parse_item_route(&parts) else {
        return fail_with_origin("Pedido inválido.", origin);
    };
    let Some((path, items)) = lookup(route.p) else {
        return fail_with_origin("El archivo ya no está.", origin);
    };
    if route.what == "swatches" {
        return handle_swatches(&items, route.key, origin);
    }
    let Some(mut o) = Opened::open(&path) else {
        return fail_with_origin("No se pudo abrir el archivo.", origin);
    };
    if let Some(resp) = handle_object_route(&mut o, &route, other, &pose, origin) {
        return resp;
    }
    handle_casp_route(&mut o, &route, other, &pose, origin)
}
