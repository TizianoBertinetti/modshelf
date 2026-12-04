# AGENTS.md — Modshelf

App de escritorio para Windows (Rust + Tauri 2 + WebView2 vanilla) que indexa,
organiza, combina, resuelve conflictos e instala mods/CC de Los Sims 4 sin romper archivos.

## Estructura del workspace
- `crates/dbpf`: lectura/escritura binaria DBPF 2.1 (CASP, GEOM, MODL, texturas, rigs). Sin deps de UI.
- `crates/core` (`s4core`): escaneo paralelo en 2 fases, conflictos, ediciones con backup/undo, instalador, Tray.
- `crates/cli` (`s4mod`): binario CLI de inspección y diagnóstico.
- `crates/app` (`modshelf`): backend Tauri 2 (comandos IPC, protocolos `thumb:` / `tray:` / `cas3d:`, visor 3D).
- `ui/`: interfaz WebView2 (HTML/CSS/JS vanilla, sin bundler ni Node).

## Comandos principales
```powershell
cargo test --workspace                 # Suite rápida (~0,2 s incremental; 70 tests)
cargo clippy --workspace --all-targets # Lint obligatorio antes de cerrar cambios en Rust
cargo build --release -p modshelf      # Binario de producción
cargo run -p modshelf                  # Ejecutar en dev
```
- **Probar sin tocar Mods reales:** `$env:MODSHELF_MODS="C:\ruta\a\copia\Mods"` antes de correr la app.
- **Tests con colección/API real (`#[ignore]`):** `cargo test -p modshelf catalog -- --ignored` (requiere `MODSHELF_CF_KEY`).

## Reglas de seguridad e integridad (innegociables)
- **Cero pérdida de datos:** toda escritura en `Mods` debe escribir a `.modshelf-tmp`, mover el original a `Modshelf_Backups` (fuera de `Mods`) y ser reversible con `undo_change`.
- **Juego cerrado:** toda operación de escritura debe comprobar `ensure_game_closed()` en el backend.
- **Rutas y archivos:** toda ruta que venga por IPC o comprimidos debe validarse y canonicalizarse dentro de su raíz permitida (`Mods` o `Modshelf_Backups`). Rechazar `..`, unidades, symlinks y nombres reservados de Windows.
- **Capabilities y CSP:** mantener `capabilities/default.json` en mínimo privilegio. No reintroducir `'unsafe-inline'` en `script-src` una vez modularizado `ui/`.
- **Secretos:** nunca loguear ni devolver a la UI `curseforge_key` ni `MODSHELF_CF_KEY`.

## Convenciones de código
- **Rust:** evitar `.lock().unwrap()` en código nuevo/modificado; usar errores tipados con `thiserror` y `spawn_blocking` para I/O pesado o llamadas Win32.
- **UI:** respetar el contrato visual de `DESIGN.md` (tokens OKLCH, densidad desktop, cero estilos inline con `px` fijos que rompan `--text-scale`, escapar siempre con `esc()` o usar `textContent`).
- **Idioma:** toda la interfaz, mensajes de error y comentarios visibles al usuario van en castellano rioplatense claro, sin jerga técnica innecesaria.
- **Cambios en UI:** validar con `cargo test --workspace` y verificación visual real en la app; no tocar `design/respaldos/`.
