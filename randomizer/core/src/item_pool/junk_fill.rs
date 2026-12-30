use std::cmp::Reverse;
use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::bombchu_bag::Bag;
use crate::item_pool::cures::is_cure_item;
use crate::item_pool::Mode;
use crate::logic_items::ItemId;
use crate::progression_places::need::sphere_of;
use crate::progressive::bags_of;
use crate::rng::Rng;
use crate::rules::{eval, Age, Ctx as Rc, ALL_TIME};
use crate::search::{explore, Search};
use crate::settings::Settings;
use crate::slice::ammo_order::{gates, magic, Gate};
use crate::slice::chest_targets::adjust;
use crate::slice::data::Data;
use crate::slice::place_rules::{junk, JUNK};
use crate::slice::remake_overworld::SEED;
use crate::slice::silver::is_spot;
use crate::slice::support::Plan;
use crate::spoiler::shown;
use crate::world::{Loc, LocId, Placement, World};

pub(crate) const FROM: &str = "Rupee (1)";
pub(crate) const TO: &str = "Rupees (5)";
const DEKU: &str = "Deku Shield";
const SHIELDS: [&str; 2] = [DEKU, "Hylian Shield"];
const CHUS: &str = "Bombchus";
const CUT: u64 = 4;
const TIERS: [Tier; 5] = [Tier::S, Tier::A, Tier::B, Tier::C, Tier::D];

type Row = (&'static str, u64, Tag);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    S,
    A,
    B,
    C,
    D,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag {
    Heal,
    Magic,
    Ammo,
    Shield,
    Utility,
    Rupee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roll {
    pub tier: Tier,
    pub primary: &'static str,
    pub fallback: &'static str,
}

pub type JunkRolls = BM<String, Roll>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JunkMark {
    pub tier: Tier,
    pub fallback: String,
}

impl Tier {
    pub fn as_str(self) -> &'static str {
        match self {
            Tier::S => "S",
            Tier::A => "A",
            Tier::B => "B",
            Tier::C => "C",
            Tier::D => "D",
        }
    }

    pub fn parse(id: &str) -> Option<Tier> {
        TIERS.into_iter().find(|t| t.as_str() == id)
    }
}

pub fn marks(rolls: &JunkRolls) -> BM<String, JunkMark> {
    rolls.iter().map(|(l, r)| (l.clone(), JunkMark { tier: r.tier, fallback: r.fallback.to_string() })).collect()
}

pub fn label(item: &str, m: &JunkMark) -> String {
    let (name, tier): (&str, &str) = (shown(item), m.tier.as_str());
    if item == m.fallback { format!("{name} [{tier}]") } else { format!("{name} [{tier} -> {}]", shown(&m.fallback)) }
}

pub fn summary(junk: &BM<String, JunkMark>) -> String {
    let n: Vec<String> = TIERS.iter().map(|t| format!("{} {}", junk.values().filter(|m| m.tier == *t).count(), t.as_str())).collect();
    format!("Junk Fill: {}", n.join(", "))
}

pub(crate) struct Ctx<'a> {
    pub d: &'a Data,
    pub w: &'a World,
    pub p: &'a Plan,
    pub s: &'a Settings,
    pub open: &'a [LocId],
    pub ok: &'a dyn Fn(ItemId, LocId) -> bool,
}

pub fn curve(m: Mode) -> [u32; 5] {
    match m {
        Mode::Ludicrous => [25, 35, 40, 0, 0],
        Mode::Generous => [12, 20, 28, 25, 15],
        Mode::Plentiful => [10, 18, 27, 25, 20],
        Mode::Balanced => [5, 10, 15, 25, 45],
        Mode::Scarce => [2, 5, 10, 23, 60],
        Mode::Minimal => [0, 0, 5, 15, 80],
    }
}

fn shut_curve(m: Mode) -> [u32; 5] {
    let [_, _, _, c, d]: [u32; 5] = curve(m);
    if c + d > 0 { [0, 0, 0, c, d] } else { shut_curve(Mode::Balanced) }
}

pub fn fallback(t: Tier, primary: &str) -> &'static str {
    match t {
        Tier::S => "Rupees (200)",
        Tier::A => "Rupees (50)",
        Tier::B => "Rupees (20)",
        Tier::D if primary == FROM => FROM,
        Tier::C | Tier::D => TO,
    }
}

pub fn price(t: Tier) -> i32 {
    match t {
        Tier::S => 100,
        Tier::A => 50,
        Tier::B => 20,
        Tier::C => 10,
        Tier::D => 5,
    }
}

fn rows(t: Tier) -> &'static [Row] {
    match t {
        Tier::S => &[
            ("Blue Potion Refill", 25, Tag::Heal),
            ("Full Heal + Magic", 25, Tag::Heal),
            ("Hylian Shield", 15, Tag::Shield),
            (DEKU, 15, Tag::Shield),
            ("Rupees (200)", 20, Tag::Rupee),
        ],
        Tier::A => &[
            ("Red Potion Refill", 20, Tag::Heal),
            ("Green Potion Refill", 15, Tag::Magic),
            ("Full Heal", 20, Tag::Heal),
            ("Full Magic", 15, Tag::Magic),
            ("Bombs (20)", 10, Tag::Ammo),
            ("Arrows (30)", 10, Tag::Ammo),
            ("Bombchus (10)", 10, Tag::Ammo),
            ("Rupees (50)", 20, Tag::Rupee),
        ],
        Tier::B => &[
            ("Fairy Refill", 15, Tag::Heal),
            ("Milk Refill", 15, Tag::Heal),
            ("Bombs (10)", 15, Tag::Ammo),
            ("Arrows (10)", 15, Tag::Ammo),
            ("Bombchus (5)", 10, Tag::Ammo),
            ("Deku Sticks (3)", 10, Tag::Ammo),
            ("Deku Nuts (10)", 10, Tag::Ammo),
            ("Rupees (20)", 20, Tag::Rupee),
        ],
        Tier::C => &[
            ("Magic Jar (Large)", 20, Tag::Magic),
            ("Recovery Heart", 20, Tag::Heal),
            (SEED, 12, Tag::Utility),
            ("Bombs (5)", 14, Tag::Ammo),
            ("Arrows (5)", 14, Tag::Ammo),
            ("Deku Nuts (5)", 10, Tag::Ammo),
            ("Deku Stick (1)", 10, Tag::Ammo),
        ],
        Tier::D => &[
            (TO, 45, Tag::Rupee),
            ("Deku Seeds (30)", 25, Tag::Ammo),
            ("Small Magic Jar", 20, Tag::Magic),
            (FROM, 10, Tag::Rupee),
        ],
    }
}

fn weight(r: &Row, no_hearts: bool, no_ammo: bool) -> u64 {
    let cut: bool = (r.2 == Tag::Heal && no_hearts) || (r.2 == Tag::Ammo && no_ammo);
    if cut { r.1 * CUT / CUT } else { r.1 * CUT }
}

pub(crate) fn low(no_hearts: bool, no_ammo: bool) -> Vec<(&'static str, u64)> {
    [Tier::C, Tier::D].into_iter().flat_map(rows).map(|r| (r.0, weight(r, no_hearts, no_ammo))).collect()
}

fn found(item: &str) -> Option<(Tier, &'static str)> {
    TIERS.into_iter().find_map(|t| rows(t).iter().find(|r| r.0 == item).map(|r| (t, r.0)))
}

pub fn tier_of(item: &str) -> Option<Tier> {
    found(item).map(|x| x.0)
}

fn roll_of(item: &str) -> Option<Roll> {
    found(item).map(|(tier, primary)| Roll { tier, primary, fallback: fallback(tier, primary) })
}

fn draw(v: &[Row], no_hearts: bool, no_ammo: bool, rng: &mut Rng) -> Option<&'static str> {
    let total: u64 = v.iter().map(|r| r.1 * CUT).sum();
    if total == 0 {
        return None;
    }
    loop {
        let mut n: u64 = rng.below(total);
        for r in v {
            if n < r.1 * CUT {
                if n < weight(r, no_hearts, no_ammo) {
                    return Some(r.0);
                }
                break;
            }
            n -= r.1 * CUT;
        }
    }
}

fn quotas(n: usize, c: [u32; 5]) -> [usize; 5] {
    let sum: usize = c.iter().map(|x| *x as usize).sum::<usize>().max(1);
    let mut out: [usize; 5] = c.map(|x| n * x as usize / sum);
    let mut order: [usize; 5] = [0, 1, 2, 3, 4];
    order.sort_by_key(|k| Reverse(n * c[*k] as usize % sum));
    let left: usize = n - out.iter().sum::<usize>();
    for k in order.into_iter().take(left) {
        out[k] += 1;
    }
    out
}

fn deal(q: [usize; 5]) -> Vec<Tier> {
    let n: usize = q.iter().sum();
    let mut used: [usize; 5] = [0; 5];
    let mut out: Vec<Tier> = Vec::with_capacity(n);
    for at in 1..=n {
        let due = |k: usize| (q[k] * at) as i64 - (used[k] * n) as i64;
        if let Some(k) = (0..TIERS.len()).filter(|k| used[*k] < q[*k]).max_by_key(|k| (due(*k), Reverse(*k))) {
            used[k] += 1;
            out.push(TIERS[k]);
        }
    }
    out
}

fn swaps(d: &Data, item: &str) -> bool {
    tier_of(item).is_some() || JUNK.contains(&item) || is_cure_item(item) || d.item(item).and_then(|i| i.actor.as_deref()).is_some_and(|a| bags_of(a, Bag::One).is_some())
}

pub(crate) fn names(d: &Data) -> impl Iterator<Item = &str> {
    d.items.iter().map(|i| i.name.as_str()).filter(|n| swaps(d, n))
}

#[cfg(test)]
pub(crate) fn lump(d: &Data, item: &str) -> String {
    if swaps(d, item) { "junk fill".to_string() } else { item.to_string() }
}

pub fn settle(d: &Data, left: &mut BM<String, isize>) {
    let mut over: isize = 0;
    for n in names(d) {
        if let Some(v) = left.get_mut(n).filter(|v| **v < 0) {
            over -= *v;
            *v = 0;
        }
    }
    for n in [FROM, TO].into_iter().chain(names(d)) {
        if let Some(v) = left.get_mut(n).filter(|v| **v > 0) {
            let m: isize = over.min(*v);
            *v -= m;
            over -= m;
        }
    }
}

pub fn fit_actors(d: &Data, item: &str, want: usize, acts: &mut Vec<String>) {
    if swaps(d, item) {
        adjust(d, item, want as isize - acts.len() as isize, acts);
    }
}

fn narrow(v: Vec<Row>, keep: impl Fn(&Row) -> bool) -> Vec<Row> {
    let few: Vec<Row> = v.iter().copied().filter(keep).collect();
    if few.is_empty() { v } else { few }
}

impl Ctx<'_> {
    fn name(&self, l: LocId) -> &str {
        &self.w.locs[l].name
    }

    fn fits(&self, item: &str, l: LocId) -> bool {
        self.w.item(item).is_some_and(|i| (self.ok)(i, l))
    }

    fn filler(&self, i: ItemId) -> bool {
        let n: &str = &self.w.items.names[i];
        swaps(self.d, n)
            && !SHIELDS.contains(&n)
            && !(self.p.chus && n.starts_with(CHUS))
            && self.d.item(n).is_some_and(|x| x.kind != "Shop")
            && (!self.w.items.adv[i] || self.w.users[i].is_empty())
    }

    fn slots(&self, got: &Placement) -> Vec<LocId> {
        let mut out: Vec<LocId> = self.open.iter().copied().filter(|l| !is_spot(self.name(*l)) && got.get(*l).is_some_and(|i| self.filler(i))).collect();
        out.sort_unstable();
        out
    }

    fn child(&self, s: &Search, l: LocId) -> bool {
        let lc: &Loc = &self.w.locs[l];
        let cnt: Vec<u32> = vec![u32::from(u8::MAX); self.w.items.names.len()];
        let c: Rc = Rc { cnt: &cnt, age: Some(Age::Child), tod: ALL_TIME, region: lc.region, q: None };
        s.region_reached(lc.region, Some(Age::Child)) && (lc.rule.always || (!lc.rule.never && eval(&lc.rule.node, &c)))
    }

    fn gates(&self, got: &Placement) -> Vec<Gate> {
        if self.p.no_logic {
            return Vec::new();
        }
        let jars: Vec<ItemId> = TIERS.into_iter().flat_map(rows).filter(|r| r.2 == Tag::Magic).filter_map(|r| self.w.item(r.0)).collect();
        let mut out: Vec<Gate> = gates(self.d, self.w, self.p.bag, got);
        out.extend(magic(self.w, got, jars));
        out
    }

    pub(crate) fn apply(&self, got: &mut Placement, seed: &str) -> JunkRolls {
        let (hearts, ammo): (bool, bool) = (self.p.difficulty.no_hearts, self.p.difficulty.no_ammo);
        let sph: Vec<usize> = sphere_of(self.w, got, self.open);
        let gs: Vec<Gate> = self.gates(got);
        let end: Search = explore(self.w, got, &[]);
        let mut at: Vec<LocId> = self.slots(got);
        Rng::from_text(&format!("{seed} junk fill")).shuffle(&mut at);
        at.sort_by_key(|l| sph[*l]);
        let (shut, live): (Vec<LocId>, Vec<LocId>) = at.into_iter().partition(|l| self.p.excluded.iter().any(|e| e == self.name(*l)));
        let mut mixed: Vec<LocId> = live.clone();
        Rng::from_text(&format!("{seed} junk fill traps")).shuffle(&mut mixed);
        let homes: Vec<&str> = mixed.iter().map(|l| self.name(*l)).collect();
        let cold: BS<&str> = crate::frost::homes(self.d, self.s, &homes);
        let mode: Mode = self.p.item_pool;
        let dealt: Vec<(LocId, Tier)> = [(live, curve(mode)), (shut, shut_curve(mode))]
            .into_iter()
            .flat_map(|(v, c)| {
                let t: Vec<Tier> = deal(quotas(v.len(), c));
                v.into_iter().zip(t)
            })
            .collect();
        let mut out: JunkRolls = JunkRolls::new();
        for (l, tier) in dealt {
            let name: &str = self.name(l);
            let fits = |r: &&Row| {
                let chu: bool = self.p.chus && r.0.starts_with(CHUS);
                let deku: bool = r.0 == DEKU && !self.p.ageless.deku_shield && !self.child(&end, l);
                !chu && !deku && self.fits(r.0, l)
            };
            let all: Vec<Row> = rows(tier).iter().filter(fits).copied().collect();
            let late: Vec<Row> = narrow(all, |r| !self.w.item(r.0).is_some_and(|i| gs.iter().any(|g| g.early(i, l))));
            let v: Vec<Row> = if cold.contains(name) { narrow(late, |r| junk(self.d, r.0)) } else { late };
            let mut rng: Rng = Rng::from_text(&format!("{seed} junk fill {name}"));
            let item: Option<&'static str> = draw(&v, hearts, ammo, &mut rng).or_else(|| [fallback(tier, ""), TO, FROM].into_iter().find(|n| self.fits(n, l)));
            if let Some(i) = item
                && let Some(id) = self.w.item(i)
            {
                got.put(l, id);
                out.insert(name.to_string(), Roll { tier, primary: i, fallback: fallback(tier, i) });
            } else if let Some(r) = got.get(l).and_then(|i| roll_of(&self.w.items.names[i])) {
                out.insert(name.to_string(), r);
            }
        }
        out
    }

    pub(crate) fn refresh(&self, was: &Placement, got: &Placement, rolls: &mut JunkRolls) {
        for l in self.open.iter().copied().filter(|l| was.get(*l) != got.get(*l)) {
            rolls.remove(self.name(l));
            if let Some(r) = got.get(l).filter(|i| self.filler(*i)).and_then(|i| roll_of(&self.w.items.names[i])) {
                rolls.insert(self.name(l).to_string(), r);
            }
        }
    }

    pub(crate) fn read(&self, base: &Placement, got: &Placement, away: &[&str]) -> JunkRolls {
        let mut out: JunkRolls = JunkRolls::new();
        self.refresh(&Placement::new(self.w.locs.len()), got, &mut out);
        for n in SHIELDS {
            let Some((i, r)) = self.w.item(n).zip(roll_of(n)) else {
                continue;
            };
            let at = |g: &Placement| self.open.iter().copied().filter(|l| g.get(*l) == Some(i)).collect::<Vec<LocId>>();
            let here: Vec<LocId> = at(got);
            if here.len() + away.iter().filter(|x| **x == n).count() > at(base).len() {
                out.extend(here.into_iter().map(|l| (self.name(l).to_string(), r)));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::NO_AMMO;
    use crate::item_pool::SETTING;
    use crate::settings::Value;
    use crate::slice::chest_targets::actors_for;
    use crate::slice::generate::{generate_data, GenOpts, Generated};
    use crate::slice::starts::rebuild;

    const ALL: [Mode; 6] = [Mode::Ludicrous, Mode::Plentiful, Mode::Generous, Mode::Balanced, Mode::Scarce, Mode::Minimal];

    fn many(mode: Mode, more: &[(&str, Value)]) -> Settings {
        let mut s: Settings = Settings::default();
        for k in ["shuffle_chests", "shuffle_freestanding_items", "shuffle_grass", "shuffle_pots"] {
            s.set(k, Value::s("all")).unwrap();
        }
        s.set(SETTING, Value::s(mode.as_str())).unwrap();
        for (k, v) in more {
            s.set(k, v.clone()).unwrap();
        }
        s.finish().unwrap()
    }

    fn roll(d: &Data, s: &Settings, seed: &str) -> Generated {
        let g: Generated = generate_data(d, s, seed, &GenOpts::default()).unwrap();
        actors_for(d, &g.seed_file).unwrap();
        for (l, r) in &g.junk {
            assert_eq!(g.seed_file.placements[l], r.primary, "{l}");
            assert_eq!(r.fallback, fallback(r.tier, r.primary), "{l}");
        }
        g
    }

    fn counts(g: &Generated, shut: &[String]) -> [usize; 5] {
        TIERS.map(|t| g.junk.iter().filter(|(l, r)| r.tier == t && !shut.contains(l)).count())
    }

    fn tagged(g: &Generated, tag: Tag) -> usize {
        let items: Vec<&str> = TIERS.into_iter().flat_map(rows).filter(|r| r.2 == tag).map(|r| r.0).collect();
        g.seed_file.placements.values().filter(|i| items.contains(&i.as_str())).count()
    }

    #[test]
    fn feat_every_mode_has_the_approved_curve_and_exact_quotas() {
        let want: [([u32; 5], [usize; 5]); 6] = [
            ([25, 35, 40, 0, 0], [2, 2, 3, 0, 0]),
            ([10, 18, 27, 25, 20], [1, 1, 2, 2, 1]),
            ([12, 20, 28, 25, 15], [1, 1, 2, 2, 1]),
            ([5, 10, 15, 25, 45], [0, 1, 1, 2, 3]),
            ([2, 5, 10, 23, 60], [0, 0, 1, 2, 4]),
            ([0, 0, 5, 15, 80], [0, 0, 0, 1, 6]),
        ];
        for (m, (c, seven)) in ALL.into_iter().zip(want) {
            assert_eq!(curve(m), c, "{m:?}");
            assert_eq!(c.iter().sum::<u32>(), 100, "{m:?}");
            assert_eq!(quotas(100, c), c.map(|x| x as usize), "{m:?}");
            assert_eq!(quotas(7, c), seven, "{m:?}");
            for n in 0..400 {
                let q: [usize; 5] = quotas(n, c);
                assert_eq!(q.iter().sum::<usize>(), n, "{m:?}");
                assert!((0..5).all(|k| (q[k] * 100).abs_diff(n * c[k] as usize) < 100), "{m:?} {n} {q:?}");
            }
        }
        assert_eq!(quotas(70, shut_curve(Mode::Ludicrous)), [0, 0, 0, 25, 45]);
    }

    #[test]
    fn feat_a_deal_uses_every_quota_and_never_clusters_a_tier() {
        for m in ALL {
            for n in [1, 7, 60, 333, 2000] {
                let q: [usize; 5] = quotas(n, curve(m));
                let v: Vec<Tier> = deal(q);
                assert_eq!(TIERS.map(|t| v.iter().filter(|x| **x == t).count()), q, "{m:?} {n}");
                for size in [5, 20, 80] {
                    for part in v.chunks(size) {
                        for (k, t) in TIERS.into_iter().enumerate() {
                            let have: usize = part.iter().filter(|x| **x == t).count();
                            assert!((have * n).abs_diff(q[k] * part.len()) <= 3 * n, "{m:?} {n} {size} {t:?} {have}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn feat_a_scaled_draw_keeps_a_quarter_of_the_weight_and_only_ever_drops_the_scaled_kind() {
        assert_eq!(TIERS.map(|t| rows(t).iter().map(|r| r.1).sum::<u64>()), [100, 120, 110, 100, 100]);
        assert_eq!(low(true, false).iter().find(|r| r.0 == "Recovery Heart"), Some(&("Recovery Heart", 20)));
        assert_eq!(low(false, true).iter().find(|r| r.0 == "Recovery Heart"), Some(&("Recovery Heart", 80)));
        for t in TIERS {
            let kind = |n: &str| rows(t).iter().find(|r| r.0 == n).unwrap().2;
            let mut heals: [usize; 2] = [0, 0];
            for k in 0..8000 {
                let [off, on]: [&str; 2] = [false, true].map(|x| draw(rows(t), x, false, &mut Rng::from_text(&format!("draw {k}"))).unwrap());
                assert!(kind(on) != Tag::Heal || kind(off) == Tag::Heal);
                heals[0] += usize::from(kind(off) == Tag::Heal);
                heals[1] += usize::from(kind(on) == Tag::Heal);
            }
            let sum = |cut: bool| rows(t).iter().map(|r| weight(r, cut, false)).sum::<u64>() as usize;
            let part = |cut: bool| 8000 * rows(t).iter().filter(|r| r.2 == Tag::Heal).map(|r| weight(r, cut, false)).sum::<u64>() as usize / sum(cut);
            assert!(heals[0].abs_diff(part(false)) < 250 && heals[1].abs_diff(part(true)) < 250, "{t:?} {heals:?}");
        }
    }

    #[test]
    fn feat_tiers_have_their_fallback_and_price_and_no_item_sits_in_two() {
        let d: Data = Data::load().unwrap();
        let all: Vec<&str> = TIERS.into_iter().flat_map(rows).map(|r| r.0).collect();
        assert_eq!((all.len(), all.iter().collect::<BS<&&str>>().len()), (32, 32));
        assert!(all.iter().all(|n| d.item(n).is_some()));
        assert_eq!(TIERS.map(|t| fallback(t, "")), ["Rupees (200)", "Rupees (50)", "Rupees (20)", TO, TO]);
        assert_eq!(fallback(Tier::D, FROM), FROM);
        assert_eq!(TIERS.map(price), [100, 50, 20, 10, 5]);
    }

    #[test]
    fn feat_seeds_hold_the_exact_quotas_spread_over_the_spheres() {
        let d: Data = Data::load().unwrap();
        for m in ALL {
            let g: Generated = roll(&d, &many(m, &[]), "junk spheres");
            let n: [usize; 5] = counts(&g, &[]);
            let total: usize = n.iter().sum();
            assert!(total > if m == Mode::Ludicrous { 0 } else { 200 }, "{m:?} {total}");
            assert_eq!(n, quotas(total, curve(m)), "{m:?}");
            let (w, got): (World, Placement) = rebuild(&d, &g.seed_file).unwrap();
            let sph: Vec<usize> = sphere_of(&w, &got, &w.real);
            let mut at: BM<usize, Vec<Tier>> = BM::new();
            for (l, r) in &g.junk {
                at.entry(sph[w.loc(l).unwrap()]).or_default().push(r.tier);
            }
            println!("{m:?}: {n:?} over {} spheres", at.len());
            for (s, v) in at.iter().filter(|x| x.1.len() >= 40) {
                for (k, t) in TIERS.into_iter().enumerate() {
                    let have: usize = v.iter().filter(|x| **x == t).count();
                    let even: usize = v.len() * n[k] / total;
                    assert!(have.abs_diff(even) <= 4 + v.len() / 10, "{m:?} sphere {s}: {have} {t:?} of {}, even is {even}", v.len());
                }
            }
        }
    }

    #[test]
    fn feat_fewer_hearts_and_less_ammo_never_add_what_they_cut() {
        let d: Data = Data::load().unwrap();
        for m in ALL {
            let base: Generated = roll(&d, &many(m, &[]), "junk cuts");
            for (k, tag) in [(crate::difficulty::NO_HEARTS, Tag::Heal), (NO_AMMO, Tag::Ammo)] {
                let g: Generated = roll(&d, &many(m, &[(k, Value::Bool(true))]), "junk cuts");
                let (off, on): (usize, usize) = (tagged(&base, tag), tagged(&g, tag));
                println!("{m:?} {tag:?}: {off} off, {on} on");
                assert!(on <= off, "{m:?} {tag:?}: {off} off, {on} on");
                assert_eq!(counts(&g, &[]), counts(&base, &[]), "{m:?} {tag:?}");
            }
        }
    }

    #[test]
    fn feat_bombchus_in_logic_keeps_bombchus_out_of_the_junk() {
        let d: Data = Data::load().unwrap();
        let chus = |g: &Generated| g.junk.values().filter(|r| r.primary.starts_with(CHUS)).count();
        assert!(chus(&roll(&d, &many(Mode::Generous, &[]), "junk chus")) > 0);
        let s: Settings = many(Mode::Generous, &[("bombchus_in_logic", Value::Bool(true))]);
        assert_eq!(chus(&roll(&d, &s, "junk chus")), 0);
    }

    #[test]
    fn feat_a_junk_deku_shield_never_waits_at_an_adult_only_check() {
        let d: Data = Data::load().unwrap();
        let mut n: usize = 0;
        for k in 0..4 {
            let s: Settings = many(Mode::Generous, &[]);
            let g: Generated = roll(&d, &s, &format!("junk shields {k}"));
            let p: Plan = crate::slice::support::plan(&s).unwrap();
            let (w, got): (World, Placement) = rebuild(&d, &g.seed_file).unwrap();
            let c: Ctx = Ctx { d: &d, w: &w, p: &p, s: &s, open: &w.real, ok: &|_, _| true };
            let end: Search = explore(&w, &got, &[]);
            for l in g.junk.iter().filter(|x| x.1.primary == DEKU).map(|x| x.0) {
                assert!(c.child(&end, w.loc(l).unwrap()), "{l}");
                n += 1;
            }
        }
        assert!(n > 0);
    }

    #[test]
    fn feat_excluded_checks_only_hold_the_two_low_tiers() {
        let d: Data = Data::load().unwrap();
        let names: Vec<String> = roll(&d, &many(Mode::Balanced, &[]), "junk shut").seed_file.placements.keys().filter(|l| l.starts_with("KF ") || l.starts_with("LW ")).cloned().collect();
        let list: Vec<&str> = names.iter().map(|l| l.as_str()).collect();
        for m in ALL {
            let g: Generated = roll(&d, &many(m, &[("disabled_locations", Value::set(&list))]), "junk shut");
            assert!(names.iter().all(|l| junk(&d, &g.seed_file.placements[l])), "{m:?}");
            assert!(names.iter().filter_map(|l| g.junk.get(l)).all(|r| r.tier >= Tier::C), "{m:?}");
            let n: [usize; 5] = counts(&g, &names);
            assert_eq!(n, quotas(n.iter().sum(), curve(m)), "{m:?}");
        }
    }

    #[test]
    fn feat_every_mode_works_with_ice_traps_starting_items_souls_and_a_triforce_hunt() {
        let d: Data = Data::load().unwrap();
        for m in ALL {
            let s: Settings = many(
                m,
                &[
                    ("starting_items", Value::set(&["bow"])),
                    (crate::triforce::SETTING, Value::Bool(true)),
                    (crate::boss_souls::SETTING, Value::s("dungeons")),
                    (crate::enemy_souls::SETTING, Value::Bool(true)),
                    (crate::qol::NAVI, Value::s("dungeons")),
                    (crate::frost::SETTING, Value::Bool(true)),
                    (crate::frost::COUNT, Value::Int(crate::frost::MAX)),
                ],
            );
            let o: GenOpts = GenOpts { extras: true, ..GenOpts::default() };
            let g: Generated = generate_data(&d, &s, "junk mixed", &o).unwrap();
            let (w, got): (World, Placement) = rebuild(&d, &g.seed_file).unwrap();
            assert!(explore(&w, &got, &[]).won(), "{m:?}");
            let traps: usize = g.seed_file.placements.values().filter(|i| *i == crate::frost::TRAP).count();
            assert_eq!(traps, crate::frost::MAX as usize, "{m:?}");
            assert!(g.junk.iter().all(|(l, r)| g.seed_file.placements[l] == r.primary), "{m:?}");
            let out: crate::settings::seed::SeedFile = crate::frost::prepare(&crate::key_rings::prepare(&g.seed_file)).unwrap().0;
            actors_for(&d, &out).unwrap();
        }
    }

    #[test]
    fn feat_every_silver_rupee_spot_keeps_a_rupee_beside_the_junk() {
        let d: Data = Data::load().unwrap();
        let s: Settings = many(Mode::Balanced, &[(crate::slice::silver::SETTING, Value::Bool(true)), ("navi_return", Value::s("dungeons"))]);
        let g: Generated = roll(&d, &s, "junk silver");
        let at: Vec<&String> = g.seed_file.placements.iter().filter(|(l, _)| is_spot(l)).map(|(_, i)| i).collect();
        assert!(!at.is_empty());
        assert!(at.iter().all(|i| crate::slice::silver::junk(i).is_some()), "{at:?}");
    }

    #[test]
    fn feat_the_spoiler_and_seed_file_name_the_tier_and_fallback_of_every_junk_check() {
        let of = |t: Tier, item: &str| label(item, &JunkMark { tier: t, fallback: fallback(t, item).to_string() });
        assert_eq!(of(Tier::S, "Blue Potion Refill"), "Blue Potion Refill [S -> Rupees (200)]");
        assert_eq!(of(Tier::A, "Rupees (50)"), "Rupees (50) [A]");
        assert_eq!(of(Tier::D, FROM), "Rupee (1) [D]");
        let d: Data = Data::load().unwrap();
        let s: Settings = many(Mode::Balanced, &[(crate::frost::SETTING, Value::Bool(true)), (crate::frost::COUNT, Value::Int(5))]);
        let g: Generated = generate_data(&d, &s, "junk spoiler", &GenOpts { spoiler: true, extras: true, ..GenOpts::default() }).unwrap();
        assert_eq!(g.seed_file.junk, marks(&g.junk));
        assert_eq!(crate::settings::seed::SeedFile::parse(&g.seed_file.to_text()).unwrap(), g.seed_file);
        let t: String = g.spoiler.unwrap();
        let [a, b, c, e, f]: [usize; 5] = TIERS.map(|t| g.junk.values().filter(|r| r.tier == t).count());
        assert!(t.lines().any(|l| l == format!("Junk Fill: {a} S, {b} A, {c} B, {e} C, {f} D")));
        for (l, m) in &g.seed_file.junk {
            assert!(t.contains(&format!("  {l}: {} (vanilla ", label(&g.seed_file.placements[l], m))), "{l}");
        }
        assert!(g.seed_file.placements.iter().filter(|(_, i)| *i == crate::frost::TRAP).all(|(l, _)| !g.junk.contains_key(l)));
    }

    #[test]
    fn feat_added_junk_settles_against_the_missing_rupees() {
        let d: Data = Data::load().unwrap();
        let of = |v: &[(&str, isize)]| v.iter().map(|(k, n)| (k.to_string(), *n)).collect::<BM<String, isize>>();
        let mut left: BM<String, isize> = of(&[(FROM, 7), (TO, 3), ("Bombs (5)", -4), ("Milk Refill", -2), (DEKU, -1), ("Rupees (200)", -1), ("Piece of Heart", 1)]);
        settle(&d, &mut left);
        assert_eq!(left, of(&[(FROM, 0), (TO, 2), ("Bombs (5)", 0), ("Milk Refill", 0), (DEKU, 0), ("Rupees (200)", 0), ("Piece of Heart", 1)]));
    }

    #[test]
    fn feat_every_junk_item_fits_any_number_of_checks() {
        let d: Data = Data::load().unwrap();
        for r in TIERS.into_iter().flat_map(rows) {
            for (had, want) in [(0, 3), (3, 1)] {
                let mut acts: Vec<String> = vec![d.item(r.0).unwrap().actor.clone().unwrap(); had];
                fit_actors(&d, r.0, want, &mut acts);
                assert_eq!(acts, vec![d.item(r.0).unwrap().actor.clone().unwrap(); want], "{}", r.0);
            }
        }
    }
}
