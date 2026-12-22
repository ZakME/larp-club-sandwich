#!/bin/bash
# boot.sh <log name> [extra env file or -] [settings k=v,k=v]: starts the game as the launcher's PLAY does, without the
# window, and prints its process id. The settings are settings.ini's names (bvh_quality=high) and count for this start
# only. Uses tooldata\ with a copy of your settings, not your saves; DATA=user takes data\ itself (settings given here
# stay in it then). EXE=larp-test.exe starts another build from bin. DRY=1 prints the environment and the command line
# and starts nothing. Send the output to a file or the screen, not into a pipe: the game keeps a pipe open.
name=${1:-tool}; extra=${2:--}; keys=$3
root=$(cd "$(dirname "$0")/.." && pwd); title=7952987A; data=$root/data
if [ "$DATA" != "user" ]; then
  mkdir -p "$root/tooldata/$title"; data=$root/tooldata
  for f in settings.ini launcher_settings.ini menu_style.ini imgui_style.ini; do
    if [ -f "$root/data/$title/$f" ]; then cp "$root/data/$title/$f" "$data/$title/$f"; else rm -f "$data/$title/$f"; fi
  done
fi
args=(--start); [ -n "$DRY" ] && args=(--dry-run)
args+=(--data "$(cygpath -w "$data")" --exe "${EXE:-larp.exe}" --log "$(cygpath -w "$root/logs/$name.log")")
[ "$extra" != "-" ] && args+=(--env-file "$(cygpath -w "$extra")")
IFS=, read -ra pairs <<< "$keys"
for p in "${pairs[@]}"; do [ -n "$p" ] && args+=(--set "$p"); done
exec "$root/LarpClubSandwich.exe" "${args[@]}"
