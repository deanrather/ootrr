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
               lives in water and the measure offered none; "point" where the region has no floor
               (its old offers are kept)
  nearest_open dropped on region rows (the region covers it), kept on point rows only within 3 m
  water_near   a wet placement (one whose offers hold water) of the same map, and of the same room where
               both rooms are known, stands within --water-reach metres (flat distance), this one included

Water from the kind: the collision files hold no water, so the measure reads a lake bed as floor. A
placement is wet when its own kind (--kinds) stands only on water, or stands on water and on floor and
the floor lies more than --wet-drop below the spot (a Blue Tektite on a river). A wet spot that the
measure gave no water offer gets the kind's water anchors in place of its floor: an underwater spot
offers only underwater, a water surface spot keeps its air, ceiling and wall offers.

Run: python -I tools/region_offers.py --space <placement_space.json> --placements data/enemy_placements.json [--kinds data/enemy_kinds.json] [--holes 8] [--wet-drop 0.5] [--water-reach 10]
"""

import argparse
import json
import math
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


def wet_anchors(kind, drop, wet_drop):
    anchors = (kind or {}).get("anchors") or []
    w = [x for x in anchors if x in WATER]
    if not w or all(x in WATER for x in anchors):
        return w
    return w if drop is not None and drop > wet_drop else []


def soaked(offers, wet):
    clear = max([o["clear_radius"] for o in offers], default=REGION)
    head = max([o["headroom"] for o in offers], default=OPEN)
    keep = [] if "underwater" in wet else [o for o in offers if o["anchor"] not in ("floor", "sand") + WATER]
    return keep + [offer(x, clear, head) for x in wet]


def has_water(sp):
    return any(o["anchor"] in WATER for o in sp["offers"])


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--space", required=True)
    ap.add_argument("--placements", required=True)
    ap.add_argument("--kinds", default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "data", "enemy_kinds.json"))
    ap.add_argument("--holes", type=int, default=8)
    ap.add_argument("--wet-drop", type=float, default=0.5)
    ap.add_argument("--water-reach", type=float, default=10.0)
    a = ap.parse_args()
    with open(a.space, encoding="utf-8") as f:
        space = {s["id"]: s for s in json.load(f)["placements"]}
    with open(a.placements, encoding="utf-8") as f:
        places = json.load(f)
    with open(a.kinds, encoding="utf-8") as f:
        kinds = json.load(f)
    log("measured placements", len(space), "placements", len(places))
    rooms = {(s["map"], s["room"]) for s in space.values() if s["room"] is not None and s["hole_cells"] >= a.holes}
    counts = {"region": 0, "region, water from the kind": 0, "point": 0, "unmeasured": 0}
    soaked_n = 0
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
        wet = wet_anchors(kinds.get(p["kind"]), sp.get("floor_drop"), a.wet_drop)
        if new:
            water_only = all(o["anchor"] in WATER for o in new)
            how = "region, water from the kind" if wet and (not has_water({"offers": new}) or (water_only and sp.get("offers_from") == "region, water from the kind")) else "region"
            if wet and not has_water({"offers": new}):
                new = soaked(new, wet)
                soaked_n += 1
            sp["offers"] = new
            sp["nearest_open"] = None
        else:
            how = "point"
            if wet and not has_water(sp):
                sp["offers"] = soaked(sp["offers"], wet)
                sp["nearest_open"] = None
                soaked_n += 1
            if sp["nearest_open"] is not None and sp["nearest_open"]["distance"] > REGION:
                sp["nearest_open"] = None
            if s is None:
                counts["unmeasured"] += 1
        counts[how] += 1
        sp["has_voids"] = voids
        sp["offers_from"] = how
        if voids:
            flagged.setdefault(p["map"], []).append(p["hash"])
    wets = [p for p in places if p.get("spot") and has_water(p["spot"])]
    near = 0
    for p in places:
        sp = p.get("spot")
        if sp is None:
            continue
        sp["water_near"] = any(q["map"] == p["map"] and (q["room"] is None or p["room"] is None or q["room"] == p["room"]) and math.hypot(q["pos"][0] - p["pos"][0], q["pos"][2] - p["pos"][2]) <= a.water_reach for q in wets)
        near += sp["water_near"]
    log("water from the kind, offers rewritten:", soaked_n, "wet placements:", len(wets), "water_near true:", near)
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
