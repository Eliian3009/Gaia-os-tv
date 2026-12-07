#!/usr/bin/env bash
# Smoke test API GAIA-TV — vérifie les contrats des endpoints corrégés.
# Usage: ./scripts/smoke_api.sh [BASE_URL]
# Retourne 0 si tout est OK, 1 sinon. Utilisable en CI (sur un hôte qui atteint la TV).
set -u
BASE="${1:-http://192.168.2.16:8080}"
fail=0

check() {
  local name="$1" want="$2" url="$3" body code
  body=$(curl -s -m 8 -w '\n%{http_code}' "$BASE$url")
  code="${body##*$'\n'}"
  body="${body%$'\n'*}"
  if { [[ "$code" == "200" || "$code" == "404" ]]; } && grep -q -- "$want" <<<"$body"; then
    printf 'OK   %-28s (%s)\n' "$name" "$code"
  else
    printf 'FAIL %-28s (%s, got: %.80s)\n' "$name" "$code" "$body"
    fail=1
  fi
}

check "states JSON"            '"ok"'              "/api/states"
check "convars JSON"           '"gaia_theme"'      "/api/convars"
check "recent JSON"            '"items"'           "/api/recent"
check "launch absent -> 404"   '"not_found"'       "/api/launch_path?path=/sdcard/nope.WAD"
check "cast loopback refused"  '"ok":false'        "/api/cast?url=http://127.0.0.1:80/"
check "cast public allowed"    '"ok":true'         "/api/cast?url=https://example.com/"
check "voice honest ack"       'reponse a venir' "/api/voice"
check "kbd not verified"       '"verified":false'  "/api/kbd?text=TEST123"

exit "$fail"