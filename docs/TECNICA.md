# Modshelf: documentación técnica

Estado descrito: versión 0.1.0. Las rutas son relativas a la raíz del repo.

## 1. Qué resuelve

Los Sims 4 carga mods desde una carpeta `Mods` llena de archivos `.package` (formato binario DBPF 2.1) y
`.ts4script`. Con miles de archivos no se sabe qué hay adentro, qué se pisa con qué ni qué se usa. Modshelf lee
esos archivos, agrupa sus recursos en ítems (prendas, peinados, objetos) y permite combinarlos, moverlos,
desactivarlos o limpiarlos, con copia del original e historial para deshacer.

Es una app de escritorio para Windows, para quien junta mucho contenido personalizado. No tiene servidor ni
cuentas. Vocabulario mínimo para leer el código:

| Término | Qué es |
|---|---|
| Recurso | Un bloque de datos dentro de un `.package`, identificado por tipo, grupo e instancia (`ResourceKey`) |
| CASP | Recurso que define una parte de CAS (el editor de Sims): una prenda en un color |
| Swatch | Cada color de una prenda. Varios CASP con la misma malla forman un solo ítem |
| OBJD | Recurso que define un objeto de Comprar y Construir |
| Merge | Un `.package` que junta el contenido de varios |
| Tray | Carpeta del juego con las familias, terrenos y habitaciones guardadas |
| `rel` | Ruta relativa a `Mods`, con `\` como separador. Es la identidad de un archivo en toda la app |

## 2. Mapa de componentes

Un workspace de Cargo con cuatro crates y una interfaz web sin paso de compilación.

```mermaid
flowchart TB
  subgraph UI["ui/ (WebView2, módulos ES nativos)"]
    APP["app.js: arranque y navegación"]
    VIEWS["explorer, ops, install, tray, mods, catalog, pages"]
    V3D["viewer3d.js, autothumb.js"]
  end
  subgraph HOST["crates/app (Tauri 2)"]
    CMD["commands/: 61 comandos IPC"]
    PROTO["protocols.rs, viewer.rs, sim.rs, pose.rs, game.rs"]
    ST["state.rs: AppState, hilos, validación de rutas"]
    W32["win32.rs"]
  end
  CORE["crates/core (s4core): escaneo, edición, historial, instalación, Tray"]
  DBPF["crates/dbpf: formato .package"]
  CLI["crates/cli (s4mod)"]
  DISK[("Mods, Tray, Modshelf_Backups, Modshelf_Desactivados")]
  DATA[("LOCALAPPDATA: caché, ajustes, registro")]
  NET["GitHub Releases y API de CurseForge"]

  APP --> CMD
  VIEWS --> CMD
  VIEWS -->|"thumb: y tray:"| PROTO
  V3D -->|"cas3d:"| PROTO
  CMD --> ST
  PROTO --> ST
  CMD --> CORE
  PROTO --> CORE
  PROTO --> DBPF
  CMD --> W32
  CLI --> CORE
  CLI --> DBPF
  CORE --> DBPF
  CORE --> DISK
  PROTO --> DISK
  ST --> DATA
  CMD --> NET
```

- **`crates/dbpf`** no sabe nada de carpetas Mods ni de interfaz. Abre un archivo leyendo solo cabecera e índice y
  carga cada recurso cuando se lo piden (`crates/dbpf/src/package.rs`). También escribe
  (`crates/dbpf/src/writer.rs`) y decodifica CASP, mallas, texturas, esqueletos y modelos.
- **`crates/core`** (se importa como `s4core`) tiene la lógica de negocio sin Tauri. Por eso casi todo lo que toca
  archivos se prueba sin abrir la app.
- **`crates/app`** (binario `modshelf`) valida lo que llega de la interfaz, administra el estado y expone comandos
  y protocolos.
- **`ui/`** es HTML, CSS y JavaScript sin bundler. `ui/js/state.js` guarda el estado compartido y un objeto `hooks`
  con funciones registradas por `ui/js/app.js`, para evitar imports circulares.
- **`crates/cli`** (`s4mod`) inspecciona archivos desde la terminal con las mismas bibliotecas.

## 3. Flujos principales

### 3.1 Abrir la app y leer la biblioteca

El objetivo es mostrar algo enseguida aunque haya 100 GB en un disco mecánico. Son tres pasos:

1. **Caché.** `boot()` en `ui/js/app.js` llama a `load_cached` (`crates/app/src/commands/library.rs`), que arma la
   biblioteca solo con la caché, sin tocar `Mods`. Se puede mirar y buscar; las acciones que escriben esperan.
2. **Primera fase.** `load_library` llama a `s4core::scan_quick` (`crates/core/src/lib.rs`). Recorre la carpeta y
   reutiliza de la caché todo archivo con el mismo tamaño y fecha. De los nuevos o cambiados lee solo cabecera e
   índice (`index_quick`, en `crates/core/src/index.rs`) y los marca `partial`. Eso alcanza para la lista y los
   conflictos. El avance viaja en el evento `scan-progress`.
3. **Segunda fase.** `start_details` (`crates/app/src/state.rs`) lee los ítems de los archivos parciales, de menor a
   mayor tamaño. La carpeta que el usuario abre pasa al frente con el comando `prioritize`. Los resultados se
   aplican en tandas, salen por `details-progress` y la caché se guarda cada 30 segundos: si se cierra la app, la
   próxima vez sigue desde ahí. Si el archivo cambió mientras tanto, `apply_details` descarta el resultado.

`index_package` agrupa los CASP por el conjunto de mallas que usan. Si no traen malla propia, agrupa por nombre y
tipo de prenda. Los objetos van uno por OBJD.

Un **conflicto** es una clave presente en más de un archivo. `find_conflicts` ordena todas las claves y agrupa por
conjunto de archivos. Texturas, mallas y miniaturas repetidas no cuentan (`IGNORED_FOR_CONFLICTS`), porque no
cambian qué versión de un ítem usa el juego.

### 3.2 Combinar archivos

Sirve de modelo para todas las operaciones que reescriben un `.package`.

1. El asistente de `ui/js/ops.js` pide `plan_merge`, que lee los índices y devuelve las claves repetidas agrupadas.
   El usuario elige qué copia gana en cada grupo.
2. `merge_files` (`crates/app/src/commands/edit.rs`) comprueba que el juego esté cerrado, traduce posiciones a
   rutas y valida el destino con `validate_target_in_mods`.
3. `s4core::edit::merge` (`crates/core/src/edit.rs`) escribe el resultado en `<destino>.modshelf-tmp` con
   `StreamWriter`. Copia los bytes ya comprimidos, recurso por recurso, sin descomprimir ni cargar todo en memoria.
4. Recién con el temporal completo mueve los originales a `Modshelf_Backups\<fecha UTC>\...` y renombra el
   temporal. Si un paso falla, los originales vuelven a su lugar.
5. `record_restore` (`crates/app/src/commands/history.rs`) anota el cambio en el historial.
6. La interfaz pide `refresh_files` con las rutas tocadas: se releen solo esos archivos y se recalculan conflictos.

Quitar ítems (`remove_items`), resolver conflictos (`drop_keys`) y mover ítems (`move_items`) siguen el mismo orden:
temporal, copia, renombrar. Al quitar un ítem salen solo los recursos que ningún otro ítem del archivo usa.

**Deshacer.** `ui/js/history.js` pide `history_check`; si el cambio es de otra sesión o los archivos cambiaron por
fuera, pide confirmación. Después llama a `history_undo` con el **número** del cambio, nunca con rutas.
`crates/core/src/history.rs` solo acepta el último cambio pendiente de esa carpeta, revalida cada ruta y ejecuta.
Lo que se saca de `Mods` al deshacer queda en `Modshelf_Backups` con el sufijo `.deshecho`.

### 3.3 Instalar mods

1. `prepare_install` (`crates/app/src/commands/install.rs`) descomprime en `datos\preparado`, fuera de `Mods`. Los
   `.zip` se leen con la crate `zip`; los `.rar` y `.7z` se delegan a WinRAR o 7-Zip si están instalados. Los
   `.package` y `.ts4script` sueltos se usan desde donde están.
2. Se indexa cada `.package` y se sugiere un destino, en este orden: donde ya hay un archivo con el mismo nombre
   (es una actualización); carpeta propia si la fuente trae un script; la carpeta con más ítems de esa categoría;
   una con el nombre del comprimido; la raíz de `Mods`.
3. El usuario confirma y `run_install` llama a `s4core::install::install` (`crates/core/src/install.rs`). Un script a
   más de una carpeta de profundidad se rechaza (`SCRIPT_MAX_DEPTH`), porque el juego no lo cargaría.
4. Si dos archivos de la misma tanda van al mismo lugar, el segundo entra como `nombre (2)`. Si algo falla, se
   deshace lo hecho hasta ahí.

Al igual que en la sección 3.2, cada archivo nuevo se copia primero a un temporal `.modshelf-tmp` y recién entonces se
mueve el original a la copia y se renombra; si algo falla, se borra el temporal y se deshace lo hecho.

## 4. Modelo de datos y dónde se guarda

En memoria, `Library` (`crates/core/src/lib.rs`) contiene `packages` (ruta e índice), `scripts` y `conflicts`. Cada
`PackageIndex` lleva tamaño, fecha, `items`, claves para conflictos y recursos sueltos por tipo. Los comandos
identifican archivos por su **posición** en `packages`, que solo vale hasta el próximo cambio de la biblioteca.

| Dónde | Archivo | Contenido |
|---|---|---|
| `%LOCALAPPDATA%\ar.modshelf.desktop\datos` | `indice-<carpeta>.bin` | Caché de índices (bincode, versión 4; convierte la 3) |
| | `ajustes.json` | Carpeta elegida, copia de miniaturas, clave de CurseForge |
| | `perfiles-<carpeta>.json` | Perfiles: qué archivos están desactivados |
| | `cincuenta-<carpeta>.json` | Búsqueda 50/50 en curso, para retomarla |
| | `pesos-<carpeta>.json` | Triángulos por prenda |
| | `miniaturas-<carpeta>.bin` y `.idx` | Copia opcional de miniaturas en el disco del sistema |
| | `catalogo-juego.bin` | Ropa del juego instalado |
| | `modshelf.log` y `modshelf.log.1` | Registro; rota al pasar 256 KB |
| | `preparado\`, `descargas\` | Temporales de instalación y de CurseForge |
| `The Sims 4\Modshelf_Backups` | `AAAA-MM-DD_HHMMSS\...` | Originales, una carpeta por cambio, hora UTC |
| | `historial.json` | Hasta 200 cambios por carpeta `Mods` |
| `The Sims 4\Modshelf_Desactivados` | misma ruta relativa que en `Mods` | Mods desactivados |
| WebView2 | `localStorage`, IndexedDB | Apariencia, idioma y miniaturas generadas en 3D |

`<carpeta>` es un hash de la ruta de `Mods` (`folder_tag`, en `crates/app/src/state.rs`): una copia de prueba no
pisa los datos de la carpeta real.

El historial guarda **cómo volver**, no qué se hizo. La enumeración `Action` tiene tres formas: `Restore` (devolver
copias y sacar lo creado), `Organize` (movimientos inversos) y `Enabled` (activar o desactivar). Cada entrada anota
tamaño y fecha de los archivos tal como los dejó, para detectar cambios hechos por fuera.

## 5. Protocolos y contratos

La app no abre puertos. La interfaz se comunica con el backend por IPC de Tauri y por tres protocolos propios.

**Comandos IPC.** Se registran en `crates/app/src/main.rs` y se invocan con `TAURI.core.invoke`. Los nombres van en
`snake_case` y los campos de los DTO en `camelCase`. Los errores llegan como un texto listo para mostrar.

| Módulo en `crates/app/src/commands/` | De qué se ocupa |
|---|---|
| `library.rs` | Cargar, refrescar, priorizar |
| `edit.rs` | Quitar, combinar, resolver, mover, Sims al azar, espacio libre |
| `install.rs` | Preparar, instalar, descartar |
| `organize.rs` | Proponer y aplicar un orden en carpetas |
| `mods_state.rs` | Activar, perfiles, copias exactas, asistente 50/50 |
| `history.rs` | Historial, copias, registro, diagnóstico |
| `tray.rs`, `meshes.rs` | Familias y atuendos; mallas faltantes y peso de los modelos |
| `catalog.rs`, `settings.rs`, `update.rs` | CurseForge y Descargas; ajustes; actualizaciones |

**Eventos del backend:** `scan-progress`, `details-progress`, `remove-progress`, `thumbs-progress` y `thumbs-done`.

**Protocolos.** En la interfaz se piden como `http://<nombre>.localhost/...`:

| Ruta | Devuelve |
|---|---|
| `thumb.localhost/<p>/<tipo>/<grupo>/<instancia>[?alpha]` | Miniatura, o su máscara de transparencia |
| `thumb.localhost/game/<instancia>` | Miniatura de ropa del juego |
| `tray.localhost/<archivo>[?alpha]` | Foto de Tray decodificada |
| `cas3d.localhost/mesh/<p>/<T>/<G>/<I>[/<lod>]` | Mallas en binario |
| `cas3d.localhost/tex`, `ntex` o `stex`, misma clave | Textura principal, de relieve o de brillo, en PNG |
| `cas3d.localhost/obj`, `otex<n>`, `osw`, `ost` | Mallas, texturas, colores y estados de un objeto |
| `cas3d.localhost/pose/<esqueleto>/<forma>/...` | Las mismas mallas, con pose y forma del Sim |
| `cas3d.localhost/skin/<familia>/<sim>/<atuendo>` | Piel compuesta del Sim |
| `cas3d.localhost/base`, `gmesh`, `gtex`, `swatches`, `lods` | Piezas del juego y metadatos |

El binario de mallas empieza con `SVM1`, la cantidad de mallas (`u32`) y, por malla, cantidad de vértices y de
índices, posiciones, normales, UV e índices, todo en little endian. Lo escribe `encode` en
`crates/app/src/viewer.rs` y lo lee `parseMeshes` en `ui/js/viewer3d.js`: si cambia uno, cambia el otro.

**Biblioteca por columnas.** `LibraryDto` (`crates/app/src/dto.rs`) manda los ítems como una lista por campo, con
diccionarios para los textos repetidos. `unpackItems` (`ui/js/state.js`) los rearma. Agregar un campo obliga a tocar
los dos lados.

**Variables de entorno:**

| Variable | Efecto |
|---|---|
| `MODSHELF_MODS` | Usa esa carpeta en vez de la real. Es la forma segura de probar |
| `MODSHELF_DOWNLOADS` | Reemplaza la carpeta Descargas |
| `MODSHELF_GAME` | Reemplaza la instalación del juego, que si no sale del registro de Windows |
| `MODSHELF_CF_KEY` | **Al compilar**, incluye una clave de CurseForge en el binario |

## 6. Concurrencia y manejo de errores

**Hilos.** Los comandos con disco pesado corren en `spawn_blocking` a través de `blocking`
(`crates/app/src/error.rs`). El escaneo y la segunda fase usan tantos hilos como núcleos, con tope de 8 (`default_workers`). Los tres
protocolos comparten un `WorkerPool` de 8 hilos con cola sin límite (`crates/app/src/state.rs`).

**Estado.** `AppState` es un conjunto de `Mutex`, uno por recurso. Los comandos copian lo que necesitan y sueltan el
bloqueo antes de leer disco. Una excepción es `refresh_files`: saca la biblioteca del `Mutex` mientras relee, así
que otro comando en ese lapso puede responder «Todavía no se escaneó Mods». La segunda fase contempla ese caso y
espera con los resultados en la mano.

**Archivos abiertos.** `AppState.open` mantiene `.package` abiertos para servir miniaturas, con un candado por
archivo: leer uno no hace esperar a los demás. Hay que vaciarlo antes de
reemplazar archivos: en Windows un archivo abierto puede impedir el movimiento, y las claves del mapa son
posiciones que dejan de valer.

**Un solo proceso.** `tauri_plugin_single_instance` se registra primero: una segunda copia solo trae al frente la
ventana existente. Así no hay dos procesos escribiendo en `Mods`, la caché o el historial.

**Errores.** `AppError` unifica los del backend. Al serializarse para la interfaz también queda en el registro, y un
gancho de pánico anota las caídas. Un `.package` ilegible no frena el escaneo: su error queda en
`PackageIndex.error`. En las operaciones de a muchos archivos (`remove_items_bulk`, `set_random`) el que falla se
informa y se sigue con los demás; el juego se vuelve a comprobar antes de cada uno.

**Si el historial no se puede guardar,** el cambio sigue hecho y las copias existen. La interfaz lo detecta comparando
el último número y avisa (`recorded`, en `ui/js/history.js`).

## 7. Seguridad y privacidad

Se consideran no confiables los comprimidos, los `.package`, el contenido de `historial.json` y lo que manda la
interfaz.

- **Rutas:** `is_safe_rel_path` rechaza `..`, unidades, caracteres inválidos y nombres reservados de Windows.
  `validate_target_in_mods` además recorre cada tramo y rechaza enlaces o salidas de la raíz.
- **Comprimidos:** se rechazan enlaces y rutas peligrosas, con tope de 8 GB descomprimidos. En `.zip` el tope se
  controla con el tamaño declarado antes de extraer y se corta si una entrada trae más bytes de los declarados; en
  `.rar` y `.7z`, recién después de extraer.
- **Juego abierto:** `ensure_game_closed` busca `TS4_x64.exe` antes de escribir. La interfaz también deshabilita los
  botones, pero la garantía es la del backend. Es una comprobación al empezar, no un bloqueo.
- **Interfaz:** la CSP de `crates/app/tauri.conf.json` no permite scripts inline ni externos. La ventana tiene solo
  `core:default` y `dialog:allow-open` (`crates/app/capabilities/default.json`). La descripción HTML de CurseForge se
  convierte a texto.
- **Enlaces:** `open_url` abre solo HTTPS de una lista de sitios (`crates/app/src/catalog.rs`).
- **Registro:** `sanitize` (`crates/app/src/log.rs`) reemplaza las rutas personales antes de escribir. El diagnóstico
  no lleva rutas ni usuario, pero puede nombrar archivos de `Mods`.
- **Red:** solo hay dos destinos, GitHub (buscar versión nueva al abrir; se puede apagar) y CurseForge (si hay
  clave), más las imágenes de `forgecdn.net`. Las descargas de CurseForge validan el dominio de confianza en la URL
  inicial y en cada redirección (hasta 6 saltos), sin límite global de tiempo (30 s de conexión, 60 s por lectura) y
  con tope de 2 GB. No hay telemetría.
- **Clave de CurseForge:** queda sin cifrar en `ajustes.json`. No vuelve a la interfaz.

## 8. Decisiones técnicas

| Decisión | Alternativa | Qué se paga |
|---|---|---|
| Copiar los recursos ya comprimidos al combinar | Descomprimir y recomprimir | No se achica nada: el merge hereda la compresión de cada origen |
| Copia completa del original antes de reescribir | Guardar solo la diferencia | Mucho disco. Las copias no se borran solas |
| Leer en dos fases | Leer todo antes de mostrar | Hay archivos `partial`, y cada función tiene que contemplarlos |
| Invalidar la caché por tamaño y fecha | Hash del contenido | No detecta un cambio que conserve ambos valores |
| Deshacer en orden estricto | Deshacer cualquier cambio | Para llegar a uno viejo hay que deshacer o quitar de la lista los nuevos |
| Desactivar moviendo a una carpeta hermana | Renombrar la extensión en el lugar | Al desinstalar, los mods desactivados quedan fuera de `Mods` |
| Ítems por columnas en el IPC | Un objeto por ítem | Un contrato menos legible, repetido en Rust y JavaScript |
| Hasta 8 hilos (según núcleos) en cualquier disco | 2 hilos en discos mecánicos | Se midió: 37 s con 8 contra 40 s con 2 para 5,5 GB; 16 empeora |
| WebGL 2 escrito a mano | Una biblioteca 3D | Más código propio (`ui/js/viewer3d.js`) para mantener |
| Interfaz sin bundler | Framework con compilación | Sin tipos ni componentes; el HTML se arma con plantillas y hay que escapar con `esc()` |
| Inglés por diccionario sobre el texto en castellano | Claves de traducción | Cambiar un texto en castellano rompe su traducción sin avisar (`ui/js/i18n.js`) |

## 9. Rendimiento

Mediciones sobre una colección real de 2.939 archivos en un disco mecánico, tomadas en versiones anteriores (no se
repitieron tras los cambios posteriores).

| Qué | Resultado |
|---|---|
| Abrir con caché | Visible en 2,6 s; revisión completa a los 3,6 s |
| Abrir sin caché, disco frío | Usable a los 5,9 s; todos los ítems a los 12,4 min |
| Lo mismo antes de las dos fases | 15 min con la app bloqueada |
| Refresco después de un cambio | 0,7 s (antes, entre 1,0 y 1,2 s) |
| Tamaño de la biblioteca en el IPC | De 18,5 MB a 7,8 MB con el envío por columnas |
| Partes de CAS leídas | 400.916, al 99,9 %; agrupadas en 31.727 ítems, más 13.176 objetos |
| Primera copia de miniaturas | 20.752 miniaturas, 272,5 MB, 113 s |
| Leer Tray (180 familias) | De 0,35 a 0,7 s en caliente; unos 7 s en frío |

El límite en frío es el disco. En los merges de CAS los CASP están repartidos por todo el archivo, así que
indexarlos cuesta casi lo mismo que leerlos completos. Para medir la apertura: `modshelf.exe --time-open`.

## 10. Pruebas

Hay 125 pruebas de Rust, 7 de ellas ignoradas por defecto porque necesitan archivos reales, el juego o una clave.
La interfaz tiene 11 más (7 de historial y 4 de visita guiada). Son conteos del código: **la suite no se ejecutó**.

| Dónde | Cubre |
|---|---|
| `crates/dbpf` | Ida y vuelta de escritura y lectura, límite de 4 GB, compresión e índices dañados, CASP, mallas, texturas |
| `crates/core` | Combinar, mover, quitar, fallos a mitad de camino, historial alterado o dañado, zip malicioso, enlaces, caché vieja |
| `crates/app` | Nombres reservados, origen CORS, redirecciones de CurseForge, limpieza del registro, JSON dañados, índice de recursos de Mods, prioridades, copia de miniaturas |
| `tests/ui/history.test.mjs` | La secuencia de deshacer de la interfaz, con un backend simulado |
| `tests/ui/tour.test.mjs` | Avance, saltos y ubicación de tarjetas de la visita guiada |

**Sin pruebas automáticas:** los comandos IPC como tales (`crates/app/src/commands/` no tiene ninguna),
`crates/app/src/viewer.rs`, la CLI y toda la interfaz salvo el historial y la visita guiada. Tampoco hay pruebas
de punta a punta con la ventana abierta. El CI (`.github/workflows/ci.yml`) corre las pruebas de Rust, Clippy sin
avisos y las dos pruebas de la interfaz en Windows, igual que `scripts/empaquetar.ps1`.

## 11. Compilar, empaquetar y publicar

Hace falta Windows 10 u 11 con WebView2 y Rust estable. Node solo se usa para las pruebas de la interfaz y los avisos
de licencias.

```powershell
$env:MODSHELF_MODS = "C:\ruta\a\una\copia\Mods"   # nunca probar contra la carpeta real
cargo run -p modshelf
cargo test --workspace
cargo clippy --workspace --all-targets
node --test tests/ui/history.test.mjs tests/ui/tour.test.mjs
```

`scripts/empaquetar.ps1` arma el instalador NSIS por usuario y lo deja en `dist\` con sus SHA-256 y notas:

1. Toma la versión de `Cargo.toml`, que es la única fuente, y exige su sección en `CHANGELOG.md`.
2. Corre pruebas y lint, y regenera `THIRD-PARTY-NOTICES.txt` con `scripts/licencias.mjs`.
3. Compila sin la clave de firma ni la de CurseForge en el entorno, y se frena si el `.exe` contiene la carpeta del
   usuario.
4. Con `TAURI_SIGNING_PRIVATE_KEY` genera además la firma y el `latest.json` del actualizador. Sin ella, el
   instalador sale sin firmar y la app no ofrece esa versión.

Un tag `v<versión>` ejecuta `.github/workflows/release.yml`, que deja una Release en **borrador**; se publica a mano.
La firma del actualizador no es Authenticode: sin certificado de código, SmartScreen avisa igual.

## 12. Cómo hacer cambios frecuentes

- **Una operación nueva que escribe en `Mods`:** lógica y pruebas en `crates/core/src/edit.rs` (temporal, copia,
  renombrar, vuelta atrás). En el comando: `ensure_game_closed`, validar rutas, vaciar `state.open`, ejecutar con
  `blocking` y anotar con `record_restore`. Registrarlo en `crates/app/src/main.rs`. En la interfaz, marcar el botón con
  `data-write` y llamar a `recorded()` y `refreshFiles`.
- **Un campo nuevo por ítem:** `Item` y `fill` en `crates/core/src/index.rs`, subir `CACHE_VERSION` en
  `crates/core/src/lib.rs` (bincode no tolera cambios de estructura), `crates/app/src/dto.rs` y `unpackItems`.
- **Otro tipo de textura:** `decode_texture` en `crates/dbpf/src/texture.rs`.
- **Un texto de interfaz:** escribirlo en castellano y sumar la entrada en `ui/js/i18n.js`.

## 13. Limitaciones y deuda conocida

- Solo Windows; en Windows 10 y con `Mods` sincronizada en la nube no se probó.
- El catálogo de CurseForge necesita una clave que todavía no está aprobada.
- Los Sims en 3D no muestran mapas de normales, caderas, cintura ni embarazo. Las texturas RLES no se leen.
- Deshacer depende de las copias: si se borran, esos cambios no vuelven.
- **Límite de 4 GB por `.package`:** el formato DBPF guarda posiciones de 32 bits; `end_of` (`crates/dbpf/src/writer.rs`)
  comprueba el tope y devuelve `Error::TooLarge` sin tocar los originales. La interfaz recomienda no pasar de 500 MB.
- **Historial:** se anota después del cambio. Un corte justo en el medio deja las copias, pero sin entrada para
  deshacer.
- **Ajustes, perfiles y 50/50 dañados:** se escriben de forma atómica con `s4core::write_atomic`, pero si un JSON se
  daña en disco, `read_json` (`crates/app/src/state.rs`) lo aparta como `<nombre>-dañado-<fecha>.json`, lo anota en el
  registro y vuelve a los valores por defecto sin aviso en pantalla.

## 14. Mapa del repo

```text
Cargo.toml                  workspace, versión y dependencias comunes
crates/dbpf/src/            package, writer, compression: el contenedor
                            casp, geom, model, texture, lrle, rig, bond, dmap, tone, stbl: los recursos
crates/core/src/            lib, index: escaneo, caché y conflictos
                            edit, install, organize, disable: cambios en Mods
                            history, backups: deshacer y copias
                            tray, bisect, names: familias, asistente 50/50, nombres
crates/app/src/             main, state, error, log, win32, dto: base de la app
                            protocols, viewer, sim, pose, game, thumbs: imágenes y 3D
                            catalog: CurseForge y Descargas
                            commands/: comandos IPC
crates/cli/src/main.rs      s4mod
ui/index.html, ui/js/       interfaz (app.js es la entrada)
ui/styles/                  tokens, base, vistas y páginas
tests/ui/                   pruebas de la interfaz (deshacer y visita guiada)
scripts/                    empaquetado y licencias
.github/workflows/          CI y Release
```

Orden sugerido de lectura: `crates/core/src/lib.rs`, `crates/core/src/edit.rs`, `crates/app/src/state.rs`,
`crates/app/src/commands/edit.rs` y `ui/js/app.js`.
