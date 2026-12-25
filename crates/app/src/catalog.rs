//! Catálogo de mods: CurseForge (API oficial, con la clave del usuario), los mods recién bajados
//! a la carpeta Descargas y enlaces a otros sitios.
//!
//! Solo se descarga desde los servidores de CurseForge y solo los archivos que el autor permite
//! bajar desde otras apps; el resto se abre en el navegador.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const API: &str = "https://api.curseforge.com";
/// Tamaño máximo de un archivo descargado.
const MAX_DOWNLOAD: u64 = 2 << 30;

/// Error para mostrar en pantalla cuando el autor no permite descargar desde otras apps.
pub const NOT_ALLOWED: &str = "El autor de este mod solo permite descargarlo desde su página.";

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .user_agent("Modshelf")
        .build()
        .into()
}

/// Para bajar archivos: sin tope total (un mod grande en una conexión lenta tarda lo que tarda), pero
/// se corta si el servidor no manda nada en 60 s. No sigue redirecciones: las revisa [`open_download`].
fn download_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent("Modshelf")
        .build()
        .into()
}

/// Pide la descarga siguiendo redirecciones solo hacia servidores que `trusted` acepta.
fn open_download(url: &str, trusted: fn(&str) -> bool) -> Result<ureq::Body, String> {
    let agent = download_agent();
    let mut url = url.to_string();
    for _ in 0..6 {
        if !trusted(&url) {
            return Err("La descarga no viene de los servidores de CurseForge; no se bajó.".into());
        }
        let resp = agent.get(&url).call().map_err(|e| format!("No se pudo descargar: {e}"))?;
        match resp.status().as_u16() {
            200 => return Ok(resp.into_body()),
            301 | 302 | 303 | 307 | 308 => {
                let to = resp.headers().get("location").and_then(|v| v.to_str().ok()).unwrap_or("");
                url = redirect_target(&url, to);
            }
            s => return Err(format!("La descarga falló ({s}).")),
        }
    }
    Err("La descarga falló: demasiadas redirecciones.".into())
}

/// Adónde lleva `Location`: puede venir entera o solo la ruta dentro del mismo servidor.
fn redirect_target(from: &str, to: &str) -> String {
    match from.split_once("://").map(|(scheme, rest)| (scheme, rest.split('/').next().unwrap_or(""))) {
        Some((scheme, host)) if to.starts_with('/') && !to.starts_with("//") => format!("{scheme}://{host}{to}"),
        _ => to.to_string(),
    }
}

fn get(key: &str, path: &str, query: &[(&str, String)]) -> Result<Value, String> {
    let mut req = agent().get(format!("{API}{path}")).header("x-api-key", key).header("Accept", "application/json");
    for (k, v) in query {
        req = req.query(*k, v);
    }
    let mut resp = req.call().map_err(|e| format!("No se pudo conectar con CurseForge: {e}"))?;
    match resp.status().as_u16() {
        200 => resp.body_mut().read_json::<Value>().map_err(|e| format!("Respuesta inesperada de CurseForge: {e}")),
        401 | 403 => Err("CurseForge rechazó la clave. Revisá que esté completa y que siga activa.".into()),
        404 => Err("CurseForge no encontró eso.".into()),
        s => Err(format!("CurseForge respondió con un error ({s}).")),
    }
}

/// Id de Los Sims 4 en CurseForge: se busca por nombre la primera vez.
fn game_id(key: &str) -> Result<u64, String> {
    static ID: Mutex<Option<u64>> = Mutex::new(None);
    if let Some(id) = *ID.lock().unwrap() {
        return Ok(id);
    }
    let mut index = 0;
    loop {
        let v = get(key, "/v1/games", &[("index", index.to_string()), ("pageSize", "50".into())])?;
        let list = v["data"].as_array().cloned().unwrap_or_default();
        if let Some(g) = list.iter().find(|g| g["slug"] == "sims4" || g["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case("The Sims 4"))) {
            let id = g["id"].as_u64().ok_or("CurseForge devolvió un juego sin id")?;
            *ID.lock().unwrap() = Some(id);
            return Ok(id);
        }
        if list.len() < 50 {
            return Err("CurseForge no tiene a Los Sims 4 en su lista de juegos.".into());
        }
        index += 50;
    }
}

/// Comprueba la clave: sirve si se puede leer la lista de juegos.
pub fn check_key(key: &str) -> Result<(), String> {
    // Sin pasar por `game_id`: recuerda la respuesta de cualquier clave anterior
    get(key, "/v1/games", &[("pageSize", "1".into())]).map(|_| ())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    id: u64,
    name: String,
    /// Sección (clase) a la que pertenece; las secciones tienen `is_class`.
    class_id: Option<u64>,
    parent_id: Option<u64>,
    is_class: bool,
    icon: String,
}

pub fn categories(key: &str) -> Result<Vec<Category>, String> {
    let gid = game_id(key)?;
    let v = get(key, "/v1/categories", &[("gameId", gid.to_string())])?;
    let mut out: Vec<Category> = v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| Category {
            id: c["id"].as_u64().unwrap_or(0),
            name: c["name"].as_str().unwrap_or("").to_string(),
            class_id: c["classId"].as_u64(),
            parent_id: c["parentCategoryId"].as_u64(),
            is_class: c["isClass"].as_bool().unwrap_or(false),
            icon: c["iconUrl"].as_str().unwrap_or("").to_string(),
        })
        .collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    id: u64,
    name: String,
    size: u64,
    date: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    id: u64,
    name: String,
    summary: String,
    url: String,
    authors: Vec<String>,
    categories: Vec<String>,
    class_id: Option<u64>,
    downloads: u64,
    likes: u64,
    created: String,
    updated: String,
    released: String,
    logo: String,
    screenshots: Vec<String>,
    /// El autor permite descargarlo desde otras apps.
    can_download: bool,
    file: Option<FileInfo>,
}

fn mod_info(m: &Value) -> ModInfo {
    let main = m["mainFileId"].as_u64();
    let files = m["latestFiles"].as_array().cloned().unwrap_or_default();
    let available = |f: &&Value| f["isAvailable"].as_bool() != Some(false);
    // El archivo principal o, si no está entre los últimos, el más nuevo que sea versión final.
    let file = files
        .iter()
        .filter(available)
        .find(|f| f["id"].as_u64() == main)
        .or_else(|| files.iter().filter(available).filter(|f| f["releaseType"] == 1).max_by_key(|f| f["fileDate"].as_str().unwrap_or("").to_string()))
        .or_else(|| files.iter().filter(available).max_by_key(|f| f["fileDate"].as_str().unwrap_or("").to_string()))
        .map(|f| FileInfo {
            id: f["id"].as_u64().unwrap_or(0),
            name: f["fileName"].as_str().unwrap_or("").to_string(),
            size: f["fileLength"].as_u64().unwrap_or(0),
            date: f["fileDate"].as_str().unwrap_or("").to_string(),
        });
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    ModInfo {
        id: m["id"].as_u64().unwrap_or(0),
        name: text(&m["name"]),
        summary: text(&m["summary"]),
        url: text(&m["links"]["websiteUrl"]),
        authors: m["authors"].as_array().into_iter().flatten().map(|a| text(&a["name"])).collect(),
        categories: m["categories"].as_array().into_iter().flatten().map(|c| text(&c["name"])).collect(),
        class_id: m["classId"].as_u64(),
        downloads: m["downloadCount"].as_f64().unwrap_or(0.0) as u64,
        likes: m["thumbsUpCount"].as_u64().unwrap_or(0),
        created: text(&m["dateCreated"]),
        updated: text(&m["dateModified"]),
        released: text(&m["dateReleased"]),
        logo: m["logo"]["thumbnailUrl"].as_str().or(m["logo"]["url"].as_str()).unwrap_or("").to_string(),
        screenshots: m["screenshots"].as_array().into_iter().flatten().filter_map(|s| s["url"].as_str().or(s["thumbnailUrl"].as_str()).map(String::from)).collect(),
        can_download: m["allowModDistribution"].as_bool() != Some(false) && file.is_some(),
        file,
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    #[serde(default)]
    text: String,
    class_id: Option<u64>,
    category_id: Option<u64>,
    /// Campo de orden de CurseForge: 1 destacados, 2 popularidad, 3 actualizados,
    /// 6 descargas, 11 fecha de publicación, 12 valoración.
    sort: u32,
    #[serde(default)]
    index: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    mods: Vec<ModInfo>,
    total: u64,
    index: u32,
}

pub const PAGE: u32 = 40;

pub fn search(key: &str, q: &SearchQuery) -> Result<SearchResult, String> {
    let gid = game_id(key)?;
    // CurseForge no deja pasar de 10.000 resultados.
    let index = q.index.min(10_000 - PAGE);
    let mut query = vec![
        ("gameId", gid.to_string()),
        ("sortField", q.sort.clamp(1, 12).to_string()),
        ("sortOrder", "desc".to_string()),
        ("index", index.to_string()),
        ("pageSize", PAGE.to_string()),
    ];
    if !q.text.trim().is_empty() {
        query.push(("searchFilter", q.text.trim().chars().take(100).collect()));
    }
    if let Some(c) = q.class_id {
        query.push(("classId", c.to_string()));
    }
    if let Some(c) = q.category_id {
        query.push(("categoryId", c.to_string()));
    }
    let v = get(key, "/v1/mods/search", &query)?;
    Ok(SearchResult {
        mods: v["data"].as_array().into_iter().flatten().map(mod_info).collect(),
        total: v["pagination"]["totalCount"].as_u64().unwrap_or(0),
        index,
    })
}

/// Descripción completa (HTML de CurseForge; la pantalla la muestra como texto).
pub fn description(key: &str, mod_id: u64) -> Result<String, String> {
    let v = get(key, &format!("/v1/mods/{mod_id}/description"), &[])?;
    Ok(v["data"].as_str().unwrap_or("").to_string())
}

/// Solo HTTPS y solo los servidores de CurseForge.
fn trusted_download(url: &str) -> bool {
    let Ok(u) = url.parse::<ureq::http::Uri>() else { return false };
    let host = u.host().unwrap_or("").to_ascii_lowercase();
    u.scheme_str() == Some("https") && (host.ends_with(".forgecdn.net") || host == "forgecdn.net" || host.ends_with(".curseforge.com"))
}

/// Nombre de archivo seguro: sin carpetas ni caracteres que Windows no acepta.
pub fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let c: String = base.chars().map(|c| if r#"<>:"|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let c = c.trim().trim_matches('.').to_string();
    if c.is_empty() { "descarga".into() } else { c }
}

/// Descarga un archivo de un mod a `dir` y devuelve dónde quedó.
pub fn download(key: &str, mod_id: u64, file_id: u64, dir: &Path) -> Result<PathBuf, String> {
    let f = get(key, &format!("/v1/mods/{mod_id}/files/{file_id}"), &[])?;
    let f = &f["data"];
    if f["modId"].as_u64() != Some(mod_id) {
        return Err("CurseForge devolvió otro archivo.".into());
    }
    let url = match f["downloadUrl"].as_str().filter(|u| !u.is_empty()) {
        Some(u) => u.to_string(),
        None => get(key, &format!("/v1/mods/{mod_id}/files/{file_id}/download-url"), &[])
            .ok()
            .and_then(|v| v["data"].as_str().map(String::from))
            .filter(|u| !u.is_empty())
            .ok_or(NOT_ALLOWED)?,
    };
    let expected = f["fileLength"].as_u64().unwrap_or(0);
    if expected > MAX_DOWNLOAD {
        return Err("El archivo es demasiado grande.".into());
    }
    let name = safe_file_name(f["fileName"].as_str().unwrap_or("descarga"));
    let folder = dir.join(mod_id.to_string());
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let target = folder.join(&name);
    let part = folder.join(format!("{name}.part"));

    let mut body = open_download(&url, trusted_download)?;
    let mut reader = body.with_config().limit(MAX_DOWNLOAD).reader();
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 1 << 16];
    let mut total = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("La descarga se cortó: {e}"))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    drop(out);
    if expected > 0 && total != expected {
        let _ = std::fs::remove_file(&part);
        return Err(format!("La descarga quedó incompleta ({total} de {expected} bytes)."));
    }
    std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    path: String,
    name: String,
    size: u64,
    /// Milisegundos desde 1970.
    modified: u64,
    /// "package", "script" o "archive".
    kind: &'static str,
    /// Ya hay un archivo con el mismo nombre en Mods.
    installed: bool,
}

/// Un comprimido que trae .package o .ts4script. En los .zip la lista de archivos está al
/// final y sin comprimir; en .rar y .7z puede estar comprimida, así que esos se aceptan.
/// La respuesta se recuerda: la carpeta se mira cada pocos segundos.
fn archive_has_mods(path: &Path, ext: &str, size: u64, modified: SystemTime) -> bool {
    type Seen = HashMap<PathBuf, (u64, SystemTime, bool)>;
    static SEEN: LazyLock<Mutex<Seen>> = LazyLock::new(Mutex::default);
    if ext != "zip" {
        return true;
    }
    if let Some(&(s, m, has)) = SEEN.lock().unwrap().get(path) {
        if (s, m) == (size, modified) {
            return has;
        }
    }
    let has = zip_lists_mods(path);
    SEEN.lock().unwrap().insert(path.to_path_buf(), (size, modified, has));
    has
}

fn zip_lists_mods(path: &Path) -> bool {
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let len = f.metadata().map_or(0, |m| m.len());
    let tail = len.min(4 << 20);
    use std::io::Seek;
    if f.seek(std::io::SeekFrom::Start(len - tail)).is_err() {
        return false;
    }
    let mut b = Vec::with_capacity(tail as usize);
    if f.take(tail).read_to_end(&mut b).is_err() {
        return false;
    }
    let low = b.to_ascii_lowercase();
    [b".package".as_slice(), b".ts4script".as_slice()].iter().any(|n| low.windows(n.len()).any(|w| w == *n))
}

/// Mods bajados en los últimos `days` días a la carpeta Descargas (sin entrar en subcarpetas).
pub fn recent_downloads(days: u64, installed: &dyn Fn(&str) -> bool) -> Vec<Download> {
    // MODSHELF_DOWNLOADS permite probar con otra carpeta sin tocar la real.
    let dir = std::env::var_os("MODSHELF_DOWNLOADS").map(std::path::PathBuf::from).or_else(dirs::download_dir);
    let Some(dir) = dir else { return Vec::new() };
    let since = SystemTime::now() - Duration::from_secs(days * 86_400);
    let mut out = Vec::new();
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let Ok(meta) = e.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);
        if modified < since {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let ext = name.rsplit_once('.').map(|(_, x)| x.to_ascii_lowercase()).unwrap_or_default();
        let kind = match ext.as_str() {
            "package" => "package",
            "ts4script" => "script",
            "zip" | "rar" | "7z" if archive_has_mods(&e.path(), &ext, meta.len(), modified) => "archive",
            _ => continue,
        };
        out.push(Download {
            path: e.path().to_string_lossy().to_string(),
            installed: kind != "archive" && installed(&name.to_lowercase()),
            name,
            size: meta.len(),
            modified: modified.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64),
            kind,
        });
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.modified));
    out
}

/// Sitios que se pueden abrir en el navegador desde la app.
const OPEN_HOSTS: &[&str] = &["curseforge.com", "thesimsresource.com", "modthesims.info", "simsfinds.com", "patreon.com", "tumblr.com"];

pub fn can_open(url: &str) -> bool {
    let Ok(u) = url.parse::<ureq::http::Uri>() else { return false };
    let host = u.host().unwrap_or("").to_ascii_lowercase();
    u.scheme_str() == Some("https") && OPEN_HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_curseforge_servers_download() {
        assert!(trusted_download("https://edge.forgecdn.net/files/1/2/mod.zip"));
        assert!(trusted_download("https://mediafilez.forgecdn.net/files/1/2/mod.zip"));
        assert!(!trusted_download("http://edge.forgecdn.net/files/mod.zip"));
        assert!(!trusted_download("https://forgecdn.net.evil.com/mod.zip"));
        assert!(!trusted_download("https://example.com/mod.zip"));
    }

    /// Servidor local que contesta una respuesta por conexión, en orden.
    fn serve(answers: Vec<String>) -> String {
        use std::io::{BufRead, BufReader};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for a in answers {
                let Ok((mut s, _)) = server.accept() else { return };
                let mut lines = BufReader::new(s.try_clone().unwrap()).lines();
                while lines.next().is_some_and(|l| l.is_ok_and(|l| !l.is_empty())) {}
                let _ = s.write_all(a.as_bytes());
            }
        });
        base
    }

    #[test]
    fn every_redirect_is_checked() {
        let go = |to: &str| format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let ok = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nDBPF".to_string();
        let local = |u: &str| u.starts_with("http://127.0.0.1:");

        let base = serve(vec![go("/otro/mod.zip"), ok.clone()]);
        assert_eq!(open_download(&base, local).unwrap().read_to_string().unwrap(), "DBPF");
        // El segundo salto va a un servidor que no es de confianza: no se pide nada ahí.
        let evil = serve(vec![ok]).replace("127.0.0.1", "localhost");
        let base = serve(vec![go(&evil)]);
        assert!(open_download(&base, local).unwrap_err().contains("CurseForge"));
        assert!(open_download("https://example.com/x", trusted_download).is_err());
    }

    #[test]
    fn redirects_resolve_against_the_same_server() {
        assert_eq!(redirect_target("https://a.forgecdn.net/x?y=1", "/z"), "https://a.forgecdn.net/z");
        assert!(!trusted_download(&redirect_target("https://a.forgecdn.net/x", "//evil.com/z")));
        assert!(!trusted_download(&redirect_target("https://a.forgecdn.net/x", "http://a.forgecdn.net/z")));
    }

    #[test]
    fn file_names_stay_in_their_folder() {
        assert_eq!(safe_file_name("..\\..\\Windows\\x.package"), "x.package");
        assert_eq!(safe_file_name("a/b:c?.zip"), "b_c_.zip");
        assert_eq!(safe_file_name(".."), "descarga");
    }

    #[test]
    fn opens_only_known_sites() {
        assert!(can_open("https://www.thesimsresource.com/"));
        assert!(can_open("https://www.curseforge.com/sims4/mods/x"));
        assert!(!can_open("http://www.curseforge.com/"));
        assert!(!can_open("https://curseforge.com.evil.net/"));
        assert!(!can_open("file:///C:/Windows"));
    }

    #[test]
    fn zips_count_only_if_they_bring_mods() {
        let d = std::env::temp_dir().join("modshelf-catalog-zip");
        std::fs::create_dir_all(&d).unwrap();
        let with = d.join("con.zip");
        let without = d.join("sin.zip");
        std::fs::write(&with, [&[0u8; 100][..], b"PK\x01\x02 Pelo/Pelo_Largo.PACKAGE"].concat()).unwrap();
        std::fs::write(&without, [&[0u8; 100][..], b"PK\x01\x02 juego/setup.exe"].concat()).unwrap();
        assert!(archive_has_mods(&with, "zip", 1, UNIX_EPOCH));
        assert!(!archive_has_mods(&without, "zip", 1, UNIX_EPOCH));
        assert!(archive_has_mods(&without, "rar", 1, UNIX_EPOCH));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Con una clave real en MODSHELF_CF_KEY: `cargo test -p modshelf catalog -- --ignored`.
    #[test]
    #[ignore]
    fn real_search() {
        let Ok(key) = std::env::var("MODSHELF_CF_KEY") else { return };
        let cats = categories(&key).unwrap();
        assert!(!cats.is_empty());
        let r = search(&key, &SearchQuery { text: String::new(), class_id: None, category_id: None, sort: 2, index: 0 }).unwrap();
        assert!(!r.mods.is_empty());
    }
}
