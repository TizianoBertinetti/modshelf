fn main() {
    // La clave de CurseForge se incluye al compilar: si cambia, hay que volver a compilar.
    println!("cargo:rerun-if-env-changed=MODSHELF_CF_KEY");
    tauri_build::build()
}
