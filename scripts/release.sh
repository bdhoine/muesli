#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'EOF'
Muesli's release process, from your Mac.

  scripts/release.sh setup [--certificate FILE.p12] [--identity NAME]
                           [--notary-key AuthKey_ID.p8 --notary-issuer ISSUER_ID]
      Once: creates the updater key (~/.tauri/muesli.key) if it is missing, stores it and its
      password as repository secrets, and writes its public key into
      apps/desktop/tauri.release.conf.json (commit and push that). It also stores the macOS
      signing certificate (exported from Keychain Access as .p12; --certificate, or ~/muesli.p12
      when that exists) and its identity, so CI signs the Mac app with it, and then offers to
      delete the .p12. Use a "Developer ID Application" certificate.
      --notary-key is the App Store Connect API key (team key, Developer access) with which CI
      has Apple notarise the app; --notary-issuer is the Issuer ID above the list of keys.
      Run it again with either option to replace that part.

  scripts/release.sh run
      Checks that main is pushed and clean, the updater key is in place and the secrets exist,
      then starts the Release workflow for the version in Cargo.toml, follows it and prints
      the draft release. Publish the draft on GitHub after trying the installers.

  scripts/release.sh test-build
      Starts the Release workflow with test_build for the current branch, as pushed: installers
      as downloadable artifacts only, signed and notarised like a release.

  scripts/release.sh rebuild VERSION
      Builds the existing tag vVERSION again and attaches the installers, updater bundles and
      latest.json to its release (draft or published), for a release whose files are missing.
      No tag, no version bump.
EOF
}

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
config="apps/desktop/tauri.release.conf.json"
key="$HOME/.tauri/muesli.key"

step() { printf '\n==> %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }

need_gh() {
  command -v gh >/dev/null || fail "the GitHub CLI (gh) is not installed"
  gh auth status >/dev/null 2>&1 || fail "gh is not logged in: run 'gh auth login'"
}

secret_names() { gh secret list --json name --jq '.[].name'; }

setup() {
  local certificate="" identity="" notary_key="" notary_issuer=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --certificate) certificate="$2"; shift 2 ;;
      --identity) identity="$2"; shift 2 ;;
      --notary-key) notary_key="$2"; shift 2 ;;
      --notary-issuer) notary_issuer="$2"; shift 2 ;;
      *) usage; exit 1 ;;
    esac
  done
  if [ -z "$certificate" ] && [ -f "$HOME/muesli.p12" ]; then certificate="$HOME/muesli.p12"; fi
  if [ -n "$notary_key$notary_issuer" ]; then
    [ -n "$notary_key" ] && [ -n "$notary_issuer" ] || fail "--notary-key and --notary-issuer go together"
    [ -f "$notary_key" ] || fail "$notary_key does not exist"
  fi
  need_gh
  for dir in /opt/homebrew/opt/rustup/bin "$HOME/.cargo/bin"; do [ -d "$dir" ] && PATH="$dir:$PATH"; done

  local names; names="$(secret_names)"
  if grep -qx TAURI_SIGNING_PRIVATE_KEY <<<"$names" && grep -qx TAURI_SIGNING_PRIVATE_KEY_PASSWORD <<<"$names" \
    && ! grep -q 'TODO(barry)' "$config"; then
    step "Updater key"
    echo "Already stored and its public key is in $config: skipped."
  else
    step "Updater key"
    if [ -f "$key" ]; then
      echo "Using the existing $key"
    else
      command -v cargo >/dev/null && cargo tauri --version >/dev/null 2>&1 || fail "the Tauri CLI is needed: cargo install tauri-cli --version '^2' --locked"
      mkdir -p "$(dirname "$key")"
      echo "Choose a password for the updater key and keep both in your password manager:"
      cargo tauri signer generate -w "$key"
    fi

    step "Secrets for the updater key"
    gh secret set TAURI_SIGNING_PRIVATE_KEY < "$key"
    echo "Type the updater key's password:"
    gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD

    step "Public key in $config"
    KEY_PUB="$(tr -d '\n' < "$key.pub")" CONFIG="$config" python3 - <<'PY'
import json, os, re
path, pub = os.environ["CONFIG"], os.environ["KEY_PUB"]
text = open(path).read()
text = re.sub(r'("pubkey"\s*:\s*)"[^"]*"', lambda m: m.group(1) + json.dumps(pub), text, count=1)
open(path, "w").write(text)
PY
    if git diff --quiet -- "$config"; then
      echo "Already set."
    else
      echo "Updated. Commit and push it: git commit -m 'Updater public key' $config && git push"
    fi
  fi

  if [ -n "$certificate" ]; then
    step "macOS signing certificate"
    [ -f "$certificate" ] || fail "$certificate does not exist"
    command -v openssl >/dev/null || fail "openssl is needed to check the certificate"
    local password contents=""
    read -r -s -p "Password of $certificate: " password; echo
    for flags in "" "-legacy"; do
      # shellcheck disable=SC2086
      contents="$(P12_PASSWORD="$password" openssl pkcs12 -in "$certificate" -nodes -passin env:P12_PASSWORD $flags 2>/dev/null)" && break
      contents=""
    done
    [ -n "$contents" ] || fail "cannot open $certificate: wrong password, or not a .p12"
    grep -q "PRIVATE KEY" <<<"$contents" || fail "$certificate has no private key. Export the certificate together with its key: Keychain Access, login keychain, My Certificates, select the certificate (the row with the arrow), Export, .p12"
    grep -q "BEGIN CERTIFICATE" <<<"$contents" || fail "$certificate has no certificate"
    if [ -z "$identity" ]; then
      identity="$(openssl x509 -noout -subject -nameopt multiline <<<"$contents" | sed -nE 's/^ *commonName *= *(.*)$/\1/p' | head -n 1)"
    fi
    [ -n "$identity" ] || fail "no certificate name found; pass --identity 'Developer ID Application: …'"
    contents=""
    base64 -i "$certificate" | tr -d '\n' | gh secret set APPLE_CERTIFICATE
    printf '%s' "$password" | gh secret set APPLE_CERTIFICATE_PASSWORD
    password=""
    printf '%s' "$identity" | gh secret set APPLE_SIGNING_IDENTITY
    echo "CI signs the Mac app as: $identity"
    case "$identity" in
      "Developer ID Application"*) ;;
      *) echo "warning: only a 'Developer ID Application' certificate can be notarised; with this one macOS keeps blocking the first open" ;;
    esac
    read -r -p "Delete $certificate now that it is stored? [Y/n] " answer
    if [ "$answer" != "n" ] && [ "$answer" != "N" ]; then
      rm -P "$certificate" 2>/dev/null || rm "$certificate"
      echo "Deleted."
    else
      echo "Kept $certificate; delete it yourself once you no longer need it."
    fi
  else
    echo "No certificate given (--certificate, or ~/muesli.p12): the certificate secrets stay as they are."
  fi

  if [ -n "$notary_key" ]; then
    step "Apple notarisation key"
    local key_id; key_id="$(basename "$notary_key" .p8)"; key_id="${key_id#AuthKey_}"
    [[ "$key_id" =~ ^[A-Z0-9]{10}$ ]] || fail "keep the file name Apple gave the key, AuthKey_<key id>.p8"
    xcrun notarytool history --key "$notary_key" --key-id "$key_id" --issuer "$notary_issuer" >/dev/null \
      || fail "Apple does not accept this key: check the issuer id and that the key has Developer access"
    gh secret set APPLE_API_KEY_P8 < "$notary_key"
    printf '%s' "$key_id" | gh secret set APPLE_API_KEY
    printf '%s' "$notary_issuer" | gh secret set APPLE_API_ISSUER
    echo "CI has Apple notarise the app with key $key_id. Apple lets you download the key once: keep $notary_key in your password manager, then delete the file."
  fi
}

check_ready() {
  need_gh
  step "Checks"
  [ "$(git rev-parse --abbrev-ref HEAD)" = "main" ] || fail "switch to main first"
  git fetch -q origin main --tags
  [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || fail "main differs from origin/main: push or pull first"
  git diff --quiet && git diff --cached --quiet || fail "uncommitted changes"
  version="$(python3 scripts/release.py version)"
  resume=0
  if git rev-parse -q --verify "refs/tags/v$version" >/dev/null; then
    if [ "$(gh release view "v$version" --json isDraft --jq .isDraft 2>/dev/null)" = "true" ]; then
      resume=1
      echo "v$version is tagged and its draft release exists: the builds run again for it"
    else
      fail "v$version is already released; main should be on the next version"
    fi
  fi
  local released_config; released_config="$(git show "origin/main:$config")"
  if grep -q 'TODO(barry)' <<<"$released_config"; then fail "the updater public key is not set on main: run 'scripts/release.sh setup', commit and push"; fi
  local names; names="$(secret_names)"
  for name in TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD; do
    grep -qx "$name" <<<"$names" || fail "secret $name is missing: run 'scripts/release.sh setup'"
  done
  grep -qx APPLE_CERTIFICATE <<<"$names" || echo "warning: no APPLE_CERTIFICATE secret, the Mac app will be signed ad hoc"
  grep -qx APPLE_API_KEY_P8 <<<"$names" || echo "warning: no APPLE_API_KEY_P8 secret, the Mac app will not be notarised (scripts/release.sh setup --notary-key …)"
  local tests
  tests="$(gh run list --workflow Tests --branch main --commit "$(git rev-parse HEAD)" --limit 1 --json conclusion --jq '.[0].conclusion // "none"')"
  [ "$tests" = "success" ] || echo "warning: Tests on this commit: $tests"
  python3 scripts/release.py notes > /dev/null
  echo "Ready to release $version"
}

start_and_watch() {
  local ref="$1"; shift
  local started; started="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  gh workflow run Release --ref "$ref" "$@"
  local id=""
  for _ in $(seq 1 30); do
    id="$(gh run list --workflow Release --branch "$ref" --event workflow_dispatch --limit 5 \
      --json databaseId,createdAt --jq "map(select(.createdAt >= \"$started\")) | .[0].databaseId // empty")"
    [ -n "$id" ] && break
    sleep 2
  done
  [ -n "$id" ] || fail "the run did not show up; look in the Actions tab"
  gh run watch "$id" --exit-status
}

run() {
  check_ready
  local question="Release Muesli $version (tag v$version, draft release, main moves to the next version)?"
  [ "$resume" = 1 ] && question="Build Muesli $version again for the existing draft v$version, then move main to the next version?"
  read -r -p "$question [y/N] " answer
  [ "$answer" = "y" ] || [ "$answer" = "Y" ] || { echo "Nothing done."; exit 0; }
  step "Release workflow"
  start_and_watch main
  step "Draft release"
  gh release view "v$version" --json url,assets --jq '.url, (.assets[].name | "  " + .)'
  echo "Try the installers, then publish the draft as Latest on GitHub."
  git pull -q --ff-only origin main
}

test_build() {
  need_gh
  local branch; branch="$(git rev-parse --abbrev-ref HEAD)"
  [ "$branch" != "HEAD" ] || fail "switch to a branch first"
  step "Test build of $branch"
  start_and_watch "$branch" -f test_build=true
  echo "Download the installers from the run's artifacts (gh run download)."
}

rebuild() {
  need_gh
  local version="${1:-}"
  [ -n "$version" ] || { usage; exit 1; }
  git fetch -q origin --tags
  git rev-parse -q --verify "refs/tags/v$version" >/dev/null || fail "there is no tag v$version"
  gh release view "v$version" >/dev/null 2>&1 || fail "there is no release v$version"
  read -r -p "Build v$version again and attach its files to the release v$version? [y/N] " answer
  [ "$answer" = "y" ] || [ "$answer" = "Y" ] || { echo "Nothing done."; exit 0; }
  step "Rebuild v$version"
  start_and_watch main -f rebuild="$version"
  gh release view "v$version" --json url,assets --jq '.url, (.assets[].name | "  " + .)'
}

case "${1:-}" in
  setup) shift; setup "$@" ;;
  run) run ;;
  test-build) test_build ;;
  rebuild) shift; rebuild "$@" ;;
  -h|--help|"") usage ;;
  *) usage; exit 1 ;;
esac
