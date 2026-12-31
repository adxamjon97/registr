#!/usr/bin/env bash
# Refreshes third_party/andoza: macros the tests are written with (`bsl_text!`: a module of BSL as it looks in 1C).
#   third_party/andoza.sh <tag, as andoza/0.4.0> <repository of Andoza>
# Only the sources of the two crates are taken; they need nothing else. After it: cargo test, and commit Cargo.lock too.
set -euo pipefail
tag=$1 from=$2
cd "$(dirname "$0")"
commit=$(git -C "$from" rev-parse --verify --quiet "refs/tags/$tag^{commit}") || { echo "no tag $tag in $from" >&2; exit 1; }
new=$(mktemp -d ./andoza.XXXXXX)
trap 'rm -rf "$new"' EXIT
git -C "$from" archive "$commit" Cargo.toml LICENSE-MIT LICENSE-APACHE crates/andoza/{Cargo.toml,src} crates/andoza-macros/{Cargo.toml,src} | tar -x -C "$new"
# of the workspace only these two are here
python3 - "$new/Cargo.toml" <<'PY'
import re, sys
path = sys.argv[1]
text = open(path, encoding="utf-8").read()
text, n = re.subn(r"(?ms)^members\s*=\s*\[.*?\]", 'members = ["crates/andoza", "crates/andoza-macros"]', text)
assert n == 1, "members of the workspace not found"
open(path, "w", encoding="utf-8").write(text)
PY
printf '%s\n%s\n' "$tag" "$commit" > "$new/VERSION"
rm -rf andoza && mv "$new" andoza && chmod 755 andoza
trap - EXIT
