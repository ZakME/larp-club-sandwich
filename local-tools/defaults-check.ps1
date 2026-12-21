# defaults-check.ps1: prints what a first start of the launcher (no saved profile) would begin with.
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$tmp = Join-Path $env:TEMP 'larp-defaults-check'; New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$env:LARPSANDWICH_ROOT = $tmp
$src = Get-Content -LiteralPath (Join-Path $root 'launcher\LarpSandwich-Launcher.ps1') -Encoding UTF8
$gui = ($src | Select-String -SimpleMatch '[xml]$Xaml = @"' | Select-Object -First 1).LineNumber
$first = ($src | Select-String -SimpleMatch '$ScriptDir = Split-Path -Parent' | Select-Object -First 1).LineNumber
$core = @('$ScriptDir = "' + (Join-Path $root 'launcher') + '"') + $src[$first..($gui - 2)]
$coreFile = Join-Path $env:TEMP 'larp-defaults-core.ps1'; Set-Content -LiteralPath $coreFile -Value $core -Encoding UTF8
Add-Type -AssemblyName System.Windows.Forms
. $coreFile
"vram $($script:VramMb) MB"
foreach ($k in 'GfxPreset','GfxBase','DlssPreset','RayReconstruction','UpscalerScale','Reflex','GfxBvh','GfxRtDirShadows','GfxGi','GfxDirShadows','GfxMotionBlur','GfxSoftShadows','GfxTexStreaming') { "{0,-18} {1}" -f $k, $script:Cfg[$k] }
