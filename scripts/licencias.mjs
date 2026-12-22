// Genera THIRD-PARTY-NOTICES.txt con los avisos de las bibliotecas de Rust que van dentro de
// modshelf.exe. Correr desde la raíz del repo: node scripts/licencias.mjs
import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const TARGET = "x86_64-pc-windows-msvc";
const cargo = args => execFileSync("cargo", args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });

const meta = JSON.parse(cargo(["metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET]));
const own = new Set(meta.workspace_members);
// Solo lo que termina en el ejecutable: dependencias normales de la app para Windows.
const linked = new Set(cargo(["tree", "--locked", "-p", "modshelf", "-e", "normal", "--target", TARGET, "--prefix", "none", "-f", "{p}"])
  .split("\n").map(l => { const [name, version] = l.trim().split(" "); return version ? `${name} ${version.slice(1)}` : ""; }));
const crates = meta.packages
  .filter(p => !own.has(p.id) && linked.has(`${p.name} ${p.version}`))
  .sort((a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version));

const texts = new Map(); // texto de licencia -> crates que lo usan
const bare = [];
for (const p of crates) {
  const dir = dirname(p.manifest_path);
  const files = readdirSync(dir).filter(f => /^(licen[cs]e|copying|notice|copyright|unlicense)/i.test(f) && statSync(join(dir, f)).isFile()).sort();
  if (!files.length) { bare.push(p); continue; }
  for (const f of files) {
    const text = readFileSync(join(dir, f), "utf8").replace(/\r\n/g, "\n").trim();
    if (!texts.has(text)) texts.set(text, []);
    texts.get(text).push(`${p.name} ${p.version}`);
  }
}

const rule = "=".repeat(80);
const line = p => `${p.name} ${p.version} — ${p.license ?? "ver archivo de licencia"}${p.repository ? ` — ${p.repository}` : ""}`;
const out = [
  "Modshelf: avisos de software de terceros",
  "",
  "Modshelf se distribuye bajo licencia MIT (ver LICENSE). El ejecutable incluye las bibliotecas",
  "de Rust que se listan abajo, cada una con su propia licencia. El código fuente de cada una está",
  "en su repositorio y en https://crates.io (incluidas las de licencia MPL-2.0, sin modificaciones).",
  "",
  rule, "Componentes", rule, "",
  ...crates.map(line),
  "",
];
if (bare.length) {
  out.push("Sin archivo de licencia dentro del paquete (vale la licencia indicada; textos más abajo):",
    ...bare.map(p => `  ${p.name} ${p.version}: ${p.license}${p.authors.length ? ` — ${p.authors.join(", ")}` : ""}`), "");
}
for (const [text, names] of texts) out.push(rule, `Usado por: ${names.join(", ")}`, rule, "", text, "");

// Lo que no viene con su texto dentro del crate y hay que reproducir igual. El cargador de WebView2
// (WebView2LoaderStatic.lib, del SDK de Microsoft) va enlazado dentro del ejecutable.
const extra = [
  ["Microsoft Edge WebView2 SDK (cargador enlazado en el ejecutable)\nhttps://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3650.58/License", "webview2-sdk.txt"],
  ["webview2-com, webview2-com-macros y webview2-com-sys\nhttps://github.com/wravery/webview2-rs/blob/main/LICENSE", "webview2-rs.txt"],
];
for (const [title, file] of extra) {
  const text = readFileSync(join("scripts", "licencias", file), "utf8").replace(/\r\n/g, "\n").trim();
  out.push(rule, title, rule, "", text, "");
}

writeFileSync("THIRD-PARTY-NOTICES.txt", out.join("\n"));
console.log(`THIRD-PARTY-NOTICES.txt: ${crates.length} bibliotecas, ${texts.size} textos, ${bare.length} sin archivo propio`);
