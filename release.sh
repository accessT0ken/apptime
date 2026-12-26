#!/usr/bin/env bash
# usage: ./release.sh 1.0.1 "what changed"
set -e
cd "$(dirname "$0")"
v="$1"
repo=accessT0ken/apptime
key="$(cygpath -m "$HOME")/.apptime/signing.key"
[[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "usage: ./release.sh 1.0.1 \"what changed\""; exit 1; }
[ -f "$key" ] || { echo "missing $key"; exit 1; }
if gh release view "v$v" -R $repo >/dev/null 2>&1; then echo "$v is already out"; exit 1; fi

sed -i "0,/^version = .*/s//version = \"$v\"/" Cargo.toml
./build.sh test
./build.sh sign
./build.sh
source env.sh
"$CARGO_TARGET_DIR/release/sign.exe" sign "$key" "$v" dist/AppTime.exe > dist/latest.txt

git add -A
git diff --cached --quiet || git commit -qm "$v"
git push -q origin main
gh release create "v$v" dist/AppTime.exe dist/latest.txt -R $repo --title "$v" --notes "${2:-}"
