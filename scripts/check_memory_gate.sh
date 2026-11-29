#!/usr/bin/env bash
# C0 — gate mémoire : plafond 125 Mo + alerte si derive > 5% vs baseline 118124 Ko.
set -euo pipefail
ADB="${ADB:-adb}"
PKG="org.gaiatv.gaia"
LIMIT_KB=128000  # 125 Mo — plafond recalibre pour Android 14 / Bento 4K
PSS=$("$ADB" exec-out "timeout 25 dumpsys meminfo $PKG" 2>/dev/null | awk '/TOTAL PSS/ {print $3; exit}')
# La mesure n'est fiable que si GAIA est au premier plan (sinon GL mtrack s'effondre).
TOP=$("$ADB" shell dumpsys activity activities 2>/dev/null | grep -i topResumedActivity | head -1)
if [[ "$TOP" != *"org.gaiatv.gaia"* ]]; then
  echo "PSS non mesurable: GAIA n'est pas au premier plan (${TOP:-inconnu})"
  exit 2
fi
if [[ -z "${PSS:-}" ]]; then echo "PSS indisponible"; exit 2; fi
BASELINE_KB=118124  # mesure stable du 29/11 (PID 3378)
DRIFT_PCT=5
echo "PSS=${PSS} Ko (limite ${LIMIT_KB} Ko, baseline ${BASELINE_KB} Ko)"
if (( PSS > LIMIT_KB )); then echo "ECHEC: PSS au-dessus du plafond recalibre"; exit 1; fi
DRIFT=$(( (PSS - BASELINE_KB) * 100 / BASELINE_KB ))
if (( DRIFT > DRIFT_PCT )); then echo "ALERTE: derive de ${DRIFT}% par rapport a la baseline"; exit 1; fi
echo "OK (derive ${DRIFT}%)"
