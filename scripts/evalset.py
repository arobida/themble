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
