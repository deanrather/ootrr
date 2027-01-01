use std::cmp::Reverse;
use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::sync::OnceLock as Once;

use crate::bombchu_bag::Bag;
use crate::error::{Error as E, Res};
use crate::item_pool::cures::is_cure_item;
use crate::item_pool::nut::ITEM as NUT;
use crate::item_pool::{Mode, MODES};
use crate::json::{self as js, Json as J};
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
const WEIGHTS: &str = include_str!("../../../../data/junk_pool_weights.json");
const WEIGHTS_FILE: &str = "data/junk_pool_weights.json";
const LOW_MAX: u8 = 4;
pub const RARITY_MIN: u8 = 1;
pub const RARITY_MAX: u8 = 10;
pub const RARITIES: usize = RARITY_MAX as usize;

const ENTRIES: [Entry; 33] = [
    entry(TO, 1, 40, TO, 5, Tag::Rupee),
    entry(FROM, 1, 10, FROM, 5, Tag::Rupee),
    entry("Deku Seeds (5)", 2, 20, TO, 5, Tag::Ammo),
    entry(NUT, 2, 15, TO, 5, Tag::Ammo),
    entry("Small Magic Jar", 2, 15, TO, 5, Tag::Magic),
    entry("Recovery Heart", 3, 20, TO, 10, Tag::Heal),
    entry("Magic Jar (Large)", 3, 20, TO, 10, Tag::Magic),
    entry("Bombs (5)", 4, 14, TO, 10, Tag::Ammo),
    entry("Arrows (5)", 4, 14, TO, 10, Tag::Ammo),
    entry(SEED, 4, 12, TO, 10, Tag::Utility),
    entry("Deku Nuts (5)", 4, 10, TO, 10, Tag::Ammo),
    entry("Deku Stick (1)", 4, 10, TO, 10, Tag::Ammo),
    entry("Rupees (20)", 5, 20, "Rupees (20)", 20, Tag::Rupee),
    entry("Deku Sticks (3)", 5, 10, "Rupees (20)", 20, Tag::Ammo),
    entry("Deku Nuts (10)", 5, 10, "Rupees (20)", 20, Tag::Ammo),
    entry("Bombs (10)", 6, 15, "Rupees (20)", 20, Tag::Ammo),
    entry("Arrows (10)", 6, 15, "Rupees (20)", 20, Tag::Ammo),
    entry("Bombchus (5)", 6, 10, "Rupees (20)", 20, Tag::Ammo),
    entry("Milk Refill", 6, 15, "Rupees (20)", 20, Tag::Heal),
    entry("Fairy Refill", 6, 15, "Rupees (20)", 20, Tag::Heal),
    entry("Rupees (50)", 7, 20, "Rupees (50)", 50, Tag::Rupee),
    entry("Bombs (20)", 7, 10, "Rupees (50)", 50, Tag::Ammo),
    entry("Arrows (30)", 7, 10, "Rupees (50)", 50, Tag::Ammo),
    entry("Bombchus (10)", 7, 10, "Rupees (50)", 50, Tag::Ammo),
    entry("Red Potion Refill", 8, 20, "Rupees (50)", 50, Tag::Heal),
    entry("Green Potion Refill", 8, 15, "Rupees (50)", 50, Tag::Magic),
    entry("Full Heal", 8, 20, "Rupees (50)", 50, Tag::Heal),
    entry("Full Magic", 8, 15, "Rupees (50)", 50, Tag::Magic),
    entry("Rupees (200)", 9, 16, "Rupees (200)", 200, Tag::Rupee),
    entry(DEKU, 9, 22, "Rupees (50)", 50, Tag::Shield),
    entry("Hylian Shield", 9, 22, "Rupees (50)", 50, Tag::Shield),
    entry("Blue Potion Refill", 10, 20, "Rupees (200)", 200, Tag::Heal),
    entry("Full Heal + Magic", 10, 20, "Rupees (200)", 200, Tag::Heal),
];

type Curve = [u32; RARITIES];
type Weights = BM<Mode, Curve>;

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
struct Entry {
    item: &'static str,
    rarity: u8,
    weight: u64,
    fallback: &'static str,
    price: i32,
    tag: Tag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roll {
    pub rarity: u8,
    pub primary: &'static str,
    pub fallback: &'static str,
}

pub type JunkRolls = BM<String, Roll>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JunkMark {
    pub rarity: u8,
    pub fallback: String,
}

const fn entry(item: &'static str, rarity: u8, weight: u64, fallback: &'static str, price: i32, tag: Tag) -> Entry {
    Entry { item, rarity, weight, fallback, price, tag }
}

pub fn marks(rolls: &JunkRolls) -> BM<String, JunkMark> {
    rolls.iter().map(|(l, r)| (l.clone(), JunkMark { rarity: r.rarity, fallback: r.fallback.to_string() })).collect()
}

pub fn label(item: &str, m: &JunkMark) -> String {
    let (name, rarity): (&str, u8) = (shown(item), m.rarity);
    if item == m.fallback { format!("{name} [R{rarity}]") } else { format!("{name} [R{rarity} -> {}]", shown(&m.fallback)) }
}

pub fn summary(junk: &BM<String, JunkMark>) -> String {
    let count = |r: u8| junk.values().filter(|m| m.rarity == r).count();
    let n: Vec<String> = (RARITY_MIN..=RARITY_MAX).map(|r| (r, count(r))).filter(|x| x.1 > 0).map(|(r, n)| format!("{n} R{r}")).collect();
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

fn bad(what: &str) -> E {
    E::Msg(format!("{WEIGHTS_FILE}: {what}"))
}

fn parse_weights(t: &str) -> Res<Weights> {
    let j: J = js::parse(t).map_err(|e| bad(&e.to_string()))?;
    let top: &[(String, J)] = j.as_obj().ok_or_else(|| bad("the top level is not an object"))?;
    let mut w: Weights = Weights::new();
    for (name, v) in top {
        let m: Mode = Mode::parse(name).ok_or_else(|| bad(&format!("{name} is not an item pool choice")))?;
        let mut row: Curve = [0; RARITIES];
        for (x, r) in row.iter_mut().zip(RARITY_MIN..) {
            let n: i64 = v.get(&r.to_string()).and_then(J::as_i64).ok_or_else(|| bad(&format!("{name}: rarity {r} is missing or not a whole number")))?;
            *x = u32::try_from(n).ok().filter(|n| *n <= 100).ok_or_else(|| bad(&format!("{name}: rarity {r} is not from 0 to 100")))?;
        }
        if v.as_obj().is_some_and(|o| o.len() != RARITIES) {
            return Err(bad(&format!("{name} has a key that is not a rarity from {RARITY_MIN} to {RARITY_MAX}")));
        }
        let sum: u32 = row.iter().sum();
        if sum != 100 {
            return Err(bad(&format!("{name} adds up to {sum}, not 100")));
        }
        w.insert(m, row);
    }
    if let Some((m, _)) = MODES.iter().find(|x| !w.contains_key(&x.0)) {
        return Err(bad(&format!("{} is missing", m.as_str())));
    }
    Ok(w)
}

fn curve(m: Mode) -> Res<Curve> {
    static W: Once<Result<Weights, String>> = Once::new();
    let w: &Weights = W.get_or_init(|| parse_weights(WEIGHTS).map_err(|e| e.to_string())).as_ref().map_err(|e| E::Msg(e.clone()))?;
    w.get(&m).copied().ok_or_else(|| bad(&format!("{} is missing", m.as_str())))
}

fn shut_curve(m: Mode) -> Res<Curve> {
    let mut c: Curve = curve(m)?;
    c[LOW_MAX as usize..].fill(0);
    if c.iter().any(|x| *x > 0) { Ok(c) } else { shut_curve(Mode::Balanced) }
}

fn rows(r: u8) -> impl Iterator<Item = &'static Entry> {
    ENTRIES.iter().filter(move |x| x.rarity == r)
}

fn found(item: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|x| x.item == item)
}

pub fn rarity_of(item: &str) -> Option<u8> {
    found(item).map(|x| x.rarity)
}

pub fn is_shield(item: &str) -> bool {
    SHIELDS.contains(&item)
}

pub fn fallback(item: &str) -> &'static str {
    found(item).map_or(TO, |x| x.fallback)
}

pub fn price(item: &str) -> i32 {
    found(item).map_or(5, |x| x.price)
}

pub fn low() -> Vec<(&'static str, u64)> {
    ENTRIES.iter().filter(|x| x.rarity <= LOW_MAX).map(|x| (x.item, x.weight)).collect()
}

fn roll_of(item: &str) -> Option<Roll> {
    found(item).map(|x| Roll { rarity: x.rarity, primary: x.item, fallback: x.fallback })
}

fn step_down(dealt: u8, fits: impl Fn(&Entry) -> bool) -> u8 {
    let mut r: u8 = dealt;
    while r > RARITY_MIN && rows(r).any(|x| x.tag != Tag::Rupee) && !rows(r).any(|x| x.tag != Tag::Rupee && fits(x)) {
        r -= 1;
    }
    r
}

fn draw(v: &[Entry], rng: &mut Rng) -> Option<&'static str> {
    let mut n: u64 = rng.below(v.iter().map(|x| x.weight).sum());
    for x in v {
        if n < x.weight {
            return Some(x.item);
        }
        n -= x.weight;
    }
    None
}

pub(crate) fn spare_chus(w: &World, p: &Plan, i: ItemId) -> bool {
    !p.chus && w.items.names[i].starts_with(CHUS) && w.users[i].is_empty()
}

fn quotas(n: usize, c: Curve) -> [usize; RARITIES] {
    let sum: usize = c.iter().map(|x| *x as usize).sum::<usize>().max(1);
    let mut out: [usize; RARITIES] = c.map(|x| n * x as usize / sum);
    let mut order: [usize; RARITIES] = std::array::from_fn(|k| k);
    order.sort_by_key(|k| Reverse(n * c[*k] as usize % sum));
    let left: usize = n - out.iter().sum::<usize>();
    for k in order.into_iter().take(left) {
        out[k] += 1;
    }
    out
}

fn deal(q: [usize; RARITIES]) -> Vec<u8> {
    let n: usize = q.iter().sum();
    let mut used: [usize; RARITIES] = [0; RARITIES];
    let mut out: Vec<u8> = Vec::with_capacity(n);
    for at in 1..=n {
        let due = |k: usize| (q[k] * at) as i64 - (used[k] * n) as i64;
        if let Some((k, r)) = (0..RARITIES).zip(RARITY_MIN..).filter(|(k, _)| used[*k] < q[*k]).max_by_key(|(k, _)| (due(*k), Reverse(*k))) {
            used[k] += 1;
            out.push(r);
        }
    }
    out
}

fn swaps(d: &Data, item: &str) -> bool {
    rarity_of(item).is_some() || JUNK.contains(&item) || is_cure_item(item) || d.item(item).and_then(|i| i.actor.as_deref()).is_some_and(|a| bags_of(a, Bag::One).is_some())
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

fn narrow(v: Vec<Entry>, keep: impl Fn(&Entry) -> bool) -> Vec<Entry> {
    let few: Vec<Entry> = v.iter().copied().filter(keep).collect();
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
        let jars: Vec<ItemId> = ENTRIES.iter().filter(|x| x.tag == Tag::Magic).filter_map(|x| self.w.item(x.item)).collect();
        let mut out: Vec<Gate> = gates(self.d, self.w, self.p.bag, got);
        out.extend(magic(self.w, got, jars));
        out
    }

    pub(crate) fn apply(&self, got: &mut Placement, seed: &str) -> Res<JunkRolls> {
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
        let dealt: Vec<(LocId, u8)> = [(live, curve(mode)?), (shut, shut_curve(mode)?)]
            .into_iter()
            .flat_map(|(v, c)| {
                let t: Vec<u8> = deal(quotas(v.len(), c));
                v.into_iter().zip(t)
            })
            .collect();
        let mut out: JunkRolls = JunkRolls::new();
        for (l, r) in dealt {
            let name: &str = self.name(l);
            let fits = |x: &Entry| {
                let chu: bool = self.p.chus && x.item.starts_with(CHUS);
                let deku: bool = x.item == DEKU && !self.p.ageless.deku_shield && !self.child(&end, l);
                !chu && !deku && self.fits(x.item, l)
            };
            let all: Vec<Entry> = rows(step_down(r, fits)).filter(|x| fits(x)).copied().collect();
            let late: Vec<Entry> = narrow(all, |x| !self.w.item(x.item).is_some_and(|i| gs.iter().any(|g| g.early(i, l))));
            let v: Vec<Entry> = if cold.contains(name) { narrow(late, |x| junk(self.d, x.item)) } else { late };
            let mut rng: Rng = Rng::from_text(&format!("{seed} junk fill {name}"));
            if let Some(id) = draw(&v, &mut rng).and_then(|i| self.w.item(i)) {
                got.put(l, id);
            }
            if let Some(x) = got.get(l).and_then(|i| roll_of(&self.w.items.names[i])) {
                out.insert(name.to_string(), x);
            }
        }
        Ok(out)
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
            assert_eq!(Some(*r), roll_of(r.primary), "{l}");
        }
        g
    }

    fn per_rarity(v: impl Iterator<Item = u8>) -> [usize; RARITIES] {
        let mut n: [usize; RARITIES] = [0; RARITIES];
        v.for_each(|r| n[usize::from(r - RARITY_MIN)] += 1);
        n
    }

    fn counts(g: &Generated, shut: &[String]) -> [usize; RARITIES] {
        per_rarity(g.junk.iter().filter(|(l, _)| !shut.contains(l)).map(|(_, r)| r.rarity))
    }

    #[test]
    fn feat_every_mode_has_the_approved_curve_and_exact_quotas() {
        let want: [(Curve, [usize; RARITIES]); 6] = [
            ([0, 0, 0, 0, 16, 24, 17, 18, 17, 8], [0, 0, 0, 0, 1, 2, 1, 1, 1, 1]),
            ([10, 10, 10, 15, 11, 16, 9, 9, 7, 3], [1, 1, 1, 1, 1, 1, 1, 0, 0, 0]),
            ([7, 8, 10, 15, 11, 17, 10, 10, 8, 4], [0, 1, 1, 1, 1, 1, 1, 1, 0, 0]),
            ([22, 23, 10, 15, 6, 9, 5, 5, 3, 2], [2, 2, 1, 1, 0, 1, 0, 0, 0, 0]),
            ([30, 30, 9, 14, 4, 6, 2, 3, 1, 1], [2, 2, 1, 1, 0, 1, 0, 0, 0, 0]),
            ([40, 40, 6, 9, 2, 3, 0, 0, 0, 0], [3, 3, 0, 1, 0, 0, 0, 0, 0, 0]),
        ];
        assert_eq!(parse_weights(WEIGHTS).unwrap().len(), ALL.len());
        for (m, (c, seven)) in ALL.into_iter().zip(want) {
            assert_eq!(curve(m).unwrap(), c, "{m:?}");
            assert_eq!(c.iter().sum::<u32>(), 100, "{m:?}");
            assert_eq!(quotas(100, c), c.map(|x| x as usize), "{m:?}");
            assert_eq!(quotas(7, c), seven, "{m:?}");
            for n in 0..400 {
                let q: [usize; RARITIES] = quotas(n, c);
                assert_eq!(q.iter().sum::<usize>(), n, "{m:?}");
                assert!((0..RARITIES).all(|k| (q[k] * 100).abs_diff(n * c[k] as usize) < 100), "{m:?} {n} {q:?}");
            }
        }
        for m in [Mode::Ludicrous, Mode::Balanced] {
            assert_eq!(shut_curve(m).unwrap(), [22, 23, 10, 15, 0, 0, 0, 0, 0, 0], "{m:?}");
        }
        assert_eq!(shut_curve(Mode::Minimal).unwrap(), [40, 40, 6, 9, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn feat_a_bad_weights_file_names_itself_and_what_is_wrong() {
        let swap = |from: &str, to: &str| {
            assert!(WEIGHTS.contains(from), "{from}");
            WEIGHTS.replacen(from, to, 1)
        };
        let cases: [(String, &str); 10] = [
            ("{".to_string(), ""),
            ("[]".to_string(), "not an object"),
            ("{}".to_string(), "ludicrous is missing"),
            (swap("\"minimal\"", "\"tiny\""), "tiny is not"),
            (WEIGHTS.lines().filter(|l| !l.contains("\"minimal\"")).collect::<Vec<&str>>().join("\n").replace(",\n}", "\n}"), "minimal is missing"),
            (swap("\"5\": 16, ", ""), "ludicrous: rarity 5 is missing"),
            (swap("\"5\": 16", "\"5\": 1.5"), "ludicrous: rarity 5 is missing or not a whole number"),
            (swap("\"5\": 16", "\"5\": -1"), "ludicrous: rarity 5 is not from 0 to 100"),
            (swap("\"5\": 16", "\"5\": 17"), "ludicrous adds up to 101, not 100"),
            (swap("\"10\": 8", "\"10\": 8, \"11\": 0"), "ludicrous has a key"),
        ];
        for (text, want) in cases {
            let e: String = parse_weights(&text).unwrap_err().to_string();
            assert!(e.contains("data/junk_pool_weights.json") && e.contains(want), "{want}: {e}");
        }
    }

    #[test]
    fn feat_a_deal_uses_every_quota_and_never_clusters_a_rarity() {
        for m in ALL {
            for n in [1, 7, 60, 333, 2000] {
                let q: [usize; RARITIES] = quotas(n, curve(m).unwrap());
                let v: Vec<u8> = deal(q);
                assert_eq!(per_rarity(v.iter().copied()), q, "{m:?} {n}");
                for size in [5, 20, 80] {
                    for part in v.chunks(size) {
                        for (k, have) in per_rarity(part.iter().copied()).into_iter().enumerate() {
                            assert!((have * n).abs_diff(q[k] * part.len()) <= 3 * n, "{m:?} {n} {size} R{} {have}", k + 1);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn feat_a_draw_follows_the_weight_of_each_item() {
        assert_eq!(low().len(), 12);
        assert_eq!(low().iter().find(|r| r.0 == "Recovery Heart"), Some(&("Recovery Heart", 20)));
        assert_eq!(draw(&[], &mut Rng::from_text("draw")), None);
        for (r, want) in (RARITY_MIN..=RARITY_MAX).zip([50, 50, 40, 60, 40, 70, 50, 70, 60, 40]) {
            let v: Vec<Entry> = rows(r).copied().collect();
            let sum: u64 = v.iter().map(|x| x.weight).sum();
            assert_eq!(sum, want, "R{r}");
            let got: Vec<&str> = (0..8000).map(|k| draw(&v, &mut Rng::from_text(&format!("draw {k}"))).unwrap()).collect();
            for x in &v {
                let have: usize = got.iter().filter(|n| **n == x.item).count();
                assert!(have.abs_diff((8000 * x.weight / sum) as usize) < 250, "R{r} {} {have}", x.item);
            }
        }
    }

    #[test]
    fn feat_every_item_has_one_rarity_a_placeable_fallback_and_a_price_that_covers_it() {
        let d: Data = Data::load().unwrap();
        let worth: BM<&str, i32> = BM::from([(FROM, 1), (TO, 5), ("Rupees (20)", 20), ("Rupees (50)", 50), ("Rupees (200)", 200)]);
        assert_eq!(ENTRIES.iter().map(|x| x.item).collect::<BS<&str>>().len(), ENTRIES.len());
        for x in &ENTRIES {
            assert!(d.item(x.item).is_some(), "{}", x.item);
            let other: &crate::slice::data::Item = d.item(x.fallback).unwrap();
            assert!(other.actor.is_some() && !other.world.is_empty(), "{} to {}", x.item, x.fallback);
            assert!(x.price >= worth[x.fallback], "{} costs {} and falls back to {}", x.item, x.price, x.fallback);
            assert_eq!((rarity_of(x.item), fallback(x.item), price(x.item)), (Some(x.rarity), x.fallback, x.price));
            assert!(x.tag != Tag::Rupee || x.item == x.fallback, "{}", x.item);
        }
        assert_eq!((rarity_of("Boomerang"), fallback("Boomerang"), price("Boomerang")), (None, TO, 5));
        for n in SHIELDS {
            assert_eq!((rarity_of(n), fallback(n), price(n)), (Some(9), "Rupees (50)", 50), "{n}");
        }
    }

    #[test]
    fn feat_a_rarity_with_only_rupees_left_steps_down_and_the_lowest_never_does() {
        assert_eq!(step_down(9, |x| x.tag != Tag::Shield), 8);
        assert_eq!(step_down(9, |x| x.item != DEKU), 9);
        assert_eq!(step_down(7, |x| x.tag != Tag::Ammo), 6);
        assert_eq!(step_down(10, |x| x.tag == Tag::Rupee), 1);
        assert_eq!(step_down(1, |_| false), 1);
    }

    #[test]
    fn bug_rupees_200_do_not_pile_up_where_key_items_may_not_lie() {
        let d: Data = Data::load().unwrap();
        let s: Settings = many(Mode::Generous, &[(crate::progression_places::SETTING, Value::set(&["chests"]))]);
        let g: Generated = roll(&d, &s, "junk step down");
        let p: Plan = crate::slice::support::plan(&s).unwrap();
        let (off, on): (Vec<(&String, &Roll)>, Vec<(&String, &Roll)>) = g.junk.iter().partition(|(l, _)| p.places.is_off(&d, l));
        let big = |v: &[(&String, &Roll)]| v.iter().filter(|x| x.1.primary == "Rupees (200)").count();
        let nine = |v: &[(&String, &Roll)]| v.iter().filter(|x| x.1.rarity == 9).count();
        println!("unticked: {} checks, {} R9, {} Rupees (200), ticked: {} checks, {} R9, {} Rupees (200)", off.len(), nine(&off), big(&off), on.len(), nine(&on), big(&on));
        assert!(off.len() > 200);
        assert_eq!((nine(&off), big(&off)), (0, 0));
    }

    #[test]
    fn feat_seeds_hold_the_exact_quotas_spread_over_the_spheres() {
        let d: Data = Data::load().unwrap();
        for m in ALL {
            let g: Generated = roll(&d, &many(m, &[]), "junk spheres");
            let n: [usize; RARITIES] = counts(&g, &[]);
            let total: usize = n.iter().sum();
            assert!(total > if m == Mode::Ludicrous { 0 } else { 200 }, "{m:?} {total}");
            assert_eq!(n, quotas(total, curve(m).unwrap()), "{m:?}");
            let (w, got): (World, Placement) = rebuild(&d, &g.seed_file).unwrap();
            let sph: Vec<usize> = sphere_of(&w, &got, &w.real);
            let mut at: BM<usize, Vec<u8>> = BM::new();
            for (l, r) in &g.junk {
                at.entry(sph[w.loc(l).unwrap()]).or_default().push(r.rarity);
            }
            println!("{m:?}: {n:?} over {} spheres", at.len());
            for (s, v) in at.iter().filter(|x| x.1.len() >= 40) {
                for (k, have) in per_rarity(v.iter().copied()).into_iter().enumerate() {
                    let even: usize = v.len() * n[k] / total;
                    assert!(have.abs_diff(even) <= 4 + v.len() / 10, "{m:?} sphere {s}: {have} R{} of {}, even is {even}", k + 1, v.len());
                }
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
    fn bug_junk_bombchus_may_lie_where_key_items_may_not() {
        let d: Data = Data::load().unwrap();
        let s: Settings = many(Mode::Generous, &[(crate::progression_places::SETTING, Value::set(&["chests"]))]);
        let g: Generated = roll(&d, &s, "junk chus places");
        let p: Plan = crate::slice::support::plan(&s).unwrap();
        let shut = |item: &str| g.junk.iter().filter(|(l, r)| r.primary == item && p.places.is_off(&d, l)).count();
        println!("unticked places: {} Bombchus (10), {} Bombchus (5)", shut("Bombchus (10)"), shut("Bombchus (5)"));
        assert!(shut("Bombchus (10)") > 0 && shut("Bombchus (5)") > 0);
        assert_eq!((shut(DEKU), shut("Hylian Shield")), (0, 0));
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
    fn feat_excluded_checks_only_hold_the_four_low_rarities() {
        let d: Data = Data::load().unwrap();
        let names: Vec<String> = roll(&d, &many(Mode::Balanced, &[]), "junk shut").seed_file.placements.keys().filter(|l| l.starts_with("KF ") || l.starts_with("LW ")).cloned().collect();
        let list: Vec<&str> = names.iter().map(|l| l.as_str()).collect();
        for m in ALL {
            let g: Generated = roll(&d, &many(m, &[("disabled_locations", Value::set(&list))]), "junk shut");
            assert!(names.iter().all(|l| junk(&d, &g.seed_file.placements[l])), "{m:?}");
            assert!(names.iter().filter_map(|l| g.junk.get(l)).all(|r| r.rarity <= 4), "{m:?}");
            let n: [usize; RARITIES] = counts(&g, &names);
            assert_eq!(n, quotas(n.iter().sum(), curve(m).unwrap()), "{m:?}");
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
    fn feat_the_spoiler_and_seed_file_name_the_rarity_and_fallback_of_every_junk_check() {
        let mark = |rarity: u8, fallback: &str| JunkMark { rarity, fallback: fallback.to_string() };
        assert_eq!(label("Blue Potion Refill", &mark(10, "Rupees (200)")), "Blue Potion Refill [R10 -> Rupees (200)]");
        assert_eq!(label("Rupees (50)", &mark(7, "Rupees (50)")), "Rupees (50) [R7]");
        assert_eq!(label(FROM, &mark(1, FROM)), "Rupee (1) [R1]");
        let few: BM<String, JunkMark> = [("a", 1), ("b", 10), ("c", 1)].into_iter().map(|(l, r)| (l.to_string(), mark(r, TO))).collect();
        assert_eq!(summary(&few), "Junk Fill: 2 R1, 1 R10");
        let d: Data = Data::load().unwrap();
        let s: Settings = many(Mode::Balanced, &[(crate::frost::SETTING, Value::Bool(true)), (crate::frost::COUNT, Value::Int(5))]);
        let g: Generated = generate_data(&d, &s, "junk spoiler", &GenOpts { spoiler: true, extras: true, ..GenOpts::default() }).unwrap();
        assert_eq!(g.seed_file.junk, marks(&g.junk));
        assert_eq!(crate::settings::seed::SeedFile::parse(&g.seed_file.to_text()).unwrap(), g.seed_file);
        let t: String = g.spoiler.unwrap();
        assert!(t.lines().any(|l| l == summary(&g.seed_file.junk)));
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
        for x in &ENTRIES {
            for (had, want) in [(0, 3), (3, 1)] {
                let mut acts: Vec<String> = vec![d.item(x.item).unwrap().actor.clone().unwrap(); had];
                fit_actors(&d, x.item, want, &mut acts);
                assert_eq!(acts, vec![d.item(x.item).unwrap().actor.clone().unwrap(); want], "{}", x.item);
            }
        }
    }
}
