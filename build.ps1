#Requires -Version 5.1
<#
.SYNOPSIS
  Build multiplataforma do Fogueira (Windows + Linux, x86_64 apenas).

.DESCRIPTION
  1. Gera crates/gui/icon.ico a partir do mesmo desenho procedural de
     `fire_icon(size)` em crates/gui/src/main.rs (port fiel em PowerShell;
     PNG de 256x256 dentro do container ICO).
   Licencas: regenera LICENSES.md a partir do grafo do Cargo.lock (sempre,
   antes de compilar) para a pagina Sobre nunca ficar desatualizada.
   2. Builda o binario release x86_64 para cada alvo pedido e copia para
     dist/: fogueira-windows-x86_64.exe e fogueira-linux-x86_64.
  3. Grava dist/SHA256SUMS.txt com o hash dos artefatos.

  Windows: cargo build normal (o build.rs embute o icone via winresource).
  Linux (a partir do Windows): cargo-zigbuild + zig como linker/compilador
  C cruzado. Se o zig nao existir, o script baixa o zig oficial (0.14.0)
  para .tools/zig e instala o cargo-zigbuild via cargo. Requer rede na
  primeira execucao que instala as ferramentas.

.PARAMETER Target
  windows | linux | all (padrao: all)

.PARAMETER SkipIcon
  Nao regenera o icon.ico (usa o que ja estiver na pasta, se houver).

.PARAMETER Release
  Modo release: exige a tag v<versao> e arvore limpa, detecta a versao do
  [workspace.package] do Cargo.toml, compila Windows e Linux e, no fim,
  substitui dist/release-v<versao>/ pelo pacote com binarios, SHA256SUMS de
  todos os arquivos, LICENSES, LICENSE, OFL e notas geradas da tag/commits.

.PARAMETER AllowDirty
  Com -Release: permite arvore suja e tag fora do HEAD (para testar o
  empacotamento antes do commit final).

.EXAMPLE
  ./build.ps1
  ./build.ps1 -Target linux
  ./build.ps1 -Release
  ./build.ps1 -Release -AllowDirty
#>
param(
    [Parameter(Mandatory = $false)]
    [ValidateSet("windows", "linux", "all")]
    [string]$Target = "all",

    [Parameter(Mandatory = $false)]
    [switch]$SkipIcon,

    [Parameter(Mandatory = $false)]
    [switch]$Release,

    [Parameter(Mandatory = $false)]
    [switch]$AllowDirty
)

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch { }

$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$DistDir = Join-Path $Root "dist"
$IconPath = Join-Path $Root "crates\gui\icon.ico"
$ToolsDir = Join-Path $Root ".tools"
$ZigVersion = "0.14.0"
$ZigWindowsZipSha256 = "f53e5f9011ba20bbc3e0e6d0a9441b31eb227a97bac0e7d24172f1b8b27b4371"
$CargoZigbuildVersion = "0.24.1"

function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string]$FilePath,
        [Parameter(Mandatory = $true)][string[]]$ArgumentList,
        [Parameter(Mandatory = $true)][string]$Step
    )
    Write-Host "==> $Step"
    Write-Host "    $FilePath $($ArgumentList -join ' ')"
    & $FilePath @ArgumentList | Out-Host
    if ($LASTEXITCODE -ne 0) {
        throw "$Step falhou (codigo $LASTEXITCODE)"
    }
}

# Captura stdout de comando nativo sem deixar stderr virar erro terminante
# no PowerShell 5.1 quando $ErrorActionPreference = "Stop".
function Invoke-NativeCapture {
    param([Parameter(Mandatory = $true)][scriptblock]$Command)
    $previous = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $output = @(& $Command 2>$null)
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    [pscustomobject]@{ Output = $output; Code = $code }
}

function Write-LfLines {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][AllowEmptyString()][string[]]$Lines
    )
    $text = if ($Lines.Count -gt 0) { (($Lines -join "`n") + "`n") } else { "" }
    [System.IO.File]::WriteAllText($Path, $text, (New-Object System.Text.UTF8Encoding $false))
}

# ---------------------------------------------------------------- icon ---
# Port fiel de fire_color/fire_icon (crates/gui/src/main.rs).
# Paradas do gradiente de fogo (iguais a fire_color em crates/gui/src/main.rs).
$script:FireStops = @(
    @{ T = 0.0;  R = 150.0; G = 20.0;  B = 5.0 },
    @{ T = 0.35; R = 220.0; G = 60.0;  B = 5.0 },
    @{ T = 0.6;  R = 245.0; G = 130.0; B = 10.0 },
    @{ T = 0.8;  R = 255.0; G = 200.0; B = 60.0 },
    @{ T = 1.0;  R = 255.0; G = 240.0; B = 180.0 }
)

function Get-FireColor {
    param([double]$T)
    $stops = $script:FireStops
    for ($i = 0; $i -lt $stops.Count - 1; $i++) {
        $t0 = $stops[$i].T
        $t1 = $stops[$i + 1].T
        if ($T -le $t1) {
            $k = ($T - $t0) / ($t1 - $t0)
            if ($k -lt 0.0) { $k = 0.0 }
            if ($k -gt 1.0) { $k = 1.0 }
            $mix = {
                param($a, $b)
                [byte][Math]::Round(
                    [single]$a + ([single]$b - [single]$a) * [single]$k,
                    [MidpointRounding]::AwayFromZero
                )
            }
            return @(
                (& $mix $stops[$i].R $stops[$i + 1].R),
                (& $mix $stops[$i].G $stops[$i + 1].G),
                (& $mix $stops[$i].B $stops[$i + 1].B)
            )
        }
    }
    return @(255, 240, 180)
}

function Write-FireIcon {
    param([Parameter(Mandatory = $true)][string]$Path)

    Add-Type -AssemblyName System.Drawing
    $size = 256
    $side = [double]$size
    $bmp = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)

    for ($y = 0; $y -lt $size; $y++) {
        for ($x = 0; $x -lt $size; $x++) {
            $u = ($x + 0.5) / $side
            $v = 1.0 - ($y + 0.5) / $side
            $nx = $u * 2.0 - 1.0
            $sway = 0.10 * [Math]::Sin($v * 5.0) + 0.05 * [Math]::Sin($v * 11.0)
            $width = [Math]::Max(0.62 * [Math]::Pow(1.0 - $v, 0.65) * (0.45 + 0.55 * (1.0 - $v)), 0.001)
            $dist = [Math]::Abs($nx - $sway) / $width
            $flicker = 0.06 * [Math]::Sin($x * 0.35 + $y * 0.22)
            $temp = 1.0 - $v * 0.45 - $dist * 0.55 + $flicker
            if ($temp -lt 0.0) { $temp = 0.0 }
            if ($temp -gt 1.0) { $temp = 1.0 }
            $c = Get-FireColor $temp
            if ($dist -ge 1.0) {
                $alpha = [byte]0
            } else {
                $alpha = [byte][Math]::Truncate([Math]::Pow(1.0 - $dist, 0.35) * 255.0)
            }
            $color = [System.Drawing.Color]::FromArgb($alpha, $c[0], $c[1], $c[2])
            $bmp.SetPixel($x, $y, $color)
        }
    }

    $pngStream = New-Object System.IO.MemoryStream
    $bmp.Save($pngStream, [System.Drawing.Imaging.ImageFormat]::Png)
    $png = $pngStream.ToArray()
    $bmp.Dispose()
    $pngStream.Dispose()

    # Container ICO com a imagem PNG (suportado desde o Windows Vista).
    $out = New-Object System.IO.MemoryStream
    $bw = New-Object System.IO.BinaryWriter($out)
    $bw.Write([UInt16]0)            # reserved
    $bw.Write([UInt16]1)            # type: 1 = icon
    $bw.Write([UInt16]1)            # count
    $bw.Write([byte]0)              # width (0 = 256)
    $bw.Write([byte]0)              # height (0 = 256)
    $bw.Write([byte]0)              # palette colors
    $bw.Write([byte]0)              # reserved
    $bw.Write([UInt16]1)            # planes
    $bw.Write([UInt16]32)           # bits per pixel
    $bw.Write([UInt32]$png.Length)  # bytes in resource
    $bw.Write([UInt32]22)           # offset of PNG header (6 + 16)
    $bw.Write($png)
    $bw.Flush()
    $bytes = $out.ToArray()
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $newHash = [BitConverter]::ToString($sha.ComputeHash($bytes)).Replace("-", "")
    $unchanged = (Test-Path -LiteralPath $Path) -and ((Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash -eq $newHash)
    if (-not $unchanged) {
        [System.IO.File]::WriteAllBytes($Path, $bytes)
        Write-Host "Icone gerado: $Path ($($png.Length) bytes de PNG)"
    } else {
        Write-Host "Icone inalterado: $Path"
    }
    $bw.Dispose()
    $out.Dispose()
}

# ----------------------------------------------------------------- zig ---
function Assert-ZigVersion {
    param([Parameter(Mandatory = $true)][string]$Exe)
    $found = (& $Exe version).Trim()
    if ($found -ne $ZigVersion) {
        throw "zig $found encontrado em $Exe; esperado $ZigVersion"
    }
}

function Ensure-Zig {
    $cmd = Get-Command zig -ErrorAction SilentlyContinue
    if ($cmd) {
        Assert-ZigVersion $cmd.Source
        Write-Host "zig encontrado no PATH: $($cmd.Source)"
        return
    }
    $local = Join-Path $ToolsDir "zig-windows-x86_64-$ZigVersion\zig.exe"
    if (Test-Path -LiteralPath $local) {
        Assert-ZigVersion $local
        $env:PATH = "$(Split-Path -Parent $local);$env:PATH"
        Write-Host "zig local: $local"
        return
    }
    New-Item -ItemType Directory -Force -Path $ToolsDir | Out-Null
    $zipUrl = "https://ziglang.org/download/$ZigVersion/zig-windows-x86_64-$ZigVersion.zip"
    $zipPath = Join-Path $ToolsDir "zig-$ZigVersion.zip"
    if (-not (Test-Path -LiteralPath $zipPath)) {
        Write-Host "Baixando zig $ZigVersion de $zipUrl ..."
        Invoke-WebRequest -Uri $zipUrl -OutFile $zipPath
    }
    $hash = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash.ToLower()
    if ($hash -ne $ZigWindowsZipSha256) {
        Remove-Item -LiteralPath $zipPath -Force -ErrorAction SilentlyContinue
        throw "checksum do zig nao confere: $hash (esperado $ZigWindowsZipSha256); zip removido"
    }
    Expand-Archive -LiteralPath $zipPath -DestinationPath $ToolsDir -Force
    if (-not (Test-Path -LiteralPath $local)) {
        throw "zig.exe nao encontrado apos extrair $zipPath"
    }
    Assert-ZigVersion $local
    $env:PATH = "$(Split-Path -Parent $local);$env:PATH"
    Write-Host "zig instalado em $local"
}

function Ensure-CargoZigbuild {
    $cmd = Get-Command cargo-zigbuild -ErrorAction SilentlyContinue
    if ($cmd) {
        $versionLine = (& $cmd.Source --version | Out-String).Trim()
        if ($versionLine -notmatch "\b$([regex]::Escape($CargoZigbuildVersion))\b") {
            throw "cargo-zigbuild $versionLine encontrado; esperado $CargoZigbuildVersion"
        }
        Write-Host "cargo-zigbuild $CargoZigbuildVersion ja instalado"
        return
    }
    Invoke-Native -FilePath "cargo" -ArgumentList @(
        "install", "cargo-zigbuild", "--version", $CargoZigbuildVersion, "--locked"
    ) -Step "Instalando cargo-zigbuild $CargoZigbuildVersion"
}

function Ensure-RustTarget {
    param([Parameter(Mandatory = $true)][string]$TargetTriple)
    if (-not (Get-Command rustup -ErrorAction SilentlyContinue)) {
        throw "rustup nao encontrado; instale o alvo $TargetTriple manualmente"
    }
    Invoke-Native -FilePath "rustup" -ArgumentList @("target", "add", $TargetTriple) -Step "Instalando alvo $TargetTriple"
}

# -------------------------------------------------------------- release ---
function Get-WorkspaceVersion {
    $cargoToml = Join-Path $Root "Cargo.toml"
    $text = [System.IO.File]::ReadAllText($cargoToml)
    $match = [regex]::Match(
        $text,
        '(?ms)^\[workspace\.package\][ \t]*\r?$(?:(?!^\[).)*?^version[ \t]*=[ \t]*"([^"]+)"'
    )
    if (-not $match.Success) {
        throw "versao do workspace nao encontrada em $cargoToml"
    }
    return $match.Groups[1].Value
}

function Write-ReleaseNotes {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$Version
    )
    $tag = "v$Version"
    $lines = @("# Fogueira $tag", "")

    $tagMessage = Invoke-NativeCapture { git -C $Root tag -l --format='%(contents)' $tag }
    if ($tagMessage.Code -eq 0 -and $tagMessage.Output.Count -gt 0) {
        $joined = ($tagMessage.Output -join "`n").Trim()
        if ($joined) {
            $lines += $joined
            $lines += ""
        }
    }

    $previous = Invoke-NativeCapture { git -C $Root describe --tags --abbrev=0 "$tag^" }
    if ($previous.Code -eq 0 -and $previous.Output.Count -gt 0) {
        $previousTag = $previous.Output[0].Trim()
        $lines += "## Commits desde $previousTag"
        $lines += ""
        $commits = Invoke-NativeCapture { git -C $Root log --oneline "$previousTag..$tag" }
        if ($commits.Code -eq 0) {
            $lines += @($commits.Output | ForEach-Object { "- $_" })
        }
        $lines += ""
    }

    $lines += @(
        "## Artefatos",
        "",
        "- ``fogueira-windows-x86_64.exe`` (Windows 10/11 x64, portatil)",
        "- ``fogueira-linux-x86_64`` (Linux x86_64, portatil)",
        "",
        "Verifique os downloads com ``SHA256SUMS.txt``. Estado, mudancas e",
        "limitacoes conhecidas: ``docs/status/`` e ``docs/SESSIONS/`` no",
        "repositorio."
    )
    Write-LfLines -Path $Path -Lines $lines
}

function New-ReleasePackage {
    param(
        [Parameter(Mandatory = $true)][string]$ReleaseDir,
        [Parameter(Mandatory = $true)][string]$Version,
        [Parameter(Mandatory = $true)][string[]]$Artifacts
    )
    $parent = Split-Path -Parent $ReleaseDir
    $staging = Join-Path $parent (".release-v$Version.tmp-$PID")
    if (Test-Path -LiteralPath $staging) {
        Remove-Item -LiteralPath $staging -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $staging | Out-Null
    try {
        foreach ($artifact in $Artifacts) {
            Copy-Item -LiteralPath $artifact -Destination $staging -Force
        }
        foreach ($name in @("LICENSES.md", "LICENSE")) {
            $file = Join-Path $Root $name
            if (-not (Test-Path -LiteralPath $file)) {
                throw "arquivo obrigatorio da release ausente: $name"
            }
            Copy-Item -LiteralPath $file -Destination $staging -Force
        }
        $ofl = Join-Path $Root "crates\gui\assets\fonts\OFL.txt"
        if (-not (Test-Path -LiteralPath $ofl)) {
            throw "OFL.txt das fontes ausente: $ofl"
        }
        Copy-Item -LiteralPath $ofl -Destination (Join-Path $staging "OFL.txt") -Force

        Write-ReleaseNotes -Path (Join-Path $staging "RELEASE_NOTES.md") -Version $Version

        $sumLines = @()
        $published = Get-ChildItem -LiteralPath $staging -File |
            Where-Object { $_.Name -ne "SHA256SUMS.txt" } |
            Sort-Object Name
        foreach ($file in $published) {
            $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLower()
            $sumLines += "$hash  $($file.Name)"
        }
        Write-LfLines -Path (Join-Path $staging "SHA256SUMS.txt") -Lines $sumLines

        if (Test-Path -LiteralPath $ReleaseDir) {
            Remove-Item -LiteralPath $ReleaseDir -Recurse -Force
        }
        Move-Item -LiteralPath $staging -Destination $ReleaseDir
    } catch {
        if (Test-Path -LiteralPath $staging) {
            Remove-Item -LiteralPath $staging -Recurse -Force -ErrorAction SilentlyContinue
        }
        throw
    }
    Write-Host "Pacote: $ReleaseDir"
}

function Assert-ReleaseReady {
    param([Parameter(Mandatory = $true)][string]$Version)
    $tag = "v$Version"
    $tagCheck = Invoke-NativeCapture { git -C $Root rev-parse -q --verify "refs/tags/$tag" }
    if ($tagCheck.Code -ne 0) {
        throw "tag $tag nao existe; crie a tag antes do -Release"
    }
    $status = Invoke-NativeCapture { git -C $Root status --porcelain }
    if ($status.Code -ne 0) {
        throw "git status falhou (codigo $($status.Code))"
    }
    if (-not $AllowDirty -and $status.Output.Count -gt 0) {
        throw "arvore suja; commite ou use -AllowDirty"
    }
    $head = Invoke-NativeCapture { git -C $Root rev-parse HEAD }
    $tagCommit = Invoke-NativeCapture { git -C $Root rev-parse "$tag^{commit}" }
    if ($head.Code -eq 0 -and $tagCommit.Code -eq 0 -and $head.Output[0] -ne $tagCommit.Output[0]) {
        if (-not $AllowDirty) {
            throw "tag $tag nao aponta para HEAD; use -AllowDirty para empacotar mesmo assim"
        }
        Write-Host "AVISO: tag $tag nao aponta para HEAD (AllowDirty)"
    }
}

# ------------------------------------------------------------- licencas ---
# Sempre regenera LICENSES.md do grafo resolvido (cargo metadata), antes de
# compilar: a pagina Sobre embute o arquivo e nao pode ficar desatualizada.
# Regra (RULES.md): o build FALHA se alguma dependencia resolvida nao tiver
# licenca declarada ou se alguma fonte embutida nao estiver coberta pelo
# OFL.txt ao lado dela — nada entra no exe sem licenca carregada junto.
function Update-Licenses {
    Write-Host "==> Regenerando LICENSES.md (cargo metadata)"
    $metadata = Invoke-NativeCapture { cargo metadata --locked --format-version 1 }
    if ($metadata.Code -ne 0) {
        throw "cargo metadata falhou (codigo $($metadata.Code))"
    }
    $meta = ($metadata.Output -join "`n") | ConvertFrom-Json
    $workspace = @{}
    foreach ($id in $meta.workspace_members) { $workspace[$id] = $true }
    $dash = [char]0x2014
    $entries = @()
    $semLicenca = @()
    foreach ($pkg in $meta.packages) {
        if ($workspace.ContainsKey($pkg.id)) { continue }
        if ([string]::IsNullOrWhiteSpace($pkg.license)) {
            $semLicenca += "$($pkg.name) $($pkg.version)"
            continue
        }
        $entries += "- $($pkg.name) $($pkg.version) $dash $($pkg.license)"
    }
    if ($semLicenca.Count -gt 0) {
        throw "dependencias sem licenca declarada (build abortado): $($semLicenca -join ', ')"
    }

    # Fontes embutidas: cada .ttf exige o OFL.txt cobrindo o arquivo.
    $fontsDir = Join-Path $Root "crates\gui\assets\fonts"
    $oflPath = Join-Path $fontsDir "OFL.txt"
    if (-not (Test-Path -LiteralPath $oflPath)) {
        throw "OFL.txt das fontes nao encontrado em $fontsDir"
    }
    $ofl = Get-Content -LiteralPath $oflPath -Raw -Encoding UTF8
    $fontLines = @()
    foreach ($font in @(Get-ChildItem -LiteralPath $fontsDir -Filter "*.ttf")) {
        if ($ofl -cnotlike "*$($font.Name)*") {
            throw "fonte embutida sem licenca no OFL.txt: $($font.Name)"
        }
        $fontLines += "- $($font.Name) $dash OFL-1.1 (ver crates/gui/assets/fonts/OFL.txt)"
    }

    $sorted = @($entries | Sort-Object)
    $header = @(
        '# Third-party license notices',
        '',
        'Dependencies whose licenses require attribution/notice, extracted from the',
        '`cargo metadata` package graph (name, version and SPDX license expression).',
        'Regenerate with `cargo metadata --format-version 1` and re-extract `.packages`.',
        'The build fails if any resolved package lacks a declared license, or if any',
        'embedded `.ttf` font is not covered by the adjacent `OFL.txt` (see RULES.md).',
        '',
        '## Embedded fonts (not cargo packages)',
        ''
    )
    $lines = @($header) + $sorted
    if ($fontLines.Count -gt 0) {
        $lines += @('', 'Embedded fonts shipped in `crates/gui/assets/fonts/`:') + $fontLines
    }
    $path = Join-Path $Root "LICENSES.md"
    $text = (($lines -join "`n") + "`n")
    $unchanged = (Test-Path -LiteralPath $path) -and ([System.IO.File]::ReadAllText($path) -ceq $text)
    if (-not $unchanged) {
        [System.IO.File]::WriteAllText(
            $path,
            $text,
            (New-Object System.Text.UTF8Encoding $false)
        )
    }
    $state = if ($unchanged) { "inalterado" } else { "regenerado" }
    Write-Host "    LICENSES.md $state`: $($sorted.Count) entradas, $($fontLines.Count) fontes"
}

# --------------------------------------------------------------- builds ---
function Build-Windows {
    if (-not (Test-Path -LiteralPath $IconPath)) {
        throw "icon.ico ausente em $IconPath; rode sem -SkipIcon"
    }
    Ensure-RustTarget "x86_64-pc-windows-msvc"
    Invoke-Native -FilePath "cargo" -ArgumentList @(
        "build", "--release", "--locked", "--target", "x86_64-pc-windows-msvc", "-p", "fogueira"
    ) -Step "Build Windows x86_64"
    $src = Join-Path $Root "target\x86_64-pc-windows-msvc\release\fogueira.exe"
    $dst = Join-Path $DistDir "fogueira-windows-x86_64.exe"
    Copy-Item -LiteralPath $src -Destination $dst -Force
    Write-Host "Artefato: $dst"
    return $dst
}

function Build-Linux {
    Ensure-RustTarget "x86_64-unknown-linux-gnu"
    Ensure-Zig
    Ensure-CargoZigbuild
    Invoke-Native -FilePath "cargo" -ArgumentList @(
        "zigbuild", "--release", "--locked",
        "--target", "x86_64-unknown-linux-gnu.2.17", "-p", "fogueira"
    ) -Step "Build Linux x86_64 (zigbuild, glibc 2.17)"
    $src = Join-Path $Root "target\x86_64-unknown-linux-gnu\release\fogueira"
    $dst = Join-Path $DistDir "fogueira-linux-x86_64"
    Copy-Item -LiteralPath $src -Destination $dst -Force
    Write-Host "Artefato: $dst"
    return $dst
}

# ----------------------------------------------------------------- main ---
Push-Location -LiteralPath $Root
try {
    New-Item -ItemType Directory -Force -Path $DistDir | Out-Null

    $Version = $null
    $ReleaseDir = $null
    if ($Release) {
        $Target = "all"
        $Version = Get-WorkspaceVersion
        $ReleaseDir = Join-Path $DistDir "release-v$Version"
        Assert-ReleaseReady -Version $Version
    }

    if (-not $SkipIcon) {
        Write-FireIcon $IconPath
    }

    Update-Licenses
    if ($Release) {
        Assert-ReleaseReady -Version $Version
    }

    $artifacts = @()
    $failures = @()

    if ($Target -eq "windows" -or $Target -eq "all") {
        try {
            $artifacts += Build-Windows
        } catch {
            $failures += "windows: $($_.Exception.Message)"
            Write-Host "ERRO no build Windows: $($_.Exception.Message)"
        }
    }
    if ($Target -eq "linux" -or $Target -eq "all") {
        try {
            $artifacts += Build-Linux
        } catch {
            $failures += "linux: $($_.Exception.Message)"
            Write-Host "ERRO no build Linux: $($_.Exception.Message)"
        }
    }

    $distArtifacts = @(
        Get-ChildItem -LiteralPath $DistDir -File |
            Where-Object { $_.Name -like "fogueira-*" } |
            Sort-Object Name
    )
    if ($distArtifacts.Count -gt 0) {
        $lines = foreach ($file in $distArtifacts) {
            $hash = (Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash.ToLower()
            "$hash  $($file.Name)"
        }
        $sumsPath = Join-Path $DistDir "SHA256SUMS.txt"
        Write-LfLines -Path $sumsPath -Lines $lines
        Write-Host "Hashes: $sumsPath"
    }

    Write-Host ""
    Write-Host "=== Resumo ==="
    foreach ($file in $artifacts) {
        $item = Get-Item -LiteralPath $file
        Write-Host ("OK  {0} ({1:N1} MB)" -f $item.FullName, ($item.Length / 1MB))
    }
    foreach ($failure in $failures) {
        Write-Host "FALHOU  $failure"
    }

    if ($failures.Count -gt 0) {
        exit 1
    }
    if ($Release) {
        if ($artifacts.Count -eq 0) {
            throw "nenhum artefato gerado para o pacote de release"
        }
        New-ReleasePackage -ReleaseDir $ReleaseDir -Version $Version -Artifacts $artifacts
    }
} finally {
    Pop-Location
}
