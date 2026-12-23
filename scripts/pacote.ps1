# Compila a versão de distribuição sem caminhos locais no executável e monta o zip.
#   powershell -ExecutionPolicy Bypass -File scripts\pacote.ps1 [-Saida pasta] [-Target pasta] [-SemCompilar]
# -SemCompilar volta a montar o zip e o SHA-256 com o executável já compilado em -Target.
# Se houver um notas.md na pasta de saída, a linha do SHA-256 é atualizada.
# Os caminhos a retirar saem das variáveis de ambiente desta máquina.
param(
    [string]$Saida,
    [string]$Target,
    [switch]$SemCompilar
)
$ErrorActionPreference = 'Stop'

$raiz = Split-Path -Parent $PSScriptRoot
if (-not $Saida) { $Saida = Join-Path $raiz 'dist' }
if (-not $Target) { $Target = Join-Path $raiz 'target\pacote' }
New-Item -ItemType Directory -Force $Saida, $Target | Out-Null
$Saida = (Resolve-Path $Saida).Path
$Target = (Resolve-Path $Target).Path

if (-not $SemCompilar) {
    $cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
    $rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }

    # O rustc aplica o último prefixo que servir: do mais geral para o mais específico.
    $mapa = @(
        @($env:USERPROFILE, 'home'),
        @($raiz, 'orbe'),
        @($cargoHome, 'cargo'),
        @($rustupHome, 'rustup'),
        @($Target, 'target')
    )
    # Separados por 0x1F, para aceitar caminhos com espaços.
    $env:CARGO_ENCODED_RUSTFLAGS = ($mapa | ForEach-Object { "--remap-path-prefix=$($_[0])=$($_[1])" }) -join [char]0x1F
    # O código C (SQLite) usa __FILE__ nas asserções; /pathmap faz o mesmo no MSVC.
    $env:CFLAGS = ($mapa | ForEach-Object { "`"/pathmap:$($_[0])=$($_[1])`"" }) -join ' '
    $env:CFLAGS = "/experimental:deterministic $env:CFLAGS"
    $env:CC_SHELL_ESCAPED_FLAGS = '1'
    $env:CARGO_TARGET_DIR = $Target

    Push-Location $raiz
    try {
        # O cargo escreve o progresso no stderr; no PowerShell 5.1 isso não é um erro.
        $ErrorActionPreference = 'Continue'
        cargo build --release --locked -p orbe-app
        $codigo = $LASTEXITCODE
        $ErrorActionPreference = 'Stop'
        if ($codigo -ne 0) { throw "cargo build falhou ($codigo)" }
    } finally {
        Pop-Location
    }
}

$exe = Join-Path $Target 'release\orbe.exe'
if (-not (Test-Path $exe)) { throw "não há executável em $exe; corra sem -SemCompilar" }
$bytes = [IO.File]::ReadAllBytes($exe)
$latin = [Text.Encoding]::GetEncoding(28591).GetString($bytes)
$perfil = $env:USERPROFILE
foreach ($texto in @($perfil, $perfil.Replace('\', '/'))) {
    $largo = [Text.Encoding]::GetEncoding(28591).GetString([Text.Encoding]::Unicode.GetBytes($texto))
    foreach ($agulha in @($texto, $largo)) {
        if ($latin.IndexOf($agulha, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
            throw 'o executável contém o caminho do perfil do utilizador'
        }
    }
}

$versao = [regex]::Match((Get-Content (Join-Path $raiz 'Cargo.toml') -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
$nome = "orbe-$versao-windows-x64"
$pasta = Join-Path $Target "pacote-$versao"
if (Test-Path $pasta) { Remove-Item -Recurse -Force $pasta }
New-Item -ItemType Directory $pasta | Out-Null
Copy-Item $exe, (Join-Path $raiz 'THIRD-PARTY-LICENSES.txt'), (Join-Path $raiz 'LICENSE') $pasta
Copy-Item (Join-Path $PSScriptRoot 'LEIA-ME.txt') $pasta

$zip = Join-Path $Saida "$nome.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $pasta '*') -DestinationPath $zip
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$zip.sha256", "$hash  $nome.zip`n")
Write-Host "$zip"
Write-Host "SHA-256 $hash"
$notas = Join-Path $Saida 'notas.md'
if (Test-Path $notas) {
    $utf8 = New-Object Text.UTF8Encoding $false
    $texto = [IO.File]::ReadAllText($notas, $utf8)
    $texto = [regex]::Replace($texto, "(?m)^(@HASH@|[0-9a-f]{64})(?=  $([regex]::Escape($nome))\.zip)", $hash)
    [IO.File]::WriteAllText($notas, $texto, $utf8)
}
if (Select-String -Path (Join-Path $pasta 'LEIA-ME.txt') -SimpleMatch ('{{REPO' + '_URL}}') -Quiet) {
    Write-Warning 'scripts\LEIA-ME.txt ainda tem o endereço do repositório por preencher'
}
