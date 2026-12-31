#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'USAGE'
Signs the programs and libraries that go inside Muesli.app but that Tauri does not sign itself.

  scripts/sign-mac.sh [FILE_OR_FOLDER ...]

Without arguments: LocalVQE's libraries (apps/desktop/resources/aec) and the `muesli` command
(apps/desktop/resources/cli). `tauri build` runs it that way right before it bundles
(beforeBundleCommand in tauri.release.conf.json). Apple refuses to notarise an app when one program
in it is not signed with a Developer ID, the hardened runtime and a timestamp.

Uses APPLE_SIGNING_IDENTITY. Does nothing without it, or on another system than macOS.
USAGE
}

case "${1:-}" in -h|--help) usage; exit 0 ;; esac

[ "$(uname)" = "Darwin" ] || exit 0
identity="${APPLE_SIGNING_IDENTITY:-}"
if [ -z "$identity" ] || [ "$identity" = "-" ]; then
  echo "sign-mac: no APPLE_SIGNING_IDENTITY, nothing signed"
  exit 0
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
if [ $# -eq 0 ]; then set -- "$root/apps/desktop/resources/aec" "$root/apps/desktop/resources/cli"; fi

# Apple's timestamp server is only needed for notarisation; other certificates sign offline.
timestamp="--timestamp=none"
case "$identity" in "Developer ID Application"*) timestamp="--timestamp" ;; esac

signed=0
for path in "$@"; do
  [ -e "$path" ] || { echo "sign-mac: $path does not exist" >&2; exit 1; }
  while IFS= read -r -d '' file; do
    case "$(file -b "$file")" in
      *Mach-O*)
        codesign --force --options runtime "$timestamp" --sign "$identity" "$file"
        codesign --verify --strict "$file"
        echo "sign-mac: signed ${file#"$root"/}"
        signed=$((signed + 1)) ;;
    esac
  done < <(find "$path" -type f -print0)
done
[ "$signed" -gt 0 ] || { echo "sign-mac: found nothing to sign in: $*" >&2; exit 1; }
