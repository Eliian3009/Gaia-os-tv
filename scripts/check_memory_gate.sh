#!/usr/bin/env bash
# C0 — gate mémoire : échec si le PSS GAIA dépasse 35 Mo.
set -euo pipefail
ADB="${ADB:-adb}"
PKG="org.gaiatv.gaia"
LIMIT_KB=35840
PSS=$("$ADB" exec-out "timeout 25 dumpsys meminfo $PKG" 2>/dev/null | awk '/TOTAL PSS/ {print $3; exit}')
if [[ -z "${PSS:-}" ]]; then echo "PSS indisponible"; exit 2; fi
echo "PSS=${PSS} Ko (limite ${LIMIT_KB} Ko)"
if (( PSS > LIMIT_KB )); then echo "ECHEC: PSS au-dessus de 35 Mo"; exit 1; fi
echo "OK"
