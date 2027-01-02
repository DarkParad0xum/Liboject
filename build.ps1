# Baut die exe und stellt die Auslieferung unter release\ zusammen.
# Aufruf: .\build.ps1   (Rust liegt in %USERPROFILE%\.cargo\bin, nicht im PATH)
$ErrorActionPreference = 'Stop'
$root  = $PSScriptRoot
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
if (-not (Test-Path $cargo)) { throw "cargo.exe nicht gefunden: $cargo" }

# Version aus Cargo.toml (erste version-Zeile steht im Abschnitt [package])
$cargoToml = Get-Content (Join-Path $root 'Cargo.toml') -Raw
if ($cargoToml -notmatch '(?m)^version\s*=\s*"([^"]+)"') { throw 'Version in Cargo.toml nicht gefunden' }
$version = $Matches[1]

# 1. Bauen. Cargo schreibt Fortschritt nach stderr, das darf kein Fehler sein.
Push-Location $root
try {
    $ErrorActionPreference = 'Continue'
    # Sonst stünde der Benutzerordner dessen, der baut, tausendfach in der exe. Cargo hängt das an die rustflags aus .cargo\config.toml an.
    $flag = "build.rustflags=['--remap-path-prefix=$env:USERPROFILE=~']"
    & $cargo --config $flag build --release 2>&1 | ForEach-Object { "$_" } | Out-Host
    $code = $LASTEXITCODE
    if ($code -eq 0) {
        & $cargo --config $flag build --release --example signieren 2>&1 | ForEach-Object { "$_" } | Out-Host
        $code = $LASTEXITCODE
    }
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { throw "cargo build ist mit Code $code fehlgeschlagen" }
} finally { Pop-Location }

# 2. Diese Version leeren, ältere bleiben
$exe = Join-Path $root 'target\release\liboject.exe'
if ([Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($exe)).Contains($env:USERPROFILE)) { throw 'In der exe steht der Benutzerordner' }
$outDir = Join-Path $root "release\$version"
if (Test-Path $outDir) { Remove-Item $outDir -Recurse -Force }
$folder = Join-Path $outDir 'Liboject'
New-Item -ItemType Directory -Path $folder | Out-Null
Copy-Item $exe (Join-Path $folder 'Liboject.exe')
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $folder 'LICENSE.txt')

# 3. Zip mit dem Ordner Liboject darin, dazu die Prüfsummen
$zipName = "liboject-$version-windows-x64-portable.zip"
$zip = Join-Path $outDir $zipName
Add-Type -AssemblyName System.IO.Compression.FileSystem
[IO.Compression.ZipFile]::CreateFromDirectory($folder, $zip, [IO.Compression.CompressionLevel]::Optimal, $true)
$lines = foreach ($f in (Join-Path $folder 'Liboject.exe'), $zip) { "$((Get-FileHash $f -Algorithm SHA256).Hash.ToLower()) *$(Split-Path $f -Leaf)" }
[IO.File]::WriteAllText((Join-Path $outDir 'SHA256SUMS.txt'), ($lines -join "`n") + "`n", (New-Object System.Text.UTF8Encoding($false)))

# 4. update.json für das Update aus dem Programm heraus, signiert. Der Schlüssel liegt nur beim Herausgeber. Fehlt er, aus der
#    Sicherung holen und nie einen neuen anlegen: verteilte Fassungen nähmen sonst kein Update mehr an.
$key = if ($env:LIBOJECT_SIGN_KEY) { $env:LIBOJECT_SIGN_KEY } else { Join-Path $root 'keys\update-signing.key' }
if (Test-Path $key) {
    & (Join-Path $root 'target\release\examples\signieren.exe') $zip $version $key (Join-Path $outDir 'update.json') | Out-Host
    if ($LASTEXITCODE -ne 0) { throw 'update.json ließ sich nicht signieren' }
} else { Write-Warning "Kein Schlüssel ($key): ohne update.json findet niemand diese Version aus dem Programm heraus." }
"Liboject.exe: {0:N2} MB, {1}: {2:N2} MB" -f ((Get-Item $exe).Length / 1MB), $zipName, ((Get-Item $zip).Length / 1MB)
"Fertig: $outDir"
