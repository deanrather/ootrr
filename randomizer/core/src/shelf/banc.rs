use std::collections::BTreeMap as BM;

use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::shelf::actor::int;
use crate::shelf::stand::Seat;

pub const FOR_SALE: &str = "ForSale";

pub fn actors(y: &Byml) -> &[Node] {
    y.root.get("Actors").and_then(|l| l.as_arr()).unwrap_or(&[])
}

pub fn gyaml(n: &Node) -> &str {
    n.get("Gyaml").and_then(|v| v.as_str()).unwrap_or("")
}

fn slot_of(n: &Node) -> i64 {
    n.get("Dynamic").and_then(|d| int(d, "ShopItemIndex")).unwrap_or(0)
}

pub fn shelves(y: &Byml, keeper: &str, slot: usize) -> Vec<u64> {
    let list: &[Node] = actors(y);
    let by: BM<u64, &Node> = list.iter().filter_map(|n| hash_of(n).map(|h| (h, n))).collect();
    let mut out: Vec<u64> = Vec::new();
    for k in list.iter().filter(|n| gyaml(n) == keeper) {
        for l in k.get("Links").and_then(|l| l.as_arr()).unwrap_or(&[]) {
            if l.get("Name").and_then(|v| v.as_str()) != Some(FOR_SALE) {
                continue;
            }
            let Some(Node::U64(d)) = l.get("Dst") else {
                continue;
            };
            if by.get(d).is_some_and(|t| slot_of(t) == slot as i64 && gyaml(t).starts_with("Shop_")) && !out.contains(d) {
                out.push(*d);
            }
        }
    }
    out
}

pub fn on_shelf(y: &Byml, keeper: &str, slot: usize) -> Vec<String> {
    let hs: Vec<u64> = shelves(y, keeper, slot);
    actors(y).iter().filter(|n| hash_of(n).is_some_and(|h| hs.contains(&h))).map(|n| gyaml(n).to_string()).collect()
}

pub fn swap(y: &mut Byml, keeper: &str, slot: usize, to: &str) -> usize {
    let hs: Vec<u64> = shelves(y, keeper, slot);
    let mut n: usize = 0;
    if let Some(list) = y.root.get_mut("Actors").and_then(|l| l.as_arr_mut()) {
        for a in list.iter_mut() {
            if hash_of(a).is_some_and(|h| hs.contains(&h)) {
                a.set("Gyaml", Node::Str(to.to_string()));
                n += 1;
            }
        }
    }
    n
}

fn height(n: &Node) -> Option<f32> {
    match n.get("Translate")?.as_arr()?.get(1)? {
        Node::F32(v) => Some(*v),
        _ => None,
    }
}

/// Puts one placement on its seat, from the vanilla height `base`.
fn sit(a: &mut Node, base: f32, seat: Seat) -> bool {
    match seat.scale {
        Some(k) => {
            a.set("Scale", Node::Arr(vec![Node::F32(k); 3]));
        }
        None => {
            a.remove("Scale");
        }
    }
    let Some(Node::F32(v)) = a.get_mut("Translate").and_then(|t| t.as_arr_mut()).and_then(|t| t.get_mut(1)) else {
        return false;
    };
    *v = base + seat.dy;
    true
}

/// Seats the shelf actors of `keeper` slot `slot`, from where `stock` (the vanilla Banc) places
/// them. Set from the vanilla height, so a second pass on a built mod does not lift twice, and a
/// shelf two keepers share moves once. No vanilla shelf placement has a size of its own, so a seat
/// without one takes away what an earlier pass set. Returns how many actors were placed.
pub fn seat(y: &mut Byml, stock: &Byml, keeper: &str, slot: usize, to: Seat) -> usize {
    let hs: Vec<u64> = shelves(y, keeper, slot);
    let at: BM<u64, f32> = actors(stock).iter().filter_map(|n| Some((hash_of(n)?, height(n)?))).filter(|(h, _)| hs.contains(h)).collect();
    let mut n: usize = 0;
    if let Some(list) = y.root.get_mut("Actors").and_then(|l| l.as_arr_mut()) {
        for a in list.iter_mut() {
            let Some(base) = hash_of(a).and_then(|h| at.get(&h)) else {
                continue;
            };
            n += usize::from(sit(a, *base, to));
        }
    }
    n
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gate {
    pub flag: String,
    pub tier: usize,
    pub base: Option<Node>,
}

fn presence(flag: &str, lazy: bool) -> Node {
    Node::Map(vec![("FlagName".to_string(), Node::Str(flag.to_string())), ("IsCheckLazy".to_string(), Node::Bool(lazy)), ("IsNegation".to_string(), Node::Bool(false))])
}

fn presence_flag(n: &Node) -> Option<&str> {
    n.get("Presence").and_then(|p| p.get("FlagName")).and_then(|v| v.as_str())
}

fn clone_hash(list: &[Node], h: u64, t: usize) -> Res<u64> {
    let mut k: u64 = h ^ ((t as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    for _ in 0..16 {
        if !list.iter().any(|n| hash_of(n) == Some(k)) {
            return Ok(k);
        }
        k = k.rotate_left(7) ^ 0x5bd1_e995;
    }
    Err(E::Msg(format!("no free placement hash for a tier copy of {h:x}")))
}

pub fn spread(y: &mut Byml, stock: &Byml, keeper: &str, slot: usize, tiers: &[(String, Seat)], own: usize, flag: &dyn Fn(u64, usize) -> String) -> Res<Vec<Gate>> {
    let at: BM<u64, f32> = actors(stock).iter().filter_map(|n| Some((hash_of(n)?, height(n)?))).collect();
    let hs: Vec<u64> = shelves(y, keeper, slot).into_iter().filter(|h| at.contains_key(h)).collect();
    let list: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|l| l.as_arr_mut()).ok_or(E::Format("shelf tiers: the Banc map has no actor list"))?;
    let mut out: Vec<Gate> = Vec::new();
    let mut made: Vec<(u64, u64)> = Vec::new();
    for h in hs {
        let i: usize = list.iter().position(|n| hash_of(n) == Some(h)).ok_or(E::Format("shelf tiers: a shelf placement vanished"))?;
        let mine: String = flag(h, own);
        if presence_flag(&list[i]) == Some(mine.as_str()) {
            continue;
        }
        let base: Option<Node> = list[i].get("Presence").cloned();
        if base.as_ref().and_then(|p| p.get("FlagName")).and_then(|v| v.as_str()).is_some_and(|f| (0..tiers.len()).any(|t| f == flag(h, t))) {
            return Err(E::Msg(format!("shelf tiers: placement {h:x} already shows a tier")));
        }
        let lazy: bool = base.as_ref().and_then(|p| p.get("IsCheckLazy")) != Some(&Node::Bool(false));
        list[i].set("Presence", presence(&mine, lazy));
        out.push(Gate { flag: mine, tier: own, base: base.clone() });
        let orig: Node = list[i].clone();
        for (t, (name, seat)) in tiers.iter().enumerate().filter(|(t, _)| *t != own) {
            let k: u64 = clone_hash(list, h, t)?;
            let mut c: Node = orig.clone();
            let f: String = flag(h, t);
            c.set("Hash", Node::U64(k));
            c.set("Gyaml", Node::Str(name.clone()));
            c.set("Presence", presence(&f, lazy));
            for l in c.get_mut("Links").and_then(|l| l.as_arr_mut()).into_iter().flatten() {
                if l.get("Src") == Some(&Node::U64(h)) {
                    l.set("Src", Node::U64(k));
                }
            }
            if let Some(p) = c.get_mut("Phive").and_then(|p| p.get_mut("Placement")) {
                p.set("ID", Node::U64(k));
            }
            sit(&mut c, at[&h], *seat);
            for a in list.iter_mut() {
                let Some(ls) = a.get_mut("Links").and_then(|l| l.as_arr_mut()) else {
                    continue;
                };
                let more: Vec<Node> = ls
                    .iter()
                    .filter(|l| l.get("Dst") == Some(&Node::U64(h)))
                    .map(|l| {
                        let mut n: Node = l.clone();
                        n.set("Dst", Node::U64(k));
                        n
                    })
                    .collect();
                ls.extend(more);
            }
            list.push(c);
            made.push((h, k));
            out.push(Gate { flag: f, tier: t, base: base.clone() });
        }
    }
    for (h, k) in made {
        crate::shelf::signs::join(y, h, k);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(hash: u64, g: &str, slot: Option<i32>, links: &[u64]) -> Node {
        let mut m: Vec<(String, Node)> = vec![("Gyaml".to_string(), Node::Str(g.to_string())), ("Hash".to_string(), Node::U64(hash))];
        if let Some(s) = slot {
            m.push(("Dynamic".to_string(), Node::Map(vec![("ShopItemIndex".to_string(), Node::I32(s))])));
        }
        if !links.is_empty() {
            let ls: Vec<Node> = links.iter().map(|d| Node::Map(vec![("Dst".to_string(), Node::U64(*d)), ("Name".to_string(), Node::Str(FOR_SALE.into()))])).collect();
            m.push(("Links".to_string(), Node::Arr(ls)));
        }
        Node::Map(m)
    }

    #[test]
    fn only_the_shelf_actor_of_that_keeper_and_slot_changes() {
        let mut y: Byml = Byml {
            root: Node::Map(vec![(
                "Actors".to_string(),
                Node::Arr(vec![
                    actor(1, "Npc_Kokiri_001_Shop_Child", None, &[10, 11]),
                    actor(2, "Npc_Kokiri_001_Shop_Adult", None, &[20]),
                    actor(10, "Shop_Heart", Some(0), &[]),
                    actor(11, "Shop_Weapon_Shield_Deku", Some(6), &[]),
                    actor(20, "Shop_Weapon_Shield_Deku", Some(6), &[]),
                ]),
            )]),
            version: 7,
            big: false,
        };
        assert_eq!(swap(&mut y, "Npc_Kokiri_001_Shop_Child", 6, "Shop_OOTRR_Item_Boomerang_20"), 1);
        assert_eq!(on_shelf(&y, "Npc_Kokiri_001_Shop_Child", 6), vec!["Shop_OOTRR_Item_Boomerang_20"]);
        assert_eq!(on_shelf(&y, "Npc_Kokiri_001_Shop_Adult", 6), vec!["Shop_Weapon_Shield_Deku"]);
        assert_eq!(on_shelf(&y, "Npc_Kokiri_001_Shop_Child", 0), vec!["Shop_Heart"]);
        assert_eq!(swap(&mut y, "Npc_Kokiri_001_Shop_Child", 5, "X"), 0);
        // Seating lifts from the vanilla height, so doing it twice changes nothing.
        let at = |y: &Byml, h: u64| actors(y).iter().find(|n| hash_of(n) == Some(h)).and_then(height);
        let mut stock: Byml = y.clone();
        for a in stock.root.get_mut("Actors").and_then(|l| l.as_arr_mut()).unwrap() {
            a.set("Translate", Node::Arr(vec![Node::F32(0.0), Node::F32(100.0), Node::F32(0.0)]));
        }
        let mut lifted: Byml = stock.clone();
        assert_eq!(seat(&mut lifted, &stock, "Npc_Kokiri_001_Shop_Child", 6, up(0.25)), 1);
        assert_eq!(seat(&mut lifted, &stock, "Npc_Kokiri_001_Shop_Child", 6, up(0.25)), 1);
        assert_eq!((at(&lifted, 11), at(&lifted, 20), at(&lifted, 10)), (Some(100.25), Some(100.0), Some(100.0)));
    }

    const KEEPER: &str = "Npc_Kokiri_001_Shop_Child";
    const TIERS: [(&str, f32); 3] = [("Shop_OOTRR_Item_Gauntlet_Goron_10", 0.125), ("Shop_OOTRR_Item_Gauntlet_Silver_10", 0.25), ("Shop_OOTRR_Item_Gauntlet_Gold_10", 0.5)];

    fn link(name: &str, d: u64) -> Node {
        Node::Map(vec![("Dst".to_string(), Node::U64(d)), ("Name".to_string(), Node::Str(name.into()))])
    }

    fn placed(hash: u64, g: &str, slot: i32, y: f32, presence: Option<Node>) -> Node {
        let mut m: Vec<(String, Node)> = vec![
            ("Dynamic".to_string(), Node::Map(vec![("ShopItemIndex".to_string(), Node::I32(slot))])),
            ("Gyaml".to_string(), Node::Str(g.to_string())),
            ("Hash".to_string(), Node::U64(hash)),
            ("Phive".to_string(), Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(hash))]))])),
            ("Translate".to_string(), Node::Arr(vec![Node::F32(3.0), Node::F32(y), Node::F32(-4.0)])),
        ];
        if let Some(p) = presence {
            m.push(("Presence".to_string(), p));
        }
        Node::Map(m)
    }

    fn map(shelf: &str, y: f32, presence: Option<Node>) -> Byml {
        let keeper: Node = Node::Map(vec![
            ("Gyaml".to_string(), Node::Str(KEEPER.into())),
            ("Hash".to_string(), Node::U64(1)),
            ("Links".to_string(), Node::Arr(vec![link(FOR_SALE, 10), link(FOR_SALE, 11), link("Reference", 11)])),
        ]);
        let sign: Node = Node::Map(vec![("Gyaml".to_string(), Node::Str("Shop_Board_Bundle_05".into())), ("Hash".to_string(), Node::U64(30)), ("Links".to_string(), Node::Arr(vec![link("Reference", 11)]))]);
        Byml { root: Node::Map(vec![("Actors".to_string(), Node::Arr(vec![keeper, placed(10, "Shop_Heart", 0, 100.0, None), placed(11, shelf, 6, y, presence), sign]))]), version: 7, big: false }
    }

    fn up(dy: f32) -> Seat {
        Seat { dy, scale: None }
    }

    fn tiers() -> Vec<(String, Seat)> {
        TIERS.iter().map(|(n, d)| (n.to_string(), up(*d))).collect()
    }

    #[test]
    fn a_shrunk_seat_sets_the_size_and_a_later_plain_one_takes_it_away() {
        let stock: Byml = map("Shop_Weapon_Shield_Deku", 100.0, None);
        let mut y: Byml = stock.clone();
        let size = |y: &Byml, h: u64| actors(y).iter().find(|n| hash_of(n) == Some(h)).and_then(|n| n.get("Scale")).cloned();
        assert_eq!(seat(&mut y, &stock, KEEPER, 6, Seat { dy: 0.25, scale: Some(0.5) }), 1);
        assert_eq!((size(&y, 11), size(&y, 10)), (Some(Node::Arr(vec![Node::F32(0.5); 3])), None));
        // A tier copy takes its own size, not the one of the placement it is copied from.
        let mut ts: Vec<(String, Seat)> = tiers();
        ts[1].1 = Seat { dy: 0.25, scale: Some(0.5) };
        ts[2].1.scale = Some(0.75);
        spread(&mut y, &stock, KEEPER, 6, &ts, 1, &crate::shelf::view::flag).unwrap();
        assert_eq!(by_gyaml(&y, TIERS[0].0)[0].get("Scale"), None);
        assert_eq!(by_gyaml(&y, TIERS[2].0)[0].get("Scale"), Some(&Node::Arr(vec![Node::F32(0.75); 3])));
        let mut z: Byml = map("Shop_Weapon_Shield_Deku", 100.0, None);
        seat(&mut z, &stock, KEEPER, 6, Seat { dy: 0.25, scale: Some(0.5) });
        seat(&mut z, &stock, KEEPER, 6, up(0.0));
        assert!(z == stock);
    }

    fn by_gyaml<'a>(y: &'a Byml, g: &str) -> Vec<&'a Node> {
        actors(y).iter().filter(|n| gyaml(n) == g).collect()
    }

    fn shows(flag: &str) -> Node {
        shows_lazy(flag, true)
    }

    fn shows_lazy(flag: &str, lazy: bool) -> Node {
        Node::Map(vec![("FlagName".to_string(), Node::Str(flag.into())), ("IsCheckLazy".to_string(), Node::Bool(lazy)), ("IsNegation".to_string(), Node::Bool(false))])
    }

    fn links_to(y: &Byml, from: u64, d: u64) -> Vec<String> {
        let a: &Node = actors(y).iter().find(|n| hash_of(n) == Some(from)).unwrap();
        a.get("Links").and_then(|l| l.as_arr()).unwrap_or(&[]).iter().filter(|l| l.get("Dst") == Some(&Node::U64(d))).map(|l| l.get("Name").and_then(|v| v.as_str()).unwrap().to_string()).collect()
    }

    #[test]
    fn spread_stands_every_other_tier_as_a_linked_copy_with_its_own_hash_actor_height_and_presence() {
        let stock: Byml = map("Shop_Weapon_Shield_Deku", 100.0, None);
        let mut y: Byml = map(TIERS[1].0, 100.25, None);
        let gates: Vec<Gate> = spread(&mut y, &stock, KEEPER, 6, &tiers(), 1, &crate::shelf::view::flag).unwrap();
        let mut got: Vec<(usize, String, Option<Node>)> = gates.iter().map(|g| (g.tier, g.flag.clone(), g.base.clone())).collect();
        got.sort_by_key(|g| g.0);
        assert_eq!(got, (0..3).map(|t| (t, crate::shelf::view::flag(11, t), None)).collect::<Vec<(usize, String, Option<Node>)>>());
        let own: &Node = actors(&y).iter().find(|n| hash_of(n) == Some(11)).unwrap();
        assert_eq!(gyaml(own), TIERS[1].0);
        assert_eq!(height(own), Some(100.25));
        assert_eq!(own.get("Presence"), Some(&shows(&crate::shelf::view::flag(11, 1))));
        let mut seen: Vec<u64> = vec![1, 10, 11, 30];
        for t in [0usize, 2] {
            let cs: Vec<&Node> = by_gyaml(&y, TIERS[t].0);
            assert_eq!(cs.len(), 1, "{}", TIERS[t].0);
            let c: &Node = cs[0];
            let k: u64 = hash_of(c).unwrap();
            assert!(!seen.contains(&k), "tier {t} reuses hash {k:x}");
            seen.push(k);
            assert_eq!(c.get("Phive").and_then(|p| p.get("Placement")).and_then(|p| p.get("ID")), Some(&Node::U64(k)));
            assert_eq!(height(c), Some(100.0 + TIERS[t].1));
            assert_eq!(c.get("Translate").and_then(|v| v.as_arr()).map(|v| (v[0].clone(), v[2].clone())), Some((Node::F32(3.0), Node::F32(-4.0))));
            assert_eq!(c.get("Dynamic"), own.get("Dynamic"));
            assert_eq!(c.get("Presence"), Some(&shows(&crate::shelf::view::flag(11, t))));
            assert_eq!(links_to(&y, 1, k), vec![FOR_SALE.to_string(), "Reference".to_string()]);
            assert_eq!(links_to(&y, 30, k), vec!["Reference".to_string()]);
        }
        assert_eq!(actors(&y).len(), 6);
        assert_eq!(links_to(&y, 1, 11), vec![FOR_SALE.to_string(), "Reference".to_string()]);
        let mut on: Vec<String> = on_shelf(&y, KEEPER, 6);
        on.sort();
        let mut want: Vec<String> = TIERS.iter().map(|t| t.0.to_string()).collect();
        want.sort();
        assert_eq!(on, want);
        assert_eq!(on_shelf(&y, KEEPER, 0), vec!["Shop_Heart"]);
        assert_eq!(actors(&y).iter().find(|n| hash_of(n) == Some(10)).and_then(|n| n.get("Presence")), None);
    }

    #[test]
    fn a_second_spread_on_the_same_placement_changes_nothing() {
        let stock: Byml = map("Shop_Weapon_Shield_Deku", 100.0, None);
        let mut y: Byml = map(TIERS[0].0, 100.125, None);
        assert_eq!(spread(&mut y, &stock, KEEPER, 6, &tiers(), 0, &crate::shelf::view::flag).unwrap().len(), 3);
        let once: Byml = y.clone();
        let again: Vec<Gate> = spread(&mut y, &stock, KEEPER, 6, &tiers(), 0, &crate::shelf::view::flag).unwrap();
        assert!(again.is_empty(), "{again:?}");
        assert!(y == once, "a second spread changed the map");
    }

    #[test]
    fn spread_keeps_the_old_presence_as_the_base_of_every_tier() {
        let old: Node = Node::Map(vec![("FlagName".to_string(), Node::Str("Shop_IsOpen".into())), ("IsCheckLazy".to_string(), Node::Bool(false)), ("IsNegation".to_string(), Node::Bool(true))]);
        let stock: Byml = map("Shop_Weapon_Shield_Deku", 100.0, Some(old.clone()));
        let mut y: Byml = map(TIERS[2].0, 100.5, Some(old.clone()));
        let gates: Vec<Gate> = spread(&mut y, &stock, KEEPER, 6, &tiers(), 2, &crate::shelf::view::flag).unwrap();
        assert_eq!(gates.len(), 3);
        assert!(gates.iter().all(|g| g.base == Some(old.clone())), "{gates:?}");
        for (t, (g, _)) in TIERS.iter().enumerate() {
            assert_eq!(by_gyaml(&y, g).iter().map(|n| n.get("Presence").cloned()).collect::<Vec<Option<Node>>>(), vec![Some(shows_lazy(&crate::shelf::view::flag(11, t), false))]);
        }
    }

    #[test]
    fn a_placement_that_already_shows_another_tier_is_an_error() {
        let stock: Byml = map("Shop_Weapon_Shield_Deku", 100.0, None);
        let mut y: Byml = map(TIERS[1].0, 100.25, Some(shows(&crate::shelf::view::flag(11, 0))));
        assert!(spread(&mut y, &stock, KEEPER, 6, &tiers(), 1, &crate::shelf::view::flag).is_err());
    }

    const OTHER: &str = "Npc_Kokiri_001_Shop_Child_ShortStock";

    fn shared(shelf: &str, y: f32) -> Byml {
        let mut b: Byml = map(shelf, y, None);
        let other: Node = Node::Map(vec![("Gyaml".to_string(), Node::Str(OTHER.into())), ("Hash".to_string(), Node::U64(2)), ("Links".to_string(), Node::Arr(vec![link(FOR_SALE, 11), link("Reference", 11)]))]);
        b.root.get_mut("Actors").and_then(|l| l.as_arr_mut()).unwrap().insert(1, other);
        b
    }

    #[test]
    fn two_keepers_that_share_one_shelf_placement_get_each_tier_copy_once_with_its_own_actor_height_and_presence() {
        let stock: Byml = shared("Shop_Weapon_Shield_Deku", 100.0);
        let mut y: Byml = stock.clone();
        let keepers: Vec<String> = vec![KEEPER.to_string(), OTHER.to_string()];
        for k in &keepers {
            assert_eq!(swap(&mut y, k, 6, TIERS[1].0), 1);
            seat(&mut y, &stock, k, 6, up(TIERS[1].1));
            crate::shelf::signs::set(&mut y, &stock, &keepers, k, 6, None).unwrap();
        }
        let mut gates: Vec<Gate> = Vec::new();
        for k in &keepers {
            gates.extend(spread(&mut y, &stock, k, 6, &tiers(), 1, &crate::shelf::view::flag).unwrap());
        }
        let mut ts: Vec<usize> = gates.iter().map(|g| g.tier).collect();
        ts.sort_unstable();
        assert_eq!(ts, vec![0, 1, 2]);
        assert_eq!(actors(&y).len(), actors(&stock).len() + 2);
        for (t, (g, dy)) in TIERS.iter().enumerate() {
            let cs: Vec<&Node> = by_gyaml(&y, g);
            assert_eq!(cs.len(), 1, "{g}");
            assert_eq!(height(cs[0]), Some(100.0 + dy), "{g}");
            assert_eq!(cs[0].get("Presence"), Some(&shows(&crate::shelf::view::flag(11, t))), "{g}");
            let k: u64 = hash_of(cs[0]).unwrap();
            for (from, _) in [(1u64, KEEPER), (2u64, OTHER)] {
                assert_eq!(links_to(&y, from, k), vec![FOR_SALE.to_string(), "Reference".to_string()], "{g} from {from}");
            }
        }
        for k in &keepers {
            assert_eq!(shelves(&y, k, 6).len(), 3, "{k}");
        }
    }

    fn src_link(src: Option<u64>, d: u64, name: &str) -> Node {
        let mut m: Vec<(String, Node)> = vec![("Dst".to_string(), Node::U64(d)), ("Name".to_string(), Node::Str(name.into()))];
        if let Some(x) = src {
            m.push(("Src".to_string(), Node::U64(x)));
        }
        Node::Map(m)
    }

    #[test]
    fn a_tier_copy_takes_over_its_own_src_links_and_joins_every_group_of_the_original() {
        let own: Vec<Node> = vec![src_link(Some(11), 30, "Mine"), src_link(None, 30, "Bare"), src_link(Some(99), 30, "Foreign")];
        let groups: Vec<(String, Node)> = vec![
            ("FarDeleteGroups".to_string(), Node::Arr(vec![Node::Arr(vec![Node::U64(1), Node::U64(11), Node::U64(u64::MAX)]), Node::Arr(vec![Node::U64(1), Node::U64(10)])])),
            ("SimultaneousGroups".to_string(), Node::Arr(vec![Node::Arr(vec![Node::U64(11)])])),
        ];
        let build = |shelf: &str, h: f32| -> Byml {
            let mut b: Byml = map(shelf, h, None);
            for a in b.root.get_mut("Actors").and_then(|l| l.as_arr_mut()).unwrap().iter_mut() {
                if hash_of(a) == Some(11) {
                    a.set("Links", Node::Arr(own.clone()));
                }
            }
            if let Node::Map(m) = &mut b.root {
                m.extend(groups.clone());
            }
            b
        };
        let stock: Byml = build("Shop_Weapon_Shield_Deku", 100.0);
        let mut y: Byml = build(TIERS[1].0, 100.25);
        spread(&mut y, &stock, KEEPER, 6, &tiers(), 1, &crate::shelf::view::flag).unwrap();
        let orig: &Node = actors(&y).iter().find(|n| hash_of(n) == Some(11)).unwrap();
        assert_eq!(orig.get("Links"), Some(&Node::Arr(own.clone())));
        let mut ks: Vec<u64> = Vec::new();
        for t in [0usize, 2] {
            let c: &Node = by_gyaml(&y, TIERS[t].0)[0];
            let k: u64 = hash_of(c).unwrap();
            ks.push(k);
            assert_eq!(c.get("Links"), Some(&Node::Arr(vec![src_link(Some(k), 30, "Mine"), src_link(None, 30, "Bare"), src_link(Some(99), 30, "Foreign")])), "tier {t}");
        }
        let sorted = |base: &[u64]| -> Node {
            let mut v: Vec<u64> = base.to_vec();
            v.extend(ks.iter().copied());
            v.sort_unstable();
            Node::Arr(v.into_iter().map(Node::U64).collect())
        };
        assert_eq!(y.root.get("FarDeleteGroups"), Some(&Node::Arr(vec![sorted(&[1, 11, u64::MAX]), Node::Arr(vec![Node::U64(1), Node::U64(10)])])));
        assert_eq!(y.root.get("SimultaneousGroups"), Some(&Node::Arr(vec![sorted(&[11])])));
    }
}
