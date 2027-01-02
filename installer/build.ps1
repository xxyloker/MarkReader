# 构建 MarkReader 的 Windows 安装包（Inno Setup 6）。
#
# 用法（仓库根目录）：
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1 -Version 0.1.0
#
# 版本号默认取 Cargo.toml 的 version；输出 target\installer\MarkReader-Setup-<版本>.exe。
# 需要先 cargo build --release，并安装 Inno Setup 6（winget install JRSoftware.InnoSetup）。
param(
    [string]$Version = '',
    [string]$Iscc = ''
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

if (-not $Version) {
    $line = Select-String -LiteralPath (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' | Select-Object -First 1
    if (-not $line) { Write-Error '无法从 Cargo.toml 读取版本号'; exit 1 }
    $Version = $line.Matches[0].Groups[1].Value
}

if (-not $Iscc) {
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe')
    )
    $Iscc = $candidates | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
}
if (-not $Iscc) {
    Write-Error '找不到 ISCC.exe：请先安装 Inno Setup 6（如 winget install JRSoftware.InnoSetup）'
    exit 1
}

$exe = Join-Path $root 'target\release\markreader.exe'
if (-not (Test-Path $exe)) {
    Write-Error '找不到 target\release\markreader.exe：请先执行 cargo build --release'
    exit 1
}

Push-Location $PSScriptRoot
try {
    & $Iscc "/DMyAppVersion=$Version" 'markreader.iss'
    $code = $LASTEXITCODE
} finally {
    Pop-Location
}
if ($code -ne 0) { exit $code }

$out = Join-Path $root "target\installer\MarkReader-Setup-$Version.exe"
Write-Output "安装包：$out"
