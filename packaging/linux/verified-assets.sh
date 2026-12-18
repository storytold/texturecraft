#!/usr/bin/env bash
# Integrity helpers for fixed Linux packaging assets.

asset_sha256() {
  local path="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum -- "$path" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 -- "$path" | awk '{print $1}'
  else
    echo "error: sha256sum or shasum is required to verify $path" >&2
    return 1
  fi
}

verify_asset() {
  local path="$1" expected="$2" executable="${3:-false}" actual
  if [[ ! -f "$path" ]]; then
    echo "error: required verified asset is missing: $path" >&2
    return 1
  fi
  actual="$(asset_sha256 "$path")" || return 1
  if [[ "$actual" != "$expected" ]]; then
    echo "error: SHA-256 mismatch for $path" >&2
    return 1
  fi
  if [[ "$executable" = true && ! -x "$path" ]]; then
    echo "error: verified executable asset is not executable: $path" >&2
    return 1
  fi
}

download_verified_asset() {
  local url="$1" destination="$2" expected="$3" executable="${4:-false}" actual temporary
  if [[ -f "$destination" ]] && [[ "$(asset_sha256 "$destination")" = "$expected" ]]; then
    if [[ "$executable" != true || -x "$destination" ]]; then
      return 0
    fi
    chmod 755 "$destination" || return 1
    return 0
  fi

  mkdir -p "$(dirname "$destination")" || return 1
  temporary="$(mktemp "${destination}.XXXXXX")" || return 1
  if ! curl --proto '=https' -fsSL -o "$temporary" "$url"; then
    rm -f "$temporary"
    return 1
  fi
  actual="$(asset_sha256 "$temporary")" || { rm -f "$temporary"; return 1; }
  if [[ "$actual" != "$expected" ]]; then
    echo "error: SHA-256 mismatch for $url" >&2
    rm -f "$temporary"
    return 1
  fi
  if [[ "$executable" = true ]]; then
    chmod 755 "$temporary" || { rm -f "$temporary"; return 1; }
  else
    chmod 644 "$temporary" || { rm -f "$temporary"; return 1; }
  fi
  mv -f "$temporary" "$destination" || { rm -f "$temporary"; return 1; }
}
