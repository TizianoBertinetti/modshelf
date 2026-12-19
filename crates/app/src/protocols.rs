//! Protocolos custom de Tauri (`thumb:`, `tray:`, `cas3d:`) y helpers CORS/MIME.

use dbpf::{Package, ResourceKey};
use tauri::http::{Request, Response};
use tauri::Manager;

use crate::error::lock;
use crate::state::{sims_dir, AppState};
use crate::{sim, viewer};

const OPAQUE_PNG: &[u8] = include_bytes!("../assets/opaque.png");

/// Origen permitido para respuestas de protocolos custom (nunca `*`).
pub fn cors_origin(req: &Request<Vec<u8>>) -> &'static str {
    match req.headers().get("origin").and_then(|v| v.to_str().ok()) {
        Some("https://tauri.localhost") => "https://tauri.localhost",
        Some("tauri://localhost") => "tauri://localhost",
        _ => "http://tauri.localhost",
    }
}

fn empty_404() -> Response<Vec<u8>> {
    Response::builder()
        .status(404)
        .body(Vec::new())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

fn fail_404(origin: &str, msg: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(404)
        .header("Access-Control-Allow-Origin", origin)
        .body(msg.as_bytes().to_vec())
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

/// `%21` → `!` y similares (el nombre llega codificado en la URL).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Recorta el PNG de transparencia que va dentro del bloque `ALFA` de las miniaturas JPEG.
fn alpha_png(jpeg: &[u8]) -> Option<&[u8]> {
    const SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
    const END: &[u8] = b"IEND\xAE\x42\x60\x82";
    let start = jpeg.windows(SIG.len()).position(|w| w == SIG)?;
    let end = jpeg[start..].windows(END.len()).position(|w| w == END)? + start + END.len();
    Some(&jpeg[start..end])
}

fn image_mime(data: &[u8]) -> &'static str {
    if data.starts_with(b"\x89PNG") {
        "image/png"
    } else if data.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else {
        "application/octet-stream"
    }
}

fn thumb_body(data: Vec<u8>, want_alpha: bool, origin: &str) -> Response<Vec<u8>> {
    let body = if want_alpha {
        // Sin bloque de transparencia: máscara blanca de 1 píxel (todo visible).
        alpha_png(&data).map_or_else(|| OPAQUE_PNG.to_vec(), <[u8]>::to_vec)
    } else {
        data
    };
    Response::builder()
        .header("Content-Type", image_mime(&body))
        .header("Cache-Control", "max-age=86400")
        .header("Access-Control-Allow-Origin", origin)
        .body(body)
        .unwrap_or_else(|_| Response::new(Vec::new()))
}

/// `http://tray.localhost/<archivo de Tray>[?alpha]`: la foto decodificada.
pub fn tray_image_response(app: &tauri::AppHandle, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let name = req.uri().path().trim_matches('/');
    let name = percent_decode(name);
    // Solo nombres de archivo de Tray, sin carpetas.
    let ok_ext = [".hhi", ".sgi", ".bpi", ".rmi"]
        .iter()
        .any(|e| name.to_ascii_lowercase().ends_with(e));
    if !ok_ext || name.contains(['/', '\\', ':']) || name.contains("..") || !name.contains('!') {
        return empty_404();
    }
    let Ok(dir) = sims_dir(&app.state::<AppState>()) else {
        return empty_404();
    };
    let Ok(raw) = std::fs::read(dir.join("Tray").join(&name)) else {
        return empty_404();
    };
    let Some(jpeg) = s4core::tray::decode_image(&raw) else {
        return empty_404();
    };
    thumb_body(
        jpeg,
        req.uri().query().is_some_and(|q| q.contains("alpha")),
        cors_origin(req),
    )
}

/// `http://cas3d.localhost/skin/<familia>/<sim>/<atuendo>`: la piel compuesta del Sim (PNG).
pub fn skin_response(app: &tauri::AppHandle, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let origin = cors_origin(req);
    let parts: Vec<&str> = req.uri().path().trim_matches('/').split('/').collect();
    let ["skin", id, sim, outfit] = parts[..] else {
        return fail_404(origin, "Pedido inválido.");
    };
    let (Ok(si), Ok(oi)) = (sim.parse::<usize>(), outfit.parse::<usize>()) else {
        return fail_404(origin, "Pedido inválido.");
    };
    let state = app.state::<AppState>();
    let Ok(dir) = sims_dir(&state) else {
        return fail_404(origin, "No se encontró la carpeta de Los Sims 4.");
    };
    let Ok(lib_guard) = lock(&state.library) else {
        return fail_404(origin, "Error interno.");
    };
    let Some(lib) = lib_guard.clone() else {
        return fail_404(origin, "Todavía no se escaneó Mods.");
    };
    drop(lib_guard);
    let result = sim::household(&dir.join("Tray"), id).and_then(|sims| {
        let s = sims.get(si).ok_or("No existe ese Sim.")?;
        let o = s.outfits.get(oi).ok_or("No existe ese atuendo.")?;
        let mut r = sim::Resolver::new(lib);
        sim::skin_atlas(&mut r, &o.parts, s.skin_tone)
    });
    match result {
        Ok(img) => Response::builder()
            .header("Content-Type", "image/png")
            .header("Access-Control-Allow-Origin", origin)
            .body(dbpf::encode_png(&img))
            .unwrap_or_else(|_| Response::new(Vec::new())),
        Err(e) => fail_404(origin, &e),
    }
}

/// `http://cas3d.localhost/...`: piel compuesta o mallas/texturas/poses del visor 3D.
pub fn cas3d_response(app: &tauri::AppHandle, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    if req.uri().path().starts_with("/skin/") {
        return skin_response(app, req);
    }
    let state = app.state::<AppState>();
    // Solo se copia lo del archivo pedido: leer una malla no debe trabar al resto de la app.
    let lookup = |p: usize| {
        let g = lock(&state.library).ok()?;
        g.as_ref()
            .and_then(|l| l.packages.get(p).map(|f| (l.root.join(&f.rel), f.index.items.clone())))
    };
    // Otros archivos de Mods: la lista se copia para no tener la biblioteca
    // bloqueada mientras se arma el índice (la primera vez).
    let other = |k: &ResourceKey| {
        let (root, rels) = {
            let g = lock(&state.library).ok()?;
            let l = g.as_ref()?;
            (
                l.root.clone(),
                l.packages.iter().map(|f| f.rel.clone()).collect::<Vec<_>>(),
            )
        };
        let rels: Vec<&str> = rels.iter().map(String::as_str).collect();
        sim::read_mods_asset(&root, &rels, k)
    };
    viewer::handle(lookup, &other, req)
}

/// `http://thumb.localhost/<archivo>/<tipo>/<grupo>/<instancia>[?alpha]`
pub fn thumb_response(app: &tauri::AppHandle, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let parts: Vec<&str> = req.uri().path().trim_matches('/').split('/').collect();
    // Miniaturas de la ropa del juego (catálogo de prueba): `thumb://localhost/game/<instancia>`.
    if let ["game", inst] = parts[..] {
        let want_alpha = req.uri().query().is_some_and(|q| q.contains("alpha"));
        return match u64::from_str_radix(inst, 16).ok().and_then(crate::game::game_thumb) {
            Some(data) => thumb_body(data, want_alpha, cors_origin(req)),
            None => empty_404(),
        };
    }
    let [p, t, g, i] = parts[..] else {
        return empty_404();
    };
    let (Ok(p), Ok(t), Ok(g), Ok(i)) = (
        p.parse::<usize>(),
        u32::from_str_radix(t, 16),
        u32::from_str_radix(g, 16),
        u64::from_str_radix(i, 16),
    ) else {
        return empty_404();
    };
    let state = app.state::<AppState>();
    let key = ResourceKey::new(t, g, i);
    let want_alpha = req.uri().query().is_some_and(|q| q.contains("alpha"));
    let origin = cors_origin(req);
    // Primero la copia del disco del sistema (si se está copiando, se lee del .package).
    let copied = state.thumbs.try_lock().ok().and_then(|mut s| {
        let store = s.as_mut()?;
        let lib = lock(&state.library).ok()?;
        store.get(lib.as_ref()?, p, &key)
    });
    if let Some(data) = copied {
        return thumb_body(data, want_alpha, origin);
    }
    let Some(path) = ({
        let Ok(lib) = lock(&state.library) else {
            return empty_404();
        };
        lib.as_ref()
            .and_then(|l| l.packages.get(p).map(|f| l.root.join(&f.rel)))
    }) else {
        return empty_404();
    };
    let Ok(mut open) = lock(&state.open) else {
        return empty_404();
    };
    if !open.contains_key(&p) {
        if open.len() > 24 {
            open.clear();
        }
        let Ok(pkg) = Package::open(&path) else {
            return empty_404();
        };
        let map = pkg.entries().iter().map(|e| (e.key, e.clone())).collect();
        open.insert(p, (pkg, map));
    }
    let Some((pkg, map)) = open.get_mut(&p) else {
        return empty_404();
    };
    let Some(entry) = map.get(&key).cloned() else {
        return empty_404();
    };
    let Ok(data) = pkg.read(&entry) else {
        return empty_404();
    };
    drop(open);
    thumb_body(data, want_alpha, origin)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cors_origin_allows_only_tauri_origins() {
        let mk = |origin: Option<&str>| {
            let mut b = Request::builder().uri("http://thumb.localhost/0/1/2/3");
            if let Some(o) = origin {
                b = b.header("origin", o);
            }
            b.body(Vec::new()).unwrap()
        };
        assert_eq!(
            cors_origin(&mk(Some("http://tauri.localhost"))),
            "http://tauri.localhost"
        );
        assert_eq!(
            cors_origin(&mk(Some("https://tauri.localhost"))),
            "https://tauri.localhost"
        );
        assert_eq!(
            cors_origin(&mk(Some("tauri://localhost"))),
            "tauri://localhost"
        );
        assert_eq!(
            cors_origin(&mk(Some("https://evil.example"))),
            "http://tauri.localhost"
        );
        assert_eq!(cors_origin(&mk(None)), "http://tauri.localhost");
    }
}
