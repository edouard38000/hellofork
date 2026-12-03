#!/usr/bin/env bash
# `pnpm tauri`, then notarize and staple the .dmg it built. The release workflow's macOS build uses this as
# tauri-action's `tauriScript`, so the dmg is stapled before tauri-action uploads it anywhere (the draft release,
# the dry run's workflow artifacts), and the publish job's stable-named copy is made from that stapled file.
#
# Tauri's bundler notarizes and staples the .app, but only signs the .dmg around it; Gatekeeper then rejects the
# downloaded dmg itself as "Unnotarized Developer ID". This closes that gap.
#
# Reads APPLE_CERTIFICATE, APPLE_ID, APPLE_PASSWORD (an app-specific password) and APPLE_TEAM_ID from the
# environment, the same variables Tauri uses to sign and notarize the .app. Without all of them (a dry run without
# the Apple secrets) the dmg is left as built.
# Never echo the command lines below: they carry the password.
set -euo pipefail

marker="$(mktemp)"
trap 'rm -f "$marker"' EXIT

pnpm tauri "$@"

# tauri-action only ever runs `build` through this script; anything else needs nothing more.
if [ "${1:-}" != build ] || [ "$(uname -s)" != Darwin ]; then
  exit 0
fi
# Without the certificate the dmg is unsigned, and Apple would reject it.
if [ -z "${APPLE_CERTIFICATE:-}" ] || [ -z "${APPLE_ID:-}" ] || [ -z "${APPLE_PASSWORD:-}" ] \
  || [ -z "${APPLE_TEAM_ID:-}" ]; then
  echo "dmg notarization skipped: APPLE_CERTIFICATE, APPLE_ID, APPLE_PASSWORD and APPLE_TEAM_ID are not all set"
  exit 0
fi

# Only the dmgs this build wrote: the cached target dir can hold older ones.
root="$(cd "$(dirname "$0")/.." && pwd)"
dmgs=()
while IFS= read -r -d '' dmg; do dmgs+=("$dmg"); done \
  < <(find "$root/target" -path '*/bundle/dmg/*.dmg' -newer "$marker" -print0)
if [ "${#dmgs[@]}" -eq 0 ]; then
  echo "::error::the build wrote no .dmg under target/*/release/bundle/dmg to notarize"
  exit 1
fi

for dmg in "${dmgs[@]}"; do
  name="$(basename "$dmg")"
  echo "Notarizing $name (waits for Apple's notary service)"
  result="$(xcrun notarytool submit "$dmg" --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" \
    --team-id "$APPLE_TEAM_ID" --wait --output-format json)" || true
  id="$(jq -r '.id // empty' <<<"$result" 2>/dev/null || true)"
  status="$(jq -r '.status // empty' <<<"$result" 2>/dev/null || true)"
  echo "$name notarization: ${status:-no status} (submission ${id:-none})"
  if [ "$status" != Accepted ]; then
    echo "::error::$name was not accepted by the notary service: ${status:-no status}"
    if [ -n "$id" ]; then
      xcrun notarytool log "$id" --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID" || true
    else
      echo "$result"
    fi
    exit 1
  fi

  xcrun stapler staple "$dmg"
  xcrun stapler validate "$dmg"

  assessment="$(spctl -a -vv -t open --context context:primary-signature "$dmg" 2>&1)" || {
    echo "$assessment"
    echo "::error::Gatekeeper rejects $name"
    exit 1
  }
  echo "$assessment"
  case "$assessment" in
    *": accepted"*"source=Notarized Developer ID"*) echo "$name: notarized, stapled, accepted by Gatekeeper" ;;
    *)
      echo "::error::Gatekeeper does not report $name as a notarized Developer ID dmg"
      exit 1
      ;;
  esac
done
