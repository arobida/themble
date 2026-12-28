"""Exercise the built binary on a disposable repository. Requires cached models."""
import json
import shutil
import subprocess
import tempfile
from pathlib import Path


binary = Path(__file__).resolve().parents[1] / "themble"


def run(*args, stdin=None):
    result = subprocess.run(
        [binary, *args], input=stdin, text=True, capture_output=True, timeout=60
    )
    assert result.returncode == 0, (args, result.stderr)
    return result.stdout


def check(root):
    assert "Usage: themble upgrade" in run("help", "upgrade")
    subprocess.run(["git", "init", "-q", root], check=True)
    (root / ".gitignore").write_text("ignored.py\n")
    (root / "ignored.py").write_text("def hidden(): pass\n")
    module = root / "parser.py"
    module.write_text("def parse_config(raw):\n    return raw.strip()\n")
    (root / "app.py").write_text(
        "from parser import parse_config\n\ndef main():\n    return parse_config('test')\n"
    )
    tree = run("tree", root, "--symbols")
    assert "parse_config" in tree and "ignored.py" not in tree, tree
    for name, source, target in [
        ("deps", "app.py", "parser.py"),
        ("impact", "parser.py", "app.py"),
    ]:
        graph = json.loads(run(name, source, root, "--json"))
        assert target in json.dumps(graph), graph
    log = "   Compiling example v1.2.3\nerror: example failure\n"
    digest = run("digest", "--format", "cargo", stdin=log)
    assert "example failure" in digest and "Compiling" not in digest, digest
    if shutil.which("ast-grep"):
        matches = run("find-pattern", "parse_config($A)", root, "--lang", "python", "--compact")
        assert any(json.loads(line)["file"].endswith("app.py") for line in matches.splitlines())
    assert json.loads(run("encode", "parse_config"))
    for name in ["parse_config", "load_config"]:
        module.write_text(f"def {name}(raw):\n    return raw.strip()\n")
        rows = json.loads(run("search", name, root, "--path", "parser.py", "--json"))
        assert rows and all(row["chunk"]["file_path"] == "parser.py" for row in rows), rows
        assert name in rows[0]["chunk"]["content"], rows
    assert isinstance(json.loads(run("find-related", "parser.py", "1", root, "--json")), list)
    assert isinstance(json.loads(run("plan", "load config", root, "--json")), dict)
    assert run("savings", "--verbose").strip()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        check(Path(tmp))
    print("CLI smoke tests passed")
