/* ============================== Idioma (inglés) ==============================
 * La interfaz se escribe en castellano. Con el idioma en inglés, cada texto que aparece en
 * pantalla (y los atributos title, placeholder y aria-label) se busca en este diccionario y
 * se reemplaza. Los números se toman como comodín (#) y se vuelven a poner en su lugar.
 * Lo que no está en el diccionario (nombres de prendas, archivos, creadores) queda igual.
 */
import { APAR } from "./state.js";

const EN = {
  // Visita guiada
  "¿Es esta tu carpeta Mods?": "Is this your Mods folder?",
  "Te muestro en la app qué tocar para mirar tus mods, desactivar uno y deshacerlo. Podés saltar cualquier paso.": "I'll show you where to click to look at your mods, disable one and undo it. You can skip any step.",
  "Es otra carpeta…": "It's another folder…",
  "Salir": "Exit",
  "Seguir": "Continue",
  "Listo": "Done",
  "Paso # de #": "Step # of #",
  "Saltar este paso": "Skip this step",
  "Mirá lo que tenés": "See what you have",
  "Tocá «Biblioteca».": "Click “Library”.",
  "Tocá una prenda o un objeto para ver qué es y en qué archivo está.": "Click an item to see what it is and which file it's in.",
  "Elegí una categoría o una carpeta para ver qué tiene.": "Pick a category or a folder to see what's in it.",
  "Desactivá un archivo": "Disable a file",
  "Tocá «Desactivar su archivo». El juego deja de cargarlo, pero no se borra: en el paso siguiente lo volvés a activar.": "Click “Disable its file”. The game stops loading it, but it isn't deleted: you'll turn it back on in the next step.",
  "Cerrá Los Sims 4 para probarlo: con el juego abierto no se cambia nada.": "Close The Sims 4 to try this: nothing is changed while the game is open.",
  "Ahora deshacelo": "Now undo it",
  "Tocá la flecha y tu carpeta queda como estaba. Todos los cambios quedan en el Historial.": "Click the arrow and your folder goes back to how it was. Every change is kept in History.",
  "Buscá repetidos": "Find duplicates",
  "Tocá «Revisar».": "Click “Review”.",
  "Acá aparecen los archivos que traen lo mismo. Podés quedarte con uno: los demás pasan a las copias de seguridad.": "Files with the same content show up here. You can keep one: the rest go to the backups.",
  "Instalá mods nuevos": "Install new mods",
  "Tocá «Descargas».": "Click “Downloads”.",
  "Instalá desde acá o soltá un .zip o un .package en cualquier parte de la ventana. Esta visita queda en Ajustes.": "Install from here or drop a .zip or .package anywhere in the window. This tour stays in Settings.",
  "Ver la visita guiada": "See the guided tour",
  "Ayuda": "Help",
  // Historial, copias, versiones y diagnóstico
  "Los cambios en esta carpeta Mods, del más nuevo al más viejo. Se guardan al cerrar Modshelf y se deshacen en orden, empezando por el último.": "Changes to this Mods folder, newest first. They're kept when you close Modshelf and are undone in order, starting with the latest.",
  "Las copias quedan hasta que las borres.": "Backups stay until you delete them.",
  "Quitar de la lista": "Remove from list",
  "Deshacer": "Undo", "Deshecho": "Undone",
  "Sus copias ya no están": "Its backups are gone",
  "Deshaciendo…": "Undoing…",
  "¿Quitar este cambio de la lista?": "Remove this change from the list?",
  "No se toca ningún archivo: solo deja de ofrecerse deshacerlo, y vas a poder deshacer los cambios anteriores.": "No file is touched: it just stops being offered for undo, and you can then undo earlier changes.",
  "No hay nada para deshacer": "Nothing to undo",
  "El cambio se hizo, pero no se pudo anotar en el Historial. Las copias están en Modshelf_Backups.": "The change was made, but it couldn't be saved to History. The backups are in Modshelf_Backups.",
  "Calculando cuánto ocupan…": "Measuring size…",
  "Todavía no hay copias guardadas.": "No backups yet.",
  "Las copias ocupan # GB (# cambios).": "Backups take # GB (# changes).",
  "Las copias ocupan # MB (# cambios).": "Backups take # MB (# changes).",
  "Las copias ocupan # KB (# cambios).": "Backups take # KB (# changes).",
  "Las copias ocupan # GB (# cambio).": "Backups take # GB (# change).",
  "Las copias ocupan # MB (# cambio).": "Backups take # MB (# change).",
  "Las copias ocupan # KB (# cambio).": "Backups take # KB (# change).",
  "Borrar las de más de # días…": "Delete those older than # days…",
  "Borrar todas…": "Delete all…",
  "Borrar copias": "Delete backups",
  "¿Borrar las copias de más de # días?": "Delete backups older than # days?",
  "¿Borrar todas las copias?": "Delete all backups?",
  "Ojo: si sacaste o reemplazaste un archivo, la copia puede ser el único original que te queda. Tus archivos de Mods no se tocan.": "Careful: if you removed or replaced a file, the backup may be the only original you have left. Your Mods files are not touched.",
  "Borrando…": "Deleting…",
  "Se borran para siempre las copias anteriores a # días.": "Backups older than # days will be deleted for good.",
  "Se borran para siempre todas las copias (# GB).": "All backups (# GB) will be deleted for good.",
  "Se borran para siempre todas las copias (# MB).": "All backups (# MB) will be deleted for good.",
  "Se borran para siempre todas las copias (# KB).": "All backups (# KB) will be deleted for good.",
  "Los cambios que dependían de ellas ya no se van a poder deshacer.": "Changes that depended on them can no longer be undone.",
  "Se liberaron # GB": "Freed # GB", "Se liberaron # MB": "Freed # MB", "Se liberaron # KB": "Freed # KB",
  "Cada cambio que reescribe o saca un archivo guarda el original en": "Every change that rewrites or removes a file saves the original in",
  ", fuera de Mods para que el juego no los cargue. Desde Ajustes ves cuánto ocupan.": ", outside Mods so the game doesn't load them. Settings shows how much space they take.",
  "¿Deshacer este cambio?": "Undo this change?",
  "# archivo cambió desde ese cambio. Al deshacer vuelve la versión de antes.": "# file has changed since that change. Undoing brings back the previous version.",
  "# archivos cambiaron desde ese cambio. Al deshacer vuelve la versión de antes.": "# files have changed since that change. Undoing brings back the previous version.",
  "Los archivos que se reemplacen quedan guardados en Modshelf_Backups, en una carpeta con la fecha de hoy.": "Any replaced files are kept in Modshelf_Backups, in a folder with today's date.",
  "No había copias tan viejas para borrar": "There were no backups that old",
  "Al abrir": "On startup",
  "Avisarme si hay una versión nueva de Modshelf": "Tell me when there's a new version of Modshelf",
  "Consulta la última Release en GitHub. No manda datos tuyos.": "Checks the latest GitHub Release. Sends none of your data.",
  "¿Algo falló?": "Something wrong?",
  "Copiar diagnóstico": "Copy diagnostics",
  "Versión, datos generales y últimos errores, sin rutas de tu PC ni tu nombre. Puede nombrar archivos de Mods: revisalo antes de pegarlo en un reporte en github.com/TizianoBertinetti/modshelf/issues.": "Version, general figures and recent errors, without your PC paths or your name. It may name Mods files: review it before pasting it into a report at github.com/TizianoBertinetti/modshelf/issues.",
  "Diagnóstico copiado: pegalo en tu reporte": "Diagnostics copied: paste it into your report",
  "Ahora no": "Not now",
  // Navegación y marco
  "Inicio": "Home", "Inicio (Alt+#)": "Home (Alt+#)", "Biblioteca": "Library", "Biblioteca: todo tu CC y tus mods (Alt+#)": "Library: all your CC and mods (Alt+#)",
  "Revisar": "Review", "Revisar: cosas repetidas o que pueden fallar (Alt+#)": "Review: duplicates and things that may break (Alt+#)",
  "Sims y lotes": "Sims & lots", "Sims y lotes guardados con su CC (Alt+#)": "Saved Sims and lots with their CC (Alt+#)", "Sims y lotes guardados (Tray)": "Saved Sims and lots (Tray)",
  "Descargas": "Downloads", "Descargas: tu carpeta Descargas y el catálogo (Alt+#)": "Downloads: your Downloads folder and the catalog (Alt+#)",
  "Herramientas": "Tools", "Juntar archivos, instalar y ordenar (Alt+#)": "Merge, install and organize (Alt+#)", "Ordenar y acelerar": "Organize & speed up",
  "Historial": "History", "Historial de cambios (Alt+#)": "Change history (Alt+#)", "Ajustes": "Settings", "Tus mods, en orden": "Your mods, in order",
  "Simple": "Simple", "Avanzado": "Advanced", "Cambiar tema": "Toggle theme", "Atajos": "Shortcuts", "Atajos de teclado": "Keyboard shortcuts", "Atajos de teclado (?)": "Keyboard shortcuts (?)",
  "Ver atajos": "Show shortcuts", "Paleta ·": "Palette ·", "Paleta de comandos": "Command palette", "Abrir paleta de comandos": "Open command palette",
  "Buscar prendas, creadores, archivos o acciones…": "Search clothes, creators, files or actions…", "Escribí un comando, un merge, un creador o una prenda…": "Type a command, a merge, a creator or an item…",
  "para moverte,": "to move,", "para ejecutar": "to run", "para cerrar": "to close", "Deshacer (Ctrl+Z)": "Undo (Ctrl+Z)", "Nada para deshacer": "Nothing to undo",
  "Sims # cerrado": "Sims # closed", "Caché # KB": "Cache # KB", "Carpeta Mods": "Mods folder", "Tu carpeta Mods": "Your Mods folder",
  "# con ítems": "# with items", "# prendas y objetos de # creadores": "# items from # creators", "# prendas y objetos de # creador": "# items from # creator", "# archivos": "# files", "# merges": "# merges", "# carpetas": "# folders", "archivos": "files", "carpetas": "folders", "merges": "merges", "creadores": "creators", "de": "of",
  // Inicio
  "Hay # cosas para revisar": "There are # things to review", "Nada grave: tu juego sigue funcionando, pero conviene mirarlas.": "Nothing serious: your game still works, but take a look.",
  "Atención recomendada": "Worth a look", "Sugerencias": "Suggestions", "Tu juego puede cargar más rápido": "Your game can load faster",
  "Tenés # archivos sueltos. Juntarlos en pocos archivos grandes acelera la pantalla de carga.": "You have # loose files. Merging them into a few big files speeds up the loading screen.",
  "Tenés dos copias de lo mismo en archivos distintos. Quedarte con una libera espacio.": "You have two copies of the same thing in different files. Keeping one frees up space.",
  "Tenés la misma prenda u objeto en más de un archivo. El juego muestra una sola copia.": "You have the same item in more than one file. The game shows only one copy.",
  "# ítems repetidos entre archivos": "# items duplicated across files", "# ítems repetidos": "# duplicated items", "# prendas u objetos repetidos": "# duplicated items",
  "Espacio en Mods": "Space in Mods", "Distribución por carpeta": "Size by folder", "Archivos más grandes": "Largest files", "Ítems por categoría": "Items by category",
  "# archivos muy grandes": "# very large files", "# archivos superan # MB": "# files over # MB", "# superan # MB": "# over # MB", "Los archivos de más de # MB pueden hacer que el juego cargue lento.": "Files over # MB can make the game load slowly.",
  "# % con miniatura": "# % with thumbnail", "Claves repetidas": "Duplicate keys", "Archivos con ítems": "Files with items", "Ítems de CC": "CC items", "Entradas de Tray": "Tray entries",
  "# avisos": "# notices", "Explorar": "Browse", "Volver a escanear": "Rescan", "Abrir": "Open",
  "La Biblioteca empieza": "The Library starts", "Ver la biblioteca": "Open the library", "Ver mi biblioteca": "Open my library",
  // Biblioteca
  "Por tipo": "By type", "Por carpeta": "By folder", "Por tipo (como en el juego)": "By type (like in the game)", "Sims (CAS)": "Sims (CAS)", "Todo": "All", "Todo el CC de Sims": "All Sims CC",
  "Construir y comprar": "Build & buy", "Mods de juego y otros archivos": "Game mods and other files", "Objetos": "Objects",
  "prendas y partes": "items and parts",
  "Buscar por nombre o creador": "Search by name or creator", "Buscar en esta vista": "Search in this view", "Todas las categorías": "All categories", "Todos los creadores": "All creators", "Todas las edades": "All ages",
  "Ordenar": "Sort", "Orden": "Order", "Nombre": "Name", "Creador": "Creator", "Tamaño": "Size", "Más colores": "Most colors", "Más nuevos": "Newest", "Más pesadas": "Heaviest", "Peso: todas": "Weight: all", "Solo pesadas": "Heavy only",
  "Cuántos triángulos tiene el modelo: las prendas muy pesadas hacen más lento el juego.": "How many triangles the model has: very heavy items slow down the game.",
  "Uso en Tray": "Tray use", "Uso en Tray: todos": "Tray use: all", "Sin usar en Tray": "Unused in Tray", "Usados en Tray": "Used in Tray",
  "Tray no incluye las familias de tus partidas guardadas: lo que no aparece en Tray puede estar en uso igual.": "Tray doesn't include the households in your saves: something missing from Tray may still be in use.",
  "Solo conflictos": "Conflicts only", "Solo repetidas": "Duplicates only", "Tiene conflictos": "Has conflicts", "Grilla": "Grid", "Lista": "List", "Tamaño de las miniaturas": "Thumbnail size",
  "Elegí por zona del cuerpo": "Pick by body area", "Detalle del ítem": "Item details", "Detalle": "Details", "Resumen": "Summary", "Ítem anterior": "Previous item", "Ítem siguiente": "Next item",
  "Tocá una prenda u objeto para verlo en detalle y en #D.": "Click an item to see its details and view it in #D.", "+ clic suma a la selección y": "+ click adds to the selection and", "+ clic elige un rango.": "+ click selects a range.",
  "Nombre interno": "Internal name", "Categoría": "Category", "Edad / género": "Age / gender", "Archivo modificado": "File modified", "Archivo": "File", "Peso en el juego": "In-game weight", "# triángulos ·": "# triangles ·",
  "Recursos DBPF (#)": "DBPF resources (#)", "Recursos": "Resources", "Total": "Total", "# recursos": "# resources", "Ver en #D": "View in #D", "Copiar nombre interno": "Copy internal name",
  "Desactivar su archivo": "Disable its file", "El juego deja de cargar el archivo; no se borra": "The game stops loading the file; nothing is deleted", "Sims al azar…": "Random Sims…", "Ver en su archivo": "Show in its file",
  "Mostrar en el Explorador": "Show in Explorer", "Abrir en el Explorador": "Open in Explorer", "Copiar la ruta": "Copy path", "Copiar": "Copy", "Mover a…": "Move to…", "Extraer": "Extract", "Quitar": "Remove",
  "Acciones sobre la selección": "Actions on the selection", "Deseleccionar (Esc)": "Deselect (Esc)", "Arrastrá a un archivo del árbol para moverlos": "Drag onto a file in the tree to move them",
  "Filtrar el árbol": "Filter the tree", "Filtrar carpetas o archivos": "Filter folders or files", "Solo merges": "Merges only", "Elegí un archivo en el árbol para ver lo que trae.": "Pick a file in the tree to see what's inside.",
  "Ítems del merge": "Items in the merge", "Ítems": "Items", "Tipos": "Types", "Tipo": "Type", "Combinar sueltos de esta carpeta": "Merge loose files in this folder", "Script · no combinable": "Script · can't be merged",
  "Scripts y archivos sin ítems de CAS u objetos": "Scripts and files without CAS items or objects", "archivos sin ítems": "files without items", "# ítem": "# item", "# ítems": "# items", "· # ítems": "· # items",
  "# ítems · # KB": "# items · # KB", "# ítems · # MB": "# items · # MB", "# swatches": "# swatches", "Swatches": "Swatches", "Swatch #": "Swatch #", "Swatch # de #": "Swatch # of #",
  "Se muestran # de # Filtrá para ver el resto.": "Showing # of # Filter to see the rest.", "Y # más.": "And # more.", "Sin identificar": "Unknown",
  // Categorías y edades
  "Pelo": "Hair", "Partes de arriba": "Tops", "Partes de abajo": "Bottoms", "Cuerpo entero": "Full body", "Calzado": "Shoes", "Sombreros": "Hats", "Accesorios": "Accessories", "Aros": "Earrings",
  "Anteojos": "Glasses", "Collares": "Necklaces", "Guantes": "Gloves", "Pulseras": "Bracelets", "Anillos": "Rings", "Piercings": "Piercings", "Medias": "Tights", "Lápiz labial": "Lipstick",
  "Sombra de ojos": "Eyeshadow", "Delineador": "Eyeliner", "Rubor": "Blush", "Maquillaje": "Makeup", "Cejas": "Eyebrows", "Pestañas": "Eyelashes", "Iris": "Eyes", "Ojos": "Eyes",
  "Tatuajes": "Tattoos", "Rostro": "Face", "Cabeza": "Head", "Base": "Foundation", "Otros": "Other", "Edad": "Age", "Adolescente": "Teen", "Joven adulto": "Young adult", "Adulto": "Adult",
  "Anciano": "Elder", "Niño": "Child", "Hombre": "Male", "Mujer": "Female",
  // Revisar
  "Lista de conflictos": "Conflict list", "Repetidos": "Duplicates", "Prendas y archivos repetidos": "Duplicate items and files", "El mismo CC está en más de un archivo y el juego usa una sola copia.": "The same CC is in more than one file and the game uses only one copy.",
  "Quedarme con el más nuevo": "Keep the newest", "Quedarme con este": "Keep this one", "Conservar este": "Keep this one", "El más nuevo": "The newest", "Más nuevo": "Newest",
  "Quedarme con lo más nuevo en # grupos": "Keep the newest in # groups", "Conservar el más nuevo en los # entre merges": "Keep the newest in the # between merges",
  "Solo grupos donde todos los archivos son merges (Merged_…)": "Only groups where every file is a merge (Merged_…)", "Ítems afectados (#)": "Affected items (#)", "# grupos de archivos": "# file groups", "grupos de archivos": "file groups",
  "# recursos": "# resources", "Elegir los que no son merges": "Pick the ones that aren't merges", "Puede ser": "Maybe",
  // Sims y lotes
  "Tray": "Tray", "Buscar en Tray": "Search Tray", "Buscar familia, Sim o creador": "Search household, Sim or creator", "Por nombre": "By name", "Más CC primero": "Most CC first",
  "CC que no usa ninguna familia": "CC no household uses", "Si quitás alguno, al ubicar esta familia en el juego va a aparecer sin esa ropa, ese peinado o ese maquillaje.": "If you remove any, this household will appear in the game without those clothes, hair or makeup.",
  // Descargas
  "Descargas nuevas": "New downloads", "Todavía no hay descargas nuevas": "No new downloads yet", "Lo que bajes de cualquier sitio y llegue a tu carpeta Descargas aparece acá, listo para instalar.": "Whatever you download from any site lands here, ready to install.",
  "El catálogo de CurseForge llega pronto": "The CurseForge catalog is coming soon", "Catálogo de CurseForge": "CurseForge catalog", "Catálogo dentro de Modshelf": "Catalog inside Modshelf", "CurseForge la está revisando": "CurseForge is reviewing it",
  "Esperando aprobación": "Waiting for approval", "Solicitud enviada": "Request sent", "En revisión": "In review",
  "Pedimos a CurseForge permiso para mostrar su catálogo acá adentro. Cuando lo aprueben vas a poder buscar ropa, pelo, muebles y mods, y instalarlos con un clic. Mientras tanto, lo que bajes desde la web aparece arriba, en tu carpeta Descargas.": "We asked CurseForge for permission to show its catalog in here. Once approved you'll be able to search clothes, hair, furniture and mods and install them in one click. Meanwhile, whatever you download from the web shows up above, in your Downloads folder.",
  "Pedimos acceso a CurseForge; cuando lo aprueben vas a poder buscar e instalar desde Modshelf.": "We requested CurseForge access; once approved you'll be able to search and install from Modshelf.",
  "Vista previa del catálogo": "Catalog preview", "Así se va a ver el catálogo. Mientras tanto lo probamos con la ropa que ya trae tu juego: solo se mira, no se copia nada a Mods.": "This is how the catalog will look. Meanwhile we try it with the clothes your game already has: view only, nothing is copied to Mods.",
  "Buscar en la ropa del juego": "Search the game's clothes", "Leyendo la ropa del juego…": "Reading the game's clothes…", "Juego base y packs": "Base game and packs", "Origen": "Source",
  "Buscar mods para bajar": "Find mods to download", "Se abren en tu navegador. Lo que bajes aparece arriba, en “En tu carpeta Descargas”.": "They open in your browser. What you download shows up above, in “In your Downloads folder”.",
  "Otros sitios": "Other sites", "El catálogo de CC más grande: ropa, pelo, muebles y Sims.": "The biggest CC catalog: clothes, hair, furniture and Sims.", "Donde publican muchos creadores; algunos con acceso anticipado.": "Where many creators publish; some with early access.",
  "Mods de juego, correcciones y CC clásico.": "Game mods, fixes and classic CC.", "Buscador de CC con filtros por tipo y creador.": "CC search with filters by type and creator.", "La web del catálogo de esta pantalla, con todo su detalle.": "The website of this screen's catalog, with full details.",
  "Tengo mi propia clave de CurseForge": "I have my own CurseForge key", "Clave de la API de CurseForge": "CurseForge API key", "Conectar": "Connect", "Conectar con CurseForge": "Connect to CurseForge", "Pedir una clave": "Request a key",
  "CurseForge pide una clave gratuita para que otras apps lean su catálogo. Pedila en la consola de CurseForge para desarrolladores (con tu cuenta de CurseForge), copiala y pegala acá. Queda guardada solo en esta computadora.": "CurseForge requires a free key for other apps to read its catalog. Request it in the CurseForge developer console (with your CurseForge account), copy it and paste it here. It's stored only on this computer.",
  // Instalar
  "Instalar mods": "Install mods", "Instalar un mod nuevo": "Install a new mod", "Instalar…": "Install…", "Elegir archivos": "Choose files", "Soltá para instalar": "Drop to install",
  "Antes de copiar nada vas a ver qué trae y dónde va cada archivo.": "Before copying anything you'll see what it contains and where each file goes.",
  "Desde un .zip, .rar, .#z o archivos sueltos. Antes de copiar nada ves qué trae y dónde va cada cosa.": "From a .zip, .rar, .#z or loose files. Before copying anything you see what's inside and where it goes.",
  "Si un archivo ya está en Mods, se actualiza en el mismo lugar. Los scripts van a una carpeta de profundidad como máximo, que es lo que el juego acepta.": "If a file is already in Mods, it's updated in place. Scripts go at most one folder deep, which is what the game accepts.",
  "# Archivos": "# Files", "# Destino": "# Destination", "# Repetidos": "# Duplicates",
  // Herramientas
  "Todo deja una copia de seguridad fuera de Mods y se puede deshacer desde el Historial.": "Everything leaves a backup outside Mods and can be undone from History.",
  "Juntar archivos": "Merge files", "Juntar archivos…": "Merge files…", "Combinar archivos": "Merge files", "Ordenar la carpeta Mods": "Organize the Mods folder", "Ver orden sugerido…": "See suggested layout…",
  "Pone los archivos sueltos de Mods en una carpeta por tipo (Ropa, Pelo, Construir y comprar, Mods de juego). Tus carpetas se respetan, y ves el antes y el después antes de mover nada.": "Puts loose files in Mods into a folder per type (Clothes, Hair, Build & buy, Game mods). Your folders are kept, and you see before and after before anything moves.",
  "Buscar el mod que causa un problema": "Find the mod causing a problem", "Empezar a buscar…": "Start searching…", "Empezar": "Start",
  "¿El juego se traba, se cierra o algo se ve mal? Te guiamos desactivando la mitad de los mods por vez hasta encontrar al culpable.": "Is the game freezing, crashing or showing something wrong? We guide you by disabling half your mods at a time until we find the culprit.",
  "Vamos a desactivar la mitad de tus mods, vos abrís el juego y nos contás si el problema sigue. Repetimos con la mitad sospechosa hasta encontrarlo.": "We'll disable half your mods, you open the game and tell us if the problem is still there. We repeat with the suspicious half until we find it.",
  "Los mods de juego se mueven con su carpeta entera, para no separar un script de sus archivos. Lo que ya tenías desactivado no se toca. Podés cerrar Modshelf entre prueba y prueba: la búsqueda sigue donde la dejaste.": "Game mods move with their whole folder, so a script is never split from its files. Anything you had disabled stays untouched. You can close Modshelf between tests: the search continues where you left it.",
  "Unas # pruebas": "About # tests", "Mods desactivados": "Disabled mods", "Ver desactivados…": "View disabled…", "No hay mods desactivados.": "No disabled mods.",
  "Lo que desactivaste no se borra: el juego no lo carga hasta que lo vuelvas a activar desde acá.": "What you disable isn't deleted: the game won't load it until you re-enable it here.",
  "Desde el detalle de una prenda podés desactivar su archivo sin borrarlo.": "From an item's details you can disable its file without deleting it.",
  "Perfiles": "Profiles", "Perfiles…": "Profiles…", "Todavía no tenés perfiles.": "You don't have profiles yet.", "Nombre del perfil nuevo": "New profile name", "Guardar el estado actual": "Save current state",
  "Guardá qué mods tenés activos y cambiá entre combinaciones, por ejemplo una partida sin mods de juego.": "Save which mods are active and switch between setups, for example a save without game mods.",
  "Un perfil recuerda qué mods tenés desactivados. Por ejemplo, «Partida tranquila» sin mods de juego y «Todo» con todo activo. Cambiar de perfil activa y desactiva archivos sin borrar nada.": "A profile remembers which mods are disabled. For example, «Chill save» without game mods and «Everything» with everything on. Switching profiles enables and disables files without deleting anything.",
  "Archivos duplicados exactos": "Exact duplicate files", "Buscar copias…": "Find copies…", "Encuentra archivos idénticos byte a byte (el mismo mod bajado dos veces) y saca las copias de más, con deshacer.": "Finds byte-for-byte identical files (the same mod downloaded twice) and removes the extra copies, with undo.",
  "Prendas que no se ven": "Invisible items", "Buscar…": "Search…", "Encuentra recolores a los que les falta la prenda original (o un pack que no tenés) y por eso salen invisibles en el juego.": "Finds recolors missing their original item (or a pack you don't have), which makes them invisible in the game.",
  "Borrar la caché de miniaturas del juego": "Clear the game's thumbnail cache", "Borrar caché": "Clear cache", "Volver a leer la carpeta Mods": "Re-read the Mods folder", "Volver a leer": "Re-read",
  "Lee de nuevo solo los archivos que cambiaron desde la última vez.": "Reads again only the files that changed since last time.",
  "No hay archivos sueltos para ordenar.": "No loose files to organize.", "Reordenar también lo que ya está en carpetas": "Also reorganize what's already in folders", "(deshace tu orden actual)": "(undoes your current layout)",
  "Filtrar por nombre o carpeta": "Filter by name or folder", "En toda la carpeta Mods": "In the whole Mods folder",
  // Historial
  "Todavía no hiciste cambios": "You haven't made changes yet", "Cuando juntes, muevas o quites algo, aparece acá con su botón para deshacer.": "When you merge, move or remove something, it shows up here with an undo button.",
  "Los cambios de esta sesión, del más nuevo al más viejo. Se deshacen en orden, empezando por el último.": "This session's changes, newest first. They're undone in order, starting with the latest.",
  "Copias de seguridad": "Backups", "Cada cambio guarda los archivos originales en": "Each change saves the original files in",
  ", fuera de Mods para que el juego no los cargue. La lista de arriba se vacía al cerrar Modshelf, pero las copias quedan guardadas.": ", outside Mods so the game doesn't load them. The list above clears when Modshelf closes, but the backups remain.",
  "Nada se borra del todo.": "Nothing is ever fully deleted.", "y podés deshacerlo con Ctrl+Z.": "and you can undo it with Ctrl+Z.",
  // Ajustes
  "Secciones": "Sections", "Secciones de Ajustes": "Settings sections", "Apariencia": "Appearance", "Modo de uso": "Mode", "Carpetas": "Folders", "Seguridad y copias": "Safety & backups",
  "Rendimiento": "Performance", "Rendimiento y caché": "Performance & cache", "Acerca de": "About", "Tema": "Theme", "Claro": "Light", "Oscuro": "Dark", "Según Windows": "Follow Windows",
  "Color de acento": "Accent color", "Tamaño del texto": "Text size", "Tamaño del texto en porcentaje": "Text size in percent", "Así se lee el texto común en paneles y diálogos.": "This is how regular text reads in panels and dialogs.",
  "Densidad": "Density", "Cómoda": "Comfortable", "Compacta": "Compact", "Miniaturas de la grilla": "Grid thumbnails", "Chico": "Small", "Mediano": "Medium", "Grande": "Large",
  "Vista previa de títulos": "Title preview", "Movimiento reducido": "Reduced motion", "Sin animaciones ni transiciones": "No animations or transitions", "Contraste AA en claro y oscuro": "AA contrast in light and dark",
  "Volver a lo de fábrica": "Reset to defaults", "Los cambios se aplican al momento y quedan guardados en esta computadora.": "Changes apply instantly and are saved on this computer.",
  "Lo justo, en palabras simples": "Just the essentials, in plain words", "Lo importante, en palabras simples. Ideal para empezar o si no te interesa lo técnico.": "The essentials, in plain words. Great to start or if you don't care about the technical side.",
  "Archivos, claves y todas las herramientas": "Files, keys and every tool", "Nombres de archivo, claves, recursos y todas las herramientas. Para creadores y modders.": "File names, keys, resources and every tool. For creators and modders.",
  "Pantalla al abrir": "Start screen", "Idioma": "Language",
  "Elegir otra carpeta…": "Choose another folder…", "Elegir carpeta": "Choose folder", "Encontrada sola": "Found automatically", "Carpeta que se mira": "Watched folder",
  "Tu carpeta Descargas de Windows, con lo que bajaste en los últimos # días.": "Your Windows Downloads folder, with what you downloaded in the last # days.",
  "Para probar con una copia sin tocar la elegida, abrí Modshelf con la variable": "To test with a copy without touching the chosen one, open Modshelf with the variable",
  "Antes de cambiar un archivo, Modshelf guarda el original acá, fuera de Mods para que el juego no lo cargue. Desde el Historial deshacés los cambios, también después de cerrar la app.": "Before changing a file, Modshelf saves the original here, outside Mods so the game doesn't load it. From History you can undo changes, even after closing the app.",
  "Con el juego abierto": "With the game open", "Los cambios quedan en pausa hasta que cierres Los Sims #: tocar archivos con el juego abierto puede romper la partida.": "Changes wait until you close The Sims #: touching files while the game is open can break your save.",
  "Avisarme cuando baje un mod nuevo a mi carpeta Descargas": "Notify me when a new mod lands in my Downloads folder", "Se comprueba cada pocos segundos": "Checked every few seconds",
  "Miniaturas": "Thumbnails", "Preparar en segundo plano las miniaturas de lo que no trae foto": "Prepare thumbnails in the background for items without a picture",
  "Se dibujan desde el modelo #D cuando la app está quieta, así al navegar ya están listas.": "They're drawn from the #D model while the app is idle, so they're ready when you browse.",
  "La caché de miniaturas está al día": "The thumbnail cache is up to date", "La primera vez tarda un poco; después abre al instante.": "The first time takes a while; after that it opens instantly.",
  "Activada": "On", "Actualizaciones": "Updates", "Buscar actualizaciones": "Check for updates", "Versión #": "Version #", "· Licencia MIT": "· MIT License", "Mostrar": "Show",
  // Visor 3D
  "Encuadres": "Framing", "Cuerpo": "Body", "Cara": "Face", "Torso": "Torso", "Piernas": "Legs", "Pies": "Feet", "Frente": "Front", "Costado": "Side", "Atrás": "Back", "Centrar": "Center",
  "Volver al encuadre inicial (R o doble clic)": "Back to the initial view (R or double-click)", "Girar solo": "Auto-rotate", "Girar solo (G)": "Auto-rotate (G)",
  "Modo de vista": "View mode", "Vista": "View", "Textura": "Texture", "Arcilla": "Clay", "Alambre": "Wireframe", "Textura + alambre": "Texture + wireframe", "Textura (vista)": "Texture (view)",
  "Con sus colores y texturas": "With its colors and textures", "Solo la forma, sin colores": "Just the shape, no colors", "La malla: cada línea es un borde de triángulo": "The mesh: each line is a triangle edge",
  "Maniquí": "Mannequin", "Mostrar el cuerpo": "Show the body", "Tono de piel": "Skin tone", "Muy clara": "Very light", "Clara": "Light", "Media": "Medium", "Morena": "Tan", "Oscura": "Dark",
  "Pose": "Pose", "Brazos abiertos": "Arms open", "Relajada": "Relaxed", "Manos en la cintura": "Hands on hips", "Saludando": "Waving",
  "«Brazos abiertos» es como viene la prenda; las otras poses sirven para ver mangas, axilas y cómo cae la tela.": "«Arms open» is how the item comes; the other poses help check sleeves, armpits and how the fabric falls.",
  "Probador": "Try-on", "Combiná esta prenda con otras de tu biblioteca.": "Combine this item with others from your library.", "Buscar entre #": "Search among #",
  "Escena": "Scene", "Exterior": "Outdoor", "Sombra en el piso": "Floor shadow", "Malla y texturas": "Mesh & textures", "Nivel de detalle": "Level of detail", "LOD #": "LOD #",
  "El nivel # es el que se ve de cerca en el juego.": "Level # is what you see up close in the game.", "Canal": "Channel", "Canal de textura": "Texture channel", "Color": "Color", "Relieve": "Normal", "Brillo": "Gloss",
  "Peso del modelo": "Model weight", "¿Hace lento el juego?": "Does it slow down the game?", "Triángulos": "Triangles", "Vértices": "Vertices", "Mallas": "Meshes", "Liviana": "Light", "Normal": "Normal", "Pesada": "Heavy", "pesada": "heavy",
  "Colores": "Colors", "Colores con la malla encima": "Colors with the mesh on top", "Color anterior (Re Pág)": "Previous color (PgUp)", "Color siguiente (Av Pág)": "Next color (PgDn)",
  "Copiar imagen": "Copy image", "Copiar la imagen al portapapeles": "Copy the image to the clipboard", "Guardar PNG": "Save PNG", "Guardar la imagen como PNG con fondo transparente": "Save the image as a PNG with a transparent background",
  "Arrastrar: girar · Clic derecho o Mayús: mover · Rueda: acercar · #–# encuadres · R centrar · G girar solo": "Drag: rotate · Right-click or Shift: pan · Wheel: zoom · #–# framing · R center · G auto-rotate",
  "Arrastrá para girar · rueda para acercar · doble clic para centrar": "Drag to rotate · wheel to zoom · double-click to center", "Izquierda #°": "Left #°", "Derecha #°": "Right #°", "#×# px": "#×# px",
  "Cerrar": "Close", "Cancelar": "Cancel", "Siguiente": "Next", "Ver": "View",
  // Colores de acento
  "Terracota": "Terracotta", "Rosa sakura": "Sakura pink", "Verde tokiwa": "Tokiwa green", "Violeta fuji": "Fuji violet", "Índigo": "Indigo", "Ámbar yamabuki": "Yamabuki amber", "Turquesa": "Turquoise",
  // Frases sueltas que se arman con datos
  "Claves de ejemplo": "Sample keys", "Ver más": "Show more", "En tu juego": "In your game", "Borra": "Clears", "Femenino": "Female", "Masculino": "Male", "Juego base": "Base game",
  "disco mecánico": "hard disk drive", "disco sólido": "solid-state drive", "Arriba": "Top", "Abajo": "Bottom", "Entero": "Full outfit", "Un solo color": "Single color",
  "Familia": "Household", "Terreno": "Lot", "Habitación": "Room", "Otro": "Other", "Sin nombre": "Unnamed", "Cargando…": "Loading…",
  "Color # de #": "Color # of #", "Color #": "Color #",
  "# Sim, # ítems de CC": "# Sim, # CC items", "# Sims, # ítems de CC": "# Sims, # CC items", "# Sim, # ítem de CC": "# Sim, # CC item", "# Sims, # ítem de CC": "# Sims, # CC item",
  "# Sim, sin CC de Mods": "# Sim, no CC from Mods", "# Sims, sin CC de Mods": "# Sims, no CC from Mods",
  "# entradas, # con CC. # de tus # ítems aparecen en alguna.": "# entries, # with CC. # of your # items appear in at least one.",
  "# entrada, # con CC. # de tus # ítems aparecen en alguna.": "# entry, # with CC. # of your # items appear in at least one.",
  "(# KB) para que el juego rehaga las miniaturas después de cambiar mods.": "(# KB) so the game rebuilds its thumbnails after you change mods.",
  "(# MB) para que el juego rehaga las miniaturas después de cambiar mods.": "(# MB) so the game rebuilds its thumbnails after you change mods.",
  "Terracota (Cálido, el de siempre)": "Terracotta (Warm, the classic)", "Índigo (Índigo clásico)": "Indigo (Classic indigo)", "Verde tokiwa (Pino perenne)": "Tokiwa green (Evergreen pine)",
  "Ámbar yamabuki (Ocre cálido)": "Yamabuki amber (Warm ochre)", "Violeta fuji (Glicina)": "Fuji violet (Wisteria)", "Rosa sakura (Cerezo sobrio)": "Sakura pink (Muted cherry)",
  "Cálido, el de siempre": "Warm, the classic", "Índigo clásico": "Classic indigo", "Pino perenne": "Evergreen pine", "Ocre cálido": "Warm ochre", "Glicina": "Wisteria", "Cerezo sobrio": "Muted cherry",
  "Esta prenda no trae esa textura": "This item doesn't include that texture", "Las prendas del juego no hace falta instalarlas": "Game items don't need to be installed",
  "CC de tu carpeta Mods que usa (#)": "CC from your Mods folder it uses (#)", "Parte de CAS (una por swatch)": "CAS part (one per swatch)",
  "Comparando el contenido de los archivos del mismo tamaño…": "Comparing the contents of files with the same size…", "Copiar las miniaturas a C:": "Copy thumbnails to C:",
  "Cuando bajes un mod (.zip, .rar, .#z o .package), aparece acá solo.": "When you download a mod (.zip, .rar, .#z or .package), it shows up here on its own.",
  "Elegí los .package que querés juntar. Los .ts#script no se pueden combinar y no aparecen.": "Pick the .package files you want to merge. .ts#script files can't be merged and aren't listed.",
  "Esta parte no tiene malla propia (por ejemplo, maquillaje o detalles de piel).": "This part has no mesh of its own (for example, makeup or skin details).",
  "Los demás se guardan en las copias de seguridad.": "The rest are kept in the backups.",
  "Modshelf busca tu carpeta Mods en Documentos\\Electronic Arts. Si tu juego la tiene en otro lado, tocá «Elegir otra carpeta…» y elegí la carpeta que se llama Mods.": "Modshelf looks for your Mods folder in Documents\\Electronic Arts. If your game keeps it somewhere else, click «Choose another folder…» and pick the folder named Mods.",
  "Revisando qué malla usa cada prenda y si está en tu carpeta Mods o en el juego. Puede tardar un par de minutos…": "Checking which mesh each item uses and whether it's in your Mods folder or in the game. It may take a couple of minutes…",
  "Soltá .zip, .rar, .#z, .package, .ts#script o carpetas en cualquier parte de la ventana": "Drop .zip, .rar, .#z, .package, .ts#script files or folders anywhere in the window",
  "Soltá un .zip o un .package en cualquier parte de la ventana, o elegilo desde acá.": "Drop a .zip or .package anywhere in the window, or choose it here.",
  "El mismo CC está en más de un archivo. El juego carga una sola copia y la otra solo ocupa lugar; si las versiones son distintas, no sabés cuál vas a ver.": "The same CC is in more than one file. The game loads only one copy and the other just takes up space; if the versions differ, you can't know which one you'll see.",
  "Estos archivos definen los mismos recursos. Suele pasar con dos versiones de un mismo mod o con packs que incluyen lo mismo.": "These files define the same resources. It usually happens with two versions of the same mod or with packs that include the same things.",
  "Al conservar uno, los demás archivos pierden estas claves y las mallas y texturas que solo usaban esos ítems.": "When you keep one, the other files lose these keys and the meshes and textures only those items used.",
  "Al conservar uno, los demás archivos pierden estas claves.": "When you keep one, the other files lose these keys.",
  "Los originales quedan en": "The originals stay in", "y podés deshacerlo con Ctrl+Z.": "and you can undo it with Ctrl+Z.",
  "# archivo ya está en su carpeta": "# file is already in its folder", "# archivos ya están en su carpeta": "# files are already in their folder",
  "# archivo queda junto a su mod de juego (script), para que siga funcionando": "# file stays next to its game mod (script) so it keeps working",
  "# archivos quedan junto a su mod de juego (script), para que siga funcionando": "# files stay next to their game mod (script) so they keep working",
  "# archivo todavía se está leyendo: volvé a abrir esta ventana en un rato": "# file is still being read: reopen this window in a while",
  "# archivos todavía se están leyendo: volvé a abrir esta ventana en un rato": "# files are still being read: reopen this window in a while",
  "# archivo ya está en tus carpetas y no se tocan": "# file is already in your folders and won't be touched", "# archivos ya están en tus carpetas y no se tocan": "# files are already in your folders and won't be touched",
  "# archivo dañado queda donde está": "# damaged file stays where it is", "# archivos dañados quedan donde están": "# damaged files stay where they are",
  "# parte translúcida": "# translucent part", "# partes translúcidas": "# translucent parts", "# sin textura": "# without texture",
  "# archivo supera # MB": "# file over # MB", "# archivo muy grande": "# very large file",
  "No se pudo leer la carpeta Mods": "Couldn't read the Mods folder", "Elegir la carpeta Mods…": "Choose the Mods folder…", "Volver a intentar": "Try again",
  "No se encontró la carpeta Mods de Los Sims 4 en Documentos.": "The Sims 4 Mods folder wasn't found in Documents.", "Leyendo tu carpeta Mods…": "Reading your Mods folder…",
  "La carpeta Mods que elegiste no está disponible. Si está en otro disco, conectalo y volvé a intentar.": "The Mods folder you chose isn't available. If it's on another drive, connect it and try again.",
  "Esperá a que termine la instalación en curso.": "Wait for the current installation to finish.",
  "Todavía se están leyendo tus mods. Probá cuando termine.": "Your mods are still being read. Try again when it's done.",
  "Tus mods cambiaron y se está volviendo a leer Tray. Esperá un momento.": "Your mods changed and Tray is being read again. Wait a moment.",
  "No se pudo leer tu carpeta Tray": "Couldn't read your Tray folder",
  "La primera vez tarda un poco; después se usa la caché.": "The first time takes a while; after that the cache is used.",
  "Conflicto": "Conflict", "# de #": "# of #", "Unisex": "Unisex", "Niño pequeño": "Toddler", "Bebé": "Baby",
  "Rojo": "Red", "Azul": "Blue", "Gris": "Gray", "Gris oscuro": "Dark gray",
  // Frases con partes en negrita (se traducen enteras)
  "Tenés # archivos sueltos. Juntarlos en pocos archivos grandes hace que el juego cargue más rápido. Los mods de juego (scripts) no se juntan.": "You have # loose files. Merging them into a few big files makes the game load faster. Game mods (scripts) aren't merged.",
  "Hay # grupos para revisar. Quedarte con una sola copia libera espacio y evita sorpresas en el juego.": "There are # groups to review. Keeping a single copy frees up space and avoids surprises in the game.",
  "Ctrl + clic suma a la selección y Shift + clic elige un rango.": "Ctrl + click adds to the selection and Shift + click selects a range.",
  "↑ ↓ para moverte, Enter para ejecutar": "↑ ↓ to move, Enter to run",
  "Unas # pruebas para # archivos. Nada se borra: al terminar todo vuelve como estaba.": "About # tests for # files. Nothing is deleted: when done everything goes back as it was.",
  "Las miniaturas se leen de una copia guardada en C: y no del disco de Mods. Se nota sobre todo mientras Modshelf está leyendo tu carpeta. Ocupa unos # MB (# miniaturas, una por ítem). Si un archivo cambia, sus miniaturas se vuelven a copiar solas. Al desactivarla, la copia se borra.": "Thumbnails are read from a copy stored on C: instead of the Mods drive. It helps most while Modshelf is reading your folder. It takes about # MB (# thumbnails, one per item). If a file changes, its thumbnails are copied again automatically. Turning it off deletes the copy.",
  "Último escaneo: # s, todo desde la caché.": "Last scan: # s, all from cache.",
  "Último escaneo: # s, todo desde la caché. Mods está en un disco mecánico: leer todo desde cero va a unos # MB por segundo, así que la primera vez (o si se borra la caché) puede tardar bastantes minutos.": "Last scan: # s, all from cache. Mods is on a hard disk drive: reading everything from scratch runs at about # MB per second, so the first time (or if the cache is cleared) it can take quite a few minutes.",
  // Avisos, ventanas y resultados
  "Hay cambios: borrá la caché de miniaturas": "Changes made: clear the thumbnail cache", "Cerrá Los Sims # para deshacer": "Close The Sims # to undo",
  "Abrí Modshelf desde la app de escritorio": "Open Modshelf from the desktop app", "Solo se leen los archivos que cambiaron.": "Only changed files are read.",
  "Mods revisado: # archivo cambió desde la última vez": "Mods checked: # file changed since last time",
  "Mods revisado: # archivos cambiaron desde la última vez": "Mods checked: # files changed since last time", "Listo: # archivo leído de nuevo": "Done: # file re-read",
  "Listo: # archivos leídos de nuevo": "Done: # files re-read", "Caché # MB": "Cache # MB", "Caché # GB": "Cache # GB", "Los Sims # está abierto.": "The Sims # is running.",
  "Mientras el juego corre no se pueden modificar archivos de Mods: las acciones que escriben están deshabilitadas.": "While the game is running, Mods files can't be changed: write actions are disabled.",
  "Leyendo las prendas y objetos de cada archivo (": "Reading items from each file (",
  "). Ya podés usar la app: los archivos que faltan aparecen sin sus ítems, y los de la carpeta que abras se leen primero.": "). You can use the app now: remaining files show without items, and the folder you open is read first.",
  "empezando": "starting", "# de # archivos": "# of # files", "# de # archivos, # de # GB": "# of # files, # of # GB",
  "Revisando si algo cambió en Mods desde la última vez (": "Checking if anything changed in Mods since last time (",
  "). Ya podés mirar y buscar; los cambios se habilitan al terminar.": "). You can browse and search now; changes are enabled when done.",
  "Cambiaste mods: borrá": "You changed mods: delete", "(# KB) para que el juego regenere las miniaturas.": "(# KB) so the game rebuilds thumbnails.",
  "(# MB) para que el juego regenere las miniaturas.": "(# MB) so the game rebuilds thumbnails.",
  "(# GB) para que el juego regenere las miniaturas.": "(# GB) so the game rebuilds thumbnails.", "Lo más popular ahora": "Most popular now", "Recién publicados": "Newly published",
  "Con versión nueva": "With a new version", "Más descargados": "Most downloaded", "De todos los tiempos": "All time", "Ver e instalar": "View and install",
  "Conectado con CurseForge": "Connected to CurseForge", "Sección": "Section", "Cargando categorías…": "Loading categories…",
  "Cambiar o quitar tu clave de CurseForge": "Change or remove your CurseForge key", "El autor solo permite bajarlo desde su página": "The author only allows downloading from their page",
  "No mostrar más este archivo": "Don't show this file again", "hace # días": "# days ago", "hace # meses": "# months ago", "hace # años": "# years ago",
  "Publicado hace # días": "Published # days ago", "Publicado hace # meses": "Published # months ago", "Publicado hace # años": "Published # years ago",
  "Actualizado hace # días": "Updated # days ago", "Actualizado hace # meses": "Updated # months ago", "Actualizado hace # años": "Updated # years ago",
  "publicado hace # días": "published # days ago", "publicado hace # meses": "published # months ago", "publicado hace # años": "published # years ago",
  "actualizado hace # días": "updated # days ago", "actualizado hace # meses": "updated # months ago", "actualizado hace # años": "updated # years ago",
  "Todas las secciones": "All sections", "Solo los que se instalan desde acá": "Only ones installable from here",
  "Está guardada en esta computadora. Si la quitás, Modshelf usa la clave que trae incluida (si la tiene).": "It's stored on this computer. If you remove it, Modshelf uses its built-in key (if it has one).",
  "No se pudo cargar el catálogo": "Couldn't load the catalog", "No hay mods con esos filtros": "No mods match those filters",
  "Probá con otra palabra, otra categoría o sacá “Solo los que se instalan desde acá”.": "Try another word, another category, or uncheck “Only ones installable from here”.",
  "El autor solo permite bajarlo desde su página. Cuando termine de bajar, aparece en “Bajado a Descargas” para instalarlo.": "The author only allows downloading from their page. Once downloaded, it shows up in Downloads ready to install.",
  "Instalar los # nuevos": "Install all # new", "En tu carpeta Descargas": "In your Downloads folder",
  "Mods de los últimos # días. Antes de copiar nada vas a ver qué trae cada uno y dónde va.": "Mods from the last # days. Before copying anything, you'll see what's inside each one and where it goes.",
  "No se pudo leer la ropa del juego": "Couldn't read the game's clothes", "No hay prendas con esos filtros": "No items match those filters",
  "Tray no incluye las familias de tus partidas guardadas": "Tray doesn't include households from your saves", "Nada coincide con los filtros": "Nothing matches the filters",
  "Todavía no hay nada de este tipo": "Nothing of this type yet", "Este archivo está vacío": "This file is empty",
  "Probá con otro texto o quitá algún filtro.": "Try different text or clear a filter.",
  "Cuando instales CC de este tipo, aparece acá.": "When you install CC of this type, it shows up here.",
  "Agregale archivos con “Agregar archivos”, o deshacé el último cambio con Ctrl+Z.": "Add files with “Add files”, or undo the last change with Ctrl+Z.",
  "Archivos (los que dicen “Leyendo ítems…” se leen primero porque abriste esta carpeta)": "Files (those saying “Reading items…” are read first because you opened this folder)",
  "El juego solo carga scripts hasta una carpeta de profundidad": "The game only loads scripts up to one folder deep",
  "Los mods de juego no tienen vista previa. Tocá “Ver carpeta” para ver dónde están.": "Game mods have no preview. Click “View folder” to see where they are.",
  "# ítem seleccionado": "# item selected", "# ítems seleccionados": "# items selected", "Resumen del archivo": "File summary", "Definición de objeto": "Object definition",
  "Fuera del filtro actual": "Outside current filter", "# ítem (# KB)": "# item (# KB)", "# ítem (# MB)": "# item (# MB)", "# ítem (# GB)": "# item (# GB)",
  "# ítems (# KB)": "# items (# KB)", "# ítems (# MB)": "# items (# MB)", "# ítems (# GB)": "# items (# GB)",
  "Listo: ya se leyeron los ítems de todos los archivos": "Done: items read from all files", "archivos sin prendas ni objetos": "files without clothes or objects",
  "todavía leyéndose": "still reading", "sin usar en Tray": "unused in Tray", "# recursos sin ítem (tuning, textos)": "# non-item resources (tuning, texts)",
  "Quedan # KB hasta el tamaño recomendado (# MB)": "# KB left before the recommended size (# MB)",
  "Quedan # MB hasta el tamaño recomendado (# MB)": "# MB left before the recommended size (# MB)",
  "Superó el tamaño recomendado por # KB: conviene dividirlo": "Over the recommended size by # KB: consider splitting it",
  "Superó el tamaño recomendado por # MB: conviene dividirlo": "Over the recommended size by # MB: consider splitting it",
  "Superó el tamaño recomendado por # GB: conviene dividirlo": "Over the recommended size by # GB: consider splitting it",
  "Qué ocupa este archivo. Hacé clic en una franja para filtrar.": "What's taking up space in this file. Click a bar to filter.", "Por categoría": "By category",
  "Agregar archivos": "Add files", "Dañado": "Damaged", "Ver carpeta": "View folder",
  "Se muestran # de #. Usá la vista Por carpeta para ver el resto.": "Showing # of #. Use the By folder view to see the rest.", "Quitar del merge": "Remove from merge",
  "Tamaño total": "Total size", "Tenés otra copia de esto en otro archivo.": "You have another copy of this in another file.", "# triángulos": "# triangles",
  "# recursos, # compartidos con otros ítems": "# resources, # shared with other items", "Hay # cosa para revisar": "There is # thing to review",
  "No encontramos nada roto ni repetido en tu carpeta Mods.": "Nothing broken or duplicated was found in your Mods folder.", "Tu carpeta está desordenada": "Your folder is messy",
  "Tenés descargas nuevas": "You have new downloads", "# archivo bajado en los últimos días que todavía no instalaste.": "# file downloaded recently that you haven't installed yet.",
  "# archivos bajados en los últimos días que todavía no instalaste.": "# files downloaded recently that you haven't installed yet.", "Ver descargas": "View downloads",
  "# archivo dañado": "# damaged file", "# archivos dañados": "# damaged files",
  "El juego no los puede usar. Podés sacarlos de la carpeta sin perder nada más.": "The game can't use them. You can remove them from the folder without losing anything else.",
  "# mod de juego que el juego no encuentra": "# game mod the game can't find", "# mods de juego que el juego no encuentra": "# game mods the game can't find",
  "Están en demasiadas subcarpetas. Hay que subirlos a una carpeta de profundidad como máximo.": "They're nested too deep. Move them up to at most one folder deep.",
  "# ítem repetido entre archivos": "# item duplicated across files", "Último escaneo: # s, # archivo leído de nuevo.": "Last scan: # s, # file re-read.",
  "Último escaneo: # s, # archivos leídos de nuevo.": "Last scan: # s, # files re-read.",
  "Mods está en un disco mecánico: leer todo desde cero va a unos # MB por segundo, así que la primera vez (o si se borra la caché) puede tardar bastantes minutos.": "Mods is on a hard disk drive: reading everything from scratch runs at about # MB per second, so the first time (or if the cache is cleared) it can take quite a few minutes.",
  "Mods está en un disco sólido.": "Mods is on a solid-state drive.", "# grupo de archivos": "# file group",
  "Estos archivos traen lo mismo. Suele pasar con dos versiones de un mismo mod.": "These files contain the same things. It usually happens with two versions of the same mod.",
  "Ojo:": "Note:",
  "si uno de estos mods pisa al otro a propósito (un parche, un reemplazo por defecto, una traducción), conservá el que tiene que ganar.": "if one of these mods intentionally overrides the other (a patch, default replacement, or translation), keep the one that should win.",
  "# archivos están sueltos en Mods, sin carpeta. Te proponemos un orden por tipo, con vista previa.": "# files are loose in Mods, with no folder. We suggest organizing them by type, with a preview.",
  "El juego solo carga .ts#script hasta # carpeta dentro de Mods.": "The game only loads .ts#script files up to # folder deep inside Mods.",
  "No hay nada que requiera tu atención.": "Nothing needs your attention.", "# aviso": "# notice", "y # más": "and # more", "Preparando # archivo…": "Preparing # file…",
  "Preparando # archivos…": "Preparing # files…", "Instalar # archivo": "Install # file", "Instalar # archivos": "Install # files",
  "Revisá el destino de cada uno.": "Check where each file goes.", "# es una actualización: lo que estaba va a la copia de seguridad.": "# is an update: the previous file goes to backups.",
  "# son actualizaciones: lo que estaba va a la copia de seguridad.": "# are updates: the previous files go to backups.",
  "# script está a más de # carpeta de profundidad dentro de Mods. El juego no los carga así.": "# script is more than # folder deep inside Mods. The game won't load it like this.",
  "# scripts están a más de # carpeta de profundidad dentro de Mods. El juego no los carga así.": "# scripts are more than # folder deep inside Mods. The game won't load them like this.",
  "No se puede leer: volvé a bajarlo": "Can't be read: download it again", "Sin ítems de CC (tuning u otros)": "No CC items (tuning or other)",
  "# archivo no se instala (leeme, imágenes…)": "# file won't be installed (readme, images…)", "# archivos no se instalan (leeme, imágenes…)": "# files won't be installed (readme, images…)",
  "Los scripts quedaron a una carpeta de profundidad": "Scripts moved to one folder deep",
  "Se descomprime en una carpeta temporal fuera de Mods y se mira qué trae cada .package.": "Extracting to a temporary folder outside Mods and checking each .package.",
  "Reemplazar el que está": "Replace existing", "Dejar los dos": "Keep both", "Profundidad #: tiene que ser # como máximo": "Depth #: must be # at most", "Qué es": "What it is",
  "No hay nada para instalar": "Nothing to install", "Buscar en el archivo": "Search in file", "Quitar la selección": "Remove selection", "Moverse entre ítems": "Move between items",
  "Sumar o quitar el ítem activo": "Toggle active item in selection", "Ver el ítem activo en #D": "View active item in #D", "Ir a cada sección": "Go to each section",
  "No había caché de miniaturas para borrar.": "No thumbnail cache to clear.", "Calculando cuánto ocuparía…": "Calculating how much space it would take…",
  "El disco del sistema también es mecánico, así que casi no se nota la diferencia.": "The system drive is also a hard disk drive, so you'll barely notice a difference.",
  "Mods ya está en un disco sólido, así que casi no se nota la diferencia.": "Mods is already on a solid-state drive, so you'll barely notice a difference.",
  "Copiando las miniaturas en segundo plano": "Copying thumbnails in the background", "Listo: las miniaturas ya se muestran desde la copia": "Done: thumbnails are now loaded from the copy",
  "Repetidos y cosas que pueden fallar": "Duplicates and things that may break", "Tema, modo de uso y carpetas": "Theme, mode and folders",
  "Soltá o elegí .zip, .rar, .#z, .package o .ts#script": "Drop or choose .zip, .rar, .#z, .package or .ts#script", "Lee de nuevo los archivos que cambiaron": "Re-reads files that changed",
  "Se borró localthumbcache.package (# KB). El juego la vuelve a crear al abrir.": "Deleted localthumbcache.package (# KB). The game will recreate it on launch.",
  "Se borró localthumbcache.package (# MB). El juego la vuelve a crear al abrir.": "Deleted localthumbcache.package (# MB). The game will recreate it on launch.",
  "Se borró localthumbcache.package (# GB). El juego la vuelve a crear al abrir.": "Deleted localthumbcache.package (# GB). The game will recreate it on launch.",
  "Se nota sobre todo mientras Modshelf está leyendo tu carpeta.": "It helps most while Modshelf is reading your folder.", "Ocupa unos": "It takes about",
  "(# miniaturas, una por ítem).": "(# thumbnails, one per item).",
  "Si un archivo cambia, sus miniaturas se vuelven a copiar solas.": "If a file changes, its thumbnails are copied again automatically.",
  "Al desactivarla, la copia se borra.": "Turning it off deletes the copy.", "Quedan # KB de una copia anterior.": "# KB remain from a previous copy.",
  "Quedan # MB de una copia anterior.": "# MB remain from a previous copy.", "Quedan # GB de una copia anterior.": "# GB remain from a previous copy.",
  "Copiando: # de # archivos.": "Copying: # of # files.", "# ítems, # KB": "# items, # KB", "# ítems, # MB": "# items, # MB", "# ítems, # GB": "# items, # GB",
  "# ítems en # merges. Abre el que más tiene.": "# items in # merges. Opens the one with the most.", "# archivo desactivado": "# disabled file",
  "# archivos desactivados": "# disabled files", "Guardar en este perfil lo que tenés desactivado ahora": "Save your currently disabled mods to this profile",
  "Encontramos # copia idéntica byte a byte a otro archivo. El juego carga las dos y no gana nada: sacar las de más libera espacio.": "Found # byte-for-byte identical copy of another file. The game loads both with no benefit: removing extras frees up space.",
  "Encontramos # copias idénticas byte a byte a otro archivo. El juego carga las dos y no gana nada: sacar las de más libera espacio.": "Found # byte-for-byte identical copies of other files. The game loads both with no benefit: removing extras frees up space.",
  "No hay archivos duplicados exactos.": "No exact duplicate files.", "y # prenda más": "and # more item", "y # prendas más": "and # more items",
  "Todas tus prendas tienen su malla.": "All your items have their mesh.", "No hay recolores huérfanos.": "No orphaned recolors.", "Elegí al menos un archivo.": "Pick at least one file.",
  "desactivar # archivo sin malla": "disable # file without mesh", "desactivar # archivos sin malla": "disable # files without mesh", "Última prueba": "Last test",
  "y # archivo más": "and # more file", "y # archivos más": "and # more files", "Moviendo archivos…": "Moving files…",
  "Listo: todo quedó como estaba antes de buscar": "Done: everything is back to how it was before searching", "y # archivo más que va con él": "and # more file that goes with it",
  "y # archivos más que van con él": "and # more files that go with it", "Elegí prendas: los objetos no se usan en Sims al azar": "Pick clothing items: objects aren't used on random Sims",
  "No se pudo: sin cambios": "Couldn't do it: no changes", "El juego deja de cargar este archivo.": "The game stops loading this file.",
  "El juego deja de cargar este archivo y las": "The game stops loading this file and the", "prendas u objetos que trae.": "items it contains.",
  "No se borra: queda guardado en": "It isn't deleted: it's kept in",
  ", junto a Mods, y lo volvés a activar cuando quieras desde «Mods desactivados».": ", next to Mods, and you can re-enable it anytime from “Disabled mods”.",
  "El juego no carga estos archivos. Elegí cuáles volver a activar.": "The game doesn't load these files. Pick which ones to re-enable.",
  "Se queda el de ruta más corta de cada grupo. Las copias van a Modshelf_Backups y se pueden devolver desde el Historial.": "The one with the shortest path in each group is kept. The copies go to Modshelf_Backups and can be restored from History.",
  "Puede necesitar el pack": "May need pack", "o una prenda de otro creador.": "or an item from another creator.", "Encontramos": "Found", "# prenda": "# item", "# prendas": "# items",
  "en # archivo cuya forma (la malla) no está ni en tu carpeta Mods ni en el juego. En el juego se ven": "in # file whose shape (mesh) is neither in your Mods folder nor in the game. In the game they look",
  "en # archivos cuya forma (la malla) no está ni en tu carpeta Mods ni en el juego. En el juego se ven": "in # files whose shape (mesh) is neither in your Mods folder nor in the game. In the game they look",
  "invisibles": "invisible", "o no aparecen.": "or don't appear.", "Suele pasar con los": "This usually happens with", "recolores": "recolors",
  ": necesitan la prenda original de otro creador, o un pack de EA que no tenés instalado.": ": they need the original item from another creator, or an EA pack you don't have installed.",
  "Desactivar no borra nada: el juego deja de cargarlos y los volvés a activar desde Herramientas → Mods desactivados. Si un archivo trae otras prendas que sí se ven, también se desactivan.": "Disabling doesn't delete anything: the game stops loading them and you can re-enable them from Tools → Disabled mods. If a file contains other items that do show up, they're disabled too.",
  "Desactivar los elegidos": "Disable selected", "Ahora solo está desactivado el sospechoso:": "Only the suspect is disabled now:",
  "Si el problema ya no pasa, es este.": "If the problem is gone, this is the one.", ". Si el problema ya no pasa, es este.": ". If the problem is gone, this is the one.",
  "Desactivamos # archivo para esta prueba. Quedan # sospechosos de #.": "We disabled # file for this test. # suspects left out of #.",
  "Desactivamos # archivos para esta prueba. Quedan # sospechosos de #.": "We disabled # files for this test. # suspects left out of #.",
  "Abrí Los Sims # y fijate si el problema sigue.": "Open The Sims # and see if the problem is still there.", "Cuando termines,": "When you're done,", "cerrá el juego": "close the game",
  "y contestá:": "and answer:", "Sí, sigue el problema": "Yes, the problem is still there", "Seguir después": "Continue later",
  "Con el último sospechoso desactivado el problema seguía, así que probablemente no lo causa un mod: puede ser el juego, la partida guardada o la caché.": "With the last suspect disabled the problem was still there, so it's probably not caused by a mod: it may be the game, the save file, or the cache.",
  "Ya volvimos a activar todo. Podés probar borrar la caché de miniaturas desde Herramientas o reparar el juego desde EA app o Steam.": "Everything has been re-enabled. You can try clearing the thumbnail cache from Tools or repairing the game from EA app or Steam.",
  "Ya volvimos a activar todo lo demás. Conviene buscar una versión nueva en la página del creador. ¿Qué hacemos mientras tanto?": "Everything else has been re-enabled. You should look for a newer version on the creator's page. What do we do in the meantime?",
  "Contando tus mods…": "Counting your mods…",
  "Unas # pruebas para # archivo. Nada se borra: al terminar todo vuelve como estaba.": "About # tests for # file. Nothing is deleted: when done everything goes back as it was.",
  "Es todo lo que tiene, así que el archivo sale de Mods.": "That's everything in it, so the file will be removed from Mods.", "Nombre del merge nuevo": "New merge name",
  "Se reescribe con los archivos nuevos adentro.": "Rewritten with the new files inside.", "No hay merges en esta carpeta.": "No merges in this folder.", "# KB en total": "# KB total",
  "# MB en total": "# MB total", "# GB en total": "# GB total", "# MB en total: supera los # MB recomendados.": "# MB total: exceeds the recommended # MB.",
  "# GB en total: supera los # MB recomendados.": "# GB total: exceeds the recommended # MB.",
  "Funciona igual, pero un merge muy grande es más lento de abrir en Sims # Studio y de reescribir.": "It still works, but a very large merge is slower to open in Sims # Studio and to rewrite.",
  "# ítem repetido": "# duplicated item", "Se quitan # ítem repetido y # clave de:": "Removing # duplicated item and # key from:",
  "Se quitan # ítem repetido y # claves de:": "Removing # duplicated item and # keys from:", "Se quitan # ítems repetidos y # clave de:": "Removing # duplicated items and # key from:",
  "Se quitan # ítems repetidos y # claves de:": "Removing # duplicated items and # keys from:", "Se quitan # clave de:": "Removing # key from:",
  "Se quitan # claves de:": "Removing # keys from:", "Buscar archivo": "Search file", "Poné un nombre para el archivo nuevo.": "Enter a name for the new file.",
  "El archivo queda hasta # KB más liviano.": "The file will be up to # KB smaller.", "El archivo queda hasta # MB más liviano.": "The file will be up to # MB smaller.",
  "El archivo queda hasta # GB más liviano.": "The file will be up to # GB smaller.",
  "Las mallas y texturas que comparten con otros ítems del archivo se conservan.": "Meshes and textures shared with other items in the file are kept.",
  "Antes de reescribirlo, el archivo original se guarda completo en": "Before rewriting it, the full original file is saved in", ", fuera de Mods.": ", outside Mods.",
  "Podés deshacerlo con Ctrl+Z.": "You can undo it with Ctrl+Z.", "Sumar a un merge que ya tenés": "Add to an existing merge",
  "Los # archivos no comparten ninguna clave. Se pueden juntar sin elegir nada.": "These # files don't share any keys. They can be merged without picking anything.",
  "Estos recursos están en más de un archivo y en el merge entra una sola copia. Por defecto se conserva la del archivo más nuevo.": "These resources are in more than one file and only one copy goes into the merge. By default the one from the newest file is kept.",
  "Si un archivo queda vacío, sale de Mods.": "If a file becomes empty, it's removed from Mods.", "Los originales se guardan en": "The originals are saved in",
  "Conservar el más nuevo en # conflicto entre merges": "Keep the newest in # merge conflict", "Conservar el más nuevo en # conflictos entre merges": "Keep the newest in # merge conflicts",
  "Los conflictos que involucran mods sueltos (tuning, animaciones, CC que pisa otro a propósito) no se tocan: revisalos de a uno. Puede tardar unos minutos con merges grandes.": "Conflicts involving loose mods (tuning, animations, CC that intentionally overrides another) aren't touched: review them one by one. This may take a few minutes with large merges.",
  "Mover # ítem a otro archivo": "Move # item to another file", "Mover # ítems a otro archivo": "Move # items to another file",
  "Lo que comparten con ítems que se quedan, se copia.": "Anything shared with items staying behind is copied.",
  "Los dos archivos se guardan en Modshelf_Backups. Ctrl+Z lo deshace.": "Both files are backed up in Modshelf_Backups. Ctrl+Z undoes it.",
  "Sirve para abrirlos en Sims # Studio o para aislar CC que da problemas.": "Useful for opening them in Sims # Studio or isolating problematic CC.",
  "Modo avanzado: se ven archivos, claves y todas las herramientas.": "Advanced mode: shows files, keys and every tool.",
  "Listo: # archivo ordenado en carpetas": "Done: # file organized into folders", "Listo: # archivos ordenados en carpetas": "Done: # files organized into folders",
  "Juntarlos en pocos archivos grandes hace que el juego cargue más rápido. Los mods de juego (scripts) no se juntan.": "Merging them into a few big files makes the game load faster. Game mods (scripts) aren't merged.",
  "No hay nada repetido. Quedarte con una sola copia libera espacio y evita sorpresas en el juego.": "Nothing is duplicated. Keeping a single copy frees up space and avoids surprises in the game.",
  "(# GB) para que el juego rehaga las miniaturas después de cambiar mods.": "(# GB) so the game rebuilds its thumbnails after you change mods.",
  "Mirando qué hay en cada archivo…": "Checking what's inside each file…", "y # carpetas más": "and # more folders", "y # más…": "and # more…",
  "Se mueve # archivo a una carpeta según su contenido. Los archivos no cambian: solo de lugar.": "# file will be moved to a folder based on its content. Files aren't changed, just moved.",
  "Se mueven # archivos a una carpeta según su contenido. Los archivos no cambian: solo de lugar.": "# files will be moved to a folder based on their content. Files aren't changed, just moved.",
  "Separar también por creador (por ejemplo, Pelo\\Creador)": "Also split by creator (for example, Hair\\Creator)",
  "Las carpetas que queden vacías se borran. Podés deshacerlo desde el Historial.": "Any folders left empty are removed. You can undo this from History.",
  "Hay una versión nueva de Modshelf": "There's a new version of Modshelf",
  "Se baja, se instala y Modshelf se vuelve a abrir solo. Tus mods, ajustes y copias de seguridad no se tocan.": "It downloads, installs, and Modshelf reopens on its own. Your mods, settings and backups aren't touched.",
  "Más tarde": "Later", "Hiciste otros cambios después: deshacelos en orden con Ctrl+Z.": "You made other changes after this: undo them in order with Ctrl+Z.",
  "Cerrá Los Sims # para hacer cambios en tus mods.": "Close The Sims # to make changes to your mods.",
  "Esperá unos segundos: Modshelf está revisando si algo cambió en Mods.": "Wait a few seconds: Modshelf is checking if anything changed in Mods.",
  "Cerrá Los Sims # para hacer cambios": "Close The Sims # to make changes", "Esperá a que termine la revisión de Mods": "Wait for the Mods check to finish", "Iluminación": "Lighting",
  "Decoración": "Decoration",
  "Si lo quitás, al ubicarlas en el juego van a aparecer sin esa ropa o ese peinado.": "If you remove it, they will appear in the game without those clothes or hair.",
  "Leyendo tu carpeta Tray…": "Reading your Tray folder…",
  "Todavía se están leyendo archivos de tu carpeta Mods, así que esta lista de CC sin usar puede estar incompleta. Esperá a que termine el escaneo para quitar ítems en bloque.": "Files in your Mods folder are still being read, so this unused CC list may be incomplete. Wait for the scan to finish to bulk remove items.",
  "Todavía no se leyó tu carpeta Tray, así que no se sabe qué CC usan tus familias.": "Your Tray folder hasn't been read yet, so it's unknown which CC your households use.",
  "Filtrar por categoría": "Filter by category", "ítem elegido": "item selected", "ítems elegidos": "items selected", "archivo que se toca": "file touched",
  "archivos que se tocan": "files touched", "archivo que se toca (# queda vacío)": "file touched (# becomes empty)",
  "archivos que se tocan (# queda vacío)": "files touched (# becomes empty)", "archivos que se tocan (# quedan vacíos)": "files touched (# become empty)",
  "Las mallas y texturas que comparten con otros ítems del mismo archivo se conservan.": "Meshes and textures shared with other items in the same file are kept.",
  "# archivo queda vacío y sale de Mods.": "# file becomes empty and is removed from Mods.", "# archivos quedan vacíos y salen de Mods.": "# files become empty and are removed from Mods.",
  "ítem a quitar": "item to remove", "ítems a quitar": "items to remove", "Quitar en bloque solo está disponible en la app instalada.": "Bulk remove is only available in the installed app.",
  "Avance de eliminación": "Removal progress", "Algunos archivos no se pudieron modificar": "Some files couldn't be modified",
  "No se pudieron modificar los archivos": "Couldn't modify the files",
  "Se actualizaron # archivo sin problemas (podés deshacerlo con Ctrl+Z), pero # archivo falló:": "# file updated without issues (you can undo with Ctrl+Z), but # file failed:",
  "Se actualizaron # archivo sin problemas (podés deshacerlo con Ctrl+Z), pero # archivos fallaron:": "# file updated without issues (you can undo with Ctrl+Z), but # files failed:",
  "Se actualizaron # archivos sin problemas (podés deshacerlo con Ctrl+Z), pero # archivo falló:": "# files updated without issues (you can undo with Ctrl+Z), but # file failed:",
  "Se actualizaron # archivos sin problemas (podés deshacerlo con Ctrl+Z), pero # archivos fallaron:": "# files updated without issues (you can undo with Ctrl+Z), but # files failed:",
  "No se quitó ningún ítem.": "No items were removed.", "El juego no guardó retrato de este Sim": "The game didn't save a portrait for this Sim",
  "No usa ningún ítem de tu carpeta Mods: solo contenido del juego.": "Doesn't use any items from your Mods folder: game content only.",
  "Todavía se están leyendo algunos archivos de Mods, así que puede faltar CC en la lista.": "Some Mods files are still being read, so some CC may be missing from the list.",
  "Todavía no se leyó tu carpeta Tray, así que no se sabe si alguna familia usa estos ítems.": "Your Tray folder hasn't been read yet, so it's unknown whether any household uses these items.",
  "Cuando guardes una familia, un terreno o una habitación en la biblioteca del juego, aparece acá con el CC que usa.": "When you save a household, lot or room to your in-game library, it shows up here with the CC it uses.",
  "※ Los objetos que tenés en terrenos de tus partidas guardadas no aparecen en Tray.": "※ Objects placed on lots in your saved games don't appear in Tray.",
  "# según filtros (# sin usar)": "# matching filters (# unused)", "# de # sin usar": "# of # unused", "# a quitar (# de # sin usar)": "# to remove (# of # unused)",
  "Mostrando #–# de # archivos · # marcados en total": "Showing #–# of # files · # checked in total", "Página # de #": "Page # of #",
  "CC que no usa ninguna familia de Tray": "CC not used by any Tray household", "# de # ítems, en # archivo.": "# of # items, in # file.",
  "# de # ítems, en # archivos.": "# of # items, in # files.", "En # de ellos no se usa nada (# KB).": "Nothing is used in # of them (# KB).",
  "En # de ellos no se usa nada (# MB).": "Nothing is used in # of them (# MB).", "En # de ellos no se usa nada (# GB).": "Nothing is used in # of them (# GB).",
  "Esto mira solo tu carpeta Tray. No incluye las familias de tus partidas guardadas, el CC que usás al crear Sims nuevos, ni los detalles de piel o reemplazos que el juego aplica a todos. Antes de quitar algo, revisá que de verdad no lo uses.": "This only checks your Tray folder. It doesn't include households in your saves, CC you use when creating new Sims, or skin details and default replacements applied to everyone. Before removing anything, make sure you really don't use it.",
  "Categorías a quitar": "Categories to remove", "Todos los creadores (#)": "All creators (#)", "Archivos con CC sin usar (#)": "Files with unused CC (#)",
  "tamaño del archivo completo": "full file size",
  "Esto mira solo tu carpeta Tray. No incluye las familias de tus partidas guardadas, el CC que usás al crear Sims nuevos, ni los detalles de piel o reemplazos por defecto.": "This only checks your Tray folder. It doesn't include households in your saves, CC you use when creating new Sims, or skin details and default replacements.",
  "Antes de reescribir cada archivo, el original se guarda completo en": "Before rewriting each file, the full original is saved in",
  "Podés deshacer todo junto con Ctrl+Z.": "You can undo everything together with Ctrl+Z.", "Cada archivo se copia primero a": "Each file is first copied to",
  "antes de reescribirse. Esperá a que termine.": "before being rewritten. Wait for it to finish.",
  "No cierres la ventana mientras se escriben los archivos.": "Don't close the window while files are being written.", "CC de tu carpeta Mods que usa": "CC from your Mods folder it uses",
  "Respuesta inválida": "Invalid response", "Sin textura": "No texture", "Marrón": "Brown", "Marrón oscuro": "Dark brown", "Marrón claro": "Light brown",
  "Esta computadora no puede mostrar #D (WebGL # no está disponible).": "This computer can't display #D (WebGL # isn't available).",
  "Imagen guardada en tu carpeta Descargas": "Image saved to your Downloads folder", ", es una prenda liviana.": ", it's a light item.", ", es una prenda normal.": ", it's a normal item.",
  ", es una prenda pesada.": ", it's a heavy item.", ", es un objeto liviano.": ", it's a light object.", ", es un objeto normal.": ", it's a normal object.",
  ", es un objeto pesado.": ", it's a heavy object.", ", es un atuendo liviano.": ", it's a light outfit.", ", es un atuendo normal.": ", it's a normal outfit.",
  ", es un atuendo pesado.": ", it's a heavy outfit.", "No hay cuerpo base para esta edad": "No base body for this age", "No se encontró el juego instalado": "Installed game not found",
  "Los niveles más altos se usan cuando el Sim está lejos de la cámara.": "Higher levels are used when the Sim is far from the camera.",
  "Elegí dos prendas o dos objetos para comparar": "Pick two clothing items or two objects to compare", "Estado del objeto": "Object state", "Para dormir": "Sleep", "Baño": "Bathing",
  "Profesión": "Career", "Situación": "Situation", "Natación": "Swimwear", "Frío": "Cold weather", "Buscando las partes del atuendo…": "Finding outfit parts…",
  "No se encontró ninguna malla para este atuendo.": "No mesh was found for this outfit.", "Peso del atuendo": "Outfit weight", "# parte (# de tu CC).": "# part (# from your CC).",
  "# partes (# de tu CC).": "# parts (# from your CC).", "# parte no está ni en Mods ni en el juego.": "# part isn't in Mods or the game.",
  "# partes no están ni en Mods ni en el juego.": "# parts aren't in Mods or the game.", "Piel con su tono, maquillaje y tatuajes.": "Skin with its tone, makeup and tattoos.",
  "Forma de cara y cuerpo: # de # ajuste.": "Face and body shape: # of # modifier.", "Forma de cara y cuerpo: # de # ajustes.": "Face and body shape: # of # modifiers.",
  "Forma de cara y cuerpo: # de # ajuste (el resto todavía no se aplica).": "Face and body shape: # of # modifier (the rest isn't applied yet).",
  "Forma de cara y cuerpo: # de # ajustes (el resto todavía no se aplica).": "Face and body shape: # of # modifiers (the rest isn't applied yet).",
  "Referencia orientativa para este tipo de prenda. La vista muestra texturas de hasta # px.": "Rough guide for this type of item. The view shows textures up to # px.",
  "Referencia orientativa para este tipo de objeto. La vista muestra texturas de hasta # px.": "Rough guide for this type of object. The view shows textures up to # px.",
  "Referencia orientativa para este tipo de atuendo. La vista muestra texturas de hasta # px.": "Rough guide for this type of outfit. The view shows textures up to # px.",
  "Girá o acercá cualquiera de las dos: la otra la sigue, así ves las diferencias desde el mismo ángulo.": "Rotate or zoom either one: the other follows, so you can see differences from the same angle.",
  "# vértices": "# vertices",
};

const norm = t => t.replace(/\s+/g, " ").trim();
const NUM = /\d[\d.,]*/g;
const ATTRS = ["title", "placeholder", "aria-label"];

/* Nombres de tipos de recurso (los mismos que TYPE_NAMES en state.js). */
const TYPES = {
  "partes de CAS": "CAS parts", "objetos": "objects", "catálogo de objetos": "object catalog entries", "animaciones": "animations",
  "cabeceras de animación": "animation headers", "sonidos": "sounds", "textos": "texts", "datos de tuning": "tuning data", "tuning": "tuning",
};
const AGE = "Bebé|Niño pequeño|Niño|Adolescente|Joven adulto|Adulto|Anciano";
const N = "(\\d[\\d.,]*)";
const count = (n, noun) => `${n} ${noun}${n === "1" ? "" : "s"}`;
const andList = x => x.replace(/ y /g, " and ");
/* Frases que llevan datos del usuario (nombres de archivo, Sims, creadores): se traduce lo fijo
 * y el dato queda como está. */
const RULES = [
  [/^Deshecho: (.+?)(\. Algunos archivos ya no estaban y se saltearon\.)?$/, (x, skipped) => `Undone: ${one(x) || x}${skipped ? ". Some files were gone and were skipped." : ""}`],
  // Entradas del Historial
  [new RegExp(`^combinar ${N} archivos? en (.+)$`), (n, x) => `merge ${count(n, "file")} into ${x}`],
  [new RegExp(`^quitar ${N} ítems?( sin usar)? de (.+)$`), (n, unused, x) => `remove ${count(n, unused ? "unused item" : "item")} from ${one(x) || x}`],
  [new RegExp(`^(mover|extraer) ${N} ítems? (?:a|de) (.+)$`), (verb, n, x) => verb === "mover" ? `move ${count(n, "item")} to ${x}` : `extract ${count(n, "item")} from ${x}`],
  [new RegExp(`^(instalar|ordenar) ${N} archivos?( en carpetas)?$`), (verb, n, folders) => `${verb === "instalar" ? "install" : "sort"} ${count(n, "file")}${folders ? " into folders" : ""}`],
  [new RegExp(`^(activar|desactivar) ${N} archivos?( sin malla)?$`), (verb, n, mesh) => `${verb === "activar" ? "enable" : "disable"} ${count(n, "file")}${mesh ? " without mesh" : ""}`],
  [/^(activar|desactivar) (.+\.(?:package|ts4script))$/i, (verb, x) => `${verb === "activar" ? "enable" : "disable"} ${x}`],
  [/^resolver conflicto en favor de (.+)$/, x => `resolve conflict in favor of ${x}`],
  [new RegExp(`^resolver ${N} conflictos? entre merges$`), n => `resolve ${count(n, "conflict")} between merges`],
  [new RegExp(`^sacar ${N} copias? exactas?$`), n => `remove ${n === "1" ? "1 exact copy" : `${n} exact copies`}`],
  [/^No se pudieron borrar las copias: (.+)$/, x => `Couldn't delete the backups: ${x}`],
  [/^Es de una sesión anterior, del (.+)\.$/, d => `It's from an earlier session, on ${d}.`],
  [/^No se pudo deshacer: (.+)\. El cambio sigue en el Historial\.$/, x => `Couldn't undo: ${x}. The change stays in History.`],
  [/^Hay una versión nueva de Modshelf \((.+)\)\.$/, x => `There's a new version of Modshelf (${x}).`],
  [/^Deshacer: (.+) \(Ctrl\+Z\)$/, x => `Undo: ${x} (Ctrl+Z)`],
  [new RegExp(`^${N} recursos? en común \\((.+)\\)$`), (n, x) => `${n} shared resource${n === "1" ? "" : "s"} (${TYPES[x] || x})`],
  [new RegExp(`^${N} recursos (.+) en común$`), (n, x) => `${n} ${x} resources in common`],
  [new RegExp(`^${N} (.+) en común$`), (n, x) => TYPES[x] ? `${n} ${TYPES[x]} in common` : null],
  [new RegExp(`^(.+) y ${N} más$`), (x, n) => `${andList(x)} and ${n} more`],
  [/^Lo usan? (.+) de tu Tray: (.+)\.$/, (x, names) => { const o = tr(x); return o ? `Used by ${o} in your Tray: ${andList(names)}.` : null; }],
  [new RegExp(`^${N} entradas?$`), n => `${n} entr${n === "1" ? "y" : "ies"}`],
  [/^El más grande es (.+)\.$/, x => `The largest is ${x}.`],
  [/^(Familia|Terreno|Habitación|Otro)(?: de (.+))?, guardada el (.+)$/, (k, who, d) => `${EN[k]}${who ? ` by ${who}` : ""}, saved on ${d}`],
  [/^Vista 3D de (.*?)(\. Flechas para girar\.)?$/, (x, arrows) => `3D view of ${x}${arrows ? ". Arrow keys to rotate." : ""}`],
  [/^(.+): buscar una prenda para combinar$/, x => `${EN[x] || x}: find an item to combine`],
  [/^Parte de (abajo|arriba): (.*)$/, (w, x) => `${w === "abajo" ? "Bottom" : "Top"}: ${x}`],
  [new RegExp(`^(${AGE}) a (${AGE})$`), (a, b) => `${EN[a]} to ${EN[b]}`],
  [new RegExp(`^${N} archivos? elegidos?, (.+)$`), (n, x) => `${n} file${n === "1" ? "" : "s"} selected, ${x}`],
  [new RegExp(`^${N} ítems? elegidos?$`), n => `${n} item${n === "1" ? "" : "s"} selected`],
  [/^No se pudieron cargar más: (.+)$/, x => `Couldn't load more: ${x}`],
  [/^Ver (.+)$/, x => `View ${x}`],
  [/^(.+): (\d[\d.,]*) ítems, (.+)$/, (name, n, sz) => `${name}: ${n} items, ${sz}`],
  [/^Mostrando todo lo de (.+) en esta vista$/, x => `Showing everything by ${x} in this view`],
  [/^Mostrando todo lo de (.+) en este archivo$/, x => `Showing everything by ${x} in this file`],
  [/^Nada coincide con "(.+)"\.$/, x => `Nothing matches "${x}".`],
  [/^No se pudo quitar del Historial: (.+)$/, x => `Couldn't remove from History: ${x}`],
  [/^Listo: (\d[\d.,]*) archivos? instalados? \(([^)]+)\)(?:, (\d[\d.,]*) actualizados?)?(?:, (\d[\d.,]*) sin instalar)?$/, (n, sz, upd, sk) => `Done: ${n} file${n === "1" ? "" : "s"} installed (${sz})${upd ? `, ${upd} updated` : ""}${sk ? `, ${sk} skipped` : ""}`],
  [/^Se instaló, pero no se pudo actualizar la lista: (.+)$/, x => `Installed, but couldn't refresh the list: ${x}`],
  [/^Copiar las miniaturas a (.+)$/, d => `Copy thumbnails to ${d === "el disco del sistema" ? "the system drive" : d}`],
  [/^Las miniaturas se leen de una copia guardada en (.+) y no del disco de Mods\.$/, d => `Thumbnails are read from a copy stored on ${d === "el disco del sistema" ? "the system drive" : d} instead of the Mods drive.`],
  [/^Copia al día \((.+) en (.+)\)\.$/, (sz, d) => `Copy up to date (${sz} on ${d === "el disco del sistema" ? "the system drive" : d}).`],
  [/^No se pudieron leer los perfiles: (.+)$/, x => `Couldn't read profiles: ${x}`],
  [/^Perfil «(.+)»: (\d[\d.,]*) activados?, (\d[\d.,]*) desactivados?(?: \((\d[\d.,]*) archivos? ya no existen?\))?$/, (name, on, off, miss) => `Profile “${name}”: ${on} enabled, ${off} disabled${miss ? ` (${miss} file${miss === "1" ? "" : "s"} no longer exist${miss === "1" ? "s" : ""})` : ""}`],
  [/^Cuando el juego crea Sims solo \(vecinos, Sims de la calle, el botón de dados del CAS\) puede ponerles (.+)\. Elegí si querés que la siga usando\.$/, x => { const m = x.match(/^(\d[\d.,]*) prendas?$/); const what = m ? `${m[1]} item${m[1] === "1" ? "" : "s"}` : x; return `When the game generates random Sims (townies, walkbys, the CAS randomize button) it can put ${what} on them. Choose whether to keep allowing it.`; }],
  [/^Se (?:quitó 1 ítem|quitaron (\d[\d.,]*) ítems) de (\d[\d.,]*) archivos?: (.+) liberados(?: \((\d[\d.,]*) archivos? (?:quedó vacío|quedaron vacíos)\))?$/, (n, f, sz, emp) => `Removed ${n ? `${n} items` : "1 item"} from ${f} file${f === "1" ? "" : "s"}: ${sz} freed${emp ? ` (${emp} file${emp === "1" ? "" : "s"} became empty)` : ""}`],
  [/^Se (?:quitó 1 ítem|quitaron (\d[\d.,]*) ítems) de (.+): (.+) menos$/, (n, name, sz) => `Removed ${n ? `${n} items` : "1 item"} from ${name}: ${sz} smaller`],
  [/^(.+) quedó vacío y salió de Mods$/, name => `${name} became empty and was removed from Mods`],
  [/^No se pudieron leer los archivos: (.+)$/, x => `Couldn't read the files: ${x}`],
  [/^Listo: (?:(\d[\d.,]*) ítems? repetidos? quitados?, )?(\d[\d.,]*) archivos? reescritos?(?:, (\d[\d.,]*) (?:quedó vacío|quedaron vacíos))?$/, (rem, rew, emp) => `Done: ${rem ? `${rem} duplicate item${rem === "1" ? "" : "s"} removed, ` : ""}${rew} file${rew === "1" ? "" : "s"} rewritten${emp ? `, ${emp} became empty` : ""}`],
  [/^(\d[\d.,]*) ítems? (movidos? a|extraídos? en) (.+?)(?: \((\d[\d.,]*) recursos? ya estaban?\))?(?:\. (.+) quedó vacío y salió de Mods)?$/, (n, act, dest, alr, emp) => `${n} item${n === "1" ? "" : "s"} ${act.startsWith("mov") ? "moved to" : "extracted to"} ${dest}${alr ? ` (${alr} resource${alr === "1" ? "" : "s"} already there)` : ""}${emp ? `. ${emp} became empty and was removed from Mods` : ""}`],
  [/^¿Quitar (\d[\d.,]*) ítems? de (\d[\d.,]*) archivos?\?$/, (n, f) => `Remove ${n} item${n === "1" ? "" : "s"} from ${f} file${f === "1" ? "" : "s"}?`],
  [/^¿Quitar (\d[\d.,]*) ítems? de (.+)\?$/, (n, name) => `Remove ${n} item${n === "1" ? "" : "s"} from ${name}?`],
  [/^¿Conservar la copia de (.+)\?$/, x => `Keep the copy from ${x}?`],
  [/^Salen de (.+) con sus mallas y texturas \((.+)\)\.$/, (name, sz) => `They're moved from ${name} with their meshes and textures (${sz}).`],
  [/^Salen de (.+) a un archivo nuevo en la misma carpeta \((.+)\)\.$/, (name, sz) => `They're extracted from ${name} to a new file in the same folder (${sz}).`],
  [/^En (.+)\. El juego lo sigue cargando como cualquier otro archivo de Mods\.$/, f => `In ${f}. The game still loads it like any other file in Mods.`],
  [/^No se pudo copiar el diagnóstico: (.+)$/, x => `Couldn't copy diagnostics: ${x}`],
  [/^No se pudieron leer los ajustes: (.+)$/, x => `Couldn't read settings: ${x}`],
  [/^Carpeta Mods: (.+)$/, p => `Mods folder: ${p}`],
  [/^Tenés la (.+) y está disponible la (.+)\.$/, (a, b) => `You have ${a} and ${b} is available.`],
  [/^Ya tenés la última versión \((.+)\)\.$/, v => `You already have the latest version (${v}).`],
  [/^(?:Este ítem lo usa|(\d[\d.,]*) de estos ítems los? usan?) (.+) \((\d[\d.,]*) entradas? de Tray\)\.$/, (n, names, ent) => `${n ? `${n} of these items ${n === "1" ? "is" : "are"} used by` : "This item is used by"} ${names.replace(/ y /g, " and ")} (${ent} Tray entr${ent === "1" ? "y" : "ies"}).`],
  [/^(Familia|Terreno|Habitación|Otro), (?:(\d[\d.,]*) ítems? de CC|sin CC de Mods)$/, (k, n) => `${({ Familia: "Household", Terreno: "Lot", Habitación: "Room", Otro: "Other" })[k]}, ${n ? `${n} CC item${n === "1" ? "" : "s"}` : "no CC from Mods"}`],
  [/^No alcanza el espacio libre para las copias de seguridad: ocupan (.+) y quedan (.+) libres \(supera el 90 % disponible: (.+)\)\. Desmarcá algunos archivos o liberá espacio en disco antes de seguir\.$/, (need, free, lim) => `Not enough free space for backups: they need ${need} and ${free} is free (exceeds 90% available: ${lim}). Uncheck some files or free up disk space before continuing.`],
  [/^Piel con color parejo \((.+)\)\.$/, err => `Flat-colored skin (${err}).`],
  [new RegExp(`^${N} (.+)$`), (n, x) => TYPES[x] ? `${n} ${TYPES[x]}` : null],
];

function one(t) {
  if (EN[t]) return EN[t];
  const nums = t.match(NUM);
  if (nums) {
    const pat = EN[t.replace(NUM, "#")];
    if (pat) { let i = 0; return pat.replace(/#/g, () => nums[i++] ?? "#"); }
  }
  for (const [rx, fn] of RULES) {
    const m = t.match(rx);
    if (m) { const out = fn(...m.slice(1)); if (out) return out; }
  }
  return null;
}
/* Textos compuestos: «Pelo · Femenino · Juego base» o varias oraciones seguidas. Se traduce cada
 * parte; si ninguna cambia, se deja el texto como está. */
function parts(t, sep, sentences) {
  const ps = t.split(sep);
  if (ps.length < 2) return null;
  const glue = sentences ? " " : sep;
  const out = [];
  let changed = false;
  // Se busca el tramo más largo que tenga traducción (una oración puede tener puntos adentro).
  for (let i = 0; i < ps.length;) {
    let hit = null, j = ps.length;
    for (; j > i && !hit; j--) {
      const cand = ps.slice(i, j).join(glue);
      hit = one(cand);
      if (!hit && sentences && cand.endsWith(".")) { const o = one(cand.slice(0, -1)); if (o) hit = o + "."; }
    }
    if (hit) { out.push(hit); changed = true; i = j + 1; } else { out.push(ps[i]); i++; }
  }
  return changed ? out.join(glue) : null;
}

/** Traduce un texto: exacto, con los números como comodín, por patrón o por partes. Devuelve null si no hay traducción. */
export function tr(text) {
  const t = norm(text);
  if (!t) return null;
  return one(t) || parts(t, " · ") || parts(t, /(?<=\.) /, true)
    || (t.split(", ").every(p => /^\d[\d.,]* \S/.test(p)) ? parts(t, ", ") : null);
}

function fixText(n) {
  const v = n.nodeValue;
  if (!v || !/[A-Za-zÁÉÍÓÚáéíóúñ]/.test(v)) return;
  const p = n.parentElement;
  if (!p || p.closest("script,style,.mono,code,[data-no-tr]")) return;
  const out = tr(v);
  if (out && out !== norm(v)) {
    const lead = v.match(/^\s*/)[0], tail = v.match(/\s*$/)[0];
    n.nodeValue = lead + out + tail;
  }
}
function fixAttrs(el) {
  for (const a of ATTRS) {
    const v = el.getAttribute?.(a);
    if (v) { const out = tr(v); if (out && out !== v) el.setAttribute(a, out); }
  }
}
/* Frases partidas por una negrita u otro formato en línea ("Tenés <b>12</b> archivos…"): se
 * traduce el texto entero del elemento y los números vuelven a ir en negrita. */
const INLINE = new Set(["B", "STRONG", "EM", "I", "SPAN", "SMALL", "KBD"]);
function fixRich(el) {
  if (!el.children.length || el.closest("script,style,.mono,code,[data-no-tr]")) return false;
  for (const c of el.children) if (!INLINE.has(c.tagName) || c.children.length || c.matches(".mono,code,[data-no-tr]")) return false;
  // Solo frases completas del diccionario: una traducción parcial borraría el formato del resto.
  const out = one(norm(el.textContent));
  if (!out) return false;
  const bold = [...el.children].some(c => c.tagName === "B" || c.tagName === "STRONG");
  el.innerHTML = out.split(/(\d[\d.,]*)/).map((part, i) => {
    const t = part.replace(/[&<>]/g, ch => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[ch]);
    return i % 2 && bold ? `<b>${t}</b>` : t;
  }).join("");
  return true;
}
function walk(root) {
  if (root.nodeType === 3) { fixText(root); return; }
  if (root.nodeType !== 1) return;
  fixAttrs(root);
  root.querySelectorAll?.("p,div,dd,dt,li,h1,h2,h3,label,span,td,small").forEach(fixRich);
  fixRich(root);
  const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT);
  let n;
  while ((n = w.nextNode())) n.nodeType === 3 ? fixText(n) : fixAttrs(n);
}

export const isEnglish = () => APAR.lang === "en";

/** Activa la traducción si el idioma elegido es inglés. Para volver al castellano se recarga. */
export function startI18n() {
  document.documentElement.lang = isEnglish() ? "en" : "es";
  if (!isEnglish()) return;
  walk(document.body);
  new MutationObserver(ms => {
    for (const m of ms) {
      if (m.type === "characterData") fixText(m.target);
      else if (m.type === "attributes") fixAttrs(m.target);
      else m.addedNodes.forEach(walk);
    }
  }).observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ATTRS });
}
