# Installe le moteur deja compile, publie par ses auteurs sur GitHub.
# Verifie l'empreinte SHA-256 publiee avec la version avant d'installer quoi que ce soit.
param(
    [Parameter(Mandatory = $true)][string]$Destination,
    [string]$Repo = 'skuza-oss/vodka',
    [string]$Asset = 'vodka-win64.zip'
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

function Say($m) { Write-Host $m }

Say "Recherche de la derniere version publiee..."
$headers = @{ 'User-Agent' = 'BHAAAA-launcher'; 'Accept' = 'application/vnd.github+json' }
$rel = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $headers
$tag = $rel.tag_name
Say "Version trouvee : $tag"

$zipAsset = $rel.assets | Where-Object { $_.name -eq $Asset }
$sumAsset = $rel.assets | Where-Object { $_.name -eq 'SHA256SUMS.txt' }
if (-not $zipAsset) { throw "L'archive $Asset est absente de la version $tag." }
if (-not $sumAsset) { throw "Le fichier d'empreintes est absent de la version $tag : installation refusee." }

$work = Join-Path ([IO.Path]::GetTempPath()) ("bhaaaa-" + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $zip = Join-Path $work $Asset
    $sums = Join-Path $work 'SHA256SUMS.txt'

    Say "Telechargement des empreintes..."
    Invoke-WebRequest -Uri $sumAsset.browser_download_url -OutFile $sums -Headers $headers -UseBasicParsing
    $expected = (Get-Content $sums | ForEach-Object {
        $p = $_ -split '\s+'
        if ($p.Count -ge 2 -and ($p[1] -replace '^\*', '') -ieq $Asset) { $p[0] }
    } | Select-Object -First 1)
    if (-not $expected) { throw "Aucune empreinte pour $Asset : installation refusee." }

    $mo = [math]::Round($zipAsset.size / 1MB)
    Say "Telechargement du moteur ($mo Mo)..."
    Invoke-WebRequest -Uri $zipAsset.browser_download_url -OutFile $zip -Headers $headers -UseBasicParsing

    Say "Verification de l'empreinte..."
    $got = (Get-FileHash $zip -Algorithm SHA256).Hash
    if ($got -ine $expected) {
        throw "Le fichier telecharge ne correspond pas a son empreinte officielle. Installation annulee."
    }
    Say "Empreinte conforme."

    $stage = Join-Path $work 'x'
    Expand-Archive -Path $zip -DestinationPath $stage -Force
    # L'archive peut contenir un dossier racine : on prend le niveau qui contient l'executable.
    $exe = Get-ChildItem $stage -Recurse -Filter 'vodka.exe' | Select-Object -First 1
    if (-not $exe) { throw "Le moteur est introuvable dans l'archive." }
    $src = $exe.Directory.FullName

    New-Item -ItemType Directory -Path $Destination -Force | Out-Null
    $old = Join-Path $Destination 'vodka.exe'
    if (Test-Path $old) { Copy-Item $old (Join-Path $Destination 'vodka.prev.exe') -Force }
    # Les shaders sont entierement remplaces : aucun fichier perime ne subsiste.
    foreach ($d in 'shader-replace', 'D3D12') {
        $t = Join-Path $Destination $d
        if ((Test-Path (Join-Path $src $d)) -and (Test-Path $t)) { Remove-Item $t -Recurse -Force }
    }
    Say "Installation..."
    Copy-Item (Join-Path $src '*') $Destination -Recurse -Force
    [IO.File]::WriteAllText((Join-Path $Destination 'version.txt'), $tag)  # sans BOM
    Say "Moteur $tag installe."
}
finally {
    Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue
}
