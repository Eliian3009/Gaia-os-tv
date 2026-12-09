#!/usr/bin/env bash
# Verification locale : compilation + memoire.
# Usage:
#   ./scripts/verify_local.sh           # tests ; depot non propre = avertissement
#   ./scripts/verify_local.sh --strict  # release/CI ; echou si le depot n'est pas propre
# Necessite la TV TCL connectee en ADB (192.168.2.16:5555) pour le gate memoire.
set -euo pipefail
export TMP="${TMPDIR:-/tmp}" TEMP="${TMPDIR:-/tmp}"
cd "$(dirname "$0")/.."
STRICT=0
if [[ "${1:-}" == "--strict" || "${1:-}" == "--release" ]]; then STRICT=1; fi
echo "=== 1/3 cargo check ARM ==="
cargo check --target armv7-linux-androideabi --lib
echo "=== 2/3 gate memoire ==="
bash scripts/check_memory_gate.sh
echo "=== 3/3 depot propre ==="
if [[ -n "$(git status --porcelain)" ]]; then
  if [[ "$STRICT" -eq 1 ]]; then
    echo "ECHEC (strict): depot non propre"; git status --short; exit 1
  else
    echo "AVERTISSEMENT: depot non propre (tests OK ; --strict exige un depot propre en release)"
    git status --short
  fi
else
  echo "DEPOT PROPRE ✅"
fi
if [[ "$STRICT" -eq 1 ]]; then echo "VERIFICATION STRICTE OK ✅"; else echo "VERIFICATION OK ✅"; fi
