"""Usage: python3 bench.py <themble-binary> <corpus-dir> <eval.json>. For docs/eval_external.json, <corpus-dir> is where its repos get cloned. Prints R@1/5/10, MRR, per-category."""
import json, subprocess, sys, time, statistics
from collections import defaultdict
from evalset import load

binary, corpus, eval_path = sys.argv[1:4]
queries = load(eval_path, corpus)
stats = defaultdict(lambda: [0, 0, 0, 0, 0.0])  # n, r1, r5, r10, rr
times, misses = [], []
for q in queries:
    t = time.perf_counter()
    out = subprocess.run([binary, "search", q["query"], q["corpus"], "--json", "-k", "10"], capture_output=True, text=True)
    times.append(time.perf_counter() - t)
    files = []
    for r in json.loads(out.stdout or "[]"):
        f = r["chunk"]["file_path"]
        if f not in files:
            files.append(f)
    rank = next((i + 1 for i, f in enumerate(files) if f in q["answer_files"]), None)
    for key in q["groups"]:
        s = stats[key]
        s[0] += 1
        s[1] += rank == 1
        s[2] += bool(rank and rank <= 5)
        s[3] += bool(rank and rank <= 10)
        s[4] += 1 / rank if rank else 0
    if not rank or rank > 5:
        misses.append((q["id"], q["category"], q["query"], rank))

print(f"{'cat':<14}{'n':>4}{'R@1':>7}{'R@5':>7}{'R@10':>7}{'MRR':>7}")
for k in ["all"] + sorted(k for k in stats if k != "all"):
    n, r1, r5, r10, rr = stats[k]
    print(f"{k:<14}{n:>4}{r1/n:>7.0%}{r5/n:>7.0%}{r10/n:>7.0%}{rr/n:>7.3f}")
print(f"median {statistics.median(times)*1000:.0f} ms, p95 {sorted(times)[int(len(times)*.95)]*1000:.0f} ms")
for m in misses:
    print("miss", m)
