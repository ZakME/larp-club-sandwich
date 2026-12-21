# keys.ps1 <step> [<step> ...]: brings the game's window to the front and plays input steps to it, for tool checks of
# the in-game interface. A step is a virtual key in hex (79 = F10, 78 = F9, 1B = Esc, 28 = down, 0D = Enter), a click
# "c:<x>,<y>" at a screen pixel, a move "m:<x>,<y>", a wheel turn "w:<notches>", or a pause "p:<milliseconds>".
param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Steps)
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class LarpKeys {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, int data, UIntPtr extra);
}
'@
$game = Get-Process larp*, larp-imgui -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $game) { 'no game window'; exit 1 }
# Real pixels, whatever the display's zoom.
[void][LarpKeys]::SetProcessDPIAware()
[void][LarpKeys]::SetForegroundWindow($game.MainWindowHandle)
Start-Sleep -Milliseconds 400
foreach ($step in $Steps) {
    if ($step -match '^p:(\d+)$') { Start-Sleep -Milliseconds ([int]$Matches[1]) }
    elseif ($step -match '^([cm]):(\d+),(\d+)$') {
        [void][LarpKeys]::SetCursorPos([int]$Matches[2], [int]$Matches[3])
        Start-Sleep -Milliseconds 120
        if ($Matches[1] -eq 'c') {
            [LarpKeys]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 90
            [LarpKeys]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
        }
        Start-Sleep -Milliseconds 200
    }
    elseif ($step -match '^w:(-?\d+)$') { [LarpKeys]::mouse_event(0x800, 0, 0, 120 * [int]$Matches[1], [UIntPtr]::Zero); Start-Sleep -Milliseconds 200 }
    else {
        $vk = [Convert]::ToByte($step, 16)
        [LarpKeys]::keybd_event($vk, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 110
        [LarpKeys]::keybd_event($vk, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 260
    }
}
'played'
