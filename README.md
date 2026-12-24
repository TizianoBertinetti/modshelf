<img src="crates/app/icons/logo.svg" width="72" alt="">

# Modshelf

![Windows](https://img.shields.io/badge/Windows-10%2F11-0078D6?logo=windows&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-Tauri%202-B7410E?logo=rust&logoColor=white)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-blue)](LICENSE)

**Un organizador para la carpeta Mods de Los Sims 4: ver qué tenés, ordenarlo y combinarlo sin romper nada.**

[Versiones](https://github.com/TizianoBertinetti/modshelf/releases) · [Documentación técnica](docs/TECNICA.md) · [Cambios](CHANGELOG.md) · [Reportar un problema](https://github.com/TizianoBertinetti/modshelf/issues)

![Biblioteca de Modshelf: miles de peinados con su miniatura, filtros por categoría, creador y edad](docs/capturas/biblioteca.webp)

## Por qué existe

Bajás un peinado, después diez, y un día la carpeta Mods tiene miles de archivos con nombres que no dicen nada. No sabés qué hay adentro, qué está repetido, qué usa tu familia ni cuál rompió el juego. La única forma de ver un vestido es abrir Los Sims y buscarlo.

Modshelf abre esos archivos y te muestra lo que traen: cada prenda, peinado y objeto con su foto. Y como nadie quiere arriesgar años de colección, guarda una copia antes de tocar algo y todo se deshace con `Ctrl+Z`, incluso después de cerrar la app.

## Qué hace

- **Ves lo que tenés,** por categoría, creador o edad, y girás en 3D una prenda o un Sim entero sin abrir el juego.
- **Encontrás lo repetido** y elegís cuál se queda.
- **Sabés qué usan tus familias guardadas** y qué no usa nadie, para liberar espacio sin adivinar.
- **Juntás muchos archivos en pocos,** que puede hacer que el juego cargue más rápido. También podés sacar de uno solo lo que no te gusta.
- **Encontrás el mod que rompe el juego:** un asistente va descartando la mitad cada vez, en lugar de probar uno por uno.
- **Instalás arrastrando** un `.zip`, `.rar`, `.7z` o archivos sueltos. Sugiere dónde va cada uno y avisa si actualiza algo que ya tenías.

![Visor 3D de Modshelf con un vestido, sus colores y opciones de pose](docs/capturas/visor-3d.webp)

## Instalar

Necesitás Windows 10 u 11 de 64 bits. Para abrir `.rar` hace falta [WinRAR](https://www.win-rar.com), y para `.7z`, WinRAR o [7-Zip](https://www.7-zip.org).

> [!IMPORTANT]
> Está en **beta** (0.1.x). Antes de usarla sobre una colección grande, guardá tu propia copia de la carpeta Mods.
> Las copias que hace Modshelf están en `The Sims 4\Modshelf_Backups`: si las borrás, esos cambios ya no se pueden deshacer.

**Todavía no hay una versión publicada.** Cuando salga va a estar en [Releases](https://github.com/TizianoBertinetti/modshelf/releases); hasta entonces hay que [compilarla](#compilar).

1. Bajá `Modshelf_<versión>_x64-setup.exe`. Para comprobar que es el original, abrí PowerShell en esa carpeta, escribí `Get-FileHash .\Modshelf_<versión>_x64-setup.exe` y compará el resultado con `SHA256SUMS.txt`.
2. Abrí el instalador; no pide permisos de administrador. Windows puede mostrar «Windows protegió su PC» porque el programa todavía no tiene firma digital. Si lo bajaste de acá, tocá **Más información → Ejecutar de todas formas**.
3. Cerrá Los Sims 4 y abrí Modshelf. Una visita guiada confirma tu carpeta Mods y te muestra qué tocar.

<details>
<summary><b>Cómo cuida tus mods</b></summary>

- Antes de reescribir, reemplazar o sacar un archivo, guarda el original en `The Sims 4\Modshelf_Backups`. Ordenar y desactivar solo mueven archivos.
- El **Historial** guarda los últimos 200 cambios y los deshace en orden, empezando por el último.
- Con el juego abierto no escribe nada.
- Las copias **no se borran solas** y pueden ocupar mucho: se limpian desde **Ajustes → Seguridad y copias**. Si las borrás, esos cambios ya no se pueden deshacer.
- Al desinstalar, `Modshelf_Backups` y `Modshelf_Desactivados` quedan como están. Si tenías mods desactivados, activalos antes.

</details>

<details>
<summary><b>Si algo no anda</b></summary>

En **Ajustes → Acerca de** tocá **Copiar diagnóstico** y pegalo en un [issue](https://github.com/TizianoBertinetti/modshelf/issues), con lo que hiciste y lo que pasó. No incluye rutas ni tu usuario, pero puede nombrar archivos de Mods: revisalo antes.

</details>

## Límites conocidos

- No se probó en Windows 10 ni con carpetas Mods sincronizadas en la nube.
- El catálogo de CurseForge todavía no está disponible: falta que aprueben la clave.
- Los Sims en 3D no muestran mapas de normales, caderas, cintura ni embarazo.
- Un `.package` no puede pasar de 4 GB, por el formato: si combinás más, se cancela y no cambia nada. Conviene no pasar de 500 MB.

## Cómo funciona

```mermaid
flowchart LR
    UI["Interfaz (JavaScript, WebGL 2)"] --> APP["App (Tauri 2)"] --> CORE["Lógica: escaneo, edición, historial"]
    CORE --> DBPF["Lector del formato .package"]
    CORE --> DISK[("Mods y copias")]
```

- **Lectura en dos fases.** Primero solo el índice de cada archivo, que alcanza para la lista y los conflictos; el resto, en segundo plano. Con 2.939 archivos y 110 GB en un disco mecánico, la app abre en unos 2,6 s con la caché armada.
- **Copia completa antes de reescribir,** en vez de guardar la diferencia. Hace simple y seguro deshacer, a cambio de más espacio en disco.
- **Visor 3D en WebGL 2 escrito a mano.** Menos dependencias, a cambio de más código propio.

El formato, los flujos y el resto de las decisiones y mediciones están en la [documentación técnica](docs/TECNICA.md).

## Compilar

Con [Rust](https://rustup.rs) estable; Node solo se usa en las pruebas de la interfaz:

```powershell
cargo build --release -p modshelf
$env:MODSHELF_MODS = "C:\ruta\a\una\copia\Mods"   # para no tocar la carpeta real
.\target\release\modshelf.exe
cargo test --workspace
node --test tests/ui/history.test.mjs tests/ui/tour.test.mjs
```

También hay una herramienta de consola, `s4mod`, que inspecciona archivos `.package` sin modificarlos.

## Privacidad y licencia

Sin cuentas, publicidad ni telemetría. Al abrir consulta en GitHub si hay una versión nueva; se apaga en **Ajustes → Acerca de**.

[MIT](LICENSE) © Tiziano Bertinetti. Bibliotecas de terceros en [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt). Proyecto independiente, sin relación con Electronic Arts ni Maxis.
