# Builds the stable larp.exe (portable x86-64-v3, native libopus via clang-cl) and copies it into bin\, and the
# launcher, LarpClubSandwich.exe, which goes next to this file.
$ErrorActionPreference = 'Continue'
Set-Location (Join-Path $PSScriptRoot 'source')
# Other versions of the Windows SDK are found by the build itself.
$dxc = 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe'
if (Test-Path $dxc) { $env:DXC = $dxc }
$llvm = 'C:\Program Files\LLVM\bin'
if (Test-Path (Join-Path $llvm 'clang-cl.exe')) { $env:PATH = "$llvm;$env:PATH" }
if (Get-Command clang-cl -ErrorAction SilentlyContinue) { $env:CC = 'clang-cl' } else { Write-Host 'clang-cl not found: pure-Rust Opus will be used' }
$env:RUSTFLAGS = '-C target-cpu=x86-64-v3'
cmd /c "cargo build --release -p larp -p larp-launcher 2>&1"
if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
Copy-Item -Force .\target\release\larp.exe ..\bin\larp.exe
# The replacement shaders belong to this larp.exe: the whole folder is changed, so that no old one stays.
if (Test-Path ..\bin\shader-replace) { Remove-Item -Recurse -Force ..\bin\shader-replace }
Copy-Item -Recurse -Force .\target\shader-replace ..\bin\shader-replace
Copy-Item -Force .\packaging\shader_tune_table.json ..\bin\shader_tune_table.json
Copy-Item -Force .\target\release\LarpClubSandwich.exe ..\LarpClubSandwich.exe
Write-Host "Stable larp.exe copied to bin\larp.exe, launcher to LarpClubSandwich.exe"
