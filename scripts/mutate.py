#!/usr/bin/env python3
"""Mutation check: plant one bug per mutant and assert that Verus REJECTS it.

Writes results/mutation.json. A mutant is
  killed   - Verus reports verification errors (the bug was caught);
  survived - Verus still accepts the program (a hole in the specification);
  invalid  - the mutant did not compile / type-check (not counted as a kill).
"""
import json, os, re, shutil, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.dirname(__file__))
from mutants import MUTANTS  # noqa: E402

SRC = os.path.join(ROOT, "verified", "src")
WORK = os.path.join(ROOT, ".mutants")
VERUS = os.environ.get("VERUS", "verus")
JOBS = int(os.environ.get("MUTATION_JOBS", "3"))
TAG = re.compile(r"//\s*\[([A-Z]+\d+)\]")


def read(path):
    with open(path, newline="", encoding="utf-8") as f:
        return f.read().replace("\r\n", "\n")


def clause_map(fname):
    """[(line_no, tag)] of the clause tags inside a source file."""
    tags = []
    for i, line in enumerate(read(os.path.join(SRC, fname)).split("\n"), 1):
        m = TAG.search(line)
        if m:
            tags.append((i, m.group(1)))
    return tags


def all_clauses():
    out = []
    for f in ("ops.rs", "handler.rs"):
        out += [t for _, t in clause_map(f)]
    return out


def run_verus(srcdir):
    t0 = time.time()
    p = subprocess.run(
        [VERUS, "--crate-type=lib", "--triggers-mode", "silent", "--multiple-errors", "50", os.path.join(srcdir, "lib.rs")],
        capture_output=True, text=True, cwd=ROOT,
    )
    return p.returncode, p.stdout + p.stderr, time.time() - t0


ERR_RE = re.compile(r"^error(?:\[[^\]]*\])?: (.*)$")
ARROW_RE = re.compile(r"-->\s+(.+?):(\d+):(\d+)")


def parse_errors(out):
    errs, cur = [], None
    for line in out.split("\n"):
        m = ERR_RE.match(line)
        if m:
            cur = {"kind": m.group(1).strip(), "file": None, "line": None}
            errs.append(cur)
            continue
        a = ARROW_RE.search(line)
        if a and cur is not None and cur["file"] is None:
            cur["file"] = os.path.basename(a.group(1).replace("\\", "/"))
            cur["line"] = int(a.group(2))
    return errs


def violated_clauses(errs, cmaps):
    hit = set()
    for e in errs:
        if e["kind"].startswith("postcondition not satisfied") and e["file"] in cmaps:
            prior = [t for ln, t in cmaps[e["file"]] if ln <= e["line"]]
            if prior:
                hit.add(prior[-1])
    return sorted(hit)


def run_one(m, cmaps):
    d = os.path.join(WORK, m["id"])
    if os.path.isdir(d):
        shutil.rmtree(d)
    shutil.copytree(SRC, d)
    path = os.path.join(d, m["file"])
    text = read(path)
    n = text.count(m["find"])
    if n != 1:
        return {"id": m["id"], "status": "invalid", "reason": f"pattern occurs {n} times", **meta(m)}
    with open(path, "w", newline="\n") as f:
        f.write(text.replace(m["find"], m["replace"], 1))
    rc, out, secs = run_verus(d)
    res = re.search(r"verification results:: (\d+) verified, (\d+) errors", out)
    if res is None:
        status, errs = "invalid", parse_errors(out)
    elif int(res.group(2)) > 0:
        status, errs = "killed", parse_errors(out)
    else:
        status, errs = "survived", []
    return {
        "id": m["id"], "status": status, "seconds": round(secs, 2),
        "errors": int(res.group(2)) if res else None,
        "error_kinds": sorted({e["kind"] for e in errs if not e["kind"].startswith("aborting due to")}),
        "violated_clauses": violated_clauses(errs, cmaps),
        **meta(m),
    }


def meta(m):
    return {"targets": m["clauses"], "file": m["file"], "description": m["desc"]}


def main():
    os.makedirs(WORK, exist_ok=True)
    cmaps = {f: clause_map(f) for f in ("ops.rs", "handler.rs")}
    # Sanity: the unmutated program must verify, otherwise every mutant would look "killed".
    rc, out, secs = run_verus(SRC)
    base = re.search(r"verification results:: (\d+) verified, (\d+) errors", out)
    if rc != 0 or base is None or int(base.group(2)) != 0:
        print(out)
        sys.exit("baseline (unmutated) verification FAILED; refusing to run mutation check")
    print(f"baseline OK: {base.group(1)} verified in {secs:.1f}s; running {len(MUTANTS)} mutants")
    with ThreadPoolExecutor(max_workers=JOBS) as ex:
        results = list(ex.map(lambda m: run_one(m, cmaps), MUTANTS))
    killed = [r for r in results if r["status"] == "killed"]
    survived = [r for r in results if r["status"] == "survived"]
    invalid = [r for r in results if r["status"] == "invalid"]
    counted = len(killed) + len(survived)
    clauses = all_clauses()
    coverage = {}
    for c in clauses:
        by_target = [r["id"] for r in killed if c in r["targets"]]
        by_violation = [r["id"] for r in killed if c in r["violated_clauses"]]
        coverage[c] = {"killed_by_targeting": by_target, "observed_violated_by": by_violation}
    uncovered = [c for c, v in coverage.items() if not v["observed_violated_by"]]
    summary = {
        "verus_baseline_verified": int(base.group(1)),
        "mutants_total": len(results),
        "killed": len(killed),
        "survived": len(survived),
        "invalid": len(invalid),
        "mutation_score": round(len(killed) / counted, 4) if counted else None,
        "clauses_total": len(clauses),
        "clauses_with_an_observed_violation": len(clauses) - len(uncovered),
        "clauses_without_observed_violation": uncovered,
    }
    os.makedirs(os.path.join(ROOT, "results"), exist_ok=True)
    with open(os.path.join(ROOT, "results", "mutation.json"), "w", newline="\n") as f:
        json.dump({"summary": summary, "clause_coverage": coverage, "mutants": results}, f, indent=2)
        f.write("\n")
    print(json.dumps(summary, indent=2))
    for r in survived + invalid:
        print("!!", r["id"], r["status"], r.get("reason", ""), r["description"])
    sys.exit(0 if not survived and not invalid else 1)


if __name__ == "__main__":
    main()
