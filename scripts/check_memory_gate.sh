#!/usr/bin/env bash
# C0 / Lot 12.8 — gate mémoire : médiane de 3 relevés PSS en contexte propre (premier plan).
# Plafond 125 Mo (128 000 Ko) + alerte si dérive > 5 % vs baseline 118 124 Ko.
set -euo pipefail
ADB="${ADB:-adb}"
PKG="org.gaiatv.gaia"
LIMIT_KB=128000
BASELINE_KB=118124
DRIFT_PCT=5

TOP=$("$ADB" shell dumpsys activity activities 2>/dev/null | grep -i topResumedActivity | head -1)
if [[ "$TOP" != *"$PKG"* ]]; then
  echo "PSS non mesurable: GAIA n'est pas au premier plan (${TOP:-inconnu})"
  exit 2
fi

SAMPLES=()
for i in 1 2 3; do
  PSS=$("$ADB" exec-out "timeout 25 dumpsys meminfo $PKG" 2>/dev/null | awk '/TOTAL PSS/ {print $3; exit}')
  if [[ -z "${PSS:-}" ]]; then
    echo "PSS indisponible au releve #$i"
    exit 2
  fi
  SAMPLES+=("$PSS")
  echo "Releve PSS #$i = ${PSS} Ko"
  if [[ "$i" -lt 3 ]]; then
    sleep 2
  fi
done

SORTED=($(printf '%s\n' "${SAMPLES[@]}" | sort -n))
MEDIAN="${SORTED[1]}"
DRIFT=$(( (MEDIAN - BASELINE_KB) * 100 / BASELINE_KB ))

echo "PSS_MEDIAN=${MEDIAN} Ko (releves: ${SAMPLES[*]} | limite ${LIMIT_KB} Ko | baseline ${BASELINE_KB} Ko)"
if (( MEDIAN > LIMIT_KB )); then
  echo "ECHEC: PSS median au-dessus du plafond recalibre (${MEDIAN} > ${LIMIT_KB})"
  exit 1
fi
if (( DRIFT > DRIFT_PCT )); then
  echo "ALERTE: derive mediane de ${DRIFT}% par rapport a la baseline"
  exit 1
fi
echo "OK (derive mediane ${DRIFT}%)"
