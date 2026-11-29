#!/usr/bin/env bash
# Verification locale complete : compilation + memoire + proprete du depot.
# Necessite la TV TCL connectee en ADB (192.168.2.16:5555).
set -euo pipefail
export TMP="${TMPDIR:-/tmp}" TEMP="${TMPDIR:-/tmp}"
cd "$(dirname "$0")/.."
echo "=== 1/3 cargo check ARM ==="
cargo check --target armv7-linux-androideabi --lib
echo "=== 2/3 gate memoire ==="
bash scripts/check_memory_gate.sh
echo "=== 3/3 depot propre ==="
if [[ -n "$(git status --porcelain)" ]]; then
  echo "ECHEC: depot non propre"; git status --short; exit 1
fi
echo "DEPOT PROPRE ✅"
echo "VERIFICATION TOTALE OK ✅"
