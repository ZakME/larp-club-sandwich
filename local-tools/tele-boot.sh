#!/bin/bash
# tele-boot.sh <log name> [spot] [preset="PS5 Pro"] [extra env file] [launcher keys k=v,k=v]: unattended boot of the
# LarpSandwich build in D:\larp-sw straight to a saved test spot (LARP_AUTO_START presses A until the world runs).
# Waits for "ready <spot>" in dbg-tele.status. Leaves the game running: taskkill //IM ${EXE:-larp.exe} //F
name=$1; spot=$2; preset=${3:-PS5 Pro}; extra=$4; keys=$5; root=/d/larp-sw; env=$root/local-tools/run-$name.env
{ echo "LARP_AUTO_START = 1"; echo "LARP_DBG_TELE = 1"; [ -n "$spot" ] && echo "LARP_DBG_TELE_ON_LOAD = $spot"; [ -n "$extra" ] && cat "$extra"; } > "$env"
: > "$root/dbg-tele.status"; : > "$root/dbg-tele.ctl"
# An earlier run's log of the same name would answer the waits below at once.
mkdir -p "$root/logs"; : > "$root/logs/$name.log"
powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w $root/local-tools/sw-boot.ps1)" -Preset "$preset" -Set "$keys" -Ini "${INI:-}" -LogName "$name" -ToolEnv "$(cygpath -w "$env")" -Exe "${EXE:-larp.exe}" > "$root/local-tools/run-$name.out" 2>&1 < /dev/null &
t0=$(date +%s); log="$root/logs/$name.log"
while [ $(( $(date +%s) - t0 )) -lt ${WAIT:-1500} ]; do
  if [ -n "$spot" ]; then
    grep -q -i "^ready $spot" "$root/dbg-tele.status" 2>/dev/null && { echo "ready $spot after $(( $(date +%s) - t0 )) s"; exit 0; }
    grep -q "^error" "$root/dbg-tele.status" 2>/dev/null && { cat "$root/dbg-tele.status"; exit 1; }
  else
    grep -a -q "world starts" "$log" 2>/dev/null && { echo "world after $(( $(date +%s) - t0 )) s"; exit 0; }
  fi
  tasklist | grep -qi "${EXE:-larp.exe}" || { [ $(( $(date +%s) - t0 )) -gt 20 ] && { echo "the game is gone"; tail -c 600 "$log"; exit 1; }; }
  sleep 2
done
echo "timed out"; exit 1
