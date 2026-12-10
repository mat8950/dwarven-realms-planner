#!/usr/bin/env python3
"""Summarise a DRHitLog.jsonl (UE4SS mod DRHitLog) per test segment.

    python3 tools/validate/hitlog.py <DRHitLog.jsonl> [--seg N] [--fields]

The log is cut into segments by the Ctrl+F8 markers. For each segment and hooked function it gives
calls, calls per second, the classes of `self`, and for every numeric parameter field the sum and mean.
`--fields` also lists sample values of every parameter, to see which field holds the damage, the
causer or the crit flag on a new build.
"""

import argparse
import json
import sys
from collections import Counter, defaultdict


def flatten(prefix, value, out):
    if isinstance(value, dict):
        for k, v in value.items():
            flatten(f"{prefix}.{k}" if prefix else k, v, out)
    else:
        out[prefix] = value


def segments(path):
    seg, rows = 0, []
    with open(path, encoding="utf-8", errors="replace") as fh:
        for line in fh:
            line = line.strip()
            if not line:
                continue
            try:
                row = json.loads(line)
            except json.JSONDecodeError:
                continue
            if "mark" in row:
                yield seg, rows
                seg, rows = row["mark"], []
            elif "f" in row:
                rows.append(row)
    yield seg, rows


def per_instance(rs):
    """Normal play, no single-target test: every object-valued field ("Class Name") is grouped by class.
    Per class: live instances seen, calls per instance (a projectile or sigil actor instance = one spawn, so
    calls per instance = hits per spawn), distinct values of the other object fields per instance (targets hit
    per spawn), and the damage-like numeric fields summed per class (share of the total)."""
    obj_fields = set()
    rows = []
    for r in rs:
        flat = {}
        flatten("", r.get("p", {}), flat)
        flat["self"] = r.get("self", "")
        rows.append(flat)
        obj_fields.update(k for k, v in flat.items() if isinstance(v, str) and " " in v)
    dmg_keys = sorted({k for f in rows for k, v in f.items() if isinstance(v, (int, float)) and not isinstance(v, bool) and "amage" in k})
    for k in sorted(obj_fields):
        inst = defaultdict(list)
        for f in rows:
            v = f.get(k)
            if isinstance(v, str) and " " in v:
                inst[v].append(f)
        by_class = defaultdict(list)
        for name, fs in inst.items():
            by_class[name.split(" ")[0]].append(fs)
        if len(by_class) == 0 or all(len(v) == 1 and len(v[0]) == len(rows) for v in by_class.values()):
            continue
        print(f"  by {k}:")
        total = {d: sum(f.get(d, 0) or 0 for f in rows) for d in dmg_keys}
        for cls, groups in sorted(by_class.items(), key=lambda kv: -sum(len(g) for g in kv[1]))[:12]:
            calls = sum(len(g) for g in groups)
            others = [o for o in obj_fields if o != k]
            spread = []
            for o in others:
                per = [len({f.get(o) for f in g if isinstance(f.get(o), str)}) for g in groups]
                if any(per):
                    spread.append(f"{o} {sum(per) / len(per):.2f}/inst")
            share = []
            for d in dmg_keys:
                s = sum(f.get(d, 0) or 0 for g in groups for f in g)
                if total[d]:
                    share.append(f"{d} {s:.4g} ({100 * s / total[d]:.1f} %)")
            print(f"    {cls:<38} inst {len(groups):>5}  calls {calls:>6}  {calls / len(groups):.2f}/inst  " + "  ".join(spread[:3] + share[:2]))


def report(seg, rows, show_fields):
    if not rows:
        return
    t0, t1 = rows[0]["t"], rows[-1]["t"]
    span = max(t1 - t0, 1e-9)
    print(f"\n=== segment {seg}: {len(rows)} calls over {span:.2f} s ===")
    by_fn = defaultdict(list)
    for r in rows:
        by_fn[r["f"]].append(r)
    for fn, rs in sorted(by_fn.items(), key=lambda kv: -len(kv[1])):
        selves = Counter(r["self"].split(" ")[0] for r in rs)
        print(f"\n{fn}\n  calls {len(rs)}  ({len(rs) / span:.2f}/s)  self: " + ", ".join(f"{c} x{n}" for c, n in selves.most_common(6)))
        nums = defaultdict(list)
        objs = defaultdict(Counter)
        samples = defaultdict(list)
        for r in rs:
            flat = {}
            flatten("", r.get("p", {}), flat)
            for k, v in flat.items():
                if isinstance(v, bool):
                    objs[k][str(v)] += 1
                elif isinstance(v, (int, float)):
                    nums[k].append(v)
                elif isinstance(v, str):
                    objs[k][v.split(" ")[0]] += 1
                if show_fields and len(samples[k]) < 3:
                    samples[k].append(v)
        for k, vs in sorted(nums.items()):
            if any(vs):
                print(f"  {k:<40} sum {sum(vs):>16.6g}  mean {sum(vs) / len(vs):>14.6g}  max {max(vs):>14.6g}")
        for k, c in sorted(objs.items()):
            print(f"  {k:<40} " + ", ".join(f"{v} x{n}" for v, n in c.most_common(5)))
        per_instance(rs)
        if show_fields:
            for k, vs in sorted(samples.items()):
                print(f"    sample {k}: {vs}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("log")
    ap.add_argument("--seg", type=int)
    ap.add_argument("--fields", action="store_true")
    a = ap.parse_args()
    for seg, rows in segments(a.log):
        if a.seg is None or a.seg == seg:
            report(seg, rows, a.fields)


if __name__ == "__main__":
    sys.exit(main())
