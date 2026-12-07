"""Writes tools/enemy_fit_verdicts.json: what check_enemy_data.fits() says for every placement and every kind.

The Rust test `enemy_fit_rule_matches_the_python_fits` reads that file and compares it with enemy_data::fits_at.
Run this again whenever the data files or either fit rule change:
    python -I -u tools/enemy_fit_verdicts.py
"""
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import check_enemy_data as c


def main():
    data = os.path.join(HERE, "..", "data")
    kinds = c.load(os.path.join(data, "enemy_kinds.json"))
    places = c.load(os.path.join(data, "enemy_placements.json"))
    names = sorted(kinds)
    rows = []
    judged = 0
    misfit = 0
    for p in places:
        spot = p.get("spot")
        one = "".join("1" if c.fits(kinds[n], spot, 1.0) else "0" for n in names)
        own = None
        if p.get("scope") == "enemy" and p.get("kind") in kinds:
            own = c.fits(kinds[p["kind"]], spot, p.get("scale") or 1.0)
            judged += 1
            misfit += 0 if own else 1
        rows.append({"id": p["id"], "at_scale_1": one, "own": own})
    out = {"kinds": names, "placements": rows}
    path = os.path.join(HERE, "enemy_fit_verdicts.json")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(out, f, indent=1)
        f.write("\n")
    print("wrote %d placements x %d kinds; %d judged, %d misfits" % (len(rows), len(names), judged, misfit))


if __name__ == "__main__":
    main()
