#!/usr/bin/env bash
# Used by .github/workflows/release.yml after the macOS build. Notarises the disk image in
# $BUNDLE/dmg, attaches Apple's ticket, checks the app inside it the way macOS does on another Mac,
# and replaces the disk image on the draft release v$VERSION (not for a test build).
set -euo pipefail

: "${BUNDLE:?}" "${APPLE_API_KEY:?}" "${APPLE_API_ISSUER:?}" "${APPLE_API_KEY_PATH:?}"
notary=(--key "$APPLE_API_KEY_PATH" --key-id "$APPLE_API_KEY" --issuer "$APPLE_API_ISSUER")

shopt -s nullglob
images=("$BUNDLE"/dmg/*.dmg)
[ "${#images[@]}" -eq 1 ] || { echo "::error::Expected one disk image in $BUNDLE/dmg, found ${#images[@]}"; exit 1; }
dmg="${images[0]}"

result="$(xcrun notarytool submit "$dmg" "${notary[@]}" --wait --timeout 30m --output-format json)" || true
echo "$result"
id="$(jq -r '.id // empty' <<<"$result")"
if [ "$(jq -r '.status // empty' <<<"$result")" != "Accepted" ]; then
  [ -z "$id" ] || xcrun notarytool log "$id" "${notary[@]}" || true
  echo "::error::Apple did not notarise $(basename "$dmg")"
  exit 1
fi
# The ticket can take a moment to reach Apple's servers.
for attempt in 1 2 3 4 5; do
  xcrun stapler staple "$dmg" && break
  [ "$attempt" -lt 5 ] || { echo "::error::Could not attach Apple's ticket to $(basename "$dmg")"; exit 1; }
  sleep 15
done

xcrun stapler validate "$dmg"
spctl --assess --type open --context context:primary-signature --verbose=2 "$dmg"
mount="$(mktemp -d)"
hdiutil attach "$dmg" -nobrowse -readonly -mountpoint "$mount" > /dev/null
trap 'hdiutil detach "$mount" -force > /dev/null || true' EXIT
codesign --verify --deep --strict --verbose=2 "$mount/Muesli.app"
xcrun stapler validate "$mount/Muesli.app"
spctl --assess --type execute --verbose=2 "$mount/Muesli.app"

if [ "${TEST_BUILD:-}" != "true" ]; then
  gh release upload "v${VERSION:?}" "$dmg" --clobber --repo "$GITHUB_REPOSITORY"
fi
