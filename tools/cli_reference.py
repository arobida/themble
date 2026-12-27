"""Record/check semble CLI fixtures: uv run --with semble==0.9.2 python tools/cli_reference.py [--check]."""

import argparse
import json
import os
import subprocess
import sys
import tempfile
from importlib.metadata import version
from pathlib import Path

OUTPUT = Path(__file__).resolve().parent.parent / "fixtures" / "cli-upstream.json"
UPSTREAM = "3d5e0084de5dc2766f2941a9b0e9d4dcb007b2a0"
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--check", action="store_true")
args = parser.parse_args()
assert version("semble") == "0.9.2", "fixtures require semble 0.9.2"

cases = []
for command in (
    ["file-types"],
    ["file-types", "--content", "code"],
    ["file-types", "--content", "docs", "config"],
    ["file-types", "--content", "all"],
    ["file-types", "--content", "unknown"],
    ["clear", "index"],
    ["clear", "savings"],
    ["clear", "all"],
    ["clear", "orphans"],
    ["clear", "unknown"],
):
    with tempfile.TemporaryDirectory(prefix="semble-cli-fixture-") as directory:
        root = Path(directory)
        cache = root / "cache"
        cache.mkdir()
        savings = cache / "savings.jsonl"
        savings.write_text('{"tokens": 200}\n')
        unrelated = cache / "keep.txt"
        unrelated.write_text("unrelated")
        env = dict(os.environ, SEMBLE_CACHE_LOCATION=str(cache), HOME=directory)
        result = subprocess.run(
            [sys.executable, "-c",
             "import sys; sys.argv[0] = 'semble'; from semble.cli import _cli_main; _cli_main()",
             *command],
            env=env,
            text=True,
            capture_output=True,
            check=False,
        )
        expected_code = 2 if "unknown" in command else 0
        assert result.returncode == expected_code, result.stderr
        assert unrelated.read_text() == "unrelated"
        cleared = command[0] == "clear" and command[1] in ("all", "savings")
        assert savings.exists() != cleared
        output = result.stdout.replace(directory, "<TEMP>")
        cases.append({
            "args": command,
            "exit": result.returncode,
            "stdout": json.loads(output) if command[0] == "file-types" and result.returncode == 0 else output,
            "stderr": result.stderr.replace(directory, "<TEMP>"),
            "savings_exists": savings.exists(),
            "unrelated_preserved": True,
        })

expected = json.dumps({"upstream_commit": UPSTREAM, "cases": cases}, indent=2) + "\n"
if args.check:
    assert OUTPUT.read_text() == expected, "upstream CLI fixture differs"
else:
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_text(expected)
print(f"Verified {len(cases)} CLI fixtures against semble 0.9.2 ({UPSTREAM})")
