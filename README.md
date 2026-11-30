<img src="crates/app/icons/logo.svg" width="72" alt="">

# Modshelf

Organizador de mods y CC para Los Sims 4. Proyecto independiente, sin relación con Electronic Arts ni Maxis.

Herramienta en Rust para inspeccionar, combinar y ordenar mods y CC de Los Sims 4.

> **Historial:** se desarrolló sin control de versiones hasta noviembre de 2026; el primer commit es la primera versión
> publicada, con todo lo hecho hasta ese momento.

## Estado

**Etapa 1 (lista):** lectura y escritura de archivos `.package` (formato DBPF 2.1).
**Etapa 2 (lista, solo lectura):** app Modshelf con tus mods reales: ítems agrupados, miniaturas y claves repetidas.

| Crate | Qué hace |
|---|---|
| `crates/dbpf` | Lee la cabecera y el índice, descomprime recursos (zlib y RefPack), lee partes de CAS (CASP v26 a v52) y escribe `.package` nuevos copiando los datos sin recomprimir. |
| `crates/core` | Escanea Mods en paralelo, agrupa los CASP en ítems por malla compartida (cada swatch es un CASP), arma objetos (OBJD + COBJ), detecta claves repetidas entre archivos y guarda un índice en caché (`%LOCALAPPDATA%\Modshelf\indice.bin`). |
| `crates/cli` | Binario `s4mod` para probar todo desde la terminal. |
| `crates/app` | App de escritorio (Tauri 2, WebView2). La interfaz es `ui/index.html`, adaptada del prototipo Modshelf v2. |

**Etapa 3 (en curso): escritura.**

**Combinar archivos** (asistente de 3 pasos: archivos, destino nuevo o merge existente, recursos repetidos):
- antes de escribir se leen solo los índices y se agrupan las claves repetidas por conjunto de archivos; en cada grupo elegís qué copia se queda (por defecto, la del archivo más nuevo);
- el merge se arma copiando recurso por recurso de todos los archivos, sin recomprimir;
- los archivos combinados salen de Mods a `Modshelf_Backups`; `Ctrl+Z` los devuelve tal cual y saca el merge (probado con SHA-256).

**Resolver conflictos** (vista Claves repetidas):
- `Conservar este` en un grupo: los demás archivos pierden las claves repetidas y, si eran ítems completos, también las mallas y texturas que solo usaban esos ítems;
- `Conservar el más nuevo` en lote, solo para grupos donde todos los archivos son merges (`Merged_…`): entre mods sueltos la superposición puede ser a propósito (parches, reemplazos por defecto);
- todos los archivos se preparan antes de mover nada: si uno falla, no se toca ninguno; si uno queda vacío, sale de Mods;
- `Ctrl+Z` deja todo como estaba (probado con SHA-256).

**Instalar mods** (Instalar, `Ctrl+I`, o soltando archivos sobre la ventana):
- acepta `.zip` (se lee directo), `.rar` y `.7z` (con WinRAR o 7-Zip instalados), `.package`, `.ts4script` y carpetas; se descomprime en una carpeta temporal fuera de Mods que se borra al terminar;
- rutas peligrosas dentro de un comprimido (`..`, absolutas) se rechazan, y hay un límite de 8 GB descomprimidos;
- destino sugerido: si ya hay un archivo con el mismo nombre en Mods es una **actualización** (va al mismo lugar y el viejo a la copia); los mods con script van a su propia carpeta a un nivel de Mods; el CC va a la carpeta donde ya tenés más ítems de esa categoría;
- un `.ts4script` a más de una carpeta de profundidad no se puede instalar hasta corregirlo (botón Corregir);
- leeme, imágenes y demás no se instalan;
- `Ctrl+Z` saca lo instalado, devuelve lo reemplazado y borra las carpetas que quedaron vacías.

**Mover y extraer ítems** (botones de la selección, el detalle, o arrastrando ítems a un archivo del árbol):
- el ítem sale del origen con lo que solo él usa; lo que comparte con ítems que se quedan se copia al destino y también queda en el origen;
- si el destino ya tiene una clave, se queda la suya;
- `Extraer` crea un `.package` nuevo en la misma carpeta;
- `Ctrl+Z` deja los dos archivos como estaban (probado con SHA-256).

**Quitar ítems de un archivo**:
- se borran solo los recursos que ningún otro ítem del archivo usa (mallas y texturas compartidas se quedan; el tuning suelto también);
- el archivo nuevo se escribe al lado con otra extensión y se copia recurso por recurso, sin cargarlo entero en memoria;
- el original se mueve completo a `The Sims 4\Modshelf_Backups\<fecha>\…`, fuera de Mods;
- `Ctrl+Z` lo devuelve tal cual (probado: mismo SHA-256);
- con Los Sims 4 abierto no se escribe nada (lo comprueban la interfaz y el backend);
- botón para borrar `localthumbcache.package` después de los cambios.



Para probar sin tocar la carpeta real: `$env:MODSHELF_MODS="C:\ruta\a\una\copia\Mods"` antes de abrir la app (las copias y la caché de miniaturas se buscan en la carpeta de arriba).

Resultados sobre la colección real (2939 archivos, 110 GB): 400.916 CASP leídos byte a byte al 99,9 %, agrupados en 31.727 ítems de CAS y 13.176 objetos, 46 % con miniatura propia. Escaneo completo en 2 a 4 s con la caché del sistema caliente; desde la caché de Modshelf, menos de medio segundo.

Lo que no documenta s4pi y se midió sobre archivos reales (CASP):
- v46 en adelante: 8 bytes más en el bloque de sliders y 1 byte antes de `sortLayer`;
- v50: 2 bytes antes de la lista de flags; v51 y v52: 14 bytes;
- v49 a v51: 1 byte al final; v52: 2 bytes.

## Visor 3D

En el detalle de cada prenda, peinado o accesorio, "Ver en 3D" muestra su malla con la textura principal; se gira arrastrando, la rueda acerca y doble clic centra. Se puede cambiar de swatch.

- `dbpf::parse_casp` ahora guarda los niveles de detalle (LOD) y qué entradas de su lista son la textura difusa, la de sombra, la normal y la especular. `best_meshes()` da las mallas del LOD 0.
- `dbpf::parse_geom` lee la malla (posición, normal, primer juego de UV y triángulos). En el juego la GEOM viene dentro de un contenedor RCOL; se desenvuelve primero.
- `dbpf::decode_texture` pasa a RGBA: DDS (DXT1/3/5 y sin comprimir), DST1/DST5 (DXT con los bloques barajados por partes) y RLE2 (DXT5 por tramos). LRLE y RLES todavía no.
- La app sirve los datos por `http://cas3d.localhost/{swatches,mesh,tex}/<archivo>/<T>/<G>/<I>`: la malla en un binario simple y la textura como PNG achicado a 1024 de ancho.
- El visor es WebGL 2 escrito a mano (sin librerías): luz principal, de relleno y de borde, transparencia por recorte para el pelo, dos caras.
- Cuerpo base: debajo de la prenda se muestran la cabeza, el torso, las piernas y los pies desnudos del juego (`yf`, `ym`, `cu` niños, `pu` niños pequeños e `iu` bebés, según edad y género), sin la pieza que reemplaza la prenda, en un color de piel parejo. La ropa del cuerpo (enteros, torso, piernas, calzado) se pinta sobre ese color: lo transparente de su textura es piel, no un hueco (así se ven los brazos y piernas que trae la malla de la prenda). Se buscan en `Data\Client\ClientDeltaBuild*`/`ClientFullBuild*` de la instalación (ruta del registro, o `MODSHELF_GAME`) y quedan en memoria. Los Sims de Tray usan el esqueleto de su edad (`auRig`, `cuRig`, `puRig`, `iuRig`). `s4mod find-casp <paquetes> --name <texto>` sirve para buscar partes del juego por nombre.

Medido con merges reales: de 1.240 CASP de ropa, 1.225 con malla y 1.240 con textura legibles; de 1.501 de pelo, 1.274 y 1.359. Los que fallan son en su mayoría maquillaje y detalles de piel (no tienen malla) o usan mallas de otro archivo o del juego. Abrir un ítem tarda menos de 3 s.

### Envío de la biblioteca a la interfaz

Los ítems viajan por columnas (una lista por campo), con creadores, categorías, género y edades en diccionarios, colores como números, la clave partida en tipo y grupo (pocos distintos) más la instancia, la instancia de la miniatura solo si difiere y el título solo si difiere del nombre. La interfaz los rearma en `unpackItems` (comprobado: los 44.903 ítems salen idénticos). Con tu carpeta: de 18,5 MB a 7,8 MB, y abrir desde la caché pasó de unos 675 ms (550 de envío + 120 de armado) a unos 475 ms. `modshelf --time-open` mide cada paso (caché unos 120 ms, armado unos 62 ms, JSON unos 14 ms); el resto es el traspaso al webview, unos 20 ms por MB.

### Objetos en 3D

Los objetos de Comprar y Construir también tienen "Ver en 3D" (`open3DObject`, `/obj/...` y `/otex<n>/...`; `dbpf::model`).

- El OBJD es una tabla de propiedades; la que lista el modelo cambia según el objeto, así que se busca en todas la primera clave de tipo MODL. Si no hay ninguna y el archivo tiene un solo MODL, se usa ese.
- El MODL es un contenedor RCOL con el modelo (niveles de detalle), las mallas de cada nivel (MLOD), el formato de vértice (VRTF), los vértices (VBUF), los índices (IBUF) y los materiales (MATD, o un conjunto MTST). Se muestra el nivel de detalle más alto, que puede estar en un recurso MLOD aparte. Posiciones en Short4 (el cuarto valor divide) o Float3; UV en Short2 por la escala `UVScales` del material; índices de 16 o 32 bits, a veces como diferencias.
- Cada malla va con la textura principal de su material (`DiffuseMap`). Se busca en el archivo con cualquier grupo (muchos creadores la guardan con el grupo 0x80000000 aunque el material diga 0) y, si no está, en otro archivo de Mods o en el juego.
- Probado con 3.000 modelos del juego: 1.423 tienen el detalle alto adentro y se leen todos; los otros 1.486 lo tienen en un MLOD aparte. Con objetos de tu carpeta Mods: los 30 de una muestra traen su textura y cada uno abre en unos 2 s.
- **Colores**: cada color de un objeto es un OBJD propio que comparte el modelo. El OBJD dice su variante de material en texto (propiedad 0xECD5A95F, por ejemplo `set1-…-materialVariant`); su hash FNV-32 en minúsculas es la variante en el conjunto de materiales (MTST: material, estado, variante), y se toma la de estado normal. En el visor aparecen los otros colores del mismo archivo (`/osw/…`, los OBJD que usan el mismo modelo) con su miniatura, para cambiar entre ellos.
- **Texturas DST5** (DXT5 "barajada", común en objetos con varios niveles de detalle): el archivo trae primero todos los extremos de alfa, después los de color, los índices de alfa y los de color. Antes se leían en otro orden y salían como ruido; el orden correcto se comprobó con una textura real midiendo que los bloques vecinos queden parecidos.
- **Vidrio**: si la textura de una malla tiene muchos píxeles a medio transparentar, se dibuja al final mezclada con lo de atrás (sin escribir profundidad) en vez de recortarse.
- **Recursos en otros archivos**: si el modelo, su nivel de detalle, una malla de CAS o una textura no están en el archivo del ítem, se buscan en el resto de Mods (gana el CC y los reemplazos por defecto) y después en el juego. `sim::mods_assets` arma, la primera vez que hace falta, un índice de texturas, MODL, MLOD y GEOM de toda la carpeta (solo leyendo el índice de cada archivo), por clave exacta y por tipo e instancia para cuando el grupo no coincide. Se rehace si cambia la cantidad de archivos.
- **Listas de texturas (`CBTR`)**: algunos materiales no nombran la imagen sino un recurso con la misma imagen en varias calidades (`CBTR`, versión, cantidad y, por textura, instancia u64, tipo y grupo). Se usa la primera que se encuentre (`dbpf::texture_refs`).
- Medido con los 13.176 objetos de tu carpeta Mods: abren 13.166. De los 10 que no, 8 son objetos invisibles de mods de juego (no tienen modelo) y 2 usan un modelo que no está ni en Mods ni en el juego (les falta el mod del que dependen). 30 tienen alguna malla sin textura y se ven en gris.
- **Estados** (sucio, quemado, mojado, encendido…): en el conjunto de materiales (MTST) cada entrada es (material, estado, variante); el estado es el FNV-32 en minúsculas de su nombre en inglés (`burnt`, `dirty`, `wet`, `dry`, `broken`, `lit`/`unlit`, `on`/`off`, `cooked`/`raw`, `plain`, `glass`) y 0 es el normal. `/ost/…` devuelve los estados que cambian alguna textura (`dbpf::object_states`, sin leer vértices) y `/obj` y `/otex<n>` aceptan el estado como último tramo de la ruta. El material se elige por variante y estado; si esa variante no tiene el estado, cae al normal. Los estados con nombre van como botones; los demás (sobre todo de objetos de mods de juego, que llegan a 25) en "Otros estados", numerados. Medido en tu carpeta Mods: 1.570 de 13.176 objetos tienen estados (222 quemado, 171 sucio).

### Sims de Tray en 3D

En el detalle de una familia, cada Sim tiene "Ver en 3D": se arma con las partes de su atuendo diario (y se puede cambiar a formal, deportivo, para dormir…).

- `s4core::tray::read_household` lee del `.householdbinary` cada Sim: nombre, género, edad y atuendos. El archivo empieza con una cabecera: versión (u32) y largo; la versión 2 suma 8 bytes más (16 en total), la versión 1 (familias guardadas con versiones viejas del juego) tiene solo esos 8. Después viene el campo 1 (la familia); los bytes que siguen a ese campo no son protobuf. Sims en el campo 6; atuendos en 21 → 1, con categoría (2), partes (5 → 1, enteros de 8 bytes seguidos) y el tipo de cada parte (7 → 1, varints).
- Cada parte se busca primero en Mods (así ganan el CC y los reemplazos por defecto) y después en el juego. El índice del juego se arma una vez por sesión con los 141 paquetes de la instalación y de los packs (66 GB; 4 s): un mapa de CASP por instancia y una lista ordenada de mallas y texturas por clave. También se usa cuando un CC reusa una malla o textura de EA.
- **Piel** (`/skin/<familia>/<sim>/<atuendo>`, `sim.rs`): un atlas de 512x1024 con el mismo mapa UV que el cuerpo y la ropa. La base es la textura del tono del Sim (TONE, campo 10; si no se encuentra, su color de muestra). Encima va el detalle de la cabeza (gris, o con un tono de ejemplo) en modo superposición, como en el juego; el ojo y los dientes conservan su color. Después, las partes sin malla en su orden de capa: maquillaje, cejas, ojos, tatuajes y detalles de piel. Lo gris de esas capas aclara u oscurece la piel; lo que tiene color se pinta encima. La ropa del cuerpo se mezcla sobre este atlas donde su textura es transparente.
- Texturas LRLE (la piel del juego y muchas de CAS) y búsqueda de una textura por su instancia con los otros tipos (LRLE, RLE2, DDS). Si no está en el archivo del CASP ni en el juego, se busca en toda la carpeta Mods (un índice de texturas que se arma la primera vez, unos 15 s).
- **Pose natural** (`pose.rs`): cada malla trae los huesos de cada vértice y su peso (en la GEOM, con un u32 extra en la versión 15). Con el esqueleto del juego (`auRig`, `cuRig`, `puRig`) se bajan los brazos y se dobla apenas el codo, moviendo cada vértice según el peso de sus huesos.
- **Forma de cara y cuerpo**: cada deslizador del Sim (campo 18) es un SMOD con un BOND (cambios de huesos: desplazamiento, escala y rotación) y/o un mapa de deformación (DMAP: desplazamientos guardados sobre el segundo UV de las mallas, reflejados para el lado izquierdo, con la mezcla piel/ropa suelta y el peso de cada vértice en su etiqueta). Se aplican con el peso guardado: primero los mapas y después los huesos. El físico (pesado, en forma, delgado, huesudo) usa los mapas `yfBody_Heavy_Shape` y similares. Los SMOD, BOND y DMAP se buscan en Mods (deslizadores de CC) y en el juego.
- Falta: los mapas de normales (la luz no sigue del todo la nueva forma), la geometría de mezcla (BGEO) y las caderas, la cintura y el embarazo.

Probado con la familia BFF (3 Sims): cada uno se arma en 3,5 a 5 s con 8 a 12 partes; la piel, el maquillaje y la ropa coinciden con la foto de la familia, y se aplican todos sus deslizadores (13, 7 y 8).

## Tray

La sección Tray lista las familias (y terrenos y habitaciones, si hay) guardadas en la biblioteca del juego, con su foto, los retratos y nombres de los Sims, y el CC de Mods que usa cada una. El detalle de un ítem dice qué familias lo usan, y al quitar ítems se avisa si alguna los usa. Solo lee la carpeta Tray.

CC sin usar: cada archivo tiene el filtro "Sin usar en Tray" / "Usados en Tray" y la cuenta en su cabecera, y la sección Tray tiene "CC que no usa ninguna familia", con los archivos ordenados por ítems sin usar (no se suman tamaños de ítems porque comparten texturas). Con la colección real: 41.884 ítems en 1.548 archivos; en 1.405 archivos (47,6 GB) no se usa nada. Tray no incluye las familias de las partidas guardadas ni lo que se usa al crear Sims, así que la app lo aclara antes de que se quite algo.

Formato (`crates/core/src/tray.rs`):
- `.trayitem`: 8 bytes de cabecera (4 en cero y el largo) y un protobuf: 1 id, 2 tipo (1 familia, 2 terreno, 3 habitación), 4 nombre, 5 descripción, 7 creador, 10 → 2 → 2 los Sims (3 nombre, 4 apellido).
- `.hhi`, `.sgi`, `.bpi`, `.rmi`: 24 bytes de cabecera (los 4 primeros son el largo) y un JPEG combinado por XOR con la clave fija `41 25 E6 CD 47 BA B2 1A`. Adentro trae un bloque `ALFA` con la máscara de transparencia, igual que las miniaturas de CAS.
- Los `.sgi` (retratos) tienen su propio id, que aparece dentro del `.trayitem` de la familia; el tipo `0x000000N3` dice qué Sim es.
- **Quitar en bloque el CC sin usar** (en "CC que no usa ninguna familia"): filtros por categoría (CAS marcado y Objetos desmarcado por defecto, porque los objetos de los terrenos de las partidas no aparecen en Tray) y por creador, una casilla por archivo y un resumen de ítems, archivos y espacio de las copias. Antes de seguir compara las copias con el espacio libre (`free_space`; no deja si superan el 90 %). `remove_items_bulk` trata cada archivo como `remove_items` (copia completa en Modshelf_Backups), sigue si uno falla, se frena si se abre el juego y avisa el avance con `remove-progress`. Un solo Ctrl+Z restaura todos los archivos. No deja empezar mientras se leen Mods o Tray. Probado con una copia (3 archivos, 86 ítems, 184 MB liberados y restaurados idénticos).
- Fotos: la máscara de transparencia (?alpha) es una imagen en blanco y negro, así que se aplica con `mask-mode:luminance` (por brillo, no por canal alfa) y el mismo encuadre que la foto. Los retratos de Sims con naturaleza oculta (vampiros, sirenas…) traen las dos formas lado a lado: así los guarda el juego.
- El CC que usa: en `.householdbinary` (y `.blueprint`/`.room`) se prueba cada posición como entero de 8 bytes y como varint, y cuentan los que coinciden con la instancia de un CASP (cualquier swatch) u OBJD de Mods. Los menores a 2^32 se descartan para no coincidir por azar.

Con la colección real: 180 familias, 179 con CC, 3.019 de 44.903 ítems usados por alguna. Leer Tray tarda 0,35 a 0,7 s con los archivos en memoria y unos 7 s con el disco frío; la app lo hace en segundo plano. Desde la línea de comandos: `s4mod tray <carpeta Tray> <carpeta Mods> --cache <índice>`.

## Descubrir mods

Vista **Descubrir** (crates/app/src/catalog.rs y 
enderCatalog en la interfaz):

- **Clave incluida:** al compilar con la variable de entorno `MODSHELF_CF_KEY` la clave de Modshelf queda dentro del ejecutable y Descubrir funciona sin que el usuario haga nada (`option_env!`; nunca va en el código fuente). Si el usuario pega una clave propia, se usa esa; si CurseForge rechaza la incluida, la pantalla ofrece pegar una propia. Ejemplo: `$env:MODSHELF_CF_KEY="..."; cargo build --release -p modshelf`.
- **CurseForge**, con su API oficial (`https://api.curseforge.com`, cabecera `x-api-key`). La clave es gratuita, la pide el usuario en la consola de CurseForge y la pega en la app. Se comprueba antes de guardarla en `ajustes.json` (`curseforgeKey`) y nunca vuelve a la pantalla. El id de Los Sims 4 se busca por nombre en `/v1/games` la primera vez.
- Pestañas por campo de orden de `/v1/mods/search`: Tendencias (2, popularidad), Novedades (11, publicación), Actualizados (3), Más descargados (6), Destacados (1). Filtros: texto, sección (clase), categoría y "solo los que se instalan desde acá". 40 por página; CurseForge corta en 10.000.
- Instalar: se baja el archivo principal a la caché (`Modshelf\descargas`) y sigue el flujo de Instalar de siempre (muestra qué trae y dónde va antes de copiar). Solo se baja por HTTPS desde servidores de CurseForge (`*.forgecdn.net`, `*.curseforge.com`), con tope de 2 GB y comprobando el tamaño. Si el autor no permite descargas desde otras apps (`allowModDistribution` falso o sin `downloadUrl`), se abre la página del mod.
- La descripción llega en HTML: se pasa a texto con `DOMParser` y no se inserta en la página.
- **Bajado a Descargas**: los `.package`, `.ts4script` y comprimidos de los últimos 14 días en la carpeta Descargas (sin subcarpetas), revisada cada 5 s mientras la vista está abierta. De los `.zip` se lee la lista de archivos del final y solo cuentan los que traen `.package` o `.ts4script`; `.rar` y `.7z` se aceptan siempre. Marca los que ya están en Mods por nombre. El número en la barra lateral son los nuevos.
- **Otros sitios** (The Sims Resource, Mod The Sims, CurseForge, SimsFinds, Patreon): se abren en el navegador. `open_url` solo abre HTTPS de esos dominios. Esos sitios no tienen API y leer sus páginas automáticamente va contra sus reglas, así que lo que se baja de ahí entra por Descargas.
## Velocidad

- Al abrir, la app muestra lo que había la última vez (desde la caché, sin tocar Mods) y revisa en segundo plano qué cambió; mientras revisa se puede mirar y buscar, y las acciones que escriben esperan.
- Después de cada cambio se vuelven a leer solo los archivos tocados (unos 100 ms en el backend, contra 500 ms de revisar toda la carpeta).
- Los CASP de cada archivo se leen en orden de posición. Si Mods está en un disco mecánico (se detecta con la propiedad de "penalidad de búsqueda" de Windows) la app lo avisa. Medido en frío: 2 hilos no ayudan (40 s contra 37 s con 8, para 5,5 GB) y 16 empeoran, porque el límite es el disco (unos 100 MB/s). En los merges de CAS los CASP están repartidos por todo el archivo, así que indexarlos cuesta casi lo mismo que leerlos completos.
- Carga en dos fases. Primero se lee solo la cabecera y el índice de cada archivo nuevo o cambiado (`scan_quick`): alcanza para la lista, los tamaños y los conflictos, y la app ya se puede usar. Después, en segundo plano, se leen los ítems de cada archivo (`pending_details`, de menor a mayor tamaño); los de la carpeta que se abre pasan al frente. Cada 30 s se guarda la caché, así que si se cierra la app sigue desde ahí. Un resultado se descarta si el archivo cambió mientras tanto. La caché de la versión anterior (3) se convierte sola, sin volver a leer nada.
- Ajustes → "Copiar las miniaturas a C:" (apagado por defecto): copia la miniatura de cada ítem a `%LOCALAPPDATA%\Modshelf\miniaturas-<carpeta>.bin` (un archivo de datos que crece al final, más un índice). La app las sirve desde ahí si el `.package` no cambió de tamaño ni fecha; si cambió, las vuelve a copiar después de la segunda fase o de cada cambio. Con la colección real: 20.752 miniaturas, 272,5 MB, 113 s la primera copia. Al apagarla se borra la copia. Los ajustes se guardan en `%LOCALAPPDATA%\Modshelf\ajustes.json`.
- La caché solo se reescribe si algo cambió. Si renombrar el archivo temporal falla (AppData virtualizado), se copia.

Medido en la colección real (2939 archivos, HDD): app visible en 2,6 s con la revisión terminada a los 3,6 s; refresco después de un cambio en 0,7 s (antes 1,0 a 1,2 s). Sin caché y con el disco frío (112 GB, de los que 82 GB son merges de CAS): antes había que esperar 15 min con la app bloqueada; con las dos fases la app se puede usar a los 5,9 s y los ítems de todos los archivos terminan de llegar a los 12,4 min.

## App

```powershell
cargo build --release -p modshelf
.\target\release\modshelf.exe
```

`modshelf.exe --dump-json salida.json` escribe lo que vería la interfaz, sin abrir la ventana.
## Uso

```powershell
cargo build --release
.\target\release\s4mod.exe info  "ruta\al\archivo.package"
.\target\release\s4mod.exe list  "ruta\al\archivo.package" --type CASP
.\target\release\s4mod.exe extract "ruta\al\archivo.package" --type CASP --out .\salida --limit 5
.\target\release\s4mod.exe verify "F:\...\The Sims 4\Mods"
.\target\release\s4mod.exe items  "ruta\al\archivo.package"   # partes de CAS
.\target\release\s4mod.exe scan   "F:\...\The Sims 4\Mods" --cache indice.bin
```

`verify` abre todos los `.package` de una carpeta y descomprime cada recurso: sirve para comprobar el parser contra una colección real. Ningún comando modifica los archivos de entrada.

Prueba contra una colección real (2800 archivos, 110 GB, 1,6 millones de recursos): 2797 archivos se leen completos. Los otros 3 tienen datos realmente dañados (bloques en cero o datos corridos respecto del índice), 11 recursos en total. `cargo run --release -p dbpf --example probe -- archivo.package` muestra el detalle de cada recurso que no se puede leer.

El lector tolera dos rarezas que aparecen en mods reales:
- flujos zlib sin el cierre final, cuando el contenido está completo;
- recursos marcados como RefPack que en realidad son zlib, o al revés: se decide por los primeros bytes.

## Apariencia y sistema visual

Desde el 30/11/2026 Modshelf usa el sistema visual de las otras apps del autor (StreamerHub y Castly, "Uplifto"): estilo japonés de los 90, papel washi y tinta en el tema claro, laca negra en el oscuro, sello bermellón con la "S", títulos en Century, botones tipo tecla, pestañas de índice y filetes dobles. Lo hizo Gemini (`agy`, modelo `gemini-4-neon-high`) a partir de `streamerhub_theme.py`, `kit.py` y las paletas de Castly; las notas de su trabajo están en `design/respaldos/NOTAS-gemini-2026-11-30.md` y la interfaz anterior en `design/respaldos/index.antes-gemini-2026-11-30.html`.

**Ajustes › Apariencia** (como las opciones de Sims 4 Studio), guardado en `localStorage` (`modshelf-apariencia`) y aplicado antes de dibujar: tema (claro, oscuro o según Windows), color de acento (bermellón, índigo, verde tokiwa, ámbar yamabuki, violeta fuji, rosa sakura; contraste AA), tamaño del texto (80 a 150 %), densidad, tamaño de las miniaturas, letra de los títulos y movimiento reducido.
## Diseño de la interfaz

En `design/` están el brief, la rúbrica y los prototipos HTML (de Claude y de Gemini) que se evaluaron entre sí.
