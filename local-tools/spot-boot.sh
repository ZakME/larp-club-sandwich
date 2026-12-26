#!/bin/bash
# spot-boot.sh <log name> <spot> [extra env file or -] [settings k=v,k=v]: unattended boot to a saved test spot with your
# own settings (settings.ini's names), the spot taken with the game's own camera (`goaim`), so what
# builds up over frames does so as in play. EXE=larp-test.exe starts another build from bin. Uses tooldata\ as boot.sh
# does, not your saves. Refuses while a game is open. Prints the process id and leaves the game running: end that one
# with taskkill //PID <id> //F. Send the output to a file or the screen, not into a pipe: the game keeps a pipe open.
name=$1; spot=$2; extra=${3:--}; keys=$4; exe=${EXE:-larp.exe}
[ -z "$spot" ] && { echo "spot-boot.sh <log name> <spot> [extra env file or -] [settings k=v,k=v]"; exit 1; }
root=$(cd "$(dirname "$0")/.." && pwd); env=$root/local-tools/run-$name.env; log=$root/logs/$name.log; st=$root/dbg-tele.status
[ -f "$root/bin/$exe" ] || { echo "no $exe in bin"; exit 1; }
since() { echo $(( $(date +%s) - $1 )); }
tasks() { tasklist //FO CSV //NH | tr -d '\r' | awk -F'","' '{ sub(/^"/, "", $1); print $2, $1 }'; }  # (<id> <name>)
# (cargo's test programs are larp-<16 digits>.exe, and larp.exe is also a tool that reads shaders)
reads() { powershell -NoProfile -Command "(Get-CimInstance Win32_Process -Filter 'ProcessId=$1').CommandLine" < /dev/null | tr -d '\r' | grep -qE '\.exe"? +(inspect|census|lib-exports|shader-info|translate|sites) '; }
open=$(tasks | grep -iE ' larp(-[^ ]*)?\.exe$' | grep -viE ' larp-(launcher|[0-9a-f]{16})\.exe$' | while read -r id n; do reads "$id" || echo "$id $n"; done)
[ -n "$open" ] && { echo "a game is already open: $open"; exit 1; }
{ echo "LARP_AUTO_START = 1"; echo "LARP_DBG_TELE = 1"; [ "$extra" != "-" ] && cat "$extra"; } > "$env"
mkdir -p "$root/logs"; : > "$st"; : > "$root/dbg-tele.ctl"; : > "$log"
EXE=$exe bash "$root/local-tools/boot.sh" "$name" "$env" "$keys" < /dev/null || exit 1
t0=$(date +%s)
while ! grep -a -q "dbg tele: the play is up" "$log" 2>/dev/null; do
  [ $(since $t0) -gt ${WAIT:-1500} ] && { echo "the play never came up"; exit 1; }
  [ $(since $t0) -gt 25 ] && ! tasks | grep -qi " $exe\$" && { echo "the game is gone"; tail -c 800 "$log"; exit 1; }
  sleep 2
done
echo "in the world after $(since $t0) s"; sleep 6
: > "$st"; echo "goaim $spot" > "$root/dbg-tele.ctl"; t1=$(date +%s)
while ! grep -q -iE "^aimed|gave up|^error" "$st" 2>/dev/null; do [ $(since $t1) -gt 120 ] && break; sleep 1; done
cat "$st"; echo "process $(tasks | grep -i " $exe\$")"
grep -qi "^aimed" "$st"
