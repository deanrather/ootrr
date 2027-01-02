use std::collections::BTreeSet as BS;

use crate::byml::{Byml, Node};
use crate::difficulty::darkness::dynamic::{dist_sq, floor_metrics, gather_raw_placements, hand_candidates, is_seeded_map, is_seeded_spot, Spot, OPEN_SKY_HEADROOM};
use crate::difficulty::darkness::{clear_sky, HandsConfig, MapPlan};
use crate::difficulty::extras::{boss_rooms, gyaml, pos, room};
use crate::difficulty::ground::{Ground as Gr, CELL};
use crate::difficulty::horde::{flat_gap, ARRIVALS, ARRIVAL_ANCHOR, ARRIVAL_NAMES};
use crate::difficulty::pools::Pools;
use crate::enemy_rando::data::{Data, Placement};
use crate::error::Res;
use crate::rng::Rng;

pub(super) const WALL_CLEAR: f32 = 1.5;
const INDOOR_WALL_CLEAR: f32 = 0.5;
const EDGE_STEP: f32 = 1.5;
const MAX_TILT_DEG: f32 = 45.01;
const ARRIVAL_CLEAR: f32 = 10.0;
const DUNGEON_RISE: f64 = 1.5;
const MIN_PATCH: f32 = 150.0;
const MIN_LEDGE: f32 = 30.0;
const LIVED_MIN: u32 = 3;
const ROOM_REACH: f32 = 25.0;
const ROOM_BAND: f32 = 6.0;
const SURVEY_REACH: f64 = 10.0;
const WADE: f64 = 0.1;
const GOSSIP: &str = "GossipStone";
const GOSSIP_CLEAR: f64 = 3.0;
const RANCH_WALLS: [&str; 4] = ["LonLon_Fence_A", "LonLon_Ruins", "LonLon_House", "LonLon_Gate"];

#[derive(Default)]
struct Yard(Option<[f32; 4]>);

impl Yard {
    fn grow(&mut self, p: [f32; 3]) {
        let [x0, x1, z0, z1]: [f32; 4] = self.0.unwrap_or([p[0], p[0], p[2], p[2]]);
        self.0 = Some([x0.min(p[0]), x1.max(p[0]), z0.min(p[2]), z1.max(p[2])]);
    }

    fn holds(&self, p: [f32; 3]) -> bool {
        self.0.is_some_and(|[x0, x1, z0, z1]| (x0..=x1).contains(&p[0]) && (z0..=z1).contains(&p[2]))
    }
}

struct Site<'a> {
    ground: &'a Gr,
    pools: &'a Pools,
    open_sky: bool,
    field: bool,
    lived: Vec<bool>,
    arrivals: Vec<[f32; 3]>,
    gossips: Vec<[f32; 3]>,
    ranch: Yard,
    rooms: Vec<([f32; 3], i32)>,
    banned: BS<i32>,
    surveyed: Vec<([f32; 3], bool)>,
}

fn unit(r: &mut Rng) -> f64 {
    (r.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
}

fn is_arrival(a: &Node) -> bool {
    let n: &str = gyaml(a);
    let named: bool = n == ARRIVAL_ANCHOR
        && a.get("Name").and_then(Node::as_str).is_some_and(|t| ARRIVAL_NAMES.iter().any(|x| t.starts_with(x)));
    named || ARRIVALS.contains(&n)
}

impl<'a> Site<'a> {
    fn read(ground: &'a Gr, pools: &'a Pools, files: &[Byml], map: &str, rows: &[Placement]) -> Res<Site<'a>> {
        let open_sky: bool = clear_sky::has_open_sky(map);
        let field: bool = is_seeded_map(map);
        let mut out: Site<'a> = Site {
            ground,
            pools,
            open_sky,
            field,
            lived: Vec::new(),
            arrivals: Vec::new(),
            gossips: Vec::new(),
            ranch: Yard::default(),
            rooms: Vec::new(),
            banned: files.iter().flat_map(boss_rooms).flatten().collect(),
            surveyed: rows
                .iter()
                .filter(|_| field)
                .filter_map(|p| floor_metrics(p).map(|(_, h)| (p.pos.map(|v| v as f32), h >= OPEN_SKY_HEADROOM)))
                .collect(),
        };
        let (least, area): (u32, f32) = if open_sky { (LIVED_MIN, MIN_PATCH) } else { (1, MIN_LEDGE) };
        let mut lives: Vec<u32> = vec![0; ground.patch_area.len()];
        for a in files.iter().filter_map(|y| y.root.get("Actors").and_then(Node::as_arr)).flatten() {
            let Some(p) = pos(a) else {
                continue;
            };
            let n: &str = gyaml(a);
            if p[0].abs() < 0.01 && p[2].abs() < 0.01 {
                continue;
            }
            if RANCH_WALLS.iter().any(|w| n.contains(w)) {
                out.ranch.grow(p);
            }
            if is_arrival(a) {
                out.arrivals.push(p);
            }
            if n.contains(GOSSIP) {
                out.gossips.push(p);
            }
            if let Some(r) = room(a) {
                out.rooms.push((p, r));
            }
            if !n.starts_with("Land_")
                && !n.starts_with("Area")
                && let Some((_, f)) = ground.floor_near(p[0], p[1], p[2], 1.0, 1.0)
            {
                lives[ground.faces[f as usize].patch as usize] += 1;
            }
        }
        out.lived = lives.iter().zip(&ground.patch_area).map(|(n, a)| *n >= least && *a >= area).collect();
        Ok(out)
    }

    fn room_at(&self, p: [f32; 3]) -> Option<i32> {
        self.rooms
            .iter()
            .filter(|(q, _)| (q[1] - p[1]).abs() < ROOM_BAND && (q[0] - p[0]).hypot(q[2] - p[2]) < ROOM_REACH)
            .min_by(|a, b| dist_sq(a.0, p).total_cmp(&dist_sq(b.0, p)))
            .map(|(_, r)| *r)
    }

    fn surveyed_low(&self, p: [f32; 3]) -> bool {
        self.surveyed
            .iter()
            .map(|(q, good)| (dist_sq(*q, p), *good))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .is_some_and(|(d, good)| !good && d <= SURVEY_REACH * SURVEY_REACH)
    }

    fn settle(&self, p: [f32; 3], face: u32) -> Option<Option<i32>> {
        if !self.lived[self.ground.faces[face as usize].patch as usize] {
            return None;
        }
        if self.ranch.holds(p) || self.gossips.iter().any(|q| dist_sq(*q, p) < GOSSIP_CLEAR * GOSSIP_CLEAR) {
            return None;
        }
        if self.arrivals.iter().any(|a| flat_gap(*a, p).is_some_and(|d| d < ARRIVAL_CLEAR)) {
            return None;
        }
        if self.field && self.ground.roof(p, f32::INFINITY) {
            return None;
        }
        let clear: f32 = if self.open_sky { WALL_CLEAR } else { INDOOR_WALL_CLEAR };
        if self.pools.depth(p) > WADE || self.surveyed_low(p) || self.ground.clear(p) < clear {
            return None;
        }
        if self.ground.steep(p, EDGE_STEP).is_none_or(|s| s > MAX_TILT_DEG) {
            return None;
        }
        if self.open_sky || self.rooms.is_empty() {
            return Some(None);
        }
        let r: i32 = self.room_at(p)?;
        (!self.banned.contains(&r)).then_some(Some(r))
    }
}

pub(super) fn boss_dists(mobs: &[Spot], p: [f32; 3], open_sky: bool) -> Vec<f64> {
    let rise: f64 = if open_sky { 1.0 } else { DUNGEON_RISE };
    mobs.iter()
        .map(|m| {
            let (dx, dy, dz): (f64, f64, f64) = (f64::from(m.pos[0] - p[0]), f64::from(m.pos[1] - p[1]), f64::from(m.pos[2] - p[2]));
            dx.hypot(dz).hypot(dy * rise)
        })
        .collect()
}

fn density_at(cfg: &HandsConfig, mobs: &[Spot], p: [f32; 3], open_sky: bool) -> f64 {
    let inner: f64 = cfg.inner_start_radius_m * cfg.inner_start_radius_m;
    if mobs.iter().any(|m| dist_sq(m.pos, p) < inner) {
        return 0.0;
    }
    cfg.blended(&boss_dists(mobs, p, open_sky))
}

fn spaced(cfg: &HandsConfig, hands: &[Spot], p: [f32; 3]) -> bool {
    hands.iter().all(|h| dist_sq(h.pos, p) >= cfg.min_hand_spacing_m * cfg.min_hand_spacing_m)
}

fn from_ground(site: &Site<'_>, cfg: &HandsConfig, mobs: &[Spot], r: &mut Rng) -> Vec<Spot> {
    let mut hands: Vec<Spot> = Vec::new();
    let want: f64 = cfg.max_density() * f64::from(site.ground.total);
    let mut spent: f64 = 0.0;
    loop {
        spent -= (1.0 - unit(r)).ln();
        if spent > want {
            return hands;
        }
        let Some((p, face)) = site.ground.pick(r) else {
            return hands;
        };
        let keep: f64 = unit(r);
        let rot_deg: f32 = (unit(r) * 360.0) as f32;
        if keep * cfg.max_density() >= density_at(cfg, mobs, p, site.open_sky) || !spaced(cfg, &hands, p) {
            continue;
        }
        if let Some(room) = site.settle(p, face) {
            hands.push(Spot { pos: p, rot_deg, room, clear_radius: site.ground.clear(p) });
        }
    }
}

fn from_rows(rows: &[Placement], map: &str, cfg: &HandsConfig, mobs: &[Spot], r: &mut Rng) -> Vec<Spot> {
    let kept: Vec<Placement> = rows.iter().filter(|p| !is_seeded_map(map) || is_seeded_spot(p)).cloned().collect();
    let mut cands: Vec<Spot> = hand_candidates(&kept);
    r.shuffle(&mut cands);
    let cell: f64 = f64::from(CELL * CELL);
    let mut hands: Vec<Spot> = Vec::new();
    for s in cands {
        if unit(r) < density_at(cfg, mobs, s.pos, clear_sky::has_open_sky(map)) * cell && spaced(cfg, &hands, s.pos) {
            hands.push(s);
        }
    }
    hands
}

pub(super) fn hands(d: &Data, mp: &MapPlan, seed: &str, mobs: &[Spot], ground: Option<&Gr>, pools: &Pools, files: &[Byml]) -> Res<Vec<Spot>> {
    let map: &str = &mp.map;
    let open_sky: bool = clear_sky::has_open_sky(map);
    let rows: Vec<Placement> = gather_raw_placements(d, map, open_sky, usize::MAX)?;
    let mut r: Rng = Rng::from_text(&format!("{seed} extra_darkness hands {map}"));
    let mut out: Vec<Spot> = match ground {
        Some(g) => from_ground(&Site::read(g, pools, files, map, &rows)?, &mp.hands, mobs, &mut r),
        None => from_rows(&rows, map, &mp.hands, mobs, &mut r),
    };
    let near = |s: &Spot| -> f64 { boss_dists(mobs, s.pos, open_sky).into_iter().fold(f64::INFINITY, f64::min) };
    out.sort_by(|a, b| near(a).total_cmp(&near(b)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::custom_enemies::dead_hand::{HAND_CLASS, MOB_CLASS, MOB_HAND_CLASS};
    use crate::difficulty::darkness::dynamic::{lay_out, map_joint_count, mob_spots, planned_joints, Layout, Layouts, HAND_JOINTS, MAX_MAP_JOINTS, MOB_JOINTS};
    use crate::difficulty::darkness::{config, plan, DarknessPlan};
    use crate::difficulty::gates::map_file;
    use crate::difficulty::{ground, Opts};
    use crate::enemy_rando::data as ed;
    use crate::enemy_rando::joint_budget::Reserved;
    use crate::pickup_pack::rows::{self, ACTOR_INFO};
    use crate::romfs::Romfs;
    use crate::staging::Out;

    fn rom() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        dir.is_dir().then(|| Romfs::open(&dir).unwrap())
    }

    fn full_plan(seed: &str) -> DarknessPlan {
        plan(seed, 10, config().unwrap())
    }

    fn files(rf: &mut Romfs, map: &str) -> [Byml; 2] {
        ["Static", "Dynamic"].map(|part| rf.read_byml(&map_file(map, part)).unwrap())
    }

    fn gap(a: &Spot, b: &Spot) -> f64 {
        dist_sq(a.pos, b.pos).sqrt()
    }

    fn check(mp: &MapPlan, mobs: &[Spot], hands: &[Spot], g: &Gr, w: &Pools) {
        let clear: f32 = if clear_sky::has_open_sky(&mp.map) { WALL_CLEAR } else { INDOOR_WALL_CLEAR };
        for (i, h) in hands.iter().enumerate() {
            assert!(w.depth(h.pos) <= WADE, "{} hand {i} is under water at {:?}", mp.map, h.pos);
            assert!(mobs.iter().all(|m| gap(m, h) >= 6.0), "{} hand {i} is on the boss", mp.map);
            assert!(hands[..i].iter().all(|o| gap(o, h) >= 6.0), "{} hand {i} is on another hand", mp.map);
            assert!(g.clear(h.pos) >= clear && g.steep(h.pos, EDGE_STEP).is_some_and(|s| s <= MAX_TILT_DEG), "{} hand {i} {:?}", mp.map, h.pos);
        }
    }

    fn count(y: &Byml, kind: &str) -> usize {
        y.root.get("Actors").and_then(Node::as_arr).unwrap().iter().filter(|a| gyaml(a) == kind).count()
    }

    fn pools(rf: &mut Romfs, y: &[Byml]) -> Pools {
        let table: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        Pools::read(rf, &rows::index(&table), y).unwrap()
    }

    #[test]
    fn feat_hands_thicken_towards_the_boss_on_hyrule_field_and_never_crowd() {
        let Some(mut rf) = rom() else {
            return;
        };
        let d: &Data = ed::data().unwrap();
        let p: DarknessPlan = full_plan("roam");
        for map in ["HyruleField_Child", "HyruleField_Adult"] {
            let mp: &MapPlan = &p.maps[map];
            let y: [Byml; 2] = files(&mut rf, map);
            let g: Gr = ground::load(&mut rf, map).unwrap().unwrap();
            let w: Pools = pools(&mut rf, &y);
            let site: Site<'_> = Site::read(&g, &w, &y, map, &[]).unwrap();
            assert!(site.ranch.holds([-83.9, 150.6, 233.1]) && !site.ranch.holds([0.0, 150.9, 10.9]), "{map}");
            let mut total: usize = 0;
            for i in 0..8 {
                let seed: String = format!("roam-{i}");
                let mobs: Vec<Spot> = mob_spots(d, mp, &seed).unwrap();
                let got: Vec<Spot> = hands(d, mp, &seed, &mobs, Some(&g), &w, &y).unwrap();
                check(mp, &mobs, &got, &g, &w);
                assert!(got.iter().all(|h| !site.ranch.holds(h.pos) && !g.roof(h.pos, f32::INFINITY)), "{map}");
                let share = |lo: f64, hi: f64| -> f64 {
                    let n: usize = got.iter().filter(|h| (lo..hi).contains(&gap(h, &mobs[0]))).count();
                    n as f64 / (hi * hi - lo * lo)
                };
                assert!(share(6.0, 25.0) > share(100.0, 400.0), "{map} {seed}");
                let order: Vec<f64> = got.iter().map(|h| gap(h, &mobs[0])).collect();
                assert!(order.is_sorted(), "{map} {seed}");
                total += got.len();
            }
            assert!((8 * 12..=8 * 40).contains(&total), "{map} {total}");
        }
    }

    #[test]
    fn feat_without_floor_geometry_hands_still_follow_the_curve() {
        let d: &Data = ed::data().unwrap();
        let p: DarknessPlan = full_plan("roam");
        let mp: &MapPlan = &p.maps["HyruleField_Adult"];
        let mut near: usize = 0;
        for i in 0..40 {
            let seed: String = format!("rows-{i}");
            let mobs: Vec<Spot> = mob_spots(d, mp, &seed).unwrap();
            let got: Vec<Spot> = hands(d, mp, &seed, &mobs, None, &Pools::default(), &[]).unwrap();
            for (n, h) in got.iter().enumerate() {
                assert!(gap(&mobs[0], h) >= 6.0 && got[..n].iter().all(|o| gap(o, h) >= 6.0));
            }
            near += got.iter().filter(|h| gap(&mobs[0], h) < 25.0).count();
        }
        assert!(near >= 20, "{near}");
    }

    #[test]
    fn feat_on_every_cursed_map_hands_stand_apart_on_clear_dry_floor_in_a_known_room() {
        let Some(mut rf) = rom() else {
            return;
        };
        let p: DarknessPlan = full_plan("floor");
        let one: Layouts = lay_out(&mut rf, &|_| None, "floor", &p, false).unwrap();
        let two: Layouts = lay_out(&mut rf, &|_| None, "floor", &p, false).unwrap();
        assert_eq!(one.len(), p.maps.values().filter(|m| m.is_host).count());
        for (map, l) in &one {
            assert_eq!(format!("{:?}", l.hands), format!("{:?}", two[map].hands), "{map}");
            let y: [Byml; 2] = files(&mut rf, map);
            let w: Pools = pools(&mut rf, &y);
            check(&p.maps[map], &l.mobs, &l.hands, l.ground.as_ref().unwrap(), &w);
            let open_sky: bool = clear_sky::has_open_sky(map);
            let rooms: BS<i32> = y.iter().filter_map(|f| f.root.get("Actors").and_then(Node::as_arr)).flatten().filter_map(room).collect();
            assert!(l.hands.iter().all(|h| open_sky || rooms.is_empty() || h.room.is_some_and(|r| rooms.contains(&r))), "{map}");
        }
    }

    #[test]
    fn feat_when_joints_run_short_the_farthest_hands_go_first() {
        let Some(mut rf) = rom() else {
            return;
        };
        let map: &str = "HyruleField_Adult";
        let mut p: DarknessPlan = full_plan("short");
        p.maps.retain(|m, _| m == map);
        let all: Layouts = lay_out(&mut rf, &|_| None, "short", &p, false).unwrap();
        let want: usize = 5;
        assert!(all[map].hands.len() > want);
        let path: String = map_file(map, "Dynamic");
        let mut y: Byml = rf.read_byml(&path).unwrap();
        let filler: Node = Node::Map(vec![("Gyaml".to_string(), Node::Str(HAND_CLASS.to_string()))]);
        let over: usize = all[map].hands.len() - want + (all[map].left / HAND_JOINTS) as usize;
        let Some(Node::Arr(acts)) = y.root.get_mut("Actors") else {
            panic!("{path} has no actors");
        };
        acts.extend(vec![filler; over]);
        let z: Vec<u8> = crate::zs::compress_raw(&y.write().unwrap(), None).unwrap();
        let have = |q: &str| -> Option<Vec<u8>> { (q == path).then(|| z.clone()) };
        let few: Layouts = lay_out(&mut rf, &have, "short", &p, false).unwrap();
        assert_eq!(format!("{:?}", few[map].hands), format!("{:?}", &all[map].hands[..want]));
        let encounters: Layouts = lay_out(&mut rf, &have, "short", &p, true).unwrap();
        assert!(encounters[map].hands.is_empty());
    }

    parts!(
        planned,
        feat_cursed_maps_stay_under_the_joint_cap_with_the_planned_hands = 0,
        feat_cursed_maps_stay_under_the_joint_cap_with_special_encounters_and_triple_extra_enemies = 200,
        feat_cursed_maps_stay_under_the_joint_cap_with_special_encounters_and_tenfold_extra_enemies = 900,
    );

    fn planned(extra: i64) {
        let Some(mut rf) = rom() else {
            return;
        };
        let d: &Data = ed::data().unwrap();
        assert_eq!(MOB_JOINTS, d.kind(MOB_CLASS).unwrap().joint_count);
        let seed: &str = "joint-cap";
        let p: DarknessPlan = full_plan(seed);
        let base: Opts = Opts { encounters: extra > 0, ..Opts::default() };
        let before: Vec<Out> = crate::difficulty::stage(&mut rf, &base, &|_| None, seed).unwrap();
        let have = |path: &str| -> Option<Vec<u8>> { before.iter().find(|o| o.path == path).map(|o| o.z.clone()) };
        let laid: Layouts = lay_out(&mut rf, &have, seed, &p, extra > 0).unwrap();
        let held: Reserved = planned_joints(&laid);
        let o: Opts = Opts { extra, extra_darkness: 10, ..base };
        let outs: Vec<Out> = crate::difficulty::stage(&mut rf, &o, &|_| None, seed).unwrap();
        let mut roamers: usize = 0;
        for mp in p.maps.values().filter(|m| m.is_host) {
            let map: &str = &mp.map;
            let [s, y]: [Byml; 2] = ["Static", "Dynamic"].map(|part| {
                let path: String = map_file(map, part);
                let z: Vec<u8> = outs.iter().find(|o| o.path == path).map_or_else(|| rf.read(&path).unwrap(), |o| o.z.clone());
                Byml::parse(&rf.zs.decompress(&z).unwrap()).unwrap()
            });
            let layout: &Layout = &laid[map];
            let bosses: usize = count(&s, MOB_CLASS) + count(&y, MOB_CLASS);
            assert!(bosses >= 1, "{map} {extra}");
            assert_eq!(count(&s, MOB_HAND_CLASS) + count(&y, MOB_HAND_CLASS), 6 * bosses, "{map} {extra}");
            assert_eq!(count(&s, HAND_CLASS) + count(&y, HAND_CLASS), layout.hands.len(), "{map} {extra}");
            let joints: u32 = map_joint_count(d, &s, &y);
            println!("extra {extra} {map}: {} roaming hands, {joints} joints", layout.hands.len());
            assert!(joints < MAX_MAP_JOINTS, "{map} {extra} {joints}");
            roamers += layout.hands.len();
        }
        assert_eq!(held.joints.iter().filter(|j| j.3 == HAND_JOINTS).count(), roamers);
    }
}
