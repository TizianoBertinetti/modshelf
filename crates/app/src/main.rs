//! Modshelf: ventana de Tauri sobre el escaneo de `s4core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod commands;
mod dto;
mod error;
mod game;
mod log;
mod pose;
mod protocols;
mod sim;
mod state;
mod thumbs;
mod viewer;
mod win32;

pub(crate) use protocols::cors_origin;

use dto::to_dto;
use tauri::Manager;
use state::{app_dir, cache_path, default_mods, folder_tag, AppState, WorkerPool};

fn run_cli(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--thumb-estimate") {
        let mods = default_mods().expect("no se encontró la carpeta Mods");
        let lib = s4core::load_cached(&mods, &cache_path(&mods).expect("sin ruta de caché"))
            .expect("sin caché");
        let dir = app_dir().expect("sin carpeta de datos");
        let tag = format!("{}-prueba", folder_tag(&mods));
        let store = thumbs::ThumbStore::open(&dir, &tag).expect("no se pudo abrir la caché");
        let start = std::time::Instant::now();
        let e = store.estimate(&lib);
        println!(
            "{} miniaturas, {:.1} MB ({} ms)",
            e.count,
            e.bytes as f64 / 1_048_576.0,
            start.elapsed().as_millis()
        );
        thumbs::ThumbStore::remove(&dir, &tag);
        return true;
    }
    if args.iter().any(|a| a == "--time-open") {
        let mods = default_mods().expect("no se encontró la carpeta Mods");
        let cache = cache_path(&mods).expect("sin ruta de caché");
        for _ in 0..3 {
            let t = std::time::Instant::now();
            let lib = s4core::load_cached(&mods, &cache).expect("sin caché");
            let a = t.elapsed().as_millis();
            let t = std::time::Instant::now();
            let cm = lib.conflict_map();
            let b = t.elapsed().as_millis();
            drop(cm);
            let t = std::time::Instant::now();
            let hdd = win32::seek_penalty(&lib.root);
            let c = t.elapsed().as_millis();
            let t = std::time::Instant::now();
            let dto = to_dto(&lib, 0);
            let d = t.elapsed().as_millis();
            let t = std::time::Instant::now();
            let json = serde_json::to_vec(&dto).expect("error al serializar DTO");
            let e = t.elapsed().as_millis();
            println!(
                "caché {a} ms, mapa de conflictos {b} ms, tipo de disco {c} ms ({hdd:?}), armar datos {d} ms, JSON {e} ms ({} MB)",
                json.len() / 1_048_576
            );
        }
        return true;
    }
    if let Some(i) = args.iter().position(|a| a == "--dump-json") {
        let out = args.get(i + 1).expect("falta la ruta de salida");
        let mods = default_mods().expect("no se encontró la carpeta Mods");
        let start = std::time::Instant::now();
        let lib = s4core::scan(&mods, cache_path(&mods).as_deref(), &|_, _| {});
        let dto = to_dto(&lib, start.elapsed().as_millis());
        let json = serde_json::to_vec(&dto).expect("error al serializar DTO");
        std::fs::write(out, json).expect("no se pudo escribir");
        return true;
    }
    false
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if run_cli(&args) {
        return;
    }
    log::install_panic_hook();
    commands::history::session_start();
    log::info(concat!("abre Modshelf ", env!("CARGO_PKG_VERSION")));

    let pool = WorkerPool::new(8);
    let pool_thumb = pool.clone();
    let pool_cas3d = pool.clone();
    let pool_tray = pool.clone();

    let prepare = || {
        let dir = app_dir()?;
        state::rename_old_tags(&dir, &default_mods()?);
        // Lo que se bajó del catálogo ya se instaló o se descartó
        let _ = std::fs::remove_dir_all(dir.join("descargas"));
        Some(())
    };

    tauri::Builder::default()
        // Va primero: una segunda copia solo trae al frente la ventana abierta y se cierra, así
        // dos procesos nunca escriben a la vez en Mods, la caché o el historial.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        // Después del control de una sola copia: la segunda no tiene que tocar los datos de la primera
        .setup(move |_| {
            prepare();
            Ok(())
        })
        .manage(AppState::default())
        .register_asynchronous_uri_scheme_protocol("thumb", move |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            pool_thumb.execute(move || responder.respond(protocols::thumb_response(&app, &req)));
        })
        .register_asynchronous_uri_scheme_protocol("cas3d", move |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            pool_cas3d.execute(move || responder.respond(protocols::cas3d_response(&app, &req)));
        })
        .register_asynchronous_uri_scheme_protocol("tray", move |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            pool_tray.execute(move || responder.respond(protocols::tray_image_response(&app, &req)));
        })
        .invoke_handler(tauri::generate_handler![
            commands::library::load_library,
            commands::library::load_cached,
            commands::library::refresh_files,
            commands::library::prioritize,
            commands::library::library_now,
            commands::settings::get_settings,
            commands::settings::thumb_estimate,
            commands::settings::set_thumbs_on_ssd,
            commands::tray::load_tray,
            commands::tray::sim_outfit,
            commands::edit::game_running,
            commands::edit::reveal,
            commands::edit::remove_items,
            commands::edit::set_random,
            commands::edit::plan_merge,
            commands::edit::merge_files,
            commands::edit::resolve_conflicts,
            commands::edit::move_items,
            commands::install::prepare_install,
            commands::install::run_install,
            commands::install::discard_install,
            commands::settings::thumb_cache_size,
            commands::settings::clear_thumb_cache,
            commands::catalog::cf_set_key,
            commands::catalog::cf_categories,
            commands::catalog::cf_search,
            commands::catalog::cf_description,
            commands::catalog::cf_download,
            commands::catalog::recent_downloads,
            commands::catalog::open_url,
            commands::edit::remove_items_bulk,
            commands::edit::free_space,
            commands::organize::plan_organize,
            commands::organize::apply_organize,
            commands::settings::set_mods_dir,
            commands::catalog::game_catalog,
            commands::mods_state::list_disabled,
            commands::mods_state::set_mods_enabled,
            commands::mods_state::list_profiles,
            commands::mods_state::save_profile,
            commands::mods_state::delete_profile,
            commands::mods_state::apply_profile,
            commands::mods_state::find_exact_duplicates,
            commands::mods_state::remove_exact_duplicates,
            commands::mods_state::bisect_status,
            commands::mods_state::bisect_preview,
            commands::mods_state::bisect_start,
            commands::mods_state::bisect_answer,
            commands::mods_state::bisect_stop,
            commands::meshes::missing_meshes,
            commands::meshes::mesh_weights,
            commands::update::check_update,
            commands::update::install_update,
            commands::history::history_list,
            commands::history::history_check,
            commands::history::history_undo,
            commands::history::history_discard,
            commands::history::backups_info,
            commands::history::backups_clean,
            commands::history::log_ui,
            commands::history::diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Modshelf");
}
