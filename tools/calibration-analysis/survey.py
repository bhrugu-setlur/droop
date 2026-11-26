"""Replica-detector survey of one calibration attempt, archived or still running.

Usage:
  survey.py ATTEMPT_DIR [--native NATIVE_DIR] [--role ROLE] [--all] [--output FILE]

ATTEMPT_DIR holds invocations/ and, once archived, cases/. NATIVE_DIR holds
call-*/deck.cir and trace.raw; it defaults to ATTEMPT_DIR/native. For a running
attempt pass scratch/cell-current/LABEL with --native
scratch/cell-current-native-runs/LABEL; only conditions with all three level
records are read. Each condition has a compared run and two control runs;
--role selects which one is surveyed. With cases/, only invalid conditions are
surveyed unless --all is given.

For every wide primary cluster (span > 1 fs) it reports span, step count,
sign-alternation fraction, largest later step change, and whether it starts
within 10 fs of an input PWL time. Diagnosis only: reads evidence, writes only
the optional output file, and decides nothing about validity.
"""
import argparse, collections, glob, hashlib, json, os, re, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rawlib import W, np, primary_groups, read_raw

NEAR_S = 10e-15
WINDOW = (2e-9, 18e-9)
NAME = re.compile(r"event-(\d+)-(.+)-slew-(\d)-load-(\d)$")


def cluster_rows(deck, trace):
    text = open(deck).read()
    pwl = np.array(sorted({float(x) for m in re.findall(r"PWL\(([^)]*)\)", text) for x in m.split()[0::2]}))
    _, a = read_raw(trace)
    t, i = a[:, 0], a[:, 1]
    rows = []
    for s, e, ix in primary_groups(t, i, *WINDOW):
        if e - s <= W:
            continue
        d = np.array([i[j + 1] - i[j] for j in ix])
        rows.append({
            "start_ns": round(s * 1e9, 9),
            "span_fs": round((e - s) * 1e15, 2),
            "steps": len(ix),
            "alternation": round(float(np.mean(np.sign(d[1:]) != np.sign(d[:-1]))), 3) if len(d) > 2 else None,
            "max_later_step_uA": round(float(np.abs(d[1:]).max() * 1e6), 3) if len(d) > 1 else None,
            "near_input_corner": bool(len(pwl) and np.min(np.abs(pwl - s)) <= NEAR_S),
        })
    return rows


def main():
    p = argparse.ArgumentParser()
    p.add_argument("attempt")
    p.add_argument("--native")
    p.add_argument("--all", action="store_true")
    p.add_argument("--role", default="calibration",
                   help="calibration (the compared run), calibration_initial_control or calibration_final_control")
    p.add_argument("--output")
    args = p.parse_args()
    native = args.native or os.path.join(args.attempt, "native")
    decks = {}
    for d in glob.glob(os.path.join(native, "call-*")):
        if os.path.exists(os.path.join(d, "trace.raw")):
            decks[hashlib.sha256(open(os.path.join(d, "deck.cir"), "rb").read()).hexdigest()] = d
    cases = {}
    for f in glob.glob(os.path.join(args.attempt, "cases", "case-*.json")):
        c = json.load(open(f))["case"]
        k = c["case_id"]
        reasons = [x["reason"] for x in c.get("failures") or []]
        cases[(k["event"], k["slew_index"], k["load_index"])] = (c["state"], reasons)
    out = []
    for cdir in sorted(glob.glob(os.path.join(args.attempt, "invocations", "calibration", "event-*"))):
        m = NAME.match(os.path.basename(cdir))
        if m[2] != args.role:
            continue
        key = (int(m[1]), int(m[3]), int(m[4]))
        state, reasons = cases.get(key, (None, []))
        if cases and state != "invalid" and not args.all:
            continue
        levels = []
        for lv in range(3):
            rec = os.path.join(cdir, f"level-{lv}.json")
            d = decks.get(json.load(open(rec))["deck_sha256"]) if os.path.exists(rec) else None
            levels.append(cluster_rows(os.path.join(d, "deck.cir"), os.path.join(d, "trace.raw")) if d else None)
        if not cases and None in levels:
            continue
        near = sum(r["near_input_corner"] for lv in levels if lv for r in lv)
        far = sum(not r["near_input_corner"] for lv in levels if lv for r in lv)
        where = "none" if not near + far else "away only" if not near else "corner" if not far else "both"
        out.append({"event": key[0], "role": m[2], "slew": key[1], "load": key[2], "state": state,
                    "reasons": reasons, "wide_cluster_location": where, "levels": levels})
    summary = {
        "conditions": len(out),
        "states": dict(collections.Counter(str(r["state"]) for r in out)),
        "wide_cluster_location": dict(collections.Counter(r["wide_cluster_location"] for r in out)),
    }
    print(json.dumps(summary, indent=1))
    if args.output:
        with open(args.output, "w") as f:
            json.dump({"summary": summary, "conditions": out}, f, indent=1)


if __name__ == "__main__":
    main()
