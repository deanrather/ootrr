"""Build data/enemy_fit.json, the Enemy randomizer's spot index (format 2).

The fit itself is no longer in this file: what a kind needs is in data/enemy_kinds.json (needs, anchors,
enters_voids) and what a spot offers is in data/enemy_placements.json (offers, has_voids). This file only says,
for each placed enemy outside the dream world, which map file holds it (the child and adult files of one map
share hashes), its kind there and how far its nearest placed enemy stands.

Input, one of (derived numbers only, no game files):
  --space  placement-space.json (per placed enemy: map, hash_hex, kind, neighbours.nearest, dream_or_gallery)
  --table  an older data/enemy_fit.json (format 1 or 2): its spot rows are kept, the fit numbers dropped
Output: --out data/enemy_fit.json

Run: python -I tools/enemy_fit.py (--space <placement-space.json> | --table data/enemy_fit.json) --out data/enemy_fit.json
"""

import argparse
import json
import os
import sys

FORMAT = 2
NOTE = (
    "Spot index only, written by tools/enemy_fit.py. One row per placed enemy outside the dream world, keyed by the map file "
    "that holds it and its hash: its kind there and the distance to the nearest placed enemy (null = none measured). "
    "What a kind needs and what a spot offers are in enemy_kinds.json and enemy_placements.json."
)


def r2(v):
    return None if v is None else round(float(v), 2)


def log(msg):
    print(f"enemy_fit: {msg}", flush=True)


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def from_space(space):
    out = []
    for x in space:
        if x.get("dream_or_gallery"):
            continue
        n = x.get("neighbours") or {}
        out.append({"map": x["map"], "hash": x["hash_hex"], "kind": x["kind"], "nearest": r2(n.get("nearest"))})
    return out


def from_table(t):
    return [{"map": s["map"], "hash": s["hash"], "kind": s["kind"], "nearest": s.get("nearest")} for s in t["spots"]]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    src = ap.add_mutually_exclusive_group(required=True)
    src.add_argument("--space")
    src.add_argument("--table")
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    log(f"reading {a.space or a.table}")
    ss = from_space(load(a.space)) if a.space else from_table(load(a.table))
    ss.sort(key=lambda s: (s["map"], s["hash"]))
    log(f"{len(ss)} spots")
    rows = ",\n".join("  " + json.dumps(x, ensure_ascii=True) for x in ss)
    text = "{\n \"format\": %d,\n \"note\": %s,\n \"spots\": [\n%s\n ]\n}\n" % (FORMAT, json.dumps(NOTE), rows)
    json.loads(text)
    tmp = a.out + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    os.replace(tmp, a.out)
    log(f"wrote {a.out} ({len(text)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
