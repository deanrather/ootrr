"""Rewrite each placement's spot offers in data/enemy_placements.json from the 3 m region measure.

Input (derived numbers only, no game files): --space, a placement-space file with one row per measured
placement: id, map, room, kind, region_pairs (clear radius, headroom, distance from the spot), roof_heights,
hole_cells, offers (the surfaces the region has).
Output: --placements is rewritten in place.

Per measured placement:
  offers       one offer per measured point of the region and per surface it has; headroom null (no roof
               within the 100 m ray) is written as 100; a ceiling offer only where the roof is within 10 m
  has_voids    the region holds at least --holes cells with no floor, or another measured placement of the
               same map and room does
  offers_from  "region"; "region, water from the kind" where water is offered only because the placed kind
               lives in water and the old point measure offered none; "point" where the region has no floor
               (its old offers are kept)
  nearest_open dropped on region rows (the region covers it), kept on point rows only within 3 m

Run: python -I tools/region_offers.py --space <placement_space.json> --placements data/enemy_placements.json [--holes 8]
"""

import argparse
import json
import os
import sys

OPEN = 100.0
ROOF_MAX = 10.0
REGION = 3.0
WATER = ("water_surface", "underwater")


def log(*a):
    print(*a, flush=True)


def offer(anchor, clear, head):
    return {"anchor": anchor, "clear_radius": round(clear, 3), "headroom": round(OPEN if head is None else head, 3)}


def offers_of(s):
    pairs = [(q["clear"], q["headroom"]) for q in s["region_pairs"] if q["clear"] is not None]
    pairs = [(c, OPEN if h is None else h) for c, h in pairs]
    pairs = sorted({q for q in pairs if not any(o != q and o[0] >= q[0] and o[1] >= q[1] for o in pairs)}, key=lambda q: (-q[0], -q[1]))
    out = []
    for a in s["offers"]:
        if a in WATER:
            best = max([q[0] for q in pairs], default=REGION)
            out.append(offer(a, best, max([q[1] or OPEN for q in pairs], default=OPEN)))
        elif a == "ceiling":
            low = [q for q in pairs if q[1] is not None and q[1] <= ROOF_MAX]
            if low:
                out += [offer(a, c, h) for c, h in low]
            elif pairs and s["roof_heights"]:
                out.append(offer(a, max(q[0] for q in pairs), max(s["roof_heights"])))
        else:
            out += [offer(a, c, h) for c, h in pairs]
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--space", required=True)
    ap.add_argument("--placements", required=True)
    ap.add_argument("--holes", type=int, default=8)
    a = ap.parse_args()
    with open(a.space, encoding="utf-8") as f:
        space = {s["id"]: s for s in json.load(f)["placements"]}
    with open(a.placements, encoding="utf-8") as f:
        places = json.load(f)
    log("measured placements", len(space), "placements", len(places))
    rooms = {(s["map"], s["room"]) for s in space.values() if s["room"] is not None and s["hole_cells"] >= a.holes}
    counts = {"region": 0, "region, water from the kind": 0, "point": 0, "unmeasured": 0}
    flagged = {}
    for p in places:
        sp = p.get("spot")
        s = space.get(p.get("hash"))
        voids = None
        if s is not None:
            voids = s["hole_cells"] >= a.holes or (p["map"], p["room"]) in rooms
        elif p["room"] is not None and (p["map"], p["room"]) in rooms:
            voids = True
        if sp is None:
            continue
        new = offers_of(s) if s is not None else []
        if new:
            had = any(o["anchor"] in WATER for o in sp["offers"])
            water_only = all(o["anchor"] in WATER for o in new)
            how = "region, water from the kind" if water_only and not had and p["kind"] in ("Enemy_Octorok", "Enemy_Stinger", "Enemy_Stinger_UnderWater") else "region"
            sp["offers"] = new
            sp["nearest_open"] = None
        else:
            how = "point"
            if sp["nearest_open"] is not None and sp["nearest_open"]["distance"] > REGION:
                sp["nearest_open"] = None
            if s is None:
                counts["unmeasured"] += 1
        counts[how] += 1
        sp["has_voids"] = voids
        sp["offers_from"] = how
        if voids:
            flagged.setdefault(p["map"], []).append(p["hash"])
    tmp = a.placements + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\r\n") as f:
        f.write(json.dumps(places, indent=1, ensure_ascii=False) + "\n")
    os.replace(tmp, a.placements)
    log("offers from", json.dumps(counts))
    log("has_voids true:", sum(len(v) for v in flagged.values()))
    for m in sorted(flagged):
        log(" ", m, len(flagged[m]), " ".join(sorted(flagged[m])))
    return 0


if __name__ == "__main__":
    sys.exit(main())
