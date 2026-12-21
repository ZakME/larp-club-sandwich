#!/bin/bash
# spotshots.sh <name> <env file or -> <launcher keys> <spot>...: one boot of the LarpSandwich build (its PS5 Pro
# preset), then each spot in turn by `goaim` (no camera hold): settle, a screenshot and a flicker map
# (D:\larp-mb\test\results\sw\<name>-<spot>-shot.png / -flick.png). Closes the game. Nothing is deleted.
name=$1; envf=$2; keys=$3; shift 3; root=/d/larp-sw; out=/d/larp-mb/test/results/sw; mkdir -p $out
[ "$envf" = "-" ] && envf=""
first=$1
LARP_X=1 $root/local-tools/tele-boot.sh "$name" "" "PS5 Pro" "$envf" "$keys" || { echo "boot failed"; exit 1; }
# Not before the play is up: a spot taken while the save is still loading drops the player from the sky.
t0=$(date +%s); while ! grep -a -q "dbg tele: the play is up" $root/logs/$name.log 2>/dev/null; do [ $(( $(date +%s) - t0 )) -gt 600 ] && { echo "the play never came up"; exit 1; }; sleep 2; done
sleep 6
for spot in "$@"; do
  : > $root/dbg-tele.status; echo "goaim $spot" > $root/dbg-tele.ctl
  t0=$(date +%s); while ! grep -q -i "^aimed\|gave up\|^error" $root/dbg-tele.status 2>/dev/null; do [ $(( $(date +%s) - t0 )) -gt 120 ] && break; sleep 1; done
  st=$(cat $root/dbg-tele.status); sleep ${SETTLE:-14}
  echo "$name $spot | $st | $(cd /d/larp-mb/test && py -3 -I flickmap.py 4 "$(cygpath -w $out/$name-$spot)")"
  # GRAINBOX="x0 y0 x1 y1" (full-res): the grain of that box over 12 s too (noise that motion does not explain).
  [ -n "$GRAINBOX" ] && echo "$name $spot box $GRAINBOX | $(cd /d/larp-mb/test && py -3 -I grainwatch.py 12 $GRAINBOX "$(cygpath -w $out/$name-$spot-end.png)")"
done
taskkill //IM ${EXE:-larp.exe} //F >/dev/null 2>&1; sleep 6
