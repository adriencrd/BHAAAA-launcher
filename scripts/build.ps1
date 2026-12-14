# Compile BHAAAA.exe en version finale.
# Remplace les chemins de compilation par des noms neutres : le binaire publie
# ne contient ni le nom d'utilisateur Windows ni l'emplacement du projet.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$home_ = [Environment]::GetFolderPath('UserProfile')
$env:RUSTFLAGS = "--remap-path-prefix=$home_=/build --remap-path-prefix=$root=/src"
Push-Location $root
try {
    npx tauri build --no-bundle
    $exe = Join-Path $root 'src-tauri\target\release\BHAAAA.exe'
    Write-Host "`nBHAAAA.exe : $exe"
    (Get-FileHash $exe -Algorithm SHA256).Hash + "  BHAAAA.exe"
} finally { Pop-Location }
