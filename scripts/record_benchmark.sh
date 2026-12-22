#!/usr/bin/env bash
# Record a benchmark run with timestamp + context into benchmarks/.
# Usage: record_benchmark.sh "<title>" "<why this was run>" -- <command> [args...]
set -euo pipefail

if [ "$#" -lt 3 ]; then
  echo "usage: record_benchmark.sh <title> <context> -- <command> [args...]" >&2
  exit 2
fi

TITLE="$1"; shift
CONTEXT="$1"; shift
[ "$1" = "--" ] && shift

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIR="$ROOT/benchmarks"
mkdir -p "$DIR"

TS="$(date -u +%Y-%m-%dT%H%M%SZ)"
SLUG="$(printf '%s' "$TITLE" | tr -c 'A-Za-z0-9' '-' | tr '[:upper:]' '[:lower:]' | sed 's/-\+/-/g;s/^-//;s/-$//')"
OUT="$DIR/${TS}-${SLUG}.md"

GIT="$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo unknown)"
CHANGED="$(git -C "$ROOT" status --porcelain | wc -l | tr -d ' ')"
WORKTREE="clean"
[ "$CHANGED" != "0" ] && WORKTREE="dirty (${CHANGED} files)"

TMP="$(mktemp)"
# run and show live, keep a copy for the report
"$@" 2>&1 | tee "$TMP"

{
  echo "# ${TITLE}"
  echo
  echo "- **Date (UTC):** ${TS}"
  echo "- **Context:** ${CONTEXT}"
  echo "- **Command:** \`$*\`"
  echo "- **Git:** ${GIT} (${WORKTREE})"
  echo
  echo "## Results"
  echo
  echo '```'
  cat "$TMP"
  echo '```'
} > "$OUT"
rm -f "$TMP"

echo
echo "wrote $OUT"
