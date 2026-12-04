<img src="crates/app/icons/logo.svg" width="72" alt="">

# Modshelf

![Rust](https://img.shields.io/badge/Rust-Tauri%202-B7410E?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-10%2F11-0078D6?logo=windows&logoColor=white)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-blue)](LICENSE)

**Un organizador para la carpeta Mods de Los Sims 4: ver qué tenés, ordenarlo y combinarlo sin romper nada.**

Quien junta mucho CC termina con miles de archivos `.package` que no se pueden abrir ni revisar: no se sabe qué hay
adentro, qué se pisa con qué ni qué se usa. Modshelf lee el formato binario de esos archivos y muestra cada prenda,
peinado y objeto con su miniatura, para ordenarlos, combinarlos y limpiar lo que sobra. Todo cambio deja una copia y
se deshace con `Ctrl+Z`.

Proyecto independiente, sin relación con Electronic Arts ni Maxis.

> **Historial:** se desarrolló sin control de versiones hasta noviembre de 2026; el primer commit es la primera versión
> publicada, con todo lo hecho hasta ese momento.

## Qué hace

- **Explorar la biblioteca:** cada ítem de CAS y de Comprar y Construir con su miniatura, creador, categoría y edades,
  agrupado por archivo y carpeta, con búsqueda y filtros.
- **Combinar archivos** en merges nuevos o existentes, eligiendo qué copia se queda cuando dos archivos traen lo mismo.
- **Resolver conflictos:** encuentra las claves repetidas entre archivos y deja quedarse con una sola.
- **Instalar mods** desde `.zip`, `.rar`, `.7z` o sueltos: sugiere dónde va cada cosa, detecta actualizaciones y corrige
  los scripts que quedaron demasiado hondo.
- **Mover, extraer y quitar ítems** de un archivo sin perder las mallas y texturas que comparten con otros.
- **Tray:** qué CC usa cada familia guardada y cuál no usa nadie, para liberar espacio en bloque.
- **Visor 3D:** prendas, peinados, objetos (con sus colores y estados) y Sims completos de Tray, en WebGL escrito a mano.
- **Descubrir mods** de CurseForge con su API oficial, e instalarlos sin salir de la app.

## Cuidado con tus mods

- Antes de reescribir un archivo, el original se copia entero a `The Sims 4\Modshelf_Backups`, fuera de Mods.
- `Ctrl+Z` deshace cada operación, y se comprobó con SHA-256 que los archivos vuelven idénticos.
- Con Los Sims 4 abierto no se escribe nada: lo comprueban la interfaz y el backend de forma nativa (Win32).
- Los cambios se preparan completos antes de mover un solo archivo: si algo falla, no se toca nada.
- Toda ruta que llega por IPC, descompresión o restauración se valida y canonicaliza dentro de `Mods` o `Modshelf_Backups` (sin traversal, symlinks ni nombres reservados de Windows), y la interfaz corre bajo CSP estricta sin scripts inline.

## Con una colección real

Probado con 2.939 archivos y 110 GB de mods: 400.916 partes de CAS leídas al 99,9 %, agrupadas en 31.727 ítems y
13.176 objetos. Con la caché, la app se abre en unos 2,6 s; sin caché y con el disco frío se puede usar a los 6 s,
mientras termina de leer en segundo plano. El detalle de cada medición está en [detalles técnicos](docs/detalles-tecnicos.md).

## Estado

En desarrollo. Leer, ordenar, combinar, resolver conflictos, instalar y quitar ya funcionan sobre colecciones reales,
siempre con copia y deshacer. Faltan, entre otras cosas, los mapas de normales y las caderas en los Sims 3D, y un
instalador.

## Compilar

Necesita Windows 10/11 (WebView2) y [Rust](https://rustup.rs) estable.

```powershell
cargo build --release -p modshelf
.\target\release\modshelf.exe
cargo test --workspace
cargo clippy --workspace --all-targets
```

Para probar sin tocar la carpeta real: `$env:MODSHELF_MODS="C:\ruta\a\una\copia\Mods"` antes de abrir la app.

### Línea de comandos

`s4mod` inspecciona archivos `.package` sin modificarlos:

```powershell
.\target\release\s4mod.exe info  "ruta\al\archivo.package"
.\target\release\s4mod.exe list  "ruta\al\archivo.package" --type CASP
.\target\release\s4mod.exe extract "ruta\al\archivo.package" --type CASP --out .\salida --limit 5
.\target\release\s4mod.exe verify "C:\...\The Sims 4\Mods"
.\target\release\s4mod.exe items  "ruta\al\archivo.package"   # partes de CAS
.\target\release\s4mod.exe scan   "C:\...\The Sims 4\Mods" --cache indice.bin
```

## Estructura

| Crate | Qué hace |
|---|---|
| `crates/dbpf` | Lee y escribe el formato `.package` (DBPF 2.1): índice, recursos comprimidos (zlib y RefPack), partes de CAS, mallas, texturas y modelos |
| `crates/core` | Escanea Mods en paralelo, agrupa ítems y objetos, detecta conflictos, guarda la caché, instala y edita archivos con copia y deshacer, y lee Tray |
| `crates/cli` | `s4mod`, para probar todo desde la terminal |
| `crates/app` | La app de escritorio (Tauri 2): comandos IPC (`commands/`), protocolos custom (`protocols.rs`), estado (`state.rs`), integración Win32 (`win32.rs`) y visor 3D (`viewer.rs`) |
| `ui/` | Interfaz WebView2 vanilla (`index.html`, `styles/` con tokens OKLCH y `js/` en ES Modules nativos, sin bundler ni Node) |

## Licencia

[MIT](LICENSE). Los Sims 4 es una marca de Electronic Arts; este proyecto no está afiliado ni respaldado por EA.
