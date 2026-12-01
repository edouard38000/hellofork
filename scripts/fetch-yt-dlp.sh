#!/bin/sh
# Downloads the pinned yt-dlp release for this machine (or the target triple given as $1) into
# src-tauri/binaries/yt-dlp-<target-triple>[.exe], Tauri's `externalBin` name, and checks its SHA-256.
# Run it once before `pnpm tauri dev` or `pnpm tauri build`; the binary is gitignored, never committed.
#
# To move to a newer yt-dlp: change VERSION and the four sums below (from the release's SHA2-256SUMS file).
set -eu

VERSION="2026.11.23"
BASE="https://github.com/yt-dlp/yt-dlp/releases/download/$VERSION"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
if [ -n "${1:-}" ]; then
  TRIPLE="$1"
elif command -v rustc >/dev/null 2>&1; then
  TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"
else
  echo "fetch-yt-dlp: rustc is not on PATH, so this machine's target triple is unknown." >&2
  echo "Install Rust (https://rustup.rs) or pass the triple, e.g. scripts/fetch-yt-dlp.sh aarch64-apple-darwin" >&2
  exit 1
fi
if [ -z "$TRIPLE" ]; then
  echo "fetch-yt-dlp: rustc -vV printed no host triple; pass one, e.g. scripts/fetch-yt-dlp.sh aarch64-apple-darwin" >&2
  exit 1
fi

case "$TRIPLE" in
  *-apple-darwin)
    ASSET="yt-dlp_macos"
    SUM="57654854886d0398a798895aadf5173e2749fbb5e249b9f3728022ab376e11fb" ;;
  x86_64-pc-windows-*)
    ASSET="yt-dlp.exe"
    SUM="622ed48023cac1daa52a3bf3a6ac38f03514de214b5f0fa069389fd0f6d17e5c" ;;
  x86_64-unknown-linux-*)
    ASSET="yt-dlp_linux"
    SUM="249ddb058234276bc449b9cd9492aad9f133bda5923c61a9e39983ae114ef17d" ;;
  aarch64-unknown-linux-*)
    ASSET="yt-dlp_linux_aarch64"
    SUM="fb847a2e4a9ddc8cf5fcfb4bb7f42ba8969ecf72068def0278074f9d300bd13c" ;;
  *)
    echo "fetch-yt-dlp: no yt-dlp build for $TRIPLE" >&2
    exit 1 ;;
esac

EXT=""
case "$TRIPLE" in *-windows-*) EXT=".exe" ;; esac
DEST="$ROOT/src-tauri/binaries/yt-dlp-$TRIPLE$EXT"

sha256() {
  if command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1" | cut -d' ' -f1
  else sha256sum "$1" | cut -d' ' -f1; fi
}

if [ -f "$DEST" ] && [ "$(sha256 "$DEST")" = "$SUM" ]; then
  echo "yt-dlp $VERSION already in $DEST"
  exit 0
fi

TMP="$DEST.download"
trap 'rm -f "$TMP"' EXIT
echo "Downloading yt-dlp $VERSION ($ASSET)..."
curl --fail --location --silent --show-error --output "$TMP" "$BASE/$ASSET"
GOT="$(sha256 "$TMP")"
if [ "$GOT" != "$SUM" ]; then
  echo "fetch-yt-dlp: checksum mismatch for $ASSET: expected $SUM, got $GOT" >&2
  exit 1
fi
chmod 755 "$TMP"
mv "$TMP" "$DEST"
echo "yt-dlp $VERSION -> $DEST"
