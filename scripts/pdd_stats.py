#!/usr/bin/env python3
"""PDD evidence pipeline: runs real tools and writes results/*.json.

Subcommands: verify | bench | tests | summary | receipt | docs
Nothing here fabricates numbers: every figure comes from a tool run or a
static count over the repository sources.
"""
import datetime, glob, json, os, re, statistics, subprocess, sys, time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
RES = os.path.join(ROOT, "results")
VERUS = os.environ.get("VERUS", "verus")


# ------------------------------------------------------------------ helpers
def read(p):
    with open(p, newline="") as f:
        return f.read().replace("\r\n", "\n")


def write_json(name, obj):
    os.makedirs(RES, exist_ok=True)
    with open(os.path.join(RES, name), "w", newline="\n") as f:
        json.dump(obj, f, indent=2)
        f.write("\n")


def load_json(name):
    p = os.path.join(RES, name)
    return json.load(open(p)) if os.path.exists(p) else None


def sh(cmd, **kw):
    return subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, **kw)


def verus_version():
    p = sh([VERUS, "--version"])
    m = re.search(r"Version:\s*(\S+)", p.stdout + p.stderr)
    return m.group(1) if m else "unknown"


def touch(path):
    os.utime(path, None)


VRES = re.compile(r"verification results:: (\d+) verified, (\d+) errors")


# ------------------------------------------------------------------- verify
def direct_verus(extra=("--output-json", "--time-expanded")):
    t0 = time.perf_counter()
    p = sh([VERUS, "--crate-type=lib", "--triggers-mode", "silent", *extra, "verified/src/lib.rs"])
    wall = time.perf_counter() - t0
    return p, wall


def cmd_verify():
    # (1) the official integration: cargo-verus verifies the crate used by the backend.
    touch(os.path.join(ROOT, "verified", "src", "lib.rs"))
    t0 = time.perf_counter()
    p = sh(["cargo", "verus", "focus", "-p", "verified", "--", "--triggers-mode", "silent"])
    cargo_wall = time.perf_counter() - t0
    out = p.stdout + p.stderr
    m = VRES.search(out)
    if p.returncode != 0 or not m or int(m.group(2)) != 0:
        print(out)
        sys.exit("cargo verus focus FAILED")
    cargo = {"verified": int(m.group(1)), "errors": int(m.group(2)), "wall_seconds": round(cargo_wall, 2)}
    # (2) direct verus run for machine-readable timing and per-function detail.
    p, wall = direct_verus()
    try:
        d = json.loads(p.stdout)
    except Exception:
        print(p.stdout, p.stderr)
        sys.exit("verus --output-json produced no JSON")
    vr = d["verification-results"]
    t = d["times-ms"]
    funcs = []
    for mod in t.get("smt", {}).get("smt-run-module-times", []):
        for f in mod.get("function-breakdown", []):
            if f["function"].startswith("lib::"):
                funcs.append({"function": f["function"][5:], "mode": f.get("mode:", f.get("mode")),
                              "ms": f["time"], "success": f["success"]})
    funcs.sort(key=lambda x: x["function"])
    out_obj = {
        "verus_version": verus_version(),
        "cargo_verus_focus": cargo,
        "direct": {
            "verified_items": vr["verified"], "errors": vr["errors"],
            "total_ms": t["total"], "verification_ms": t["verification"]["total"],
            "smt_run_ms": t["smt"]["smt-run"], "wall_seconds": round(wall, 3),
        },
        "functions": funcs,
        "by_mode": {m: sum(1 for f in funcs if f["mode"] == m and f["success"]) for m in sorted({f["mode"] for f in funcs})},
    }
    write_json("verify.json", out_obj)
    print(json.dumps({k: out_obj[k] for k in ("verus_version", "cargo_verus_focus", "direct", "by_mode")}, indent=2))
    if vr["errors"]:
        sys.exit("verification errors")


def stats(xs):
    return {"mean": round(statistics.mean(xs), 4), "stdev": round(statistics.stdev(xs), 4) if len(xs) > 1 else 0.0,
            "min": round(min(xs), 4), "max": round(max(xs), 4)}


def cmd_bench():
    n = int(os.environ.get("BENCH_RUNS", "10"))
    ncargo = int(os.environ.get("BENCH_CARGO_RUNS", "3"))
    wall, total, verif, smt = [], [], [], []
    for i in range(n):
        p, w = direct_verus(("--output-json", "--time"))
        d = json.loads(p.stdout)
        if d["verification-results"]["errors"]:
            sys.exit("verification failed during bench")
        t = d["times-ms"]
        wall.append(w)
        total.append(t["total"] / 1000)
        verif.append(t["verification"]["total"] / 1000)
        smt.append(t["smt"]["smt-run"] / 1000)
        print(f"run {i+1}/{n}: wall {w:.2f}s verus-total {t['total']}ms", flush=True)
    cargo = []
    for i in range(ncargo):
        touch(os.path.join(ROOT, "verified", "src", "lib.rs"))
        t0 = time.perf_counter()
        p = sh(["cargo", "verus", "focus", "-p", "verified", "--", "--triggers-mode", "silent"])
        if p.returncode != 0:
            sys.exit("cargo verus failed during bench")
        cargo.append(time.perf_counter() - t0)
        print(f"cargo-verus run {i+1}/{ncargo}: {cargo[-1]:.1f}s", flush=True)
    out = {
        "verus_version": verus_version(), "runs": n,
        "direct_verus_wall_seconds": stats(wall),
        "verus_reported_total_seconds": stats(total),
        "verus_reported_verification_seconds": stats(verif),
        "verus_reported_smt_run_seconds": stats(smt),
        "samples_wall_seconds": [round(x, 3) for x in wall],
        "cargo_verus_focus": {"runs": ncargo, **(stats(cargo) if cargo else {}), "samples_seconds": [round(x, 2) for x in cargo]},
        "note": "direct = verus on verified/src/lib.rs with the bundled vstd; cargo_verus_focus = official integration (includes cargo overhead, source touched before every run).",
    }
    write_json("verify-times.json", out)
    print(json.dumps(out, indent=2))


# -------------------------------------------------------------------- tests
TEST_LINE = re.compile(r"^test (\S+) \.\.\. (ok|FAILED|ignored)", re.M)
CASES = re.compile(r"PROPTEST_CASES_EXECUTED (\S+)=(\d+)")

TEST_GROUPS = [
    ("unit (trusted wrappers, Given/When/Then)", ["cargo", "test", "-p", "backend", "--lib"]),
    ("integration (HTTP API)", ["cargo", "test", "-p", "backend", "--test", "api"]),
    ("unit (verified core, executed)", ["cargo", "test", "-p", "verified", "--test", "examples"]),
    ("property (verified core)", ["cargo", "test", "-p", "verified", "--test", "properties", "--", "--nocapture", "--test-threads=1"]),
    ("property (full pipeline)", ["cargo", "test", "-p", "backend", "--test", "pipeline_properties", "--", "--nocapture", "--test-threads=1"]),
    ("baseline example suite (naive v0)", ["cargo", "test", "-p", "baseline", "--test", "example_tests"]),
]


def cmd_tests():
    groups, all_names, cases = [], {}, {}
    for name, cmd in TEST_GROUPS:
        p = sh(cmd)
        out = p.stdout + p.stderr
        tests = [(n, s) for n, s in TEST_LINE.findall(out) if not n.split("::")[-1].startswith("zz_")]
        for n, s in tests:
            all_names[n.split("::")[-1]] = s
        for k, v in CASES.findall(out):
            cases[k] = int(v)
        groups.append({"kind": name, "passed": sum(1 for _, s in tests if s == "ok"),
                       "failed": sum(1 for _, s in tests if s == "FAILED"),
                       "total": len(tests), "command": " ".join(cmd[:6])})
        print(name, groups[-1]["passed"], "passed", groups[-1]["failed"], "failed", flush=True)
    # frontend unit tests (node:test), when node is available
    try:
        node = sh(["node", "--test", "--test-reporter=tap", "frontend/tests/"])
        nout = node.stdout + node.stderr
    except FileNotFoundError:
        nout = ""
    mp, mf = re.search(r"^# pass (\d+)", nout, re.M), re.search(r"^# fail (\d+)", nout, re.M)
    if mp:
        for status, n in re.findall(r"^\s*(ok|not ok) \d+ - (.+?)\s*$", nout, re.M):
            all_names[n.strip()] = "ok" if status == "ok" else "FAILED"
        groups.append({"kind": "unit (frontend, node:test)", "passed": int(mp.group(1)), "failed": int(mf.group(1)),
                       "total": int(mp.group(1)) + int(mf.group(1)), "command": "node --test frontend/tests/"})
        print("frontend", groups[-1]["passed"], "passed", groups[-1]["failed"], "failed", flush=True)
    out = {
        "groups": groups,
        "totals": {"passed": sum(g["passed"] for g in groups), "failed": sum(g["failed"] for g in groups)},
        "proptest_cases_executed": cases,
        "proptest_cases_total": sum(cases.values()),
        "test_status": all_names,
    }
    write_json("tests.json", out)
    if out["totals"]["failed"]:
        sys.exit("some tests failed")


# ---------------------------------------------------------- static analysis
VERIFIED_FILES = ["model.rs", "ops.rs", "handler.rs"]
TAG = re.compile(r"//\s*\[([A-Z]+\d+)\]")
TRAIT_FNS = {"authenticate", "now", "next_entry_id", "load", "persist"}


def strip_comment(l):
    i = l.find("//")
    return l if i < 0 else l[:i]


def clause_count(region):
    text = " ".join(strip_comment(l) for l in region)
    text = re.sub(r"(forall|exists)\s*\|[^|]*\|", r"\1|", text)
    depth, cur, n = 0, "", 0
    for ch in text:
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        if ch == "," and depth == 0:
            if cur.strip():
                n += 1
            cur = ""
        else:
            cur += ch
    if cur.strip():
        n += 1
    return n


def contract_stats():
    ens_proved = ens_assumed = req_proved = req_assumed = 0
    per_fn = []
    for fn in VERIFIED_FILES:
        lines = read(os.path.join(ROOT, "verified", "src", fn)).split("\n")
        cur_fn = None
        i = 0
        while i < len(lines):
            m = re.search(r"\bfn (\w+)", lines[i])
            if m and not lines[i].strip().startswith("//"):
                cur_fn = m.group(1)
            kw = re.match(r"^\s*(requires|ensures)\s*$", lines[i])
            if kw:
                j = i + 1
                region = []
                while j < len(lines):
                    s = lines[j].strip()
                    if s in ("{", ";", "ensures", "decreases", "requires") or s.startswith("decreases"):
                        break
                    region.append(lines[j])
                    j += 1
                n = clause_count(region)
                assumed = fn == "handler.rs" and cur_fn in TRAIT_FNS
                if kw.group(1) == "ensures":
                    if assumed:
                        ens_assumed += n
                    else:
                        ens_proved += n
                else:
                    if assumed:
                        req_assumed += n
                    else:
                        req_proved += n
                per_fn.append({"file": fn, "fn": cur_fn, "kind": kw.group(1), "clauses": n, "assumed": assumed})
                i = j
                continue
            i += 1
    return {"ensures_proved": ens_proved, "ensures_assumed_trusted": ens_assumed,
            "requires_proved": req_proved, "requires_assumed_trusted": req_assumed, "per_function": per_fn}


def is_code(l):
    s = l.strip()
    return bool(s) and not s.startswith("//")


def loc_text(text):
    return sum(1 for l in text.split("\n") if is_code(l))


def split_tests(text):
    i = text.find("#[cfg(test)]")
    return (text[:i], text[i:]) if i >= 0 else (text, "")


def classify_verified(text):
    """Heuristic split of verified source LOC into spec / proof / exec / types."""
    res = {"spec": 0, "proof": 0, "exec": 0, "types": 0}
    in_verus = False
    mode = None
    sub = None
    proof_indent = None
    for l in text.split("\n"):
        s = l.strip()
        if s.startswith("verus! {"):
            in_verus = True
            continue
        if s.startswith("} // verus!"):
            in_verus = False
            continue
        if not in_verus or not is_code(l):
            continue
        indent = len(l) - len(l.lstrip())
        if indent == 0:
            if re.match(r"^(pub )?((open|closed) )?spec fn", s):
                mode, sub = "spec", None
            elif re.match(r"^(pub )?proof fn", s):
                mode, sub = "proof", None
            elif re.match(r"^(pub )?fn ", s):
                mode, sub = "exec", "sig"
            elif s.startswith("pub trait"):
                mode = "trait"
            elif s == "}" and mode == "trait":
                res["spec"] += 1
                mode = None
                continue
            elif re.match(r"^(#\[derive|pub struct|pub enum|pub ghost struct|impl|pub const)", s):
                mode = "types"
            elif s == "}" and mode in ("spec", "proof", "exec", "types"):
                res[mode] += 1
                mode, sub = None, None
                continue
        if mode == "trait":
            res["spec"] += 1
        elif mode in ("types", "spec", "proof"):
            res[mode] += 1
        elif mode == "exec":
            if sub == "sig" and s in ("requires", "ensures"):
                sub = "contract"
            if sub == "contract" and indent == 0 and s == "{":
                sub = "body"
                res["exec"] += 1
                continue
            if sub == "body":
                if proof_indent is not None:
                    res["proof"] += 1
                    if indent == proof_indent and s == "}":
                        proof_indent = None
                    continue
                if s == "proof {":
                    proof_indent = indent
                    res["proof"] += 1
                    continue
                res["exec"] += 1
            elif sub == "contract":
                res["spec"] += 1
            else:
                res["exec"] += 1
    return res


def files(*patterns):
    out = []
    for p in patterns:
        out += glob.glob(os.path.join(ROOT, p), recursive=True)
    return sorted(set(f for f in out if os.path.isfile(f) and "/target/" not in f.replace("\\", "/")))


def loc_report():
    vsrc = {fn: read(os.path.join(ROOT, "verified", "src", fn)) for fn in VERIFIED_FILES}
    cls = {"spec": 0, "proof": 0, "exec": 0, "types": 0}
    for t in vsrc.values():
        for k, v in classify_verified(t).items():
            cls[k] += v
    verified_total = sum(loc_text(t) for t in vsrc.values()) + loc_text(read(os.path.join(ROOT, "verified/src/lib.rs")))
    trusted_code = trusted_tests = 0
    for f in files("backend/src/trusted/*.rs"):
        code, tests = split_tests(read(f))
        trusted_code += loc_text(code)
        trusted_tests += loc_text(tests)
    glue = sum(loc_text(read(f)) for f in files("backend/src/*.rs"))
    frontend = sum(loc_text(read(f)) for f in files("frontend/*.html", "frontend/css/*.css", "frontend/js/*.js", "frontend/*.css", "frontend/*.js"))
    tests_loc = sum(loc_text(read(f)) for f in files("verified/tests/**/*.rs", "backend/tests/*.rs", "baseline/tests/*.rs", "frontend/tests/*.js")) + trusted_tests
    baseline_loc = sum(loc_text(read(f)) for f in files("baseline/src/*.rs"))
    tooling = sum(loc_text(read(f)) for f in files("scripts/*.py", "scripts/*.sh", ".github/workflows/*.yml"))
    comp = {
        "verified_core": {"loc": verified_total, "breakdown_heuristic": cls, "role": "proved by Verus (spec+proof+exec)"},
        "trusted_shell_tcb": {"loc": trusted_code, "role": "assumed by Verus, covered by tests (trust cards)"},
        "untrusted_glue_backend": {"loc": glue, "role": "routes/main/seed: no money logic"},
        "frontend": {"loc": frontend, "role": "vanilla HTML/CSS/JS"},
        "tests": {"loc": tests_loc, "role": "unit + integration + property tests"},
        "baseline_naive": {"loc": baseline_loc, "role": "naive v0, evaluation only"},
        "tooling_ci": {"loc": tooling, "role": "scripts and workflows"},
    }
    total = sum(c["loc"] for c in comp.values())
    backend_logic = verified_total + trusted_code + glue
    return {"components": comp, "total": total,
            "verified_share_of_backend_code_pct": round(100 * verified_total / backend_logic, 1),
            "method": "non-blank, non-comment lines; trusted-shell inline tests counted under tests"}


def clause_locations():
    locs = {}
    for fn in ("ops.rs", "handler.rs"):
        for i, l in enumerate(read(os.path.join(ROOT, "verified", "src", fn)).split("\n"), 1):
            m = TAG.search(l)
            if m:
                locs[m.group(1)] = f"verified/src/{fn}:{i + 1}"
    return locs


def count_items():
    allsrc = "\n".join(read(os.path.join(ROOT, "verified", "src", f)) for f in VERIFIED_FILES)
    return {
        "lemmas": len(re.findall(r"^\s*pub proof fn lemma_", allsrc, re.M)),
        "spec_fns": len(re.findall(r"^\s*pub (?:open |closed )?spec fn ", allsrc, re.M)),
        "exec_fns_verified": len(re.findall(r"^pub fn ", allsrc, re.M)),
    }


def cmd_summary():
    verify = load_json("verify.json") or {}
    times = load_json("verify-times.json") or {}
    mut = load_json("mutation.json") or {}
    base = load_json("baseline.json") or {}
    tests = load_json("tests.json") or {}
    req = json.load(open(os.path.join(ROOT, "docs", "pdd", "requirements.json")))
    cs = contract_stats()
    items = count_items()
    ms = mut.get("summary", {})
    bs = base.get("summary", {})
    summary = {
        "generated_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "verus_version": verify.get("verus_version"),
        "specification": {
            "ensures_clauses_proved": cs["ensures_proved"],
            "requires_clauses_proved": cs["requires_proved"],
            "ensures_clauses_assumed_in_trusted_env_contract": cs["ensures_assumed_trusted"],
            "requires_clauses_assumed": cs["requires_assumed_trusted"],
            "lemmas": items["lemmas"],
            "spec_functions": items["spec_fns"],
            "exec_functions_with_contracts": items["exec_fns_verified"],
        },
        "verification": {
            "verus_reported_verified_items": verify.get("direct", {}).get("verified_items"),
            "verified_functions_in_crate_by_mode": verify.get("by_mode"),
            "errors": verify.get("direct", {}).get("errors"),
            "cargo_verus_focus": verify.get("cargo_verus_focus"),
        },
        "trusted": {"trust_cards": len(req["trust_cards"]), "env_contract_methods": len(TRAIT_FNS),
                    "cards": [c["id"] for c in req["trust_cards"]]},
        "loc": loc_report(),
        "verification_time": {k: times.get(k) for k in ("runs", "direct_verus_wall_seconds", "verus_reported_total_seconds",
                                                        "verus_reported_verification_seconds", "cargo_verus_focus")},
        "mutation": {k: ms.get(k) for k in ("mutants_total", "killed", "survived", "invalid", "mutation_score",
                                             "clauses_total", "clauses_with_an_observed_violation")},
        "tests": {"by_kind": tests.get("groups"), "totals": tests.get("totals"),
                  "proptest_cases_executed": tests.get("proptest_cases_executed"),
                  "proptest_cases_total": tests.get("proptest_cases_total")},
        "baseline": {k: bs.get(k) for k in ("bugs_planted", "caught_by_example_tests", "caught_by_property_tests", "caught_by_verus",
                                            "naive_v0_example_tests", "reference_fixed_verus_status")},
        "requirements": {"total": len(req["requirements"]),
                         "formal": sum(1 for r in req["requirements"] if r["kind"] == "formal"),
                         "empirical": sum(1 for r in req["requirements"] if r["kind"] == "empirical")},
    }
    write_json("summary.json", summary)
    print(json.dumps(summary, indent=2))


# ------------------------------------------------------------------ receipt
def cmd_receipt():
    verify = load_json("verify.json")
    mut = load_json("mutation.json")
    tests = load_json("tests.json")
    times = load_json("verify-times.json")
    base = load_json("baseline.json")
    summ = load_json("summary.json")
    if not all([verify, mut, tests]):
        sys.exit("run verify, mutate and tests first")
    req = json.load(open(os.path.join(ROOT, "docs", "pdd", "requirements.json")))
    locs = clause_locations()
    status_of = tests["test_status"]
    killed = [m for m in mut["mutants"] if m["status"] == "killed"]
    verify_ok = verify["direct"]["errors"] == 0
    out_reqs = []
    problems = []
    for r in req["requirements"]:
        missing = [t for t in r["tests"] if t not in status_of]
        failing = [t for t in r["tests"] if status_of.get(t) == "FAILED"]
        if missing:
            problems.append(f"{r['id']}: tests not found {missing}")
        for c in r["clauses"]:
            if c not in locs:
                problems.append(f"{r['id']}: clause {c} not found in sources")
        muts = sorted({m["id"] for m in killed if set(r["clauses"]) & (set(m["targets"]) | set(m["violated_clauses"]))})
        if r["kind"] == "formal":
            ok = verify_ok and not failing and not missing and all(any(c in m["violated_clauses"] for m in killed) for c in r["clauses"])
            st = "FORMALLY VERIFIED" if ok else "FAILED"
        else:
            ok = not failing and not missing
            st = "EMPIRICALLY TESTED" if ok else "FAILED"
        out_reqs.append({
            "id": r["id"], "title": r["title"], "statement": r["statement"], "status": st,
            "clauses": [{"id": c, "location": locs.get(c)} for c in r["clauses"]],
            "tests": [{"name": t, "result": status_of.get(t, "missing")} for t in r["tests"]],
            "mutants_killed": muts,
            "depends_on_trusted": r["trusted"],
        })
    if problems:
        sys.exit("receipt traceability problems:\n" + "\n".join(problems))
    cards = []
    for c in req["trust_cards"]:
        tt = sorted({t["name"] for r in out_reqs if c["id"] in r["depends_on_trusted"] and r["status"] == "EMPIRICALLY TESTED" for t in r["tests"]})
        cards.append({"id": c["id"], "name": c["name"], "status": "TESTED" if tt and all(status_of.get(t) == "ok" for t in tt) else "UNTESTED",
                      "tests": tt})
    receipt = {
        "title": "PDD receipt - verified-transfers",
        "generated_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "verus_version": verify["verus_version"],
        "verification": {"verified_items": verify["direct"]["verified_items"], "errors": verify["direct"]["errors"],
                         "time_ms": verify["direct"]["total_ms"],
                         "mean_seconds": (times or {}).get("verus_reported_total_seconds", {}).get("mean"),
                         "stdev_seconds": (times or {}).get("verus_reported_total_seconds", {}).get("stdev")},
        "mutation": mut["summary"],
        "counts": {"formally_verified": sum(1 for r in out_reqs if r["status"] == "FORMALLY VERIFIED"),
                   "empirically_tested": sum(1 for r in out_reqs if r["status"] == "EMPIRICALLY TESTED"),
                   "failed": sum(1 for r in out_reqs if r["status"] == "FAILED")},
        "requirements": out_reqs,
        "trusted_pieces": cards,
        "tests": {"totals": tests["totals"], "proptest_cases_total": tests["proptest_cases_total"]},
        "baseline": (base or {}).get("summary"),
        "stats": summ,
        "assumptions": "Formal results hold under the contracts of the trusted Env (docs/pdd/05-trust-cards.md); those are tested, not proved.",
    }
    write_json("receipt.json", receipt)
    print(json.dumps(receipt["counts"]), "->", os.path.join(RES, "receipt.json"))
    if receipt["counts"]["failed"]:
        sys.exit("receipt contains FAILED requirements")


# --------------------------------------------------------------------- docs
def replace_block(path, name, body):
    text = read(path)
    b, e = f"<!-- GENERATED:{name}:BEGIN -->", f"<!-- GENERATED:{name}:END -->"
    if b not in text:
        print(f"warning: marker {name} missing in {path}")
        return
    i, j = text.index(b) + len(b), text.index(e)
    with open(path, "w", newline="\n") as f:
        f.write(text[:i] + "\n" + body.strip("\n") + "\n" + text[j:])


def cmd_docs():
    receipt = load_json("receipt.json")
    mut = load_json("mutation.json")
    base = load_json("baseline.json")
    tests = load_json("tests.json")
    d = os.path.join(ROOT, "docs", "pdd")
    # 03 intent map table
    rows = ["| Req | Estado | Cláusulas ensures (archivo:línea) | Pruebas | Mutantes que la matan |", "|---|---|---|---|---|"]
    for r in receipt["requirements"]:
        cl = "<br>".join(f"`{c['id']}` {c['location']}" for c in r["clauses"]) or "— (confianza TCB)"
        ts = "<br>".join(f"`{t['name']}`" for t in r["tests"])
        rows.append(f"| **{r['id']}** | {r['status']} | {cl} | {ts} | {', '.join(r['mutants_killed']) or '—'} |")
    replace_block(os.path.join(d, "03-intent-map.md"), "intent-map", "\n".join(rows))
    # 08 mutation
    s = mut["summary"]
    lines = [f"- Mutantes plantados: **{s['mutants_total']}**; muertos (Verus rechaza): **{s['killed']}**; sobrevivientes: **{s['survived']}**; inválidos: **{s['invalid']}**.",
             f"- Puntaje de mutación: **{s['mutation_score']*100:.1f} %**. Cláusulas `ensures` con al menos una violación observada: **{s['clauses_with_an_observed_violation']}/{s['clauses_total']}**.",
             "", "| Mutante | Bug plantado | Cláusulas objetivo | Violadas (observado) | Otros rechazos de Verus | Resultado |", "|---|---|---|---|---|---|"]
    for m in mut["mutants"]:
        other = ", ".join(k for k in m["error_kinds"] if not k.startswith("postcondition")) or "—"
        lines.append(f"| {m['id']} | {m['description']} | {', '.join(m['targets'])} | {', '.join(m['violated_clauses']) or '—'} | {other} | {m['status']} |")
    lines += ["", "Cobertura por cláusula:", "", "| Cláusula | Mutantes que violan la cláusula |", "|---|---|"]
    for c, v in mut["clause_coverage"].items():
        lines.append(f"| `{c}` | {', '.join(v['observed_violated_by'])} |")
    replace_block(os.path.join(d, "08-mutation-report.md"), "mutation", "\n".join(lines))
    # 10 before/after
    bs = base["summary"]
    yn = lambda b: "SÍ" if b else "no"
    ntot = bs["naive_v0_example_tests"]["passed"] + bs["naive_v0_example_tests"]["failed"]
    l2 = [f"- `naive v0` (los 7 bugs juntos) pasa **{bs['naive_v0_example_tests']['passed']}/{ntot}** pruebas de ejemplo.",
          f"- Verus rechaza `naive v0` (cláusulas violadas: {', '.join(bs['naive_v0_verus']['violated_clauses'])}; otras obligaciones: {', '.join(bs['naive_v0_verus']['other_obligations_failed']) or '—'}).",
          f"- La variante corregida (`reference-fixed`) es **{bs['reference_fixed_verus_status']}** por Verus y no viola ninguna propiedad.", "",
          "| Bug | Descripción | Pruebas de ejemplo | Pruebas de propiedades (10 000 casos) | Verus | Cláusulas violadas / obligación |", "|---|---|---|---|---|---|"]
    for b in base["bugs"]:
        extra = ", ".join(b["verus_violated_clauses"] + b["verus_other_obligations_failed"]) or "—"
        pr = yn(b["caught_by_property_tests"]) + (f" (caso {b['property_first_violating_case']})" if b["property_first_violating_case"] else "")
        l2.append(f"| {b['id']} | {b['title']} | {yn(b['caught_by_example_tests'])} | {pr} | {yn(b['caught_by_verus'])} | {extra} |")
    l2 += ["", f"**Totales:** pruebas de ejemplo {bs['caught_by_example_tests']}/{bs['bugs_planted']}, propiedades {bs['caught_by_property_tests']}/{bs['bugs_planted']}, Verus {bs['caught_by_verus']}/{bs['bugs_planted']}."]
    replace_block(os.path.join(d, "10-before-after.md"), "before-after", "\n".join(l2))
    # 09 receipt (fully generated)
    c = receipt["counts"]
    v = receipt["verification"]
    out = ["# 09 - Recibo PDD (`pdd-ship`)", "",
           "> Generado automáticamente por `scripts/pdd_stats.py docs` a partir de ejecuciones reales. No editar a mano.", "",
           f"**Rama:** `pdd/verified-transfers`  |  **Verus:** `{receipt['verus_version']}`  |  **Generado:** {receipt['generated_at']}", "",
           "## Resumen", "",
           f"- Requisitos **formalmente verificados**: {c['formally_verified']}",
           f"- Requisitos **probados empíricamente**: {c['empirically_tested']}",
           f"- Requisitos fallidos: {c['failed']}",
           f"- Verus: {v['verified_items']} ítems verificados, {v['errors']} errores; {v['time_ms']} ms (una ejecución); media {v['mean_seconds']} s, desv. est. {v['stdev_seconds']} s (tiempo total reportado por Verus, 10 ejecuciones).",
           f"- Mutación: {s['killed']}/{s['mutants_total']} mutantes muertos ({s['mutation_score']*100:.1f} %), {s['clauses_with_an_observed_violation']}/{s['clauses_total']} cláusulas con violación observada.",
           f"- Pruebas: {tests['totals']['passed']} pasan, {tests['totals']['failed']} fallan; {tests['proptest_cases_total']} casos de proptest ejecutados.", "",
           "## Requisitos", "", "| Req | Título | Estado | Depende de (TCB) |", "|---|---|---|---|"]
    for r in receipt["requirements"]:
        out.append(f"| {r['id']} | {r['title']} | **{r['status']}** | {', '.join(r['depends_on_trusted']) or '—'} |")
    out += ["", "## Piezas de confianza (TCB)", "", "| Tarjeta | Pieza | Estado | Pruebas |", "|---|---|---|---|"]
    for t in receipt["trusted_pieces"]:
        out.append(f"| {t['id']} | {t['name']} | {t['status']} | {len(t['tests'])} pruebas |")
    out += ["", "## Supuestos y límites", "",
            "- Los resultados formales valen **bajo los contratos del entorno confiable** (`Env`): sesión, reloj, ids, SQLite atómico. Esos contratos se prueban, no se demuestran.",
            "- La interfaz web (HTML/CSS/JS) no está verificada ni cubierta por pruebas de extremo a extremo automatizadas; solo la lógica pura de formato de montos tiene pruebas unitarias.",
            "- Las contraseñas de demostración usan SHA-256 con sal: no es almacenamiento apto para producción.",
            "- El saldo máximo es `i64::MAX` centavos (límite del almacén), decisión registrada en `02-decisions.md`."]
    with open(os.path.join(d, "09-receipt.md"), "w", newline="\n") as f:
        f.write("\n".join(out) + "\n")
    print("docs updated")


if __name__ == "__main__":
    cmds = {"verify": cmd_verify, "bench": cmd_bench, "tests": cmd_tests, "summary": cmd_summary, "receipt": cmd_receipt, "docs": cmd_docs}
    if len(sys.argv) < 2 or sys.argv[1] not in cmds:
        sys.exit("usage: pdd_stats.py {" + "|".join(cmds) + "}")
    cmds[sys.argv[1]]()
