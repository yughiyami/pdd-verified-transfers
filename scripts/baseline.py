#!/usr/bin/env python3
"""Before/after evaluation: naive v0 vs tests vs property tests vs Verus.

For the pristine naive implementation and for 'reference-fixed' / 'only-Bk'
variants it runs: (1) the example-based suite, (2) the 10,000-case property
kit, (3) Verus with the SAME ensures clauses as the verified core.
Writes results/baseline.json. Everything is measured, nothing is hard-coded.
"""
import json, os, re, shutil, subprocess, sys
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.dirname(__file__))
from baseline_bugs import BUGS, PROOF_EDITS  # noqa: E402

VERUS = os.environ.get("VERUS", "verus")
WORK = os.path.join(ROOT, ".mutants", "baseline")
TARGET = os.path.join(ROOT, "target", "baseline-variants")
TAG = re.compile(r"//\s*\[([A-Z]+\d+)\]")


def read(p):
    with open(p, newline="", encoding="utf-8") as f:
        return f.read().replace("\r\n", "\n")


def write(p, s):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", newline="\n") as f:
        f.write(s)


def apply(text, find, replace):
    n = text.count(find)
    if n != 1:
        sys.exit(f"edit anchor occurs {n} times:\n{find}")
    return text.replace(find, replace, 1)


def build_texts():
    naive = read(os.path.join(ROOT, "baseline", "src", "naive.rs"))
    fixed = naive
    for b in BUGS:
        for f, r in b["edits"]:
            fixed = apply(fixed, f, r)
    for f, r in PROOF_EDITS:
        fixed = apply(fixed, f, r)
    texts = {"naive-v0": naive, "reference-fixed": fixed}
    for b in BUGS:
        t = fixed
        for f, r in reversed(b["edits"]):
            t = apply(t, r, f)  # re-introduce ONLY this bug
        texts["only-" + b["id"]] = t
    return texts


def clause_lines(text):
    return [(i, m.group(1)) for i, l in enumerate(text.split("\n"), 1) for m in [TAG.search(l)] if m]


def run_verus(text):
    d = os.path.join(WORK, "verus")
    if os.path.isdir(d):
        shutil.rmtree(d)
    os.makedirs(d)
    for f in ("model.rs", "ops.rs"):
        shutil.copy(os.path.join(ROOT, "verified", "src", f), os.path.join(d, f))
    write(os.path.join(d, "lib.rs"), "pub mod model;\npub mod ops;\npub mod naive;\n")
    write(os.path.join(d, "naive.rs"), text.replace("verified::", "crate::"))
    p = subprocess.run([VERUS, "--crate-type=lib", "--triggers-mode", "silent", "--multiple-errors", "50",
                        os.path.join(d, "lib.rs")], capture_output=True, text=True, cwd=ROOT)
    out = p.stdout + p.stderr
    res = re.search(r"verification results:: (\d+) verified, (\d+) errors", out)
    errs, cur = [], None
    for line in out.split("\n"):
        m = re.match(r"^error(?:\[[^\]]*\])?: (.*)$", line)
        if m:
            cur = {"kind": m.group(1).strip(), "file": None, "line": None}
            errs.append(cur)
        a = re.search(r"-->\s+(.+?):(\d+):(\d+)", line)
        if a and cur is not None and cur["file"] is None:
            cur["file"], cur["line"] = os.path.basename(a.group(1).replace("\\", "/")), int(a.group(2))
    errs = [e for e in errs if not e["kind"].startswith("aborting due to")]
    cl = clause_lines(text)
    violated = set()
    for e in errs:
        if e["file"] == "naive.rs" and e["kind"].startswith("postcondition"):
            prior = [t for ln, t in cl if ln <= e["line"]]
            if prior:
                violated.add(prior[-1])
    other = sorted({e["kind"] for e in errs if not e["kind"].startswith("postcondition")})
    if res is None:
        return {"status": "invalid", "output": out[-1500:]}
    return {"status": "rejected" if int(res.group(2)) else "accepted",
            "verified_items": int(res.group(1)), "errors": int(res.group(2)),
            "violated_clauses": sorted(violated), "other_obligations_failed": other}


def variant_crate(name, text):
    d = os.path.join(WORK, name)
    if os.path.isdir(d):
        shutil.rmtree(d)
    shutil.copytree(os.path.join(ROOT, "baseline"), d, ignore=shutil.ignore_patterns("target"))
    manifest = read(os.path.join(d, "Cargo.toml"))
    manifest = manifest.replace('path = "../verified"', f'path = "{ROOT.replace(os.sep, "/")}/verified"')
    manifest = manifest.replace("version.workspace = true", 'version = "0.1.0"').replace("edition.workspace = true", 'edition = "2021"')
    write(os.path.join(d, "Cargo.toml"), manifest + "\n[workspace]\n")
    # the property test includes the shared kit through a relative path -> make it absolute
    pt = read(os.path.join(d, "tests", "properties_on_naive.rs"))
    pt = pt.replace('"../../verified/tests/common/mod.rs"', f'"{ROOT.replace(os.sep, "/")}/verified/tests/common/mod.rs"')
    write(os.path.join(d, "tests", "properties_on_naive.rs"), pt)
    write(os.path.join(d, "src", "naive.rs"), text)
    return d


def cargo(d, *args):
    env = dict(os.environ, CARGO_TARGET_DIR=TARGET)
    return subprocess.run(["cargo", *args], cwd=d, capture_output=True, text=True, env=env)


def run_examples(d):
    p = cargo(d, "test", "--test", "example_tests")
    out = p.stdout + p.stderr
    m = re.search(r"test result: \w+\. (\d+) passed; (\d+) failed", out)
    if not m:
        return {"status": "build-error", "output": out[-800:]}
    failed = re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M)
    return {"passed": int(m.group(1)), "failed": int(m.group(2)), "failed_tests": failed}


def run_props(d):
    p = cargo(d, "test", "--test", "properties_on_naive", "--", "--nocapture")
    out = p.stdout + p.stderr
    m = re.search(r"BASELINE_PROPERTY_RESULT (\{.*\})", out)
    if not m:
        return {"status": "build-error", "output": out[-800:]}
    r = json.loads(m.group(1))
    r["detected"] = bool(r["violated_cases"]) or r["cases_with_panic"] > 0
    return r


def main():
    texts = build_texts()
    variants = {}
    for name, text in texts.items():
        print(f"== {name}", flush=True)
        d = variant_crate(name, text)
        variants[name] = {"verus": run_verus(text), "example_tests": run_examples(d), "property_tests": run_props(d)}
        v = variants[name]
        print("   verus:", v["verus"]["status"], v["verus"].get("errors"), "| examples:",
              v["example_tests"].get("passed"), "/", v["example_tests"].get("failed"),
              "| props detected:", v["property_tests"].get("detected"), flush=True)
    bugs = []
    for b in BUGS:
        v = variants["only-" + b["id"]]
        ex_fail = v["example_tests"].get("failed", 0) > 0
        pr = v["property_tests"]
        bugs.append({
            "id": b["id"], "title": b["title"],
            "caught_by_example_tests": ex_fail,
            "caught_by_property_tests": bool(pr.get("detected")),
            "property_first_violating_case": min(pr["first_violating_case"].values()) if pr.get("first_violating_case") else (pr.get("first_panic_case")),
            "properties_violated": sorted(pr.get("violated_cases", {}).keys()),
            "caught_by_verus": v["verus"]["status"] == "rejected",
            "verus_violated_clauses": v["verus"].get("violated_clauses", []),
            "verus_other_obligations_failed": v["verus"].get("other_obligations_failed", []),
        })
    n = len(bugs)
    naive = variants["naive-v0"]
    summary = {
        "bugs_planted": n,
        "caught_by_example_tests": sum(b["caught_by_example_tests"] for b in bugs),
        "caught_by_property_tests": sum(b["caught_by_property_tests"] for b in bugs),
        "caught_by_verus": sum(b["caught_by_verus"] for b in bugs),
        "naive_v0_example_tests": {k: naive["example_tests"].get(k) for k in ("passed", "failed")},
        "naive_v0_verus": {k: naive["verus"].get(k) for k in ("status", "errors", "violated_clauses", "other_obligations_failed")},
        "reference_fixed_verus_status": variants["reference-fixed"]["verus"]["status"],
        "reference_fixed_property_detected": variants["reference-fixed"]["property_tests"].get("detected"),
        "reference_fixed_example_failed": variants["reference-fixed"]["example_tests"].get("failed"),
    }
    out = {"summary": summary, "bugs": bugs, "variants": variants}
    write(os.path.join(ROOT, "results", "baseline.json"), json.dumps(out, indent=2) + "\n")
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
