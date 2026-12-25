#!/usr/bin/env bash
# Build vendor/lib/libbsg.a: the tree-sitter runtime, the shim and themble's 13 C grammars.
# Pinned tarballs are fetched once with curl and verified by SHA-256 (no Cargo/Rust required).
set -euo pipefail
cd "$(dirname "$0")/.."

mkdir -p vendor/crates vendor/lib
work=$(mktemp -d vendor/lib/build.XXXXXX)
trap 'rm -rf "$work"' EXIT

sha256_file() {
  if command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    sha256sum "$1" | awk '{print $1}'
  fi
}

fetch_crate() {
  local name=$1 ver=$2 want=$3
  local dir="vendor/crates/$name-$ver"
  if [ -d "$dir" ]; then return 0; fi
  local tgz="$work/$name-$ver.crate"
  curl -fsSL "https://static.crates.io/crates/$name/$name-$ver.crate" -o "$tgz"
  local got
  got=$(sha256_file "$tgz")
  if [ "$got" != "$want" ]; then
    echo "SHA-256 mismatch for $name-$ver: expected $want, got $got" >&2
    exit 1
  fi
  tar -xzf "$tgz" -C "$work"
  mv "$work/$name-$ver" "$dir"
}

while read -r name ver sha; do
  [ -n "$name" ] || continue
  fetch_crate "$name" "$ver" "$sha"
done <<'EOF'
tree-sitter            0.25.10 78f873475d258561b06f1c595d93308a7ed124d9977cb26b148c2084a4a3cc87
tree-sitter-c          0.23.4  afd2b1bf1585dc2ef6d69e87d01db8adb059006649dd5f96f31aa789ee6e9c71
tree-sitter-cpp        0.23.4  df2196ea9d47b4ab4a31b9297eaa5a5d19a0b121dceb9f118f6790ad0ab94743
tree-sitter-go         0.23.4  b13d476345220dbe600147dd444165c5791bf85ef53e28acbedd46112ee18431
tree-sitter-java       0.23.5  0aa6cbcdc8c679b214e616fd3300da67da0e492e066df01bcf5a5921a71e90d6
tree-sitter-javascript 0.23.1  bf40bf599e0416c16c125c3cec10ee5ddc7d1bb8b0c60fa5c4de249ad34dc1b1
tree-sitter-kotlin-ng  1.1.0   e800ebbda938acfbf224f4d2c34947a31994b1295ee6e819b65226c7b51b4450
tree-sitter-php        0.23.11 f066e94e9272cfe4f1dcb07a1c50c66097eca648f2d7233d299c8ae9ed8c130c
tree-sitter-python     0.23.6  3d065aaa27f3aaceaf60c1f0e0ac09e1cb9eb8ed28e7bcdaa52129cffc7f4b04
tree-sitter-ruby       0.23.1  be0484ea4ef6bb9c575b4fdabde7e31340a8d2dbc7d52b321ac83da703249f95
tree-sitter-rust       0.24.2  439e577dbe07423ec2582ac62c7531120dbfccfa6e5f92406f93dd271a120e45
tree-sitter-swift      0.7.2   f3b98fb6bc8e6a6a10023f401aa6a1858115e849dfaf7de57dd8b8ea0f257bd9
tree-sitter-typescript 0.23.2  6c5f76ed8d947a75cc446d5fccd8b602ebf0cde64ccf2ffa434d873d7a575eff
EOF

crate_dir() { echo vendor/crates/"$1"-[0-9]*; }

flags="-O3 -DNDEBUG -w -fPIC"
[ "$(uname)" = Darwin ] && flags="$flags -mmacosx-version-min=15.0"
core=$(crate_dir tree-sitter)
cc $flags -I"$core/include" -I"$core/src" -c csrc/shim.c -o "$work/shim.o"
pids=()
for l in rust python javascript typescript/typescript typescript/tsx go java c cpp kotlin-ng ruby php/php swift; do
  dir=$(crate_dir "tree-sitter-${l%%/*}")
  [ "$l" = "${l#*/}" ] || dir="$dir/${l#*/}"
  for f in parser scanner; do
    [ -f "$dir/src/$f.c" ] || continue
    cc $flags -I"$dir/src" -c "$dir/src/$f.c" -o "$work/${l//\//-}-$f.o" &
    pids+=("$!")
  done
done
failed=0
for j in "${pids[@]}"; do wait "$j" || failed=1; done
if ((failed)); then exit 1; fi
ar rcs "$work/libbsg.a" "$work"/*.o
mv "$work/libbsg.a" vendor/lib/
