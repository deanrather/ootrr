use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::pot_slice::twin::place::{presence, PRESENCE};
use crate::scrubs_b::data::Spot;

pub const SHOWN: &str = "Obj_Heart_Piece";
const TALK: &str = "TalkEventName";
const HIT: &str = "AttackedEventName";
const ITEM0: &str = "ScrubBusiness_ShopItemActorName0";
const LEAF: &str = "Enemy_Scrub_Business_Leaf";

fn have(d: &Node, k: &str) -> String {
    d.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string()
}

fn links_to(a: &Node, h: u64) -> bool {
    a.get("Gyaml").and_then(|g| g.as_str()) == Some(LEAF) && a.get("Links").and_then(|l| l.as_arr()).is_some_and(|l| l.iter().any(|r| matches!(r.get("Dst"), Some(Node::U64(d)) if *d == h)))
}

pub fn point(y: &mut Byml, sp: &Spot, entry: &str, flag: &str) -> Res<bool> {
    let Some(list) = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()) else {
        return Ok(false);
    };
    let Some(i) = list.iter().position(|a| hash_of(a) == Some(sp.hash) && a.get("Gyaml").and_then(|g| g.as_str()) == Some("Enemy_Scrub_Business")) else {
        return Ok(false);
    };
    if list[i].get(PRESENCE).is_some() {
        return Err(E::Msg(format!("scrub {} in {} already has a presence, the game files differ", sp.hash, sp.file)));
    }
    let leaf: usize = list.iter().position(|a| links_to(a, sp.hash)).ok_or_else(|| E::Msg(format!("scrub {} in {} has no flower linked to it, the game files differ", sp.hash, sp.file)))?;
    if list[leaf].get(PRESENCE).is_some() {
        return Err(E::Msg(format!("the flower of scrub {} in {} already has a presence, the game files differ", sp.hash, sp.file)));
    }
    let d: &mut Node = list[i].get_mut("Dynamic").ok_or_else(|| E::Msg(format!("scrub {} has no Dynamic block, the game files differ", sp.hash)))?;
    let talk: String = have(d, TALK);
    let hit: String = have(d, HIT);
    if talk != sp.talk || hit != sp.attacked {
        return Err(E::Msg(format!(
            "scrub {} in {} talks through {talk:?} and {hit:?} and not {:?} and {:?}, the game files differ",
            sp.hash, sp.file, sp.talk, sp.attacked
        )));
    }
    d.set(TALK, Node::Str(entry.to_string()));
    if !sp.attacked.is_empty() {
        d.set(HIT, Node::Str(entry.to_string()));
    }
    d.set(ITEM0, Node::Str(SHOWN.to_string()));
    list[i].set(PRESENCE, presence(flag, true, true));
    list[leaf].set(PRESENCE, presence(flag, true, true));
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pot_slice::twin::place::presence;

    const GONE: &str = "HavePlayedEvent.Sold_A";

    fn scrub(h: u64, dy: Vec<(&str, &str)>) -> Node {
        Node::Map(vec![
            ("Dynamic".to_string(), Node::Map(dy.into_iter().map(|(k, v)| (k.to_string(), Node::Str(v.to_string()))).collect())),
            ("Gyaml".to_string(), Node::Str("Enemy_Scrub_Business".to_string())),
            ("Hash".to_string(), Node::U64(h)),
        ])
    }

    fn leaf(h: u64, to: u64) -> Node {
        let mut r: Node = Node::Map(Vec::new());
        r.set("Dst", Node::U64(to));
        r.set("Gyaml", Node::Str("Reference".to_string()));
        r.set("Name", Node::Str("Reference".to_string()));
        r.set("Src", Node::U64(h));
        Node::Map(vec![
            ("Gyaml".to_string(), Node::Str("Enemy_Scrub_Business_Leaf".to_string())),
            ("Hash".to_string(), Node::U64(h)),
            ("Links".to_string(), Node::Arr(vec![r])),
        ])
    }

    fn with(acts: Vec<Node>) -> Byml {
        Byml { root: Node::Map(vec![("Actors".to_string(), Node::Arr(acts))]), version: 7, big: false }
    }

    fn sample() -> Byml {
        with(vec![
            leaf(7, 5),
            scrub(5, vec![(TALK, "Enemy_Scrub_Business_DekuSeed_01"), (ITEM0, "Shop_DekuSeedBundle_02")]),
            scrub(6, vec![(HIT, "Enemy_Scrub_Business_Item"), (TALK, "Enemy_Scrub_Business_Item")]),
            leaf(8, 6),
        ])
    }

    fn spot(h: u64, talk: &str, hit: &str) -> Spot {
        Spot { file: "Banc/A/A.bcett.byml.zs".to_string(), hash: h, talk: talk.to_string(), attacked: hit.to_string() }
    }

    fn act(y: &Byml, i: usize) -> Node {
        y.root.get("Actors").unwrap().as_arr().unwrap()[i].clone()
    }

    fn dynamic(y: &Byml, i: usize) -> Node {
        act(y, i).get("Dynamic").unwrap().clone()
    }

    fn gone(f: &str) -> Node {
        presence(f, true, true)
    }

    #[test]
    fn the_talk_and_attack_rows_and_the_shown_item_are_set() {
        let mut y: Byml = sample();
        assert!(point(&mut y, &spot(5, "Enemy_Scrub_Business_DekuSeed_01", ""), "OOTRR_Scrub_A", GONE).unwrap());
        assert!(point(&mut y, &spot(6, "Enemy_Scrub_Business_Item", "Enemy_Scrub_Business_Item"), "OOTRR_Scrub_B", "HavePlayedEvent.Sold_B").unwrap());
        let a: Node = dynamic(&y, 1);
        assert_eq!(have(&a, TALK), "OOTRR_Scrub_A");
        assert!(a.get(HIT).is_none());
        assert_eq!(have(&a, ITEM0), SHOWN);
        let b: Node = dynamic(&y, 2);
        assert_eq!((have(&b, TALK), have(&b, HIT), have(&b, ITEM0)), ("OOTRR_Scrub_B".to_string(), "OOTRR_Scrub_B".to_string(), SHOWN.to_string()));
        let back: Byml = Byml::parse(&y.write().unwrap()).unwrap();
        assert_eq!(back.root, y.root);
    }

    #[test]
    fn the_scrub_and_its_linked_flower_get_a_lazy_negated_presence_on_the_sold_flag() {
        let mut y: Byml = sample();
        assert!(point(&mut y, &spot(5, "Enemy_Scrub_Business_DekuSeed_01", ""), "OOTRR_Scrub_A", GONE).unwrap());
        let want: Node = Node::Map(vec![
            ("FlagName".to_string(), Node::Str(GONE.to_string())),
            ("IsCheckLazy".to_string(), Node::Bool(true)),
            ("IsNegation".to_string(), Node::Bool(true)),
        ]);
        assert_eq!(gone(GONE), want);
        assert_eq!(act(&y, 1).get("Presence"), Some(&want));
        assert_eq!(act(&y, 0).get("Presence"), Some(&want));
        assert!(act(&y, 2).get("Presence").is_none());
        assert!(act(&y, 3).get("Presence").is_none());
        let mut l: Node = act(&y, 0);
        assert!(l.remove("Presence"));
        assert_eq!(l, leaf(7, 5));
        assert_eq!(act(&y, 2), act(&sample(), 2));
        assert_eq!(act(&y, 3), act(&sample(), 3));
        assert!(point(&mut y, &spot(6, "Enemy_Scrub_Business_Item", "Enemy_Scrub_Business_Item"), "OOTRR_Scrub_B", "HavePlayedEvent.Sold_B").unwrap());
        assert_eq!(act(&y, 2).get("Presence"), Some(&gone("HavePlayedEvent.Sold_B")));
        assert_eq!(act(&y, 3).get("Presence"), Some(&gone("HavePlayedEvent.Sold_B")));
        assert_eq!(act(&y, 0).get("Presence"), Some(&want));
        let back: Byml = Byml::parse(&y.write().unwrap()).unwrap();
        assert_eq!(back.root, y.root);
    }

    #[test]
    fn a_missing_scrub_is_reported_and_a_different_row_is_refused() {
        let mut y: Byml = sample();
        assert!(!point(&mut y, &spot(7, "", ""), "X", GONE).unwrap());
        assert!(!point(&mut y, &spot(9, "", ""), "X", GONE).unwrap());
        assert!(point(&mut y, &spot(5, "Enemy_Scrub_Business_Arrow_01", ""), "X", GONE).is_err());
        assert!(point(&mut y, &spot(6, "Enemy_Scrub_Business_Item", ""), "X", GONE).is_err());
        assert_eq!(y, sample());
    }

    #[test]
    fn a_scrub_that_already_has_a_presence_is_refused_and_the_map_is_unchanged() {
        let mut s: Node = scrub(123456, vec![(TALK, "Enemy_Scrub_Business_DekuSeed_01"), (ITEM0, "Shop_DekuSeedBundle_02")]);
        s.set("Presence", presence("HavePlayedEvent.Other", false, false));
        let mut y: Byml = with(vec![leaf(7, 123456), s]);
        let before: Byml = y.clone();
        let e: String = point(&mut y, &spot(123456, "Enemy_Scrub_Business_DekuSeed_01", ""), "OOTRR_Scrub_A", GONE).unwrap_err().to_string();
        assert!(e.contains("123456"), "{e}");
        assert_eq!(y, before);
    }

    #[test]
    fn a_scrub_with_no_linked_flower_is_refused_and_the_map_is_unchanged() {
        let mut y: Byml = with(vec![leaf(7, 654321), scrub(123456, vec![(TALK, "Enemy_Scrub_Business_DekuSeed_01"), (ITEM0, "Shop_DekuSeedBundle_02")])]);
        let before: Byml = y.clone();
        let e: String = point(&mut y, &spot(123456, "Enemy_Scrub_Business_DekuSeed_01", ""), "OOTRR_Scrub_A", GONE).unwrap_err().to_string();
        assert!(e.contains("123456"), "{e}");
        assert_eq!(y, before);
        let mut z: Byml = with(vec![scrub(123456, vec![(TALK, "Enemy_Scrub_Business_DekuSeed_01")])]);
        let was: Byml = z.clone();
        let e: String = point(&mut z, &spot(123456, "Enemy_Scrub_Business_DekuSeed_01", ""), "OOTRR_Scrub_A", GONE).unwrap_err().to_string();
        assert!(e.contains("123456"), "{e}");
        assert_eq!(z, was);
    }

    #[test]
    fn a_linked_flower_that_already_has_a_presence_is_refused_and_the_map_is_unchanged() {
        let mut l: Node = leaf(7, 123456);
        l.set("Presence", presence("HavePlayedEvent.Other", false, false));
        let mut y: Byml = with(vec![l, scrub(123456, vec![(HIT, "Enemy_Scrub_Business_Item"), (TALK, "Enemy_Scrub_Business_Item")])]);
        let before: Byml = y.clone();
        let e: String = point(&mut y, &spot(123456, "Enemy_Scrub_Business_Item", "Enemy_Scrub_Business_Item"), "OOTRR_Scrub_B", GONE).unwrap_err().to_string();
        assert!(e.contains("123456"), "{e}");
        assert_eq!(y, before);
    }
}
