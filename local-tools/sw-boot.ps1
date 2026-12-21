# sw-boot.ps1: starts the LarpSandwich build in D:\larp-sw as its own launcher's PLAY does (the same settings.ini
# sync, environment and command line, taken from launcher\LarpSandwich-Launcher.ps1 itself), without the window.
# For unattended tool boots.
#   -Preset <name>   one of the launcher's presets, applied over launcher-settings.json for this start only
#                    (nothing is saved back); without it the saved configuration as it is
#   -Set k=v,k=v     launcher configuration keys changed for this start (DlssPreset=L, Upscaler=dlss, ...)
#   -LogName <name>  logs\<name>.log (the game's whole output)
#   -ToolEnv <file>  NAME = value lines set last (after env.ini), a tool's switches
#   -Exe <file>      the engine in bin\ to start (larp.exe)
#   -Data user|tool  data\ (the player's saves and settings) or tooldata\ (a copy for tools; default)
#   -DryRun          print the environment and the command line and start nothing
param(
    [string]$Preset = '',
    [string]$Set = '',
    # -Ini k=v,k=v     settings.ini keys written after the launcher's sync, for this start's data folder
    [string]$Ini = '',
    [string]$LogName = 'tool',
    [string]$ToolEnv = '',
    [string]$Exe = 'larp.exe',
    [ValidateSet('user', 'tool')][string]$Data = 'tool',
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
$env:LARPSANDWICH_ROOT = $root
$src = Get-Content -LiteralPath (Join-Path $root 'launcher\LarpSandwich-Launcher.ps1') -Encoding UTF8
# The launcher's own code before its window: defaults, presets, the settings.ini sync, the saved configuration.
$gui = ($src | Select-String -SimpleMatch '[xml]$Xaml = @"' | Select-Object -First 1).LineNumber
$first = ($src | Select-String -SimpleMatch '$ScriptDir = Split-Path -Parent' | Select-Object -First 1).LineNumber
if (-not $gui -or -not $first) { throw 'the launcher script is not laid out as this tool expects' }
$core = @('$ScriptDir = "' + (Join-Path $root 'launcher') + '"') + $src[$first..($gui - 2)]
$coreFile = Join-Path $env:TEMP 'sw-boot-core.ps1'
Set-Content -LiteralPath $coreFile -Value $core -Encoding UTF8
Add-Type -AssemblyName System.Windows.Forms
. $coreFile
$dataDir = Join-Path $root $(if ($Data -eq 'user') { 'data' } else { 'tooldata' })
# The settings.ini the sync writes: this start's data folder (the launcher's own is data\).
function Get-TitleSettingsIniPaths { @(Join-Path $dataDir '7952987A\settings.ini') }
function Get-MenuStyleIniPaths { @(Join-Path $dataDir '7952987A\menu_style.ini') }
if ($Preset) {
    if (-not $GfxPresets.Contains($Preset)) { throw "no preset '$Preset': $($GfxPresets.Keys -join ', ')" }
    $p = $GfxPresets[$Preset]
    foreach ($k in $p.Keys) { if ($k -notin $PresetMetaKeys) { $script:Cfg[$k] = $p[$k] } }
    # The launcher puts the monitor's own resolution back here; a window-less start reads that scaled by
    # the display's zoom (1920x1080 on a 2560x1440 monitor at 133%), so the saved one is kept.
    if (-not $p.ContainsKey('CardBudget')) { $script:Cfg.CardBudget = $Defaults.CardBudget }
    $script:Cfg.GfxPreset = $Preset; $script:Cfg.GfxBase = $Preset
}
foreach ($pair in ($Set -split ',')) {
    if ($pair -match '^\s*(\w+)\s*=\s*(.*?)\s*$') {
        if (-not $script:Cfg.Contains($Matches[1])) { throw "no launcher key '$($Matches[1])'" }
        $script:Cfg[$Matches[1]] = if ($Defaults[$Matches[1]] -is [int]) { [int]$Matches[2] } else { $Matches[2] }
    }
}
$script:GameDir = Load-GameDir
if (-not $script:GameDir) { throw 'no game folder: game-dir.txt' }
Sync-TitleSettingsIni
Sync-MenuStyleIni
if ($Ini) {
    $iniPath = @(Get-TitleSettingsIniPaths)[0]
    $lines = [System.Collections.Generic.List[string]]::new()
    foreach ($l in (Get-Content -LiteralPath $iniPath -Encoding UTF8)) { $lines.Add($l) }
    foreach ($pair in ($Ini -split ',')) {
        if ($pair -match '^\s*(\w+)\s*=\s*(.*?)\s*$') {
            $k = $Matches[1]; $v = $Matches[2]; $at = -1
            for ($i = 0; $i -lt $lines.Count; $i++) { if ($lines[$i] -match "^\s*$k\s*=") { $at = $i } }
            if ($at -ge 0) { $lines[$at] = "$k = $v" } else { $lines.Add("$k = $v") }
        }
    }
    Set-Content -LiteralPath $iniPath -Value $lines -Encoding UTF8
}
# PLAY's environment and command line, as the launcher's handler has them.
$a = ($src | Select-String -SimpleMatch '    $envMap = [ordered]@{' | Select-Object -First 1).LineNumber
$b = ($src | Select-String -SimpleMatch '    $streamArg = if ($streamMb -gt 0)' | Select-Object -First 1).LineNumber
if (-not $a -or -not $b) { throw 'the launcher''s PLAY handler is not laid out as this tool expects' }
$gameExe = Join-Path $script:GameDir 'game_scarlett_master.exe'
$logsDir = Join-Path $root 'logs'
$cacheDir = Get-EffectiveCacheDir
New-Item -ItemType Directory -Force -Path $dataDir, $logsDir, $cacheDir | Out-Null
$c = $script:Cfg
$logFile = Join-Path $logsDir "$LogName.log"
$binExe = Join-Path $Bin $Exe
. ([scriptblock]::Create(($src[($a - 1)..($b - 1)] -join "`n")))
$envMap['LARP_DATA_DIR'] = $dataDir
# env.ini beside the launcher (a local addition: the player's own switches), then the tool's.
foreach ($file in @((Join-Path $root 'env.ini'), $ToolEnv)) {
    if ($file -and (Test-Path -LiteralPath $file)) {
        foreach ($line in Get-Content -LiteralPath $file) {
            $t = ($line -replace '[#;].*$', '').Trim()
            if ($t -match '^([A-Za-z_][A-Za-z0-9_]*)\s*=\s*(.*)$') { $envMap[$Matches[1]] = $Matches[2].Trim() }
        }
    }
}
$arguments = "run `"$gameExe`" --execute --console $($c.Console) --card-budget $($c.CardBudget)$streamArg -- -skipToIIS"
if ($DryRun) {
    foreach ($k in $envMap.Keys) { if ([string]$envMap[$k] -ne '') { "$k=$($envMap[$k])" } }
    "CMD $binExe $arguments"
    return
}
$psi = New-Object System.Diagnostics.ProcessStartInfo
$psi.FileName = 'cmd.exe'
$psi.Arguments = "/d /c `"`"$binExe`" $arguments 1>`"$logFile`" 2>&1`""
$psi.WorkingDirectory = $Bin
$psi.WindowStyle = [System.Diagnostics.ProcessWindowStyle]::Hidden
$psi.CreateNoWindow = $true
$psi.UseShellExecute = $false
foreach ($k in $envMap.Keys) { if ([string]$envMap[$k] -ne '') { $psi.EnvironmentVariables[$k] = [string]$envMap[$k] } }
[void][System.Diagnostics.Process]::Start($psi)
"started $Exe, log $logFile"
