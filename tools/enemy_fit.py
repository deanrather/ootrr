"""Build data/enemy_fit.json, the Enemy randomizer's fit table, from the measured enemy audits.

Inputs (derived numbers only, no game files):
  --kinds    kind-size.json     (per kind: body, minimum radius, width and ceiling, medium)
  --twins    kind-twins.json    (kinds that fight as another kind)
  --space    placement-space.json (per placed enemy: medium, clear circle, width, ceiling, nearest neighbour)
Output: --out data/enemy_fit.json

Run: python -I tools/enemy_fit.py --kinds <kind-size.json> --twins <kind-twins.json> --space <placement-space.json> --out data/enemy_fit.json
"""

import argparse
import json
import os
import sys

FORMAT = 1
NOTE = (
    "Derived numbers only, written by tools/enemy_fit.py from the enemy size, space, company and twin audits. "
    "kinds: medium, body radius and height, the minimum clear radius, width and ceiling a kind needs, the kind it fights as, "
    "and caps per room and per map (0 = never placed). spots: one row per placed enemy outside the dream world, keyed by map and hash: "
    "the spot's medium, clear radius on the floor (null = not judged), width on the floor (null = open or not a floor spot), ceiling and roof (null = open sky), nearest placed enemy; "
    "measured false = the collision could not be read there and the old class rules apply."
)

SCOPES = ("in", "miniboss")
ROOM_CAPS = {
    "Enemy_MiddleBoss_DarkLink": 1,
    "Enemy_MiddleBoss_FlareDancer": 1,
    "Enemy_DeadHand": 1,
    "Enemy_Lizalfos": 2,
}
MAP_CAPS = {
    "Enemy_MiddleBoss_DarkLink": 1,
    "Enemy_MiddleBoss_FlareDancer": 1,
}
NEVER = ("Enemy_MiddleBoss_IronKnuckle_Nabooru", "Enemy_Poe_Amy", "Enemy_Poe_Beth", "Enemy_Poe_Joelle", "Enemy_Poe_Meg", "Enemy_MiddleBoss_Poe_Meg", "Enemy_Poe_SistersBase")
SPOT_MEDIUM = {"water_guess": "water"}


def r2(v):
    return None if v is None else round(float(v), 2)


def log(msg):
    print(f"enemy_fit: {msg}", flush=True)


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def fighter(twins, k):
    v = twins.get(k)
    if not isinstance(v, dict):
        return None
    s = v.get("same_fighter_as") or ""
    first = s.split()[0].rstrip(",") if s else ""
    if first.startswith("Enemy_") and " " not in s.strip():
        return first
    return None


def kinds(size, twins):
    out = []
    for k, v in sorted(size["kinds"].items()):
        if v.get("scope") not in SCOPES or not v.get("measured") or "_Dictionary" in k:
            continue
        b = v.get("read_body") or {}
        if v.get("proposed_min_radius_m") is None:
            continue
        out.append({
            "kind": k,
            "medium": v.get("medium") or "ground",
            "radius": r2(b.get("radius_m")),
            "height": r2(b.get("height_m")),
            "min_radius": r2(v.get("proposed_min_radius_m")),
            "min_width": r2(v.get("proposed_min_width_m")),
            "min_ceiling": r2(v.get("proposed_min_ceiling_m")),
            "same_fighter_as": fighter(twins, k),
            "room_cap": 0 if k in NEVER else ROOM_CAPS.get(k),
            "map_cap": 0 if k in NEVER else MAP_CAPS.get(k),
        })
    return out


def spots(space):
    out = []
    for x in space:
        if x.get("dream_or_gallery"):
            continue
        n = x.get("neighbours") or {}
        floor = x["medium"] == "floor"
        clear = x.get("clear_circle")
        if clear is None and floor:
            clear = x.get("clear_radius_min")
        roof = x.get("roof_from_spot")
        out.append({
            "map": x["map"],
            "hash": x["hash_hex"],
            "kind": x["kind"],
            "medium": SPOT_MEDIUM.get(x["medium"], x["medium"]),
            "clear": r2(clear),
            "width": None if x.get("width_open") or not floor else r2(x.get("width")),
            "ceiling": r2(x.get("ceiling")),
            "roof": r2(roof),
            "nearest": r2(n.get("nearest")),
            "measured": bool(x.get("measured")) and x.get("floor_y") is not None,
        })
    out.sort(key=lambda s: (s["map"], s["hash"]))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--kinds", required=True)
    ap.add_argument("--twins", required=True)
    ap.add_argument("--space", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    log(f"reading {a.kinds}")
    size = load(a.kinds)
    log(f"reading {a.twins}")
    twins = load(a.twins)
    log(f"reading {a.space}")
    space = load(a.space)
    ks = kinds(size, twins)
    ss = spots(space)
    log(f"{len(ks)} kinds, {len(ss)} spots, {sum(1 for s in ss if not s['measured'])} unmeasured")
    rows = lambda xs: ",\n".join("  " + json.dumps(x, ensure_ascii=True) for x in xs)
    text = "{\n \"format\": %d,\n \"note\": %s,\n \"kinds\": [\n%s\n ],\n \"spots\": [\n%s\n ]\n}\n" % (FORMAT, json.dumps(NOTE), rows(ks), rows(ss))
    json.loads(text)
    tmp = a.out + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    os.replace(tmp, a.out)
    log(f"wrote {a.out} ({len(text)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
