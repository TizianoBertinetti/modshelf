# DESIGN.md — Contrato Visual de Modshelf

> Identidad propia de Modshelf: archivador de taller y catálogo impreso para colecciones masivas de mods.
> Consolidamos el sistema papel washi / tinta sumi / laca urushi en OKLCH, sin estética SaaS genérica.

## 1. Identidad del producto
- **Tipo de app:** Herramienta desktop técnica de escritorio para Windows (Tauri 2 / WebView2).
- **Personalidad:** Sobria, táctil, archivística.
- **Modo de densidad:** Operación densa (con modo `comfortable` por defecto y `compact` opcional; escalable 80 %–150 % con `--text-scale`).

## 2. Sistema de color (OKLCH, 6 tokens núcleo)

### Tema claro — Papel washi y tinta sumi (por defecto)
- `--bg-canvas`: `oklch(0.945 0.012 85)` *(papel cálido, nunca `#FFFFFF`)*
- `--bg-surface`: `oklch(0.985 0.006 85)` *(hoja / panel elevado; sidebar en `oklch(0.912 0.014 82)`)*
- `--text-primary`: `oklch(0.245 0.008 75)` *(tinta sumi, contraste > 12:1)*
- `--text-muted`: `oklch(0.515 0.014 78)` *(contraste ≥ 4.8:1 AA)*
- `--border-subtle`: `oklch(0.875 0.014 82)` *(filetes simples y doble filete `3px double` en cabeceras/statusbar)*
- `--accent`: `oklch(0.555 0.168 29)` *(bermellón `shu` — sello único intencional; variantes opcionales en Ajustes: `ai`, `tokiwa`, `yamabuki`, `fuji`, `sakura`, todas ≥ 4.5:1 AA)*

### Tema oscuro — Laca negra (urushi)
- `--bg-canvas`: `oklch(0.215 0.005 75)` *(nunca `#000000`)*
- `--bg-surface`: `oklch(0.252 0.005 75)` *(sidebar en `oklch(0.188 0.004 75)`)*
- `--text-primary`: `oklch(0.925 0.012 85)`
- `--text-muted`: `oklch(0.665 0.014 80)`
- `--border-subtle`: `oklch(0.322 0.008 75)`
- `--accent`: `oklch(0.575 0.165 29)` *(texto de acento aclarado a `oklch(0.675 0.15 30)` para ≥ 4.5:1)*

> **Regla de estado:** nunca comunicar estado solo por color; combinar siempre punto/ícono + texto o etiqueta (`Sims 4 abierto`, `Conflicto`, `Actualización`).

## 3. Tipografía
- **UI / Cuerpo:** `"Segoe UI", system-ui, sans-serif` (13 px base × `--text-scale`). Prohibido `Inter` por defecto.
- **Títulos / Display:** `"Century", "Century Schoolbook", Georgia, serif` (opcional `Segoe UI` en Ajustes) para títulos de vista, encabezados de modal y marca.
- **Datos / Código:** `"Cascadia Mono", "Consolas", monospace` con `font-variant-numeric: tabular-nums` para tamaños, conteos, rutas y claves TGI.
- **Medida de lectura:** 45–75 caracteres en descripciones de mods, avisos y confirmaciones.

## 4. Movimiento y ergonomía desktop
- **Geometría:** radios secos de `2px` en controles, tarjetas y paneles (cero `8px`/`16px` sueltos). Botones tipo tecla con borde inferior táctil (`2px`) que se hunde en `:active`.
- **Movimiento:** animar únicamente `transform` y `opacity` (`140–200 ms`, `cubic-bezier(0.22, 1, 0.36, 1)` para entradas). Cero animaciones de `width`/`height`/`top`. Respetar `@media (prefers-reduced-motion: reduce)` y `[data-reduce-motion="1"]`.
- **Estados completos:** todo control interactivo define `:hover`, `:active`, `:focus-visible` (`2px solid var(--ai)`) y `:disabled` (cero *dead clicks*).
- **Ergonomía desktop:** scroll interno por paneles (árbol / grilla virtualizada / inspector), barra de estado fija con doble filete, atajos nativos (`Ctrl+K`, `Ctrl+Z`, `Ctrl+M`, `Ctrl+I`, `Alt+1..5`, `Esc`, `Supr`) y soporte completo de teclado en listas y modales.

## 5. Prohibiciones explícitas (Anti-AI-Slop)
- Prohibido: gradientes decorativos (`linear-gradient`/`radial-gradient`), `backdrop-filter` / glassmorphism, tarjetas anidadas (*card-in-card*), abuso de *pill badges* (`rounded-full`) y emojis decorativos en encabezados o botones.
- Prohibido: estilos inline con `px` fijos en texto (`font-size: 12px`) que ignoren `--text-scale`, colores hardcoded en SVG de marca (`#C8402B` → `var(--ac)`), y mezclar librerías de componentes externas.
