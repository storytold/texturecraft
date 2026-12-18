#!/usr/bin/env bash
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=verified-assets.sh
. "$HERE/verified-assets.sh"

TEMP_ROOT="$(mktemp -d)"
trap 'rm -rf "$TEMP_ROOT"' EXIT
FIXTURE="$TEMP_ROOT/release-asset"
DESTINATION="$TEMP_ROOT/cache/tool.AppImage"
printf 'pinned fixture bytes\n' >"$FIXTURE"
EXPECTED="$(asset_sha256 "$FIXTURE")"

# Hash stdin so checksum utilities never escape unusual file names into the digest field.
ODD_FIXTURE="$TEMP_ROOT/"$'line\\break\nname'
printf 'pinned fixture bytes\n' >"$ODD_FIXTURE"
[[ "$(asset_sha256 "$ODD_FIXTURE")" = "$EXPECTED" ]]
verify_asset "$ODD_FIXTURE" "$EXPECTED"

# Use a local fixture in place of curl so this test never contacts the network.
curl() {
  cp "$FIXTURE" "$5"
}

download_verified_asset 'https://assets.invalid/tool' "$DESTINATION" "$EXPECTED" true
verify_asset "$DESTINATION" "$EXPECTED" true

# A mismatched response must fail without installing bytes at the destination.
BAD_DESTINATION="$TEMP_ROOT/cache/bad.AppImage"
if download_verified_asset 'https://assets.invalid/bad' "$BAD_DESTINATION" "${EXPECTED%?}0" true; then
  echo 'error: mismatched release asset unexpectedly passed verification' >&2
  exit 1
fi
[[ ! -e "$BAD_DESTINATION" ]]

# An altered cached asset is rejected by the pre-execution verifier.
printf 'tampered bytes\n' >"$DESTINATION"
if verify_asset "$DESTINATION" "$EXPECTED" true; then
  echo 'error: altered cached asset unexpectedly passed verification' >&2
  exit 1
fi

echo 'verified asset checks passed'
