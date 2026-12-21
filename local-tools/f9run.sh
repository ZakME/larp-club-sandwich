#!/bin/bash
# f9run.sh <name> <env file or -> <launcher keys>: one boot (PS5 Pro preset), spot-9 by goaim, then the mural
# reflection's one-frame outliers (test\outliers.py), twice; a crop to results\sw\f9-<name>.png. Closes the game.
name=$1; envf=$2; keys=$3; root=/d/larp-sw; out=/d/larp-mb/test/results/sw
[ "$envf" = "-" ] && envf=""
taskkill //IM larp.exe //F >/dev/null 2>&1; sleep 5
$root/local-tools/tele-boot.sh "f9-$name" "" "PS5 Pro" "$envf" "$keys" >/dev/null || { echo "$name: boot failed"; exit 1; }
t0=$(date +%s); while ! grep -a -q "dbg tele: the play is up" $root/logs/f9-$name.log 2>/dev/null; do [ $(( $(date +%s) - t0 )) -gt 600 ] && { echo "$name: the play never came up"; exit 1; }; sleep 2; done
sleep 6; : > $root/dbg-tele.status; echo "goaim spot-9" > $root/dbg-tele.ctl
t0=$(date +%s); while ! grep -q -i "^aimed\|gave up\|^error" $root/dbg-tele.status 2>/dev/null; do [ $(( $(date +%s) - t0 )) -gt 120 ] && break; sleep 1; done
sleep ${SETTLE:-20}
cd /d/larp-mb/test
echo "$name | $(cat $root/dbg-tele.status)"
for i in 1 2 3; do echo "$name | $(py -3 -I calmflick.py 10 150 400 700 640 "$(cygpath -w $out/f9-$name-$i)")"; done
taskkill //IM larp.exe //F >/dev/null 2>&1; sleep 5
