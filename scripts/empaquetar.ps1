# Arma el paquete de una versión en dist\: tests, lint, instalador NSIS, SHA-256 y notas.
# Lo usan el workflow de GitHub Actions y quien quiera armarlo a mano:
#   powershell -ExecutionPolicy Bypass -File scripts\empaquetar.ps1
# La firma del actualizador se toma solo de la variable TAURI_SIGNING_PRIVATE_KEY (ver
# docs/publicar-version.md). Sin ella sale un instalador sin firmar y sin latest.json.
param(
  [string]$Tag,      # si se pasa (v0.1.0), tiene que coincidir con la versión
  [switch]$SinTests
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

# La clave de firma se saca del entorno ya mismo y vuelve solo para empaquetar y firmar: así no la
# ven los tests, el lint, los scripts ni la compilación de las dependencias.
$signKey = $env:TAURI_SIGNING_PRIVATE_KEY
$signPassword = $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue

function Run([scriptblock]$cmd) {
  & $cmd
  if ($LASTEXITCODE -ne 0) { throw "Falló: $cmd" }
}
function WriteUtf8([string]$path, [string]$text) {
  [System.IO.File]::WriteAllText($path, $text, [System.Text.UTF8Encoding]::new($false))
}

# Única fuente de la versión: [workspace.package] del Cargo.toml de la raíz.
$m = [regex]::Match((Get-Content Cargo.toml -Raw), '(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"')
if (-not $m.Success) { throw 'No encontré la versión en Cargo.toml' }
$version = $m.Groups[1].Value
if ($Tag -and $Tag -ne "v$version") { throw "El tag $Tag no coincide con la versión $version de Cargo.toml" }

# Sección de esta versión en el CHANGELOG (son las notas de la Release y del actualizador).
$log = [System.IO.File]::ReadAllText((Join-Path $root 'CHANGELOG.md'))
$s = [regex]::Match($log, "(?ms)^## \[?$([regex]::Escape($version))\]?[^\r\n]*\r?\n(.*?)(?=^## |\z)")
if (-not $s.Success) { throw "CHANGELOG.md no tiene la sección de la versión $version" }
$notes = $s.Groups[1].Value.Trim()

if (-not $SinTests) {
  Run { cargo test --workspace --locked }
  Run { cargo clippy --workspace --all-targets --locked -- -D warnings }
  $ui = @(Get-ChildItem tests\ui\*.test.mjs | ForEach-Object { $_.FullName })
  Run { node --test $ui }
}
Run { node scripts/licencias.mjs }

# La clave de CurseForge no va en un instalador público: se podría extraer del .exe.
if ($env:MODSHELF_CF_KEY) {
  Write-Warning 'MODSHELF_CF_KEY está definida: no se incluye en este paquete.'
  Remove-Item Env:MODSHELF_CF_KEY
}

# Sin rutas de esta PC (usuario de Windows incluido) dentro del .exe: los mensajes de pánico de las
# dependencias las llevan. Si se repiten, gana el último prefijo, así que el perfil va primero.
# CARGO_ENCODED_RUSTFLAGS separa con 0x1F y aguanta rutas con espacios.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$remap = @(
  "--remap-path-prefix=$($env:USERPROFILE)=~",
  "--remap-path-prefix=$cargoHome=cargo",
  "--remap-path-prefix=$rustupHome=rustup",
  "--remap-path-prefix=$root=modshelf",
  "--remap-path-prefix=$target=target"
)
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS

$signed = -not [string]::IsNullOrWhiteSpace($signKey)
$conf = $null
$configArgs = @()
if (-not $signed) {
  Write-Warning 'Sin TAURI_SIGNING_PRIVATE_KEY: el paquete sale SIN FIRMAR y sin latest.json (el actualizador no va a ofrecer esta versión).'
  $conf = Join-Path ([System.IO.Path]::GetTempPath()) "modshelf-sin-firma-$PID.json"
  WriteUtf8 $conf '{"bundle":{"createUpdaterArtifacts":false}}'
  $configArgs = @('--config', $conf)
}
Push-Location crates\app
try {
  $env:CARGO_ENCODED_RUSTFLAGS = $remap -join [char]0x1f
  Run { cargo tauri build --no-bundle @configArgs }

  $exe = Join-Path $target 'release\modshelf.exe'
  $text = [System.Text.Encoding]::GetEncoding(28591).GetString([System.IO.File]::ReadAllBytes($exe))
  if ($text.IndexOf($env:USERPROFILE, [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
    throw "modshelf.exe todavía lleva rutas de $($env:USERPROFILE): no se arma el paquete."
  }

  if ($signed) {
    $env:TAURI_SIGNING_PRIVATE_KEY = $signKey
    if ($signPassword) { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $signPassword }
  }
  Run { cargo tauri bundle --bundles nsis @configArgs }
} finally {
  Pop-Location
  $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
  Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
  if ($conf) { Remove-Item $conf -ErrorAction SilentlyContinue }
}

$name = "Modshelf_${version}_x64-setup.exe"
$setup = Join-Path $target "release\bundle\nsis\$name"
if (-not (Test-Path $setup)) { throw "No se generó $setup" }

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force $dist | Out-Null
Get-ChildItem $dist -File | Where-Object { $_.Name -match '^(Modshelf_.*-setup\.exe(\.sig)?|latest\.json|SHA256SUMS\.txt|notas\.md)$' } | Remove-Item
Copy-Item $setup $dist
$files = @($name)
WriteUtf8 (Join-Path $dist 'notas.md') ($notes + "`n")
if ($signed) {
  Copy-Item "$setup.sig" $dist
  $latest = [ordered]@{
    version   = $version
    notes     = $notes
    pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = @{ 'windows-x86_64' = [ordered]@{
        signature = (Get-Content "$setup.sig" -Raw).Trim()
        url       = "https://github.com/TizianoBertinetti/modshelf/releases/download/v$version/$name"
      } }
  }
  WriteUtf8 (Join-Path $dist 'latest.json') (($latest | ConvertTo-Json -Depth 5) + "`n")
  $files += @("$name.sig", 'latest.json')
}
$sums = foreach ($f in $files) { "$((Get-FileHash (Join-Path $dist $f) -Algorithm SHA256).Hash.ToLower())  $f" }
WriteUtf8 (Join-Path $dist 'SHA256SUMS.txt') (($sums -join "`n") + "`n")
Write-Host "`nPaquete en ${dist}:"
$sums | ForEach-Object { Write-Host "  $_" }
if (-not $signed) { Write-Warning 'Paquete SIN FIRMAR.' }
