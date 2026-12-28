#!/bin/sh
# Install or upgrade themble from a verified GitHub release archive.
#
#   curl -fsSL https://github.com/arobida/themble/releases/latest/download/install.sh | sh
#
# Re-run the same command to upgrade. The default target is the directory of
# the themble already on PATH, or ~/.local/bin when themble is not installed.

set -eu

repo=${THEMBLE_REPO:-arobida/themble}
version=${THEMBLE_VERSION:-}
version=${version#v}
bin_dir=${THEMBLE_INSTALL_DIR:-}
archive_file=
checksums_file=
check_only=false
force=false

usage() {
    cat <<'EOF'
Usage: install.sh [OPTIONS]

Install or upgrade themble from GitHub Releases.

Options:
  --version VERSION   Install VERSION instead of the latest release.
  --bin-dir DIR       Install DIR/themble instead of upgrading the themble on PATH.
  --check             Report whether an upgrade is available. Exit 0 means current,
                      1 means not installed or an upgrade is available, 2 means error.
  --force             Reinstall even when the requested version is already present.
  --archive FILE      Use a local release archive instead of downloading it.
  --checksums FILE    Use a local SHA256SUMS.txt instead of downloading it.
  --repo OWNER/REPO   Download from another GitHub repository.
  -h, --help          Show this help.

Environment:
  THEMBLE_VERSION       Same as --version.
  THEMBLE_INSTALL_DIR   Same as --bin-dir.
  THEMBLE_REPO          Same as --repo.
EOF
}

err() {
    printf 'themble install: %s\n' "$*" >&2
}

die() {
    err "$*"
    exit 2
}

while [ $# -gt 0 ]; do
    case $1 in
        --version)
            [ $# -ge 2 ] || die "--version needs a value"
            version=${2#v}
            shift 2
            ;;
        --version=*)
            version=${1#*=}
            version=${version#v}
            shift
            ;;
        --bin-dir)
            [ $# -ge 2 ] || die "--bin-dir needs a value"
            bin_dir=$2
            shift 2
            ;;
        --bin-dir=*)
            bin_dir=${1#*=}
            shift
            ;;
        --check)
            check_only=true
            shift
            ;;
        --force)
            force=true
            shift
            ;;
        --archive)
            [ $# -ge 2 ] || die "--archive needs a value"
            archive_file=$2
            shift 2
            ;;
        --archive=*)
            archive_file=${1#*=}
            shift
            ;;
        --checksums)
            [ $# -ge 2 ] || die "--checksums needs a value"
            checksums_file=$2
            shift 2
            ;;
        --checksums=*)
            checksums_file=${1#*=}
            shift
            ;;
        --repo)
            [ $# -ge 2 ] || die "--repo needs a value"
            repo=$2
            shift 2
            ;;
        --repo=*)
            repo=${1#*=}
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "unknown argument: $1"
            ;;
    esac
done

case $repo in
    */*)
        repo_owner=${repo%%/*}
        repo_name=${repo#*/}
        ;;
    *)
        die "invalid repository: $repo"
        ;;
esac
case $repo_owner$repo_name in
    ''|*[!A-Za-z0-9_.-]*)
        die "invalid repository: $repo"
        ;;
esac

if [ "$check_only" = true ] && { [ -n "$archive_file" ] || [ -n "$checksums_file" ]; }; then
    die "--check cannot be combined with --archive or --checksums"
fi
if [ -n "$archive_file" ] && [ -z "$version" ]; then
    die "--archive needs --version so the checksum entry can be verified"
fi

for tool in curl tar uname mktemp awk cp mv chmod mkdir rm; do
    command -v "$tool" >/dev/null 2>&1 || die "$tool is required"
done

if [ -z "$version" ]; then
    latest_url=$(curl -fsSL --proto '=https' --tlsv1.2 -o /dev/null \
        -w '%{url_effective}' "https://github.com/$repo/releases/latest") ||
        die "could not resolve the latest release"
    case $latest_url in
        "https://github.com/$repo/releases/tag/"*)
            version=${latest_url##*/}
            version=${version#v}
            ;;
        *)
            die "could not resolve the latest release from $latest_url"
            ;;
    esac
fi

case $version in
    [0-9]*.[0-9]*.[0-9]*) ;;
    *)
        die "invalid version: $version"
        ;;
esac
case $version in
    *[!0-9A-Za-z.+-]*)
        die "invalid version: $version"
        ;;
esac

if [ -n "$bin_dir" ]; then
    target_dir=$bin_dir
else
    existing=$(command -v themble 2>/dev/null || true)
    case $existing in
        /*)
            [ ! -L "$existing" ] ||
                die "$existing is a symlink; pass --bin-dir to choose the upgrade target"
            target_dir=${existing%/*}
            [ -n "$target_dir" ] || target_dir=/
            ;;
        *)
            [ -n "${HOME:-}" ] || die "HOME is not set; pass --bin-dir"
            target_dir=$HOME/.local/bin
            ;;
    esac
fi
target=$target_dir/themble

current_version=
if [ -x "$target" ] && [ ! -L "$target" ]; then
    current=$("$target" --version 2>/dev/null || true)
    case $current in
        "themble "*" (Blood)")
            current_version=${current#themble }
            current_version=${current_version% (Blood)}
            ;;
    esac
fi

if [ "$check_only" = true ]; then
    if [ -z "$current_version" ]; then
        printf 'themble is not installed at %s; latest version is %s\n' "$target" "$version"
        exit 1
    fi
    if [ "$current_version" = "$version" ]; then
        printf 'themble %s is up to date at %s\n' "$version" "$target"
        exit 0
    fi
    printf 'themble %s is installed at %s; %s is available\n' \
        "$current_version" "$target" "$version"
    exit 1
fi

[ ! -L "$target" ] ||
    die "$target is a symlink; pass --bin-dir to choose another target"
if [ -e "$target" ] && [ -z "$current_version" ] && [ "$force" = false ]; then
    die "$target exists but is not a themble release; pass --force to replace it"
fi

if [ "$current_version" = "$version" ] && [ "$force" = false ]; then
    printf 'themble %s is already installed at %s\n' "$version" "$target"
    exit 0
fi

case $(uname -s):$(uname -m) in
    Darwin:arm64|Darwin:aarch64)
        platform=macos-arm64
        ;;
    Linux:x86_64|Linux:amd64)
        platform=linux-x86_64
        ;;
    Linux:aarch64|Linux:arm64)
        platform=linux-arm64
        ;;
    Darwin:x86_64)
        if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then
            platform=macos-arm64
        else
            die "Intel macOS is not supported; use an Apple silicon Mac or build from source"
        fi
        ;;
    *)
        die "unsupported platform: $(uname -s) $(uname -m)"
        ;;
esac

archive_name=themble-$version-$platform.tar.gz
archive_url=https://github.com/$repo/releases/download/v$version/$archive_name
checksums_url=https://github.com/$repo/releases/download/v$version/SHA256SUMS.txt

tmp=$(mktemp -d "${TMPDIR:-/tmp}/themble-install.XXXXXX") ||
    die "could not create a temporary directory"
stage=
cleanup() {
    rc=$?
    trap - EXIT HUP INT TERM
    if [ -n "$stage" ]; then
        rm -f "$stage" 2>/dev/null || :
    fi
    rm -rf "$tmp" 2>/dev/null || :
    return "$rc"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

if [ -n "$checksums_file" ]; then
    [ -f "$checksums_file" ] || die "checksum file not found: $checksums_file"
    sums=$checksums_file
else
    sums=$tmp/SHA256SUMS.txt
    curl -fsSL --proto '=https' --tlsv1.2 "$checksums_url" -o "$sums" ||
        die "could not download $checksums_url"
fi

if [ -n "$archive_file" ]; then
    [ -f "$archive_file" ] || die "archive not found: $archive_file"
    archive=$archive_file
else
    archive=$tmp/$archive_name
    curl -fsSL --proto '=https' --tlsv1.2 "$archive_url" -o "$archive" ||
        die "could not download $archive_url"
fi

expected=$(awk -v name="$archive_name" '
    $2 == name || $2 == "*" name { print tolower($1); exit }
' "$sums")
case $expected in
    ''|*[!0-9a-f]*)
        die "no valid SHA-256 entry for $archive_name in $sums"
        ;;
esac
[ "${#expected}" -eq 64 ] || die "invalid SHA-256 entry for $archive_name"

if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$archive" | awk '{print $1}')
elif command -v shasum >/dev/null 2>&1; then
    actual=$(shasum -a 256 "$archive" | awk '{print $1}')
else
    die "sha256sum or shasum is required"
fi
[ "$actual" = "$expected" ] ||
    die "SHA-256 mismatch for $archive_name (expected $expected, got $actual)"

tar -tzf "$archive" > "$tmp/contents" 2>/dev/null ||
    die "could not read $archive_name"
awk '
    /^\// { bad = 1 }
    /(^|\/)\.\.($|\/)/ { bad = 1 }
    { entries[$0] = 1 }
    END {
        if (!entries["themble"]) bad = 1
        exit bad ? 1 : 0
    }
' "$tmp/contents" || die "$archive_name contains unsafe paths"
mkdir "$tmp/extract"
tar -xzf "$archive" -C "$tmp/extract" themble ||
    die "could not extract themble from $archive_name"
if [ ! -f "$tmp/extract/themble" ] || [ -L "$tmp/extract/themble" ]; then
    die "$archive_name does not contain a regular themble binary"
fi
chmod 755 "$tmp/extract/themble"
archive_version=$("$tmp/extract/themble" --version 2>/dev/null) ||
    die "could not run the downloaded themble binary"
[ "$archive_version" = "themble $version (Blood)" ] ||
    die "archive contains '$archive_version', expected 'themble $version (Blood)'"

mkdir -p "$target_dir" 2>/dev/null ||
    die "could not create $target_dir"
[ -d "$target_dir" ] || die "$target_dir is not a directory"
[ -w "$target_dir" ] ||
    die "$target_dir is not writable; pass --bin-dir or adjust its permissions"
[ ! -L "$target" ] ||
    die "$target is a symlink; pass --bin-dir to choose another target"

stage=$(mktemp "$target_dir/.themble-install.XXXXXX") ||
    die "could not stage the new binary in $target_dir"
cp "$tmp/extract/themble" "$stage" || die "could not stage the new binary"
chmod 755 "$stage" || die "could not set permissions on the new binary"
mv -f "$stage" "$target" || die "could not replace $target"
stage=

installed=$("$target" --version 2>/dev/null) ||
    die "the installed binary does not run"
[ "$installed" = "themble $version (Blood)" ] ||
    die "installed binary reports '$installed'"

if [ -n "$current_version" ] && [ "$current_version" != "$version" ]; then
    printf 'Upgraded themble %s -> %s at %s\n' "$current_version" "$version" "$target"
else
    printf 'Installed themble %s at %s\n' "$version" "$target"
fi

case :${PATH:-}: in
    *":$target_dir:"*) ;;
    *)
        printf '\nAdd %s to your PATH:\n' "$target_dir"
        printf "  export PATH=\"%s:\$PATH\"\n" "$target_dir"
        ;;
esac