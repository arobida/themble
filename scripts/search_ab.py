"""Paired CLI search benchmark. Use a fresh --out and predownloaded models.

Build each checkout with cargo build --locked --release, then pass the binaries
and their unchanged --baseline-source / --candidate-source worktrees (default:
this repo). Source provenance is caller-declared, not inferred from executables.
--split local always searches a shared archive of e23c3d8. Requires Python 3.12+.
"""

import argparse
import hashlib
import json
import math
import os
import random
import re
import statistics
import subprocess
import time
from collections import defaultdict
from pathlib import Path

import evalset

ROOT = Path(__file__).resolve().parents[1]
VARIANTS = ("baseline", "candidate")


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def model(key, name):
    if os.getenv(key):
        path = Path(os.environ[key]).resolve()
    else:
        hub = Path(
            os.getenv(
                "HF_HUB_CACHE",
                Path(os.getenv("HF_HOME", Path.home() / ".cache/huggingface")) / "hub",
            )
        )
        repo = hub / ("models--minishlab--" + name)
        path = (repo / "snapshots" / (repo / "refs/main").read_text().strip()).resolve()
    if not all(
        (path / f).is_file()
        for f in ["model.safetensors", "tokenizer.json", "config.json"]
    ):
        raise ValueError(f"missing local model: {path}")
    return str(path)


def parse(raw, k):
    results = json.loads(raw)
    if not isinstance(results, list) or len(results) > k:
        raise ValueError("expected a list of at most k chunks")
    chunks = []
    for item in results:
        c = item["chunk"]
        p = c["file_path"]
        a = c["start_line"]
        b = c["end_line"]
        score = item["score"]
        if not (
            isinstance(p, str)
            and p.strip()
            and not Path(p).is_absolute()
            and ".." not in Path(p).parts
            and type(a) is int
            and type(b) is int
            and 1 <= a <= b
            and type(score) in (float, int)
            and math.isfinite(score)
        ):
            raise ValueError(f"invalid result: {p!r} {a}:{b} {score}")
        chunks.append({"path": p, "start_line": a, "end_line": b, "score": score})
    return chunks


def invoke(cmd, env, timeout, log, k):
    with log.open("wb") as stderr:
        start = time.perf_counter_ns()
        proc = subprocess.run(
            cmd,
            stdout=subprocess.PIPE,
            stderr=stderr,
            env=env,
            timeout=timeout,
            check=True,
        )
        ms = (time.perf_counter_ns() - start) / 1e6
    return parse(proc.stdout, k), ms


def sample(q, v, phase, i, binary, home, models, args):
    cache = home / "cache"
    env = {
        key: value
        for key, value in os.environ.items()
        if not key.startswith(("THEMBLE_", "RUST_LOG"))
    }
    env.update(
        models,
        HOME=str(home),
        THEMBLE_CACHE_DIR=str(cache),
        THEMBLE_CACHE_STATS="1",
        HF_HUB_OFFLINE="1",
    )
    log = home / f"{phase}-{i}-{q['id']}.stderr"
    cmd = [binary, "search", q["query"], q["corpus"], "--json", "-k", str(args.k)]
    chunks, ms = invoke(cmd, env, args.timeout, log, args.k)
    paths = [c["path"] for c in chunks]
    files = list(dict.fromkeys(paths))

    def rank(seq):
        return next((j for j, p in enumerate(seq, 1) if p in q["answer_files"]), None)

    row = {
        "id": q["id"],
        "query": q["query"],
        "repo": q["repo"],
        "category": q["category"],
        "variant": v,
        "phase": phase,
        "pass_index": i,
        "ms": ms,
        "chunks": chunks,
        "rank": rank(files),
        "chunk_rank": rank(paths),
        "unique_files": len(files),
    }
    stats = log.read_text(errors="replace")
    row["instrumentation"] = {
        key: float(val)
        for key, val in re.findall(
            r"(files_parsed|dense_docs_encoded|sparse_docs_encoded|chunks|build_ms)=([\d.]+)",
            stats,
        )
    }
    if phase == "cold":
        row["cache_bytes"] = sum(
            f.stat().st_size for f in cache.rglob("*") if f.is_file()
        )
    return row


def measure(args, queries, binaries, models):
    rng = random.Random(args.seed)
    with (args.out / "samples.jsonl").open("w") as stream:
        for repo in sorted({q["repo"] for q in queries}):
            group = [q for q in queries if q["repo"] == repo]
            homes = {v: args.out / v / repo for v in VARIANTS}
            for home in homes.values():
                home.mkdir(parents=True)
            rng.shuffle(group)
            for phase, i in [("cold", 0), ("warmup", 0)] + [
                ("warm", i) for i in range(1, args.warm_passes + 1)
            ]:
                if phase == "warm":
                    rng.shuffle(group)
                for q in group if phase == "warm" else group[:1]:
                    for v in VARIANTS if i % 2 else VARIANTS[::-1]:
                        row = sample(
                            q, v, phase, i, binaries[v], homes[v], models, args
                        )
                        print(json.dumps(row), file=stream, flush=True)


def latency(rows):
    times = sorted(r["ms"] for r in rows)
    return {
        "n": len(times),
        "median_ms": statistics.median(times),
        "p95_ms": times[math.ceil(0.95 * len(times)) - 1],
    }


def quality(rows):
    ranks = [r["rank"] or math.inf for r in rows]
    return {
        "n": len(rows),
        **{f"R@{k}": sum(x <= k for x in ranks) for k in (1, 5, 10)},
        "MRR@10": statistics.fmean(1 / x if x <= 10 else 0 for x in ranks),
        "mean_unique_files": statistics.fmean(r["unique_files"] for r in rows),
    }


def compare(a, b):
    return {
        "baseline": a,
        "candidate": b,
        "delta": {key: b[key] - x for key, x in a.items()},
    }


def report(rows, ids, passes, k, self_check):
    pairs = defaultdict(dict)
    groups = defaultdict(lambda: defaultdict(list))
    cold = []
    for r in rows:
        if r["phase"] == "cold":
            cold.append(r)
        if r["phase"] != "warm":
            continue
        key = r["pass_index"], r["id"]
        v = r["variant"]
        if v in pairs[key]:
            raise ValueError("duplicate sample")
        pairs[key][v] = r
        for group in ["all", r["repo"], r["category"]]:
            groups[group][v].append(r)
    if set(pairs) != {(i, j) for i in range(1, passes + 1) for j in ids} or any(
        set(p) != set(VARIANTS) for p in pairs.values()
    ):
        raise ValueError("incomplete pairs")
    changes = []
    for (i, j), p in pairs.items():
        a, b = (p[v] for v in VARIANTS)
        for metric in ("rank", "chunk_rank"):
            x, y = a[metric], b[metric]
            if x != y:
                changes.append(
                    {
                        "pass_index": i,
                        "id": j,
                        "repo": a["repo"],
                        "metric": metric,
                        "baseline": x,
                        "candidate": y,
                        "outcome": "win"
                        if (y or math.inf) < (x or math.inf)
                        else "loss",
                    }
                )
    timing = {}
    scores = {}
    for group, variants in groups.items():
        timing[group] = compare(*(latency(variants[v]) for v in VARIANTS))
        scores[group] = [
            compare(
                *(
                    quality([r for r in variants[v] if r["pass_index"] == i])
                    for v in VARIANTS
                )
            )
            for i in range(1, passes + 1)
        ]
    t = timing["all"]
    return {
        "k": k,
        "primary": k == 10,
        "cold": cold,
        "warm": timing,
        "within_latency_budget": all(
            t["candidate"][m] <= 1.10 * t["baseline"][m]
            for m in ("median_ms", "p95_ms")
        ),
        "quality_by_pass": scores,
        "changes": changes,
        "valid": not self_check
        or (
            not changes
            and not any(any(p["delta"].values()) for g in scores.values() for p in g)
        ),
    }


def provenance(source, binary, out, v):
    def git(*args):
        return subprocess.check_output(["git", "-C", source, *args])

    diff = out / f"{v}.diff"
    diff.write_bytes(git("diff", "--binary", "HEAD"))
    files = git("ls-files", "--others", "--exclude-standard", "-z").decode().split("\0")
    return {
        "binary": str(binary),
        "sha256": digest(binary),
        "source": str(source.resolve()),
        "revision": git("rev-parse", "HEAD").decode().strip(),
        "diff_sha256": digest(diff),
        "untracked": {
            f: digest(source / f) for f in files if f and (source / f).is_file()
        },
    }


def save(path, value):
    path.write_text(json.dumps(value, indent=2, default=str, allow_nan=False) + "\n")


def run(args):
    out = args.out
    queries, pins, manifest = evalset.paired_set(ROOT, args.repos, args.split, out)
    binaries = {v: getattr(args, v).resolve(strict=True) for v in VARIANTS}
    sources = {
        v: provenance(getattr(args, v + "_source"), binaries[v], out, v)
        for v in VARIANTS
    }
    models = {
        "THEMBLE_MODEL_PATH": model("THEMBLE_MODEL_PATH", "blink-code-16M-int8"),
        "THEMBLE_SPARSE_MODEL_PATH": model("THEMBLE_SPARSE_MODEL_PATH", "shimmer"),
    }
    hashes = {
        str(f): digest(f)
        for path in models.values()
        for f in Path(path).rglob("*")
        if f.is_file()
    }
    save(
        out / "metadata.json",
        {
            "options": vars(args),
            "sources": sources,
            "models": models,
            "model_hashes": hashes,
            "manifest_sha256": digest(manifest),
            "repos": pins,
            "flags": ["search", "QUERY", "CORPUS", "--json", "-k", args.k],
        },
    )
    measure(args, queries, binaries, models)
    same = sources["baseline"]["sha256"] == sources["candidate"]["sha256"]
    with (out / "samples.jsonl").open() as stream:
        result = report(
            map(json.loads, stream),
            [q["id"] for q in queries],
            args.warm_passes,
            args.k,
            same,
        )
    save(out / "summary.json", result)
    print(
        out / "summary.json", result["warm"]["all"], "changes:", len(result["changes"])
    )
    if not result["within_latency_budget"]:
        print("Warm latency exceeds 110% budget")
    if not result["valid"]:
        raise ValueError("self-comparison quality mismatch")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for v in VARIANTS:
        parser.add_argument("--" + v, type=Path, required=True)
        parser.add_argument("--" + v + "-source", type=Path, default=ROOT)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument(
        "--repos", type=Path, default=Path.home() / ".cache/themble-eval"
    )
    parser.add_argument("--split", choices=["dev", "local", "holdout"], default="dev")
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--warm-passes", type=int, default=5)
    parser.add_argument("--timeout", type=int, default=120)
    parser.add_argument(
        "-k", type=int, default=10, help="Depths above 10 are separate diagnostic runs"
    )
    args = parser.parse_args()
    if min(args.timeout, args.warm_passes) < 1 or args.k < 10:
        parser.error("require positive passes and timeout, k >= 10")
    args.out = args.out.resolve()
    args.repos = args.repos.resolve()
    args.out.mkdir(parents=True)
    status = args.out / "status.json"
    save(status, {"valid": False})
    try:
        run(args)
    except Exception as e:
        save(status, {"valid": False, "error": str(e)})
        raise
    save(status, {"valid": True})


if __name__ == "__main__":
    main()
