# Construye el instalador NSIS (.exe) de OpenTemplates en Windows de forma
# offline. Si makensis no esta instalado, genera un .zip portable de respaldo.
# Uso: powershell -ExecutionPolicy Bypass -File packaging\build-windows.ps1
param(
    [string]$DistDir = ""
)

$ErrorActionPreference = "Stop"

$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Set-Location $Root

$CargoBin = Join-Path $env:USERPROFILE ".cargo\bin"
if (Test-Path $CargoBin) {
    $env:PATH = "$CargoBin;$env:PATH"
}

$CargoToml = Get-Content -Raw -Encoding UTF8 (Join-Path $Root "Cargo.toml")
if ($CargoToml -notmatch '(?m)^version\s*=\s*"([^"]+)"') {
    Write-Error "No se pudo leer la version de Cargo.toml"
    exit 1
}
$Version = $Matches[1]

switch ($env:PROCESSOR_ARCHITECTURE) {
    "AMD64" { $Arch = "x64" }
    "ARM64" { $Arch = "arm64" }
    "x86" { $Arch = "x86" }
    default { $Arch = $env:PROCESSOR_ARCHITECTURE.ToLowerInvariant() }
}

if (-not $DistDir) {
    if ($env:DIST_DIR) {
        $DistDir = $env:DIST_DIR
    } else {
        $DistDir = Join-Path $Root "target\dist"
    }
}
$DistDir = [System.IO.Path]::GetFullPath($DistDir)

$Bin = Join-Path $Root "target\release\opentemplates-ui.exe"
$PortableName = "OpenTemplates_${Version}_windows_${Arch}"
$PortableDir = Join-Path $DistDir $PortableName
$ZipPath = Join-Path $DistDir "${PortableName}.zip"
$InstallerPath = Join-Path $DistDir "${PortableName}_setup.exe"
$NsiPath = Join-Path $Root "packaging\windows\installer.nsi"
$IconPath = Join-Path $Root "packaging\icons\icon.ico"
$AvisoPath = Join-Path $Root "packaging\windows\AVISO.txt"
$LicensePath = Join-Path $Root "LICENSE"

Write-Host "Compilando release offline ($Version, Windows $Arch)..."
& cargo build --release --offline --locked
if ($LASTEXITCODE -ne 0) {
    Write-Error "cargo build --release --offline --locked fallo"
    exit $LASTEXITCODE
}

if (-not (Test-Path $Bin)) {
    Write-Error "No se encontro el binario release: $Bin"
    exit 1
}

New-Item -ItemType Directory -Force -Path $DistDir | Out-Null
if (Test-Path $PortableDir) {
    Remove-Item -Recurse -Force $PortableDir
}
foreach ($Artifact in @($ZipPath, $InstallerPath)) {
    if (Test-Path $Artifact) {
        Remove-Item -Force $Artifact
    }
}

New-Item -ItemType Directory -Force -Path $PortableDir | Out-Null
Copy-Item $Bin (Join-Path $PortableDir "opentemplates-ui.exe")
Copy-Item $LicensePath (Join-Path $PortableDir "LICENSE")
Copy-Item $AvisoPath (Join-Path $PortableDir "AVISO.txt")

$Makensis = Get-Command makensis -ErrorAction SilentlyContinue
if ($Makensis) {
    Write-Host "Generando instalador NSIS..."
    & $Makensis.Source `
        "/DAPP_VERSION=$Version" `
        "/DAPP_ARCH=$Arch" `
        "/DSOURCE_DIR=$PortableDir" `
        "/DOUT_FILE=$InstallerPath" `
        "/DICON_FILE=$IconPath" `
        $NsiPath
    if ($LASTEXITCODE -ne 0) {
        Write-Error "makensis fallo"
        exit $LASTEXITCODE
    }
    Write-Host "Instalador generado: $InstallerPath"
} else {
    Write-Host "makensis no esta instalado; generando ZIP portable de respaldo..."
    Compress-Archive -Path $PortableDir -DestinationPath $ZipPath -Force
    Write-Host "Paquete ZIP generado: $ZipPath"
}
