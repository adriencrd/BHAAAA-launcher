# Recupere les runtimes (Direct3D 12, DLSS/Streamline ou FSR, SDL3) avec le script
# officiel du moteur, qui verifie des empreintes epinglees.
# Le script est pris dans les sources si elles sont presentes, sinon telecharge
# depuis le depot a la version installee.
param(
    [Parameter(Mandatory = $true)][string]$Destination,
    [Parameter(Mandatory = $true)][string]$Components,
    [string]$Source,
    [string]$Repo = 'skuza-oss/vodka',
    [string]$Tag
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$local = if ($Source) { Join-Path $Source 'scripts\get-runtimes.ps1' } else { $null }
if ($local -and (Test-Path $local)) {
    $script = $local
    Write-Host "Script officiel pris dans les sources."
}
else {
    if (-not $Tag) { $Tag = 'main' }
    $url = "https://raw.githubusercontent.com/$Repo/$Tag/scripts/get-runtimes.ps1"
    $script = Join-Path $Destination '.get-runtimes.ps1'
    New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    Write-Host "Telechargement du script officiel ($Tag)..."
    Invoke-WebRequest -Uri $url -OutFile $script -UseBasicParsing -Headers @{ 'User-Agent' = 'BHAAAA-launcher' }
}

Write-Host "Composants : $Components"
& $script -Destination $Destination -Components ($Components -split ',')
if ($LASTEXITCODE -and $LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Write-Host "Runtimes en place."
