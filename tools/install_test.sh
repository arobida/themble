#!/bin/sh
# Offline tests for install.sh. Run: sh tools/install_test.sh

set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
installer=$root/install.sh
tmp=$(mktemp -d "${TMPDIR:-/tmp}/themble-install-test.XXXXXX") || exit 2
cleanup() {
    rc=$?
    trap - EXIT HUP INT TERM
    rm -rf "$tmp" 2>/dev/null || :
    return "$rc"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

fail() {
    printf 'FAIL: %s\n' "$*" >&2
    exit 1
}

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    else
        shasum -a 256 "$1" | awk '{print $1}'
    fi
}

make_archive() {
    version=$1
    platform=$2
    marker=$3
    dir=$4
    mkdir -p "$dir/stage"
    cat > "$dir/stage/themble" <<EOF
#!/bin/sh
if [ "\${1:-}" = "--version" ]; then
    printf 'themble %s (Blood)\\n' '$version'
else
    printf '%s\\n' '$marker'
fi
EOF
    printf 'test archive\n' > "$dir/stage/README.md"
    chmod 755 "$dir/stage/themble"
    archive=$dir/themble-$version-$platform.tar.gz
    tar -czf "$archive" -C "$dir/stage" themble README.md
    digest=$(sha256 "$archive")
    printf '%s  %s\n' "$digest" "themble-$version-$platform.tar.gz" > "$dir/SHA256SUMS.txt"
    printf '%s\n' "$archive"
}

platform=macos-arm64
case $(uname -s):$(uname -m) in
    Linux:x86_64|Linux:amd64) platform=linux-x86_64 ;;
    Linux:aarch64|Linux:arm64) platform=linux-arm64 ;;
esac

archive17=$(make_archive 0.17.0 "$platform" first "$tmp/v17")
archive18=$(make_archive 0.18.0 "$platform" second "$tmp/v18")

# Fresh install.
out=$(sh "$installer" --version 0.17.0 --archive "$archive17" \
    --checksums "$tmp/v17/SHA256SUMS.txt" --bin-dir "$tmp/bin")
[ -x "$tmp/bin/themble" ] || fail "fresh install did not create themble"
[ "$("$tmp/bin/themble")" = first ] || fail "fresh install has the wrong binary"
printf '%s\n' "$out" | grep -q 'Installed themble 0.17.0' ||
    fail "fresh install message: $out"

# An unrelated file named themble is not replaced without --force.
mkdir -p "$tmp/unknown"
printf 'not themble\n' > "$tmp/unknown/themble"
chmod 755 "$tmp/unknown/themble"
if sh "$installer" --version 0.18.0 --archive "$archive18" \
    --checksums "$tmp/v18/SHA256SUMS.txt" --bin-dir "$tmp/unknown" \
    >/dev/null 2>&1; then
    fail "an unrelated target should not be replaced without --force"
else
    [ $? -eq 2 ] || fail "unrelated target exit code should be 2"
fi
[ "$(cat "$tmp/unknown/themble")" = "not themble" ] ||
    fail "unrelated target was changed"
sh "$installer" --version 0.18.0 --archive "$archive18" \
    --checksums "$tmp/v18/SHA256SUMS.txt" --bin-dir "$tmp/unknown" --force \
    >/dev/null
[ "$("$tmp/unknown/themble")" = second ] || fail "--force did not replace the target"

# Upgrade in place.
out=$(sh "$installer" --version 0.18.0 --archive "$archive18" \
    --checksums "$tmp/v18/SHA256SUMS.txt" --bin-dir "$tmp/bin")
[ "$("$tmp/bin/themble")" = second ] || fail "upgrade did not replace themble"
printf '%s\n' "$out" | grep -q 'Upgraded themble 0.17.0 -> 0.18.0' ||
    fail "upgrade message: $out"

# Current version is a no-op; --force reinstalls it.
out=$(sh "$installer" --version 0.18.0 --archive "$archive18" \
    --checksums "$tmp/v18/SHA256SUMS.txt" --bin-dir "$tmp/bin")
printf '%s\n' "$out" | grep -q 'already installed' || fail "current version message: $out"
out=$(sh "$installer" --version 0.18.0 --archive "$archive18" \
    --checksums "$tmp/v18/SHA256SUMS.txt" --bin-dir "$tmp/bin" --force)
printf '%s\n' "$out" | grep -q 'Installed themble 0.18.0' || fail "force message: $out"

# --check follows the same exit-code contract as a package updater.
sh "$installer" --check --version 0.18.0 --bin-dir "$tmp/bin" >/dev/null ||
    fail "--check should report an up-to-date install"
if sh "$installer" --check --version 0.19.0 --bin-dir "$tmp/bin" >/dev/null; then
    fail "--check should report an available upgrade"
else
    [ $? -eq 1 ] || fail "--check upgrade exit code should be 1"
fi
if sh "$installer" --check --version 0.19.0 --bin-dir "$tmp/empty" >/dev/null; then
    fail "--check should report a missing install"
else
    [ $? -eq 1 ] || fail "--check missing-install exit code should be 1"
fi

# A bad checksum must leave the installed binary untouched.
cp "$tmp/v18/SHA256SUMS.txt" "$tmp/v18/BADSUMS.txt"
printf '%064d  %s\n' 0 "themble-0.18.0-$platform.tar.gz" > "$tmp/v18/BADSUMS.txt"
if sh "$installer" --version 0.18.0 --archive "$archive18" \
    --checksums "$tmp/v18/BADSUMS.txt" --bin-dir "$tmp/bin" --force \
    >/dev/null 2>&1; then
    fail "checksum mismatch should fail"
else
    [ $? -eq 2 ] || fail "checksum mismatch exit code should be 2"
fi
[ "$("$tmp/bin/themble")" = second ] || fail "checksum failure changed the binary"

# Without --bin-dir, an existing themble on PATH is the upgrade target.
mkdir -p "$tmp/path bin"
sh "$installer" --version 0.17.0 --archive "$archive17" \
    --checksums "$tmp/v17/SHA256SUMS.txt" --bin-dir "$tmp/path bin" >/dev/null
out=$(PATH="$tmp/path bin:/usr/bin:/bin" sh "$installer" --version 0.18.0 \
    --archive "$archive18" --checksums "$tmp/v18/SHA256SUMS.txt")
[ "$("$tmp/path bin/themble")" = second ] || fail "PATH upgrade did not replace themble"
printf '%s\n' "$out" | grep -q 'Upgraded themble 0.17.0 -> 0.18.0' ||
    fail "PATH upgrade target message: $out"

# Symlinked targets are rejected rather than replaced or followed.
mkdir -p "$tmp/link bin"
ln -s "$tmp/bin/themble" "$tmp/link bin/themble"
if PATH="$tmp/link bin:/usr/bin:/bin" sh "$installer" --version 0.18.0 \
    --archive "$archive18" --checksums "$tmp/v18/SHA256SUMS.txt" \
    >/dev/null 2>&1; then
    fail "a symlink on PATH should be rejected"
else
    [ $? -eq 2 ] || fail "symlink rejection exit code should be 2"
fi
[ -L "$tmp/link bin/themble" ] || fail "symlink was replaced"

# Archive paths cannot escape the extraction directory.
mkdir -p "$tmp/evil/stage"
cp "$tmp/v18/stage/themble" "$tmp/evil/stage/themble"
printf 'escape\n' > "$tmp/evil/escape"
tar -czf "$tmp/evil/evil.tar.gz" -C "$tmp/evil/stage" themble \
    -C "$tmp/evil" ./escape
cp "$tmp/evil/evil.tar.gz" "$tmp/evil/themble-0.18.0-$platform.tar.gz"
digest=$(sha256 "$tmp/evil/themble-0.18.0-$platform.tar.gz")
printf '%s  %s\n' "$digest" "themble-0.18.0-$platform.tar.gz" > "$tmp/evil/SHA256SUMS.txt"
# The extra member is safe because it is relative; add a parent member too.
tar -czPf "$tmp/evil/unsafe.tar.gz" -C "$tmp/evil/stage" themble \
    -C "$tmp/evil/stage" ../escape
cp "$tmp/evil/unsafe.tar.gz" "$tmp/evil/themble-0.18.0-$platform.tar.gz"
digest=$(sha256 "$tmp/evil/themble-0.18.0-$platform.tar.gz")
printf '%s  %s\n' "$digest" "themble-0.18.0-$platform.tar.gz" > "$tmp/evil/SHA256SUMS.txt"
if sh "$installer" --version 0.18.0 --archive "$tmp/evil/unsafe.tar.gz" \
    --checksums "$tmp/evil/SHA256SUMS.txt" --bin-dir "$tmp/bin" --force \
    >/dev/null 2>&1; then
    fail "archive with a parent path should be rejected"
else
    [ $? -eq 2 ] || fail "unsafe archive exit code should be 2"
fi

printf 'install.sh: all tests passed\n'