"""Load an eval set, clone its pinned repos if it has any, and reject labels that point at missing files."""
import json, subprocess, sys
from pathlib import Path


def load(eval_path, corpus):
    """Return queries, each with "corpus" (dir to search) and "groups" (stat rows it counts toward).

    With a top-level "repos" map, `corpus` is the directory holding the clones; otherwise it is the repo itself.
    """
    data = json.load(open(eval_path))
    repos = data.get("repos", {})
    for name, repo in repos.items():
        checkout(Path(corpus) / name, repo["url"], repo["rev"])
    stale = []
    for q in data["queries"]:
        q["corpus"], q["groups"] = corpus, ["all", q["category"]]
        if repos:
            q["corpus"] = str(Path(corpus) / q["repo"])
            q["groups"] += [f"repo:{q['repo']}", f"split:{repos[q['repo']]['split']}"]
        stale += [f"#{q['id']} {f}" for f in q["answer_files"] if not (Path(q["corpus"]) / f).is_file()]
    if stale:
        sys.exit("answer files missing from corpus:\n  " + "\n  ".join(stale))
    return data["queries"]


def checkout(path, url, rev):
    def git(*args):
        return subprocess.run(["git", "-C", str(path), *args], check=True, capture_output=True, text=True).stdout.strip()

    if not (path / ".git").exists():
        path.mkdir(parents=True, exist_ok=True)
        git("init", "-q")
    if subprocess.run(["git", "-C", str(path), "rev-parse", "-q", "--verify", "HEAD"], capture_output=True, text=True).stdout.strip() != rev:
        git("fetch", "-q", "--depth", "1", url, rev)
        git("checkout", "-q", "--detach", rev)


def paired_set(root, repos, split, out):
    """Validate before measuring. Never switch or clean the user's checkouts."""
    from collections import Counter
    import tarfile

    local = split == "local"
    manifest = root / ("docs/eval_set_100.json" if local else "docs/eval_external.json")
    data = json.loads(manifest.read_bytes())
    queries = data["queries"]
    ids = [q.get("id") for q in queries]
    expected = range(1, 101) if local else range(101, 221)
    if any(type(i) is not int for i in ids) or sorted(ids) != list(expected):
        raise ValueError("missing, invalid or duplicate query IDs")
    pins = {}
    if local:
        rev = subprocess.check_output(
            ["git", "-C", root, "rev-parse", "e23c3d8^{commit}"], text=True
        ).strip()
        pins["themble"] = rev
        repos = out
        archive = out / "local.tar"
        subprocess.run(["git", "-C", root, "archive", rev, "-o", archive], check=True)
        with tarfile.open(archive) as tar:
            tar.extractall(out / "themble", filter="data")
        for q in queries:
            q["repo"] = "themble"
    else:
        for name, spec in data["repos"].items():
            if spec["split"] != split:
                continue
            path = repos / name
            if not path.exists():
                checkout(path, spec["url"], spec["rev"])
            git = ["git", "-C", path]
            rev = subprocess.check_output(
                git + ["rev-parse", "HEAD"], text=True
            ).strip()
            if rev != spec["rev"] or subprocess.check_output(
                git + ["status", "--porcelain", "--ignored"]
            ):
                raise ValueError(f"{path}: expected clean checkout at {spec['rev']}")
            pins[name] = rev
        queries = [q for q in queries if q["repo"] in pins]
    if split == "dev" and (
        set(pins) != {"requests", "cobra", "zustand", "gson"}
        or Counter(q["category"] for q in queries)
        != {"nl_feature": 44, "exact_symbol": 24, "scenario": 12}
    ):
        raise ValueError("unexpected dev composition")
    if len(queries) != {"local": 100, "dev": 80, "holdout": 40}[split] or {
        q["repo"] for q in queries
    } != set(pins):
        raise ValueError("incomplete split")
    for q in queries:
        path = repos / q["repo"]
        if (
            not q["query"].strip()
            or not q["answer_files"]
            or not all((path / f).is_file() for f in q["answer_files"])
        ):
            raise ValueError(f"invalid query or stale label #{q['id']}")
        q["corpus"] = path
    return queries, pins, manifest
