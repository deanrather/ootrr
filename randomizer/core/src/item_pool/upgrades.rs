use std::collections::{BTreeMap as BM, VecDeque as VD};

use crate::boss_souls::is_item as soul;
use crate::error::{Error as E, Res};
use crate::frost::reserve;
use crate::item_pool::junk_fill::{names as supplies, FROM, TO};
use crate::item_pool::Mode;
use crate::logic_items::ItemId;
use crate::open_world::trade_shuffle::by_name;
use crate::open_world::zelda::GONE_ITEMS;
use crate::pool_slots::{take_junk, tier};
use crate::progression_places::refuses;
use crate::rng::Rng;
use crate::search::{explore, Search};
use crate::settings::Settings;
use crate::slice::chest_targets::adjust;
use crate::slice::data::{Data, Item};
use crate::slice::generate::allowed;
use crate::slice::place_rules::junk;
use crate::slice::silver;
use crate::slice::support::{Keep, Plan, Songs};
use crate::start_age::{crosses, needs_door};
use crate::start_items::pool::{self as sp, heart_adjusted_item, CONTAINER, JUNK, PIECES};
use crate::triforce::ITEM as PIECE;
use crate::world::{LocId, Placement, World};

type Cap = (&'static [&'static str], usize);

const TOKEN: &str = "Gold Skulltula Token";
const GROUP: usize = 4;
const FULL_HEARTS: i64 = 12;
const SCARCE: [Cap; 9] = [
    (&["Double Defense"], 0),
    (&["Magic Meter"], 1),
    (&["Deku Stick Capacity"], 1),
    (&["Deku Nut Capacity"], 1),
    (&["Bow"], 2),
    (&["Quiver"], 2),
    (&["Slingshot"], 2),
    (&["Bullet Bag"], 2),
    (&["Bomb Bag"], 2),
];
const SCARCE_CHUS: [Cap; 3] = [(&["Bombchus (5)"], 1), (&["Bombchus (10)"], 2), (&["Bombchus (20)"], 0)];
const MINIMAL: [Cap; 11] = [
    (&[CONTAINER], 0),
    (&PIECES, 0),
    (&["Double Defense"], 0),
    (&["Magic Meter"], 1),
    (&["Deku Stick Capacity"], 0),
    (&["Deku Nut Capacity"], 0),
    (&["Bow"], 1),
    (&["Quiver"], 1),
    (&["Slingshot"], 1),
    (&["Bullet Bag"], 1),
    (&["Bomb Bag"], 1),
];
const MINIMAL_CHUS: [Cap; 1] = [(&["Bombchus (5)", "Bombchus (10)", "Bombchus (20)"], 1)];
const LUXURY: [&str; 3] = ["Biggoron Sword", "Nayrus Love", "Farores Wind"];
const SINGLES: [&str; 21] = [
    "Boomerang",
    "Lens of Truth",
    "Megaton Hammer",
    "Iron Boots",
    "Hover Boots",
    "Goron Tunic",
    "Zora Tunic",
    "Mirror Shield",
    "Biggoron Sword",
    "Kokiri Sword",
    "Master Sword",
    "Fire Arrows",
    "Ice Arrows",
    "Light Arrows",
    "Dins Fire",
    "Farores Wind",
    "Nayrus Love",
    "Stone of Agony",
    "Gerudo Membership Card",
    "Double Defense",
    "Bombchu Bag",
];

fn id(w: &World, name: &str) -> Res<ItemId> {
    w.item(name).ok_or_else(|| E::Msg(format!("{name} is not in the logic item list")))
}

fn caps(mode: Mode, chus: bool) -> impl Iterator<Item = &'static Cap> {
    let (base, packs): (&'static [Cap], &'static [Cap]) = match mode {
        Mode::Scarce => (&SCARCE, &SCARCE_CHUS),
        Mode::Minimal => (&MINIMAL, &MINIMAL_CHUS),
        _ => (&[], &[]),
    };
    base.iter().chain(packs.iter().filter(move |_| chus))
}

fn holding(w: &World, free: &[LocId], base: &Placement, names: &[&str], rng: &mut Rng) -> Vec<LocId> {
    let ids: Vec<ItemId> = names.iter().filter_map(|n| w.item(n)).collect();
    let mut at: Vec<LocId> = free.iter().copied().filter(|l| base.get(*l).is_some_and(|i| ids.contains(&i))).collect();
    at.sort_unstable();
    rng.shuffle(&mut at);
    at
}

fn trim(w: &World, free: &[LocId], base: &mut Placement, rng: &mut Rng, names: &[&str], cap: usize) -> Res<usize> {
    let low: ItemId = id(w, JUNK)?;
    let held: usize = w.start.iter().filter(|x| names.contains(&w.items.names[x.0].as_str())).map(|x| x.1 as usize).sum();
    let gone: Vec<LocId> = holding(w, free, base, names, rng).into_iter().skip(cap.saturating_sub(held)).collect();
    for l in &gone {
        base.put(*l, low);
    }
    Ok(gone.len())
}

fn condense(d: &Data, w: &World, p: &Plan, free: &[LocId], base: &mut Placement, rng: &mut Rng) -> Res<usize> {
    let (low, full): (ItemId, ItemId) = (id(w, JUNK)?, id(w, CONTAINER)?);
    let mut n: usize = 0;
    for g in holding(w, free, base, &PIECES[..1], rng).chunks_exact(GROUP) {
        let Some(at) = g.iter().copied().find(|l| allowed(d, w, p, full, *l)) else {
            continue;
        };
        for l in g {
            base.put(*l, if *l == at { full } else { low });
        }
        n += 1;
    }
    Ok(n)
}

fn split_hearts(w: &World, s: &Settings, free: &[LocId], base: &mut Placement, rng: &mut Rng) -> Res<usize> {
    let (low, piece): (ItemId, ItemId) = (id(w, JUNK)?, id(w, PIECES[0])?);
    let cap: usize = (FULL_HEARTS - s.int("starting_hearts")?).max(0) as usize * GROUP;
    let pieces: Vec<LocId> = holding(w, free, base, &PIECES, rng);
    let full: Vec<LocId> = holding(w, free, base, &[CONTAINER], rng);
    for (n, l) in pieces.iter().chain(&full).enumerate() {
        if n >= cap {
            base.put(*l, low);
        } else if n >= pieces.len() {
            base.put(*l, piece);
        }
    }
    Ok((pieces.len() + full.len()).saturating_sub(cap))
}

fn joins_later(w: &World, p: &Plan) -> Vec<ItemId> {
    let mut out: Vec<ItemId> = (0..w.items.len()).filter(|i| soul(&w.items.names[*i]) || p.rewards.trade && by_name(&w.items.names[*i]).is_some()).collect();
    if let (Some(h), Some(i)) = (p.triforce, w.item(PIECE)) {
        out.extend(std::iter::repeat_n(i, usize::from(h.count)));
    }
    out
}

fn in_hand<'a>(w: &'a World, p: &Plan, free: &[LocId], base: &Placement) -> Search<'a> {
    let mut bare: Placement = base.clone();
    let mut hand: Vec<ItemId> = joins_later(w, p);
    for l in free {
        hand.extend(bare.item[*l].take());
    }
    explore(w, &bare, &hand)
}

fn spare(w: &World, p: &Plan, free: &[LocId], base: &Placement, without: &Placement) -> Res<bool> {
    let keeps = |old: Search, new: Search| old.won() == new.won() && w.real.iter().all(|l| new.loc_access(*l) || !old.loc_access(*l));
    if !keeps(explore(w, base, &[]), explore(w, without, &[])) || !keeps(in_hand(w, p, free, base), in_hand(w, p, free, without)) {
        return Ok(false);
    }
    Ok(!needs_door(p.age, &p.door) || crosses(w, without, free)? || !crosses(w, base, free)?)
}

pub fn prepare_upgrades(d: &Data, w: &World, p: &Plan, s: &Settings, free: &[LocId], base: &mut Placement, seed: &str) -> Res<Vec<String>> {
    let mut rng: Rng = Rng::from_text(&format!("{seed} item pool upgrades"));
    let mut cut: usize = match p.item_pool {
        Mode::Balanced | Mode::Generous => return Ok(Vec::new()),
        Mode::Plentiful | Mode::Ludicrous => {
            let n: usize = condense(d, w, p, free, base, &mut rng)?;
            return Ok(if n > 0 { vec![format!("Item Pool: {} Pieces of Heart became {n} Heart Containers.", n * GROUP)] } else { Vec::new() });
        }
        Mode::Scarce => split_hearts(w, s, free, base, &mut rng)?,
        Mode::Minimal => 0,
    };
    for (names, cap) in caps(p.item_pool, p.chus) {
        cut += trim(w, free, base, &mut rng, names, *cap)?;
    }
    if p.item_pool == Mode::Minimal {
        for name in LUXURY {
            let mut without: Placement = base.clone();
            let n: usize = trim(w, free, &mut without, &mut rng, &[name], 0)?;
            if n > 0 && spare(w, p, free, base, &without)? {
                *base = without;
                cut += n;
            }
        }
    }
    Ok(if cut > 0 { vec![format!("Item Pool: {cut} optional upgrades, hearts and supplies left the item pool and became {JUNK}.")] } else { Vec::new() })
}

pub(super) fn major(i: &Item) -> bool {
    match i.kind.as_str() {
        "Item" => !i.tiers.is_empty() || SINGLES.contains(&i.name.as_str()) || GONE_ITEMS.contains(&i.name.as_str()) || by_name(&i.name).is_some(),
        "SmallKey" | "SmallKeyRing" | "TCGSmallKey" | "TCGSmallKeyRing" | "BossKey" | "GanonBossKey" => true,
        "SilverRupee" | "Song" | "DungeonReward" | "BossSoul" | "EnemySoul" => true,
        _ => false,
    }
}

pub(super) fn roams(p: &Plan, kind: &str) -> bool {
    match kind {
        "SmallKey" | "SmallKeyRing" => p.keys.small == Keep::Anywhere,
        "TCGSmallKey" | "TCGSmallKeyRing" => p.tcg_keys,
        "SilverRupee" => p.silver,
        "BossKey" => p.keys.boss == Keep::Anywhere,
        "GanonBossKey" => p.keys.ganon == Keep::Anywhere,
        "Song" => p.songs == Songs::Anywhere,
        "DungeonReward" => p.rewards.dungeon_rewards && !p.rewards.dungeon_own,
        _ => true,
    }
}

pub fn duplicate_upgrades(d: &Data, w: &World, p: &Plan, s: &Settings, free: &[LocId], base: &mut Placement, seed: &str) -> Res<Vec<String>> {
    if !matches!(p.item_pool, Mode::Plentiful | Mode::Ludicrous) {
        return Ok(Vec::new());
    }
    let open: Vec<LocId> = free.iter().copied().filter(|l| !p.excluded.contains(&w.locs[*l].name)).collect();
    let fits = |i: ItemId, l: LocId| allowed(d, w, p, i, l) && !refuses(d, p, &w.locs[l].name, &w.items.names[i]);
    let plain = |i: ItemId| junk(d, &w.items.names[i]);
    let mut have: BM<ItemId, usize> = BM::new();
    for i in free.iter().filter_map(|l| base.get(*l)) {
        if d.item(&w.items.names[i]).is_some_and(|x| major(x) && roams(p, &x.kind)) {
            *have.entry(i).or_insert(0) += 1;
        }
    }
    let mut list: Vec<(ItemId, usize)> = Vec::new();
    for (i, n) in have {
        let room: usize = open.iter().filter(|l| fits(i, **l)).count().saturating_sub(n);
        if room > 0 {
            list.push((i, if p.item_pool == Mode::Plentiful { 1 } else { room }));
        }
    }
    let mut rng: Rng = Rng::from_text(&format!("{seed} item pool duplicates"));
    rng.shuffle(&mut list);
    let mut queue: VD<(ItemId, usize)> = list.into();
    let gem = |i: ItemId| silver::is_item(&w.items.names[i]);
    let coin = |i: ItemId| silver::junk(&w.items.names[i]).is_some();
    let count = |f: &dyn Fn(ItemId) -> bool| free.iter().filter_map(|l| base.get(*l)).filter(|i| f(*i)).count();
    let spots: usize = free.iter().filter(|l| silver::is_spot(&w.locs[**l].name)).count();
    let homes: usize = open.iter().filter(|l| queue.iter().any(|x| gem(x.0) && fits(x.0, **l))).count();
    let mut gems: usize = homes.saturating_sub(count(&gem));
    let mut coins: usize = count(&coin).saturating_sub(spots);
    let names: Vec<&str> = open.iter().map(|l| w.locs[*l].name.as_str()).collect();
    let traps: usize = reserve(d, s, &names);
    let tokens: usize = count(&|i: ItemId| w.items.names[i] == TOKEN);
    let mut spare: usize = count(&plain).saturating_sub(free.len() - open.len() + spots + traps + tokens);
    let mut added: usize = 0;
    for l in take_junk(d, w, &open, base, None, Some(&mut rng)) {
        let (low, paid): (bool, bool) = (base.get(l).is_some_and(plain), base.get(l).is_some_and(coin));
        if low && spare == 0 || paid && coins == 0 {
            continue;
        }
        let Some((i, n)) = queue.iter().position(|x| fits(x.0, l) && (gems > 0 || !gem(x.0))).and_then(|k| queue.remove(k)) else {
            continue;
        };
        base.put(l, i);
        added += 1;
        spare -= usize::from(low);
        coins -= usize::from(paid);
        gems -= usize::from(gem(i));
        if n > 1 {
            queue.push_back((i, n - 1));
        }
    }
    Ok(if added > 0 { vec![format!("Item Pool: {added} extra copies of major items took the place of rupees and supplies.")] } else { Vec::new() })
}

fn changes(d: &Data, mode: Mode, item: &str) -> bool {
    let filler: bool = heart_adjusted_item(item) || tier(d, item).is_some() || supplies(d).any(|n| n == item);
    match mode {
        Mode::Balanced | Mode::Generous => false,
        Mode::Plentiful | Mode::Ludicrous => filler || d.item(item).is_some_and(major),
        Mode::Scarce | Mode::Minimal => filler || LUXURY.contains(&item) || caps(mode, true).any(|c| c.0.contains(&item)),
    }
}

pub fn fit_actors(d: &Data, mode: Mode, item: &str, want: usize, acts: &mut Vec<String>) {
    if changes(d, mode, item) {
        adjust(d, item, want.saturating_sub(acts.len()) as isize, acts);
        sp::fit_actors(d, item, want, acts);
    }
}

pub fn settle(d: &Data, mode: Mode, left: &mut BM<String, isize>) {
    let order = |k: &str| match k {
        FROM => 1,
        TO => 2,
        _ if tier(d, k).is_some() => 3,
        _ => 0,
    };
    let mut rows: Vec<(usize, &mut isize)> = left.iter_mut().filter(|(k, _)| changes(d, mode, k)).map(|(k, v)| (order(k), v)).collect();
    rows.sort_by_key(|r| r.0);
    let mut over: isize = 0;
    for (_, v) in &mut rows {
        over += (-**v).max(0);
        **v = (**v).max(0);
    }
    for (_, v) in rows {
        let m: isize = over.min(*v);
        *v -= m;
        over -= m;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item_pool::SETTING;
    use crate::settings::presets::builtin;
    use crate::settings::Value;
    use crate::slice::generate::{check_excluded, restore_upgrades, shuffled};
    use crate::slice::pick::Pick;
    use crate::slice::remake_overworld::SEED;
    use crate::slice::support::plan;
    use crate::slice::tcg_keys::KEY_ITEM;
    use crate::slice::treasure::{KEYS, OFF, REWARD, SETTING as TCG};

    const ALL: [Mode; 6] = [Mode::Ludicrous, Mode::Plentiful, Mode::Generous, Mode::Balanced, Mode::Scarce, Mode::Minimal];
    const CHUS: [&str; 3] = ["Bombchus (5)", "Bombchus (10)", "Bombchus (20)"];

    struct Kit {
        d: Data,
        s: Settings,
        p: Plan,
        w: World,
        free: Vec<LocId>,
        base: Placement,
    }

    impl Kit {
        fn new(mode: Mode, more: &[(&str, Value)]) -> Kit {
            let d: Data = Data::load().unwrap();
            let mut s: Settings = Settings::default();
            s.set("shuffle_chests", Value::s("all")).unwrap();
            s.set("shuffle_freestanding_items", Value::s("all")).unwrap();
            s.set(SETTING, Value::s(mode.as_str())).unwrap();
            for (k, v) in more {
                s.set(k, v.clone()).unwrap();
            }
            Kit::of(d, s.finish().unwrap())
        }

        fn of(d: Data, s: Settings) -> Kit {
            let mut p: Plan = plan(&s).unwrap();
            let (w, v, pk): (World, Placement, Pick) = shuffled(&d, &mut p, None, "upgrades").unwrap();
            let kept: Placement = restore_upgrades(&w, &d, &v, &pk.free, &|i: ItemId, l: LocId| allowed(&d, &w, &p, i, l));
            let mut base: Placement = sp::base(&d, &w, &p, &kept, &pk.free).unwrap().0;
            sp::adjust_hearts(&w, &s, "upgrades", &mut base, &pk.free).unwrap();
            Kit { d, s, p, w, free: pk.free, base }
        }

        fn prepare(&self) -> Placement {
            let mut b: Placement = self.base.clone();
            prepare_upgrades(&self.d, &self.w, &self.p, &self.s, &self.free, &mut b, "upgrades").unwrap();
            b
        }

        fn double(&self, from: &Placement) -> Placement {
            let mut b: Placement = from.clone();
            duplicate_upgrades(&self.d, &self.w, &self.p, &self.s, &self.free, &mut b, "upgrades").unwrap();
            b
        }

        fn count(&self, b: &Placement, names: &[&str]) -> usize {
            self.free.iter().filter(|l| b.get(**l).is_some_and(|i| names.contains(&self.w.items.names[i].as_str()))).count()
        }

        fn tally(&self, b: &Placement) -> BM<&str, usize> {
            let mut out: BM<&str, usize> = BM::new();
            for i in self.free.iter().filter_map(|l| b.get(*l)) {
                *out.entry(self.w.items.names[i].as_str()).or_insert(0) += 1;
            }
            out
        }

        fn grown(&self, from: &Placement, to: &Placement) -> BM<&str, usize> {
            let was: BM<&str, usize> = self.tally(from);
            self.tally(to).into_iter().filter_map(|(k, n)| n.checked_sub(was.get(k).copied().unwrap_or(0)).filter(|x| *x > 0).map(|x| (k, x))).collect()
        }
    }

    fn keysanity() -> Vec<(&'static str, Value)> {
        vec![
            ("shuffle_smallkeys", Value::s("keysanity")),
            ("shuffle_bosskeys", Value::s("keysanity")),
            ("shuffle_ganon_bosskey", Value::s("keysanity")),
            ("shuffle_songs", Value::s("anywhere")),
        ]
    }

    #[test]
    fn feat_only_shuffled_checks_change_and_balanced_and_generous_change_nothing() {
        for mode in ALL {
            let k: Kit = Kit::new(mode, &[]);
            let b: Placement = k.double(&k.prepare());
            let same: bool = matches!(mode, Mode::Balanced | Mode::Generous);
            assert_eq!(b.item == k.base.item, same, "{mode:?}");
            for l in k.w.real.iter().filter(|l| !k.free.contains(l)) {
                assert_eq!(b.get(*l), k.base.get(*l), "{mode:?}");
            }
            assert!(k.free.iter().all(|l| b.get(*l).is_some() == k.base.get(*l).is_some()), "{mode:?}");
            assert_eq!(b.item, k.double(&k.prepare()).item, "{mode:?}");
        }
    }

    #[test]
    fn feat_plentiful_and_ludicrous_turn_four_pieces_of_heart_into_a_container() {
        for mode in [Mode::Plentiful, Mode::Ludicrous] {
            let k: Kit = Kit::new(mode, &[]);
            let b: Placement = k.prepare();
            let was: usize = k.count(&k.base, &PIECES[..1]);
            assert!(was >= GROUP, "{was}");
            assert_eq!(k.count(&b, &PIECES[..1]), was % GROUP);
            assert_eq!(k.count(&b, &[CONTAINER]), k.count(&k.base, &[CONTAINER]) + was / GROUP);
            assert_eq!(k.count(&b, &[JUNK]), k.count(&k.base, &[JUNK]) + was / GROUP * 3);
            assert_eq!(k.count(&b, &PIECES[1..]), k.count(&k.base, &PIECES[1..]));
        }
    }

    #[test]
    fn feat_scarce_swaps_containers_for_pieces_up_to_twelve_hearts() {
        for start in [1, 3, 8, 12] {
            let k: Kit = Kit::new(Mode::Scarce, &[("starting_hearts", Value::Int(start))]);
            let b: Placement = k.prepare();
            let cap: usize = (12 - start) as usize * 4;
            let had: usize = k.count(&k.base, &PIECES) + k.count(&k.base, &[CONTAINER]);
            assert_eq!(k.count(&b, &[CONTAINER]), 0, "{start}");
            assert_eq!(k.count(&b, &PIECES), had.min(cap), "{start}");
        }
    }

    #[test]
    fn feat_scarce_and_minimal_cap_the_optional_upgrades() {
        let scarce: [(&str, usize); 7] = [("Double Defense", 0), ("Magic Meter", 1), ("Deku Stick Capacity", 1), ("Deku Nut Capacity", 1), ("Bow", 2), ("Slingshot", 2), ("Bomb Bag", 2)];
        let minimal: [(&str, usize); 7] = [("Double Defense", 0), ("Magic Meter", 1), ("Deku Stick Capacity", 0), ("Deku Nut Capacity", 0), ("Bow", 1), ("Slingshot", 1), ("Bomb Bag", 1)];
        for (mode, want) in [(Mode::Scarce, scarce), (Mode::Minimal, minimal)] {
            let k: Kit = Kit::new(mode, &[]);
            let b: Placement = k.prepare();
            let mut cut: usize = 0;
            for (item, cap) in want {
                let was: usize = k.count(&k.base, &[item]);
                assert_eq!(k.count(&b, &[item]), was.min(cap), "{mode:?} {item}");
                cut += was.saturating_sub(cap);
            }
            assert!(cut > 4, "{mode:?} {cut}");
            assert_eq!(k.count(&b, &CHUS), k.count(&k.base, &CHUS), "{mode:?}");
        }
        let k: Kit = Kit::new(Mode::Minimal, &[]);
        let b: Placement = k.prepare();
        assert!(k.count(&k.base, &PIECES) > 0 && k.count(&k.base, &[CONTAINER]) > 0);
        assert_eq!(k.count(&b, &PIECES) + k.count(&b, &[CONTAINER]), 0);
    }

    #[test]
    fn feat_bombchus_in_logic_leaves_three_packs_in_scarce_and_one_in_minimal() {
        for (mode, most) in [(Mode::Scarce, [1, 2, 0]), (Mode::Minimal, [1, 1, 1])] {
            let k: Kit = Kit::new(mode, &[("bombchus_in_logic", Value::Bool(true))]);
            let mut full: Kit = Kit { base: k.base.clone(), ..k };
            let low: Vec<LocId> = take_junk(&full.d, &full.w, &full.free, &full.base, None, None);
            for (n, l) in low.into_iter().take(9).enumerate() {
                full.base.put(l, full.w.item(CHUS[n % 3]).unwrap());
            }
            let b: Placement = full.prepare();
            let left: [usize; 3] = CHUS.map(|c| full.count(&b, &[c]));
            assert!(left.iter().zip(most).all(|(n, m)| *n <= m), "{mode:?} {left:?}");
            assert_eq!(left.iter().sum::<usize>(), if mode == Mode::Scarce { 3 } else { 1 }, "{mode:?}");
        }
    }

    #[test]
    fn feat_starting_items_count_towards_the_caps() {
        for (mode, left) in [(Mode::Scarce, 1), (Mode::Minimal, 0)] {
            let k: Kit = Kit::new(mode, &[("starting_items", Value::set(&["bow"]))]);
            assert_eq!(k.count(&k.base, &["Bow"]), 2);
            let b: Placement = k.prepare();
            assert_eq!(k.count(&b, &["Bow"]), left, "{mode:?}");
            assert_eq!(k.count(&b, &["Bomb Bag"]), if mode == Mode::Scarce { 2 } else { 1 }, "{mode:?}");
        }
    }

    #[test]
    fn feat_minimal_removes_the_sword_and_both_spells_when_nothing_needs_them() {
        let k: Kit = Kit::new(Mode::Minimal, &[]);
        assert!(LUXURY.iter().all(|n| k.count(&k.base, &[n]) == 1));
        println!("vanilla order wins: {}", explore(&k.w, &k.base, &[]).won());
        let b: Placement = k.prepare();
        assert!(in_hand(&k.w, &k.p, &k.free, &k.base).won() && in_hand(&k.w, &k.p, &k.free, &b).won());
        assert_eq!(k.count(&b, &LUXURY), 0);
    }

    #[test]
    fn feat_scarce_and_minimal_keep_every_check_of_every_preset_in_reach() {
        for x in builtin().unwrap() {
            for mode in [Mode::Scarce, Mode::Minimal] {
                let mut s: Settings = x.apply(&Settings::default()).unwrap();
                s.set(SETTING, Value::s(mode.as_str())).unwrap();
                let k: Kit = Kit::of(Data::load().unwrap(), s);
                let b: Placement = k.prepare();
                let (old, new): (Search, Search) = (in_hand(&k.w, &k.p, &k.free, &k.base), in_hand(&k.w, &k.p, &k.free, &b));
                let lost: Vec<&str> = k.w.real.iter().filter(|l| old.loc_access(**l) && !new.loc_access(**l)).map(|l| k.w.locs[*l].name.as_str()).collect();
                println!("{} {mode:?}: won {} {}, kept {:?}, lost {lost:?}", x.id, old.won(), new.won(), LUXURY.map(|n| k.count(&b, &[n])));
                assert!(lost.is_empty() && old.won() == new.won(), "{} {mode:?} {lost:?}", x.id);
            }
        }
    }

    #[test]
    fn feat_minimal_keeps_nayrus_love_when_the_goron_tunic_is_gone() {
        for more in [vec![], vec![("shuffle_boss_souls", Value::s("dungeons"))], vec![("starting_age", Value::s("adult"))]] {
            let mut k: Kit = Kit::new(Mode::Minimal, &more);
            assert_eq!(k.count(&k.prepare(), &LUXURY), 0, "{more:?}");
            let low: ItemId = k.w.item(JUNK).unwrap();
            for l in k.w.real.iter().copied() {
                if k.base.get(l).is_some_and(|i| k.w.items.names[i].contains("Goron Tunic")) {
                    k.base.put(l, low);
                }
            }
            let mut without: Placement = k.base.clone();
            trim(&k.w, &k.free, &mut without, &mut Rng::from_text("x"), &["Nayrus Love"], 0).unwrap();
            let lost = |old: Search, new: Search| k.w.real.iter().filter(|l| old.loc_access(**l) && !new.loc_access(**l)).count();
            println!("{more:?}: {} {}", lost(explore(&k.w, &k.base, &[]), explore(&k.w, &without, &[])), lost(in_hand(&k.w, &k.p, &k.free, &k.base), in_hand(&k.w, &k.p, &k.free, &without)));
            let b: Placement = k.prepare();
            assert_eq!(LUXURY.map(|n| k.count(&b, &[n])), [0, 1, 0], "{more:?}");
        }
    }

    #[test]
    fn feat_silver_rupees_get_copies_only_while_shuffled_and_keep_their_homes_and_rupees() {
        let on: [(&str, Value); 2] = [(silver::SETTING, Value::Bool(true)), ("navi_return", Value::s("dungeons"))];
        for mode in [Mode::Plentiful, Mode::Ludicrous] {
            let off: Kit = Kit::new(mode, &[]);
            assert!(off.tally(&off.double(&off.prepare())).keys().all(|n| !silver::is_item(n)), "{mode:?}");
            let k: Kit = Kit::new(mode, &on);
            let from: Placement = k.prepare();
            let b: Placement = k.double(&from);
            let more: BM<&str, usize> = k.grown(&from, &b);
            assert_eq!(more.keys().filter(|n| silver::is_item(n)).count(), silver::rooms().unwrap().len(), "{mode:?} {more:?}");
            let spots: usize = k.free.iter().filter(|l| silver::is_spot(&k.w.locs[**l].name)).count();
            let rupees: usize = k.free.iter().filter(|l| silver::junk(&k.w.items.names[b.get(**l).unwrap()]).is_some()).count();
            println!("{mode:?}: {rupees} rupees for {spots} spots");
            assert!(spots == 25 && rupees >= spots, "{mode:?} {rupees}");
            let shown: Vec<&str> = silver::rooms().unwrap().iter().map(|r| r.item).collect();
            let homes: usize = k.free.iter().filter(|l| allowed(&k.d, &k.w, &k.p, k.w.item(shown[0]).unwrap(), **l)).count();
            assert!(k.count(&b, &shown) <= homes, "{mode:?} {homes}");
            for l in k.free.iter().filter(|l| b.get(**l) != from.get(**l) && silver::is_item(&k.w.items.names[b.get(**l).unwrap()])) {
                assert!(silver::home(&k.d, &k.w.locs[*l].name), "{mode:?} {}", k.w.locs[*l].name);
            }
        }
    }

    #[test]
    fn feat_silver_rupee_copies_stop_when_every_home_is_needed() {
        let on: [(&str, Value); 2] = [(silver::SETTING, Value::Bool(true)), ("navi_return", Value::s("dungeons"))];
        let mut k: Kit = Kit::new(Mode::Ludicrous, &on);
        let gem: ItemId = k.w.item(silver::rooms().unwrap()[0].item).unwrap();
        let (homes, rest): (Vec<LocId>, Vec<LocId>) = k.free.iter().copied().partition(|l| allowed(&k.d, &k.w, &k.p, gem, *l));
        let low: Vec<LocId> = take_junk(&k.d, &k.w, &homes, &k.base, None, None);
        let seeds: ItemId = k.w.item(SEED).unwrap();
        for (room, left) in [(40, 15), (27, 2), (25, 0)] {
            k.free = low.iter().copied().take(room).chain(rest.iter().copied().filter(|l| silver::is_spot(&k.w.locs[*l].name))).collect();
            for l in &low[..room] {
                k.base.put(*l, seeds);
            }
            let more: BM<&str, usize> = k.grown(&k.base, &k.double(&k.base));
            let gems: usize = more.iter().filter(|(n, _)| silver::is_item(n)).map(|x| x.1).sum();
            assert_eq!(gems, left, "{room} {more:?}");
        }
    }

    #[test]
    fn feat_treasure_chest_game_keys_get_copies_only_while_shuffled() {
        for mode in [Mode::Plentiful, Mode::Ludicrous] {
            for (choice, want) in [(OFF, false), (REWARD, false), (KEYS, true)] {
                let k: Kit = Kit::new(mode, &[(TCG, Value::s(choice))]);
                let from: Placement = k.prepare();
                let more: BM<&str, usize> = k.grown(&from, &k.double(&from));
                assert!(more.contains_key("Boomerang"), "{mode:?} {choice}");
                assert_eq!(more.contains_key(KEY_ITEM), want, "{mode:?} {choice}");
            }
        }
    }

    #[test]
    fn feat_plentiful_adds_one_copy_of_each_major_item() {
        let k: Kit = Kit::new(Mode::Plentiful, &keysanity());
        let from: Placement = k.prepare();
        let b: Placement = k.double(&from);
        let more: BM<&str, usize> = k.grown(&from, &b);
        assert!(more.values().all(|n| *n == 1), "{more:?}");
        for item in ["Boomerang", "Bow", "Progressive Hookshot", "Magic Meter", "Small Key (Fire Temple)", "Boss Key (Fire Temple)", "Boss Key (Ganons Castle)", "Zeldas Lullaby"] {
            assert_eq!(more.get(item), Some(&1), "{item} {more:?}");
        }
        for item in more.keys() {
            assert!(!item.starts_with("Bottle") && !item.starts_with("Map") && !item.starts_with("Compass"), "{item}");
            assert!(!PIECES.contains(item) && ![CONTAINER, "Gold Skulltula Token", "Triforce Piece", "Rutos Letter"].contains(item), "{item}");
        }
    }

    #[test]
    fn feat_items_locked_to_their_own_spots_get_no_extra_copy() {
        for mode in [Mode::Plentiful, Mode::Ludicrous] {
            let k: Kit = Kit::new(mode, &[("shuffle_songs", Value::s("own")), ("shuffle_smallkeys", Value::s("dungeon")), ("shuffle_bosskeys", Value::s("dungeon"))]);
            let from: Placement = k.prepare();
            let more: BM<&str, usize> = k.grown(&from, &k.double(&from));
            assert!(more.contains_key("Boomerang"), "{more:?}");
            for item in more.keys() {
                let kind: &str = &k.d.item(item).unwrap().kind;
                assert!(!["SmallKey", "BossKey", "Song", "DungeonReward"].contains(&kind), "{mode:?} {item}");
            }
        }
    }

    #[test]
    fn feat_extra_copies_of_key_items_stay_in_the_key_item_locations() {
        for mode in [Mode::Plentiful, Mode::Ludicrous] {
            let k: Kit = Kit::new(mode, &[(crate::progression_places::SETTING, Value::set(&["chests", "givers"]))]);
            let from: Placement = k.prepare();
            let b: Placement = k.double(&from);
            let shut = |item: &str, l: LocId| refuses(&k.d, &k.p, &k.w.locs[l].name, item);
            let spots: Vec<LocId> = take_junk(&k.d, &k.w, &k.free, &from, None, None);
            assert!(spots.iter().filter(|l| shut("Boomerang", **l)).count() > 20, "{mode:?}");
            assert!(k.grown(&from, &b).contains_key("Boomerang"), "{mode:?}");
            for l in spots.into_iter().filter(|l| b.get(*l) != from.get(*l)) {
                let item: ItemId = b.get(l).unwrap();
                assert!(allowed(&k.d, &k.w, &k.p, item, l) && !shut(&k.w.items.names[item], l), "{mode:?} {} {}", k.w.locs[l].name, k.w.items.names[item]);
            }
        }
    }

    #[test]
    fn feat_ludicrous_fills_the_junk_evenly() {
        let k: Kit = Kit::new(Mode::Ludicrous, &keysanity());
        let from: Placement = k.prepare();
        let b: Placement = k.double(&from);
        let more: BM<&str, usize> = k.grown(&from, &b);
        let (least, most): (usize, usize) = (*more.values().min().unwrap(), *more.values().max().unwrap());
        assert!(most > 1 && most - least <= 1, "{more:?}");
        let kinds: Vec<&str> = k.tally(&from).into_keys().filter(|n| k.d.item(n).is_some_and(major)).collect();
        assert!(kinds.len() > 40 && kinds.iter().filter(|n| more.contains_key(*n)).count() > 40, "{more:?}");
        for l in k.free.iter().filter(|l| b.get(**l) != from.get(**l)) {
            assert!(allowed(&k.d, &k.w, &k.p, b.get(*l).unwrap(), *l), "{}", k.w.locs[*l].name);
        }
        for l in take_junk(&k.d, &k.w, &k.free, &b, None, None) {
            let open: Option<&&str> = more.keys().find(|n| allowed(&k.d, &k.w, &k.p, k.w.item(n).unwrap(), l));
            assert_eq!(open, None, "{}", k.w.locs[l].name);
        }
    }

    #[test]
    fn feat_extra_copies_leave_enough_junk_for_the_excluded_checks() {
        let all: Kit = Kit::new(Mode::Ludicrous, &[]);
        let names: Vec<&str> = all.free.iter().filter(|l| all.base.get(**l).is_some_and(|i| major(all.d.item(&all.w.items.names[i]).unwrap()))).map(|l| all.w.locs[*l].name.as_str()).filter(|n| !all.d.song_ok(n)).take(20).collect();
        assert_eq!(names.len(), 20);
        let k: Kit = Kit::new(Mode::Ludicrous, &[("disabled_locations", Value::set(&names))]);
        let from: Placement = k.prepare();
        let b: Placement = k.double(&from);
        let shut: Vec<LocId> = k.free.iter().copied().filter(|l| k.p.excluded.contains(&k.w.locs[*l].name)).collect();
        assert_eq!(shut.len(), 20);
        assert!(shut.iter().all(|l| b.get(*l) == from.get(*l)));
        assert!(!k.grown(&from, &b).is_empty());
        let left: usize = k.free.iter().filter(|l| junk(&k.d, &k.w.items.names[b.get(**l).unwrap()])).count();
        assert!(left >= shut.len(), "{left}");
        check_excluded(&k.d, &k.w, &k.p, &k.free, &b).unwrap();
    }

    #[test]
    fn feat_chest_actors_follow_the_changed_counts() {
        let d: Data = Data::load().unwrap();
        let fit = |mode: Mode, item: &str, had: usize, want: usize| {
            let mut acts: Vec<String> = vec!["old".to_string(); had];
            fit_actors(&d, mode, item, want, &mut acts);
            acts.len()
        };
        for item in ["Boomerang", "Bow", CONTAINER, JUNK, "Rupees (5)", "Bombs (5)"] {
            assert_eq!((fit(Mode::Plentiful, item, 1, 3), fit(Mode::Ludicrous, item, 3, 1)), (3, 1), "{item}");
            assert_eq!((fit(Mode::Balanced, item, 1, 3), fit(Mode::Generous, item, 3, 1)), (1, 3), "{item}");
        }
        for item in ["Bow", "Double Defense", "Nayrus Love", PIECES[0], JUNK] {
            assert_eq!((fit(Mode::Scarce, item, 3, 1), fit(Mode::Minimal, item, 1, 2)), (1, 2), "{item}");
        }
        assert_eq!(fit(Mode::Minimal, "Boomerang", 1, 3), 1);
        assert_eq!(fit(Mode::Ludicrous, "Gold Skulltula Token", 1, 3), 1);
    }

    #[test]
    fn feat_changed_counts_settle_and_leave_the_rupee_an_ice_trap_replaced() {
        let d: Data = Data::load().unwrap();
        let of = |v: &[(&str, isize)]| v.iter().map(|(k, n)| (k.to_string(), *n)).collect::<BM<String, isize>>();
        let more: [(&str, isize); 5] = [(PIECES[0], 4), (CONTAINER, -1), ("Boomerang", -3), (FROM, 1), ("Bombs (5)", 1)];
        let mut left: BM<String, isize> = of(&more);
        settle(&d, Mode::Plentiful, &mut left);
        assert_eq!(left, of(&[(PIECES[0], 0), (CONTAINER, 0), ("Boomerang", 0), (FROM, 1), ("Bombs (5)", 1)]));
        let mut left: BM<String, isize> = of(&more);
        settle(&d, Mode::Balanced, &mut left);
        assert_eq!(left, of(&more));
        let mut left: BM<String, isize> = of(&[("Bow", 2), ("Double Defense", 1), (FROM, -3), (TO, 1), ("Gold Skulltula Token", 1)]);
        settle(&d, Mode::Minimal, &mut left);
        assert_eq!(left, of(&[("Bow", 0), ("Double Defense", 0), (FROM, 0), (TO, 1), ("Gold Skulltula Token", 1)]));
    }
}
