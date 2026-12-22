<img src="crates/app/icons/logo.svg" width="72" alt="">

# Modshelf

![Rust](https://img.shields.io/badge/Rust-Tauri%202-B7410E?logo=rust&logoColor=white)
![Windows](https://img.shields.io/badge/Windows-10%2F11-0078D6?logo=windows&logoColor=white)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-blue)](LICENSE)

**Un organizador para la carpeta Mods de Los Sims 4: ver qué tenés, ordenarlo y combinarlo sin romper nada.**

Quien junta mucho CC termina con miles de archivos `.package` que no se pueden abrir ni revisar: no se sabe qué hay
adentro, qué se pisa con qué ni qué se usa. Modshelf lee el formato binario de esos archivos y muestra cada prenda,
peinado y objeto con su miniatura, para ordenarlos, combinarlos y limpiar lo que sobra. Los cambios en tus mods se
anotan en un historial y se deshacen con `Ctrl+Z`, también después de cerrar la app.

Proyecto independiente, sin relación con Electronic Arts ni Maxis. Está en **beta** (0.1.x): antes de usarlo sobre
una colección grande, guardá tu propia copia de la carpeta Mods.

## Requisitos

- Windows 10 u 11 de 64 bits (desarrollado y probado en Windows 11; esta versión no se probó en Windows 10).
- WebView2, que ya viene con Windows 11 y con los Windows 10 actualizados. Si falta, el instalador lo baja (necesita internet).
- Para instalar mods comprimidos en `.rar` hace falta [WinRAR](https://www.win-rar.com); para `.7z`, WinRAR o
  [7-Zip](https://www.7-zip.org). Los `.zip`, `.package` y `.ts4script` no necesitan nada.

## Descargar e instalar

1. Entrá a [la última Release](https://github.com/TizianoBertinetti/modshelf/releases/latest) y bajá
   `Modshelf_<versión>_x64-setup.exe`. Si la página no muestra ninguna, todavía no hay versiones publicadas.
2. Abrí el instalador. Como **todavía no está firmado** con un certificado de código, SmartScreen puede mostrar
   «Windows protegió su PC»: tocá **Más información** → **Ejecutar de todas formas**. Hacelo solo si lo bajaste de
   este repositorio.
3. Si querés comprobar la descarga, compará el resultado de este comando con `SHA256SUMS.txt` de la Release:

   ```powershell
   Get-FileHash .\Modshelf_0.1.0_x64-setup.exe -Algorithm SHA256
   ```

4. Seguí el instalador (español o inglés, según tu Windows). Se instala para tu usuario, sin permisos de administrador.

## Primer uso

1. Cerrá Los Sims 4: con el juego abierto se puede mirar, pero no se cambia nada.
2. La bienvenida (3 pasos) busca tu carpeta Mods; si no es la correcta, elegila ahí o en **Ajustes → Carpetas**.
3. La primera lectura puede tardar con colecciones grandes; la app se puede usar mientras tanto.
4. Probá un cambio chico (desactivar un archivo) y deshacelo con `Ctrl+Z` para ver cómo funciona.

## Qué hace

- **Explorar la biblioteca:** cada ítem de CAS y de Comprar y Construir con su miniatura, creador, categoría y edades,
  agrupado por archivo y carpeta, con búsqueda y filtros.
- **Combinar archivos** en merges nuevos o existentes, eligiendo qué copia se queda cuando dos archivos traen lo mismo.
- **Resolver conflictos:** encuentra las claves repetidas entre archivos y deja quedarse con una sola.
- **Instalar mods** desde `.zip`, `.rar`, `.7z` o sueltos: sugiere dónde va cada cosa, detecta actualizaciones y corrige
  los scripts que quedaron demasiado hondo. Si dos archivos de la misma tanda van al mismo lugar, el segundo entra como
  `nombre (2)` en vez de pisar al primero.
- **Mover, extraer y quitar ítems** de un archivo sin perder las mallas y texturas que comparten con otros.
- **Tray:** qué CC usa cada familia guardada y cuál no usa nadie, para liberar espacio en bloque.
- **Visor 3D:** prendas, peinados, objetos (con sus colores y estados) y Sims completos de Tray, en WebGL escrito a mano.
- **Descargas:** muestra lo nuevo que llega a tu carpeta Descargas, listo para instalar.
- **Catálogo de CurseForge (todavía no disponible):** la app lo soporta, pero está pendiente de que CurseForge apruebe
  la clave. Solo funciona si cargás una clave propia de su API.

## Cuidado con tus mods

- Antes de reescribir, reemplazar o sacar un archivo, el original se guarda en `The Sims 4\Modshelf_Backups`, fuera
  de Mods. Ordenar en carpetas y desactivar solo **mueven** archivos (no hacen copia): quedan anotados para volver atrás.
  Si en una misma instalación vienen dos archivos con igual nombre y destino, el segundo no reemplaza al primero: se
  instala como `nombre (2)`.
- El **Historial** se guarda en disco (los últimos 200 cambios, separados por carpeta Mods) y se deshace en orden,
  empezando por el último. Si el cambio es de una sesión anterior o sus archivos cambiaron por fuera, primero pide
  confirmación. Lo que se saca de Mods al deshacer queda en `Modshelf_Backups`. Si algo no se puede deshacer, la app lo
  dice y el cambio queda en la lista.
- Las copias **no se borran solas**. En **Ajustes → Seguridad y copias** ves cuánto ocupan y podés borrar las de más
  de 30 días o todas, con confirmación. Con colecciones grandes pueden ocupar mucho.
- Con Los Sims 4 abierto no se escribe nada: lo comprueban la interfaz y el backend.
- Cada archivo nuevo se arma completo antes de mover el original: si falla, ese archivo queda como estaba.
- Toda ruta que llega por IPC, de un comprimido o del historial se valida dentro de sus carpetas (sin traversal,
  symlinks ni nombres reservados de Windows), y la interfaz corre bajo CSP sin scripts inline.
- Se abre una sola ventana de Modshelf a la vez.

## Limitaciones

- Solo Windows. El instalador no está firmado.
- Deshacer depende de las copias: si las borrás (o las borra otro programa), esos cambios ya no se pueden deshacer.
- El catálogo de CurseForge no está activo sin clave, y Modshelf no compara tus mods instalados contra CurseForge: solo
  reconoce una actualización cuando instalás un archivo con el mismo nombre.
- Los Sims 3D todavía no muestran mapas de normales ni caderas.
- No se probó con carpetas Mods sincronizadas en la nube (OneDrive y similares).

## Datos y privacidad

- Modshelf no tiene cuentas, publicidad ni telemetría.
- Al abrir consulta la última Release en GitHub para avisarte si hay una versión nueva. No manda datos tuyos (GitHub
  ve tu IP, como con cualquier descarga), se apaga en **Ajustes → Acerca de** y sin conexión no molesta.
- El catálogo de CurseForge, si cargás una clave, consulta los servidores de CurseForge. La clave se guarda **sin
  cifrar** en `ajustes.json`, en tu PC.
- Ajustes, caché y registro de errores quedan en `%LOCALAPPDATA%\ar.modshelf.desktop`. Las copias y los mods
  desactivados, en `The Sims 4\Modshelf_Backups` y `The Sims 4\Modshelf_Desactivados`.
- Al desinstalar, esas dos carpetas de `The Sims 4` quedan como están: si tenías mods desactivados, activalos antes o
  movelos a mano.

## Reportar un problema

1. En **Ajustes → Acerca de** tocá **Copiar diagnóstico**. Incluye versión, datos generales y últimos errores, sin
   rutas de tu PC ni tu nombre de usuario. Puede nombrar archivos de Mods: revisalo antes de publicarlo.
2. Abrí un [issue](https://github.com/TizianoBertinetti/modshelf/issues) contando qué hiciste, qué esperabas y qué
   pasó, y pegá el diagnóstico.

Los cambios de cada versión están en [CHANGELOG.md](CHANGELOG.md).

## Con una colección real

Probado con 2.939 archivos y 110 GB de mods: 400.916 partes de CAS leídas al 99,9 %, agrupadas en 31.727 ítems y
13.176 objetos. Con la caché, la app se abre en unos 2,6 s; sin caché y con el disco frío se puede usar a los 6 s,
mientras termina de leer en segundo plano.

## Compilar

Necesita Windows 10/11 (WebView2) y [Rust](https://rustup.rs) estable.

```powershell
cargo build --release -p modshelf
.\target\release\modshelf.exe
cargo test --workspace
cargo clippy --workspace --all-targets
node --test tests/ui/history.test.mjs
```

El instalador se arma con `scripts\empaquetar.ps1` (necesita `cargo install tauri-cli` y Node); deja todo en `dist\`.
Con la variable `TAURI_SIGNING_PRIVATE_KEY` deja además la firma y el `latest.json` que usa el actualizador; sin ella, el
instalador sale sin firmar. Un tag `v<versión>` arma lo mismo en GitHub y deja la release en borrador.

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

[MIT](LICENSE). Las bibliotecas incluidas y sus licencias están en [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt);
los dos archivos van dentro de la instalación. Los Sims 4 es una marca de Electronic Arts; este proyecto no está
afiliado ni respaldado por EA.
