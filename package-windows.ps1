$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target'
$programFiles = [Environment]::GetFolderPath('ProgramFilesX86')
if (-not $env:GPUI_FXC_PATH) {
    $fxc = Get-ChildItem "$programFiles\Windows Kits\10\bin\*\x64\fxc.exe" |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (-not $fxc) { throw 'Install the Windows 10 or 11 SDK with fxc.exe.' }
    $env:GPUI_FXC_PATH = $fxc.FullName
}
$compiler = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
if (-not $compiler) { $compiler = "$programFiles\Inno Setup 6\ISCC.exe" }
if (-not (Test-Path $compiler)) { throw 'Install Inno Setup 6.3 or later.' }
$version = (cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json).packages[0].version
if (-not $version) { throw 'Could not read the Nocturne version.' }
cargo build --locked --release
if ($LASTEXITCODE -ne 0) { throw 'Windows build failed.' }
& $compiler "/DAppVersion=$version" package-windows.iss
if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed.' }
