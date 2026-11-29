#!/usr/bin/env bash
# Etape 7 — latence D-Pad : delai entre keyevent ADB et log GAIA-RUST-KEY.
set -euo pipefail
ADB="${ADB:-adb}"
N="${N:-10}"
TOP=$("$ADB" shell dumpsys activity activities 2>/dev/null | grep -i topResumedActivity | head -1)
if [[ "$TOP" != *"org.gaiatv.gaia"* ]]; then echo "GAIA n'est pas au premier plan"; exit 2; fi
"$ADB" logcat -c
for i in $(seq 1 "$N"); do
  "$ADB" shell 'input keyevent 22' >/dev/null 2>&1
  sleep 0.2
done
sleep 1
"$ADB" logcat -d 2>/dev/null | grep 'GAIA-RUST-KEY' | tail -"$N"
echo "Comparer les horodatages : latence = temps log - temps envoi (~0.2s d'espacement)."
echo "Cible : < 100 ms. Si > 200 ms, investiguer le rendu (GAIA-TIMING)."
