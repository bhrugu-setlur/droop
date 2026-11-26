"""Summarize the terminal case records of one archived calibration attempt.

Usage:
  summarize.py ARCHIVE [--compare OTHER_ARCHIVE] [--output FILE]

Counts conditions by state, by failure kind (reason text with numbers removed)
and by cell. With --compare, cross-tabulates each condition's state in both
archives, which shows what an integration-method or rule change moved. Reads
case records only; writes only the optional output file.
"""
import argparse, collections, glob, json, os, re

MANIFEST = "fixtures/cell-current/input-manifest-r2-calibration.json"


def load(archive):
    cases = {}
    for f in glob.glob(os.path.join(archive, "cases", "case-*.json")):
        c = json.load(open(f))["case"]
        k = c["case_id"]
        cases[(k["event"], k["slew_index"], k["load_index"])] = c
    return cases


def kind(reason):
    # Keep the rule text; drop measured values so equal failure kinds group together.
    text = reason.split(": ")[-1]
    return re.sub(r"-?\d+(\.\d+)?(e-?\d+)?", "#", text)[:90]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("archive")
    p.add_argument("--compare")
    p.add_argument("--output")
    args = p.parse_args()
    cells = {e["id"]: e["cell"].removeprefix("sky130_fd_sc_hd__") for e in json.load(open(MANIFEST))["events"]}
    cases = load(args.archive)
    states = collections.Counter(c["state"] for c in cases.values())
    kinds = collections.Counter(kind(f["reason"]) for c in cases.values() for f in c.get("failures") or [])
    # Process failures (such as child timeouts) leave an invalid case with no comparison failure.
    kinds["invalid without a comparison failure (process failure)"] = sum(
        c["state"] == "invalid" and not c.get("failures") for c in cases.values())
    by_cell = collections.defaultdict(collections.Counter)
    for (event, _, _), c in cases.items():
        by_cell[cells[event]][c["state"]] += 1
    result = {
        "case_records": len(cases),
        "states": dict(states),
        "failure_kinds": dict(kinds.most_common()),
        "by_cell": {k: dict(v) for k, v in sorted(by_cell.items())},
    }
    if args.compare:
        other = load(args.compare)
        cross = collections.Counter()
        for key in sorted(set(cases) | set(other)):
            a = cases[key]["state"] if key in cases else "not run"
            b = other[key]["state"] if key in other else "not run"
            cross[f"{a} here / {b} there"] += 1
        result["compared_with"] = os.path.basename(os.path.normpath(args.compare))
        result["state_cross_tab"] = dict(cross.most_common())
    print(json.dumps(result, indent=1))
    if args.output:
        with open(args.output, "w") as f:
            json.dump(result, f, indent=1)


if __name__ == "__main__":
    main()
