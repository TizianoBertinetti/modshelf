//! Comandos IPC expuestos al frontend vía `tauri::generate_handler!`.

pub mod catalog;
pub mod edit;
pub mod history;
pub mod install;
pub mod library;
pub mod meshes;
pub mod mods_state;
pub mod organize;
pub mod settings;
pub mod tray;
pub mod update;

/// «1 archivo», «3 archivos».
pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Nombre del archivo de una ruta relativa a Mods.
pub(crate) fn base_name(rel: &str) -> &str {
    rel.rsplit('\\').next().unwrap_or(rel)
}
