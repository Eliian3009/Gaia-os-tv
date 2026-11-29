#!/usr/bin/env bash
# Axe 2 — controle du cycle diurne : deux captures a quelques minutes d'ecart.
# Le fond doit changer de phase (ou etre en transition courte), sans double-image.
set -euo pipefail
ADB="${ADB:-adb}"
OUT="${OUT:-/sdcard}"
TOP=$("$ADB" shell dumpsys activity activities 2>/dev/null | grep -i topResumedActivity | head -1)
if [[ "$TOP" != *"org.gaiatv.gaia"* ]]; then
  echo "Capture impossible : GAIA n'est pas au premier plan (${TOP:-inconnu})"; exit 2
fi
echo "Theme : $(curl -s -m 8 http://192.168.2.16:8080/api/health 2>/dev/null | grep -o '"theme":"[^"]*"' || echo '?')"
"$ADB" shell "screencap -p $OUT/crossfade_a.png" >/dev/null 2>&1
echo "Capture A : $OUT/crossfade_a.png"
echo "Attente 180 s (prochaine phase)..."
sleep 180
"$ADB" shell "screencap -p $OUT/crossfade_b.png" >/dev/null 2>&1
echo "Capture B : $OUT/crossfade_b.png"
echo "A comparer visuellement : paysage different OU transition courte, jamais deux images superposees."
