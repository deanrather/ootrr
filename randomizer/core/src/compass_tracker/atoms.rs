use std::collections::BTreeSet as BS;

use crate::boss_souls as bs;
use crate::dungeon_credit::{flag as dungeon_flag, key_dungeon};
use crate::error::{Error as E, Res};
use crate::hints::mix::DEEDS;
use crate::key_rings as kr;
use crate::lake_letter::LETTER;
use crate::logic_items::ItemId;
use crate::logic_val::Val;
use crate::progressive::owners;
use crate::qol::poe;
use crate::rules::{Age, Node};
use crate::skull_dad::TOKENS;
use crate::slice::data::{Data, Item};
use crate::slice::{silver, tcg_keys};
use crate::triforce;
use crate::world::World;

const CHILD: &str = "Sequence_IsChildhood";
const POE_POINTS: i32 = 100;
const JAIL_KEYS: [&str; 4] = [
    "IsGet_SmallKey_GerudoFortress.SmallKey01",
    "IsGet_SmallKey_GerudoFortress.SmallKey02",
    "IsGet_SmallKey_GerudoFortress.SmallKey03",
    "IsGet_SmallKey_GerudoFortress.SmallKey04",
];
const TCG_SETTING: &str = "shuffle_tcgkeys";
const BIG_POE: &str = "Bottle with Big Poe";
const BUY: &str = "Buy ";
const NOT_IN_THE_GAME: &str = "Blue Fire Arrows";
const LETTER_FLAG: &str = "IsGet.Item_Bottle_Letter";
const BOTTLES: [&str; 5] = [
    "PlayerStatus.AssignableItem.BottleInfo.BottleA.IsValid",
    "PlayerStatus.AssignableItem.BottleInfo.BottleB.IsValid",
    "PlayerStatus.AssignableItem.BottleInfo.BottleC.IsValid",
    "PlayerStatus.AssignableItem.BottleInfo.BottleD.IsValid",
    "PlayerStatus.AssignableItem.BottleInfo.BottleE.IsValid",
];
const POUCH_NAMES: [(&str, &str); 9] = [
    ("Item_Mask_", "Armor_Child_Mask_"),
    ("Item_Sword_", "Weapon_Sword_"),
    ("Item_Shield_", "Weapon_Shield_"),
    ("TBox_Shield_", "Weapon_Shield_"),
    ("Obj_Armor_", "Armor_Adult_"),
    ("Item_HeavyBoot", "Armor_Adult_HeavyBoot"),
    ("Item_HoverBoot", "Armor_Adult_HoverBoot"),
    ("Item_GlassTruth", "Armor_GlassTruth"),
    ("Item_BombchuBag", "Item_Bombchu"),
];
const LOSABLE: [&str; 5] = ["Weapon_Shield_Deku", "Weapon_Shield_Hylian", "Armor_Adult_Goron", "Armor_Adult_Zora", "Item_MagicBean"];
const SILVER_NEED: u32 = 5;
const SILVER_ROOMS: [(&str, &str); 11] = [
    ("Silver Rupee (Ice Cavern Spinning Scythe)", "IceCavern_Room05_Unlocked"),
    ("Silver Rupee (Shadow Temple Scythe Shortcut)", "ShadowTemple_RoomB2FC_Cleared"),
    ("Silver Rupee (Shadow Temple Huge Pit)", "ShadowTemple_Level_Room_09_Clear_B"),
    ("Silver Rupee (Shadow Temple Invisible Spikes)", "ShadowTemple_RoomB3FB4FE_Cleared_01"),
    ("Silver Rupee (Gerudo Training Ground Lava)", "GerudoTrainingGround_Dungeon_Room06_SilverRupee"),
    ("Silver Rupee (Gerudo Training Ground Water)", "GerudoTrainingGround_Dungeon_Room09_SilverRupee"),
    ("Silver Rupee (Spirit Temple Child Early Torches)", "SpiritTemple_Room05_BoardNet_On"),
    ("Silver Rupee (Spirit Temple Sun Block)", "SpiritTemple_Room10_Candle_On"),
    ("Silver Rupee (Spirit Temple Adult Boulders)", "SpiritTemple_Room16_Unlocked"),
    ("Silver Rupee (Ganons Castle Fire Trial)", "InsideGanonCastle_Dungeon_Room10_SilverRupee"),
    ("Silver Rupee (Ganons Castle Spirit Trial)", "InsideGanonCastle_Dungeon_Room16_SilverRupee"),
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Atom {
    BoolFlag(String),
    IntAtLeast(String, i32),
    FixedSource(String, u32),
    LogicEvent(String, u32),
    Not(Box<Atom>),
    AtLeast(usize, Vec<Atom>),
}

fn flag(name: &str) -> Atom {
    Atom::BoolFlag(name.to_string())
}

fn not(a: Atom) -> Atom {
    Atom::Not(Box::new(a))
}

fn all(v: Vec<Atom>) -> Atom {
    Atom::AtLeast(v.len(), v)
}

fn counter(name: String, need: u32) -> Res<Atom> {
    let n: i32 = i32::try_from(need).map_err(|_| E::Msg(format!("compass tracker: {name} cannot count to {need}")))?;
    Ok(Atom::IntAtLeast(name, n))
}

pub fn age(a: Age) -> Atom {
    match a {
        Age::Child => flag(CHILD),
        Age::Adult => not(flag(CHILD)),
    }
}

fn slots(need: usize) -> Atom {
    Atom::AtLeast(need, BOTTLES.iter().map(|b| flag(b)).collect())
}

fn bottles(need: usize) -> Atom {
    Atom::AtLeast(1, vec![all(vec![slots(need), not(flag(LETTER_FLAG))]), slots(need + 1)])
}

fn silver_flag(item: &str) -> Option<&'static str> {
    let shuffled: Option<&str> = silver::room_of_item(item).and_then(|r| r.solved.first().copied());
    shuffled.or_else(|| SILVER_ROOMS.iter().find(|r| r.0 == item).map(|r| r.1))
}

fn stored(d: &Data, it: &Item, need: u32) -> Res<Option<Atom>> {
    if let Some(f) = d.family(&it.name) {
        let v: Vec<Atom> = owners(f)?.iter().skip(need.saturating_sub(1) as usize).map(|a| flag(&format!("IsGet.{a}"))).collect();
        return Ok((!v.is_empty()).then_some(Atom::AtLeast(1, v)));
    }
    let Some(actor) = it.actor.as_deref() else {
        return Ok(None);
    };
    if actor.starts_with("Item_Bottle") {
        return Ok(Some(bottles(need as usize)));
    }
    let own: String = POUCH_NAMES.iter().find_map(|(a, b)| actor.strip_prefix(a).map(|x| format!("{b}{x}"))).unwrap_or_else(|| actor.to_string());
    if LOSABLE.contains(&own.as_str()) {
        return Ok(Some(Atom::IntAtLeast(format!("PouchData.{own}.StockNum"), 1)));
    }
    Ok((need == 1).then(|| flag(&format!("IsGet.{own}"))))
}

fn mapped(d: &Data, w: &World, i: ItemId, need: u32) -> Res<Option<Atom>> {
    let name: &str = &w.items.names[i];
    if w.items.event[i] || DEEDS.contains(&name) || w.locs.iter().any(|l| l.event == Some(i)) {
        return Ok(Some(Atom::LogicEvent(name.to_string(), need)));
    }
    let Some(it) = d.item(name) else {
        return Ok(None);
    };
    let dungeon = |member: &str| name.split_once(" (").and_then(|x| x.1.strip_suffix(')')).and_then(key_dungeon).map(|s| dungeon_flag(s, member));
    let own_keys: bool = matches!(w.settings.get(TCG_SETTING), Some(Val::Str(s)) if s == "vanilla");
    Ok(match it.kind.as_str() {
        "Event" => Some(Atom::LogicEvent(name.to_string(), need)),
        "Drop" | "Shop" => Some(Atom::FixedSource(name.to_string(), need)),
        "TCGSmallKey" if own_keys => Some(Atom::FixedSource(name.to_string(), need)),
        "TCGSmallKey" => Some(counter(tcg_keys::COUNT.to_string(), need)?),
        kr::KEY_KIND => dungeon(silver::COUNT_MEMBER).map(|f| counter(f, need)).transpose()?,
        "HideoutSmallKey" => Some(Atom::AtLeast(need as usize, JAIL_KEYS.iter().map(|k| flag(k)).collect())),
        "BossKey" | "GanonBossKey" => dungeon("IsGetBossKey").map(Atom::BoolFlag),
        "Token" => Some(counter(TOKENS.to_string(), need)?),
        silver::KIND => silver_flag(name).filter(|_| need == SILVER_NEED).map(flag),
        _ if name.starts_with(BUY) => Some(Atom::FixedSource(name.to_string(), need)),
        _ => match name {
            NOT_IN_THE_GAME => Some(Atom::AtLeast(1, Vec::new())),
            BIG_POE => Some(counter(poe::COUNTER.to_string(), need.saturating_mul(POE_POINTS.unsigned_abs()))?),
            LETTER if need == 1 => Some(flag(LETTER_FLAG)),
            LETTER => Some(all(vec![flag(LETTER_FLAG), slots(need as usize)])),
            triforce::ITEM => Some(counter(triforce::COUNTER.to_string(), need)?),
            _ => match bs::of_item(name) {
                Some(b) => Some(flag(b.flag)),
                None => stored(d, it, need)?,
            },
        },
    })
}

pub fn atom(d: &Data, w: &World, i: ItemId, need: u32) -> Res<Atom> {
    mapped(d, w, i, need)?.ok_or_else(|| E::Msg(format!("compass tracker: nothing in the save shows {need} of {}", w.items.names[i])))
}

fn leaves(n: &Node, out: &mut BS<(ItemId, u32)>) -> Res<()> {
    match n {
        Node::Const(_) | Node::Age | Node::AgeIs(_) => Ok(()),
        Node::Has(i, k) => {
            out.insert((*i, *k));
            Ok(())
        }
        Node::Any(v) | Node::All(v) | Node::Distinct(v) => {
            out.extend(v.iter().map(|i| (*i, 1)));
            Ok(())
        }
        Node::Item(i) => Err(E::Msg(format!("compass tracker: a rule reads the bare count of the logic item {i}"))),
        Node::Tod(_, x) | Node::Not(x) | Node::Neg(x) => leaves(x, out),
        Node::And(v) | Node::Or(v) | Node::List(v) => v.iter().try_for_each(|x| leaves(x, out)),
        Node::Cmp(_, a, b) | Node::Bin(_, a, b) => [a, b].into_iter().try_for_each(|x| leaves(x, out)),
        Node::If(a, b, c) => [a, b, c].into_iter().try_for_each(|x| leaves(x, out)),
    }
}

pub fn needs(w: &World) -> Res<BS<(ItemId, u32)>> {
    let mut out: BS<(ItemId, u32)> = BS::new();
    for r in w.exits.iter().map(|e| &e.rule).chain(w.locs.iter().map(|l| &l.rule)).chain([&w.goal]) {
        leaves(&r.node, &mut out)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap as BM, HashMap as HM};

    use super::*;
    use crate::compass_tracker::plan::tests::{made, wide, Made};
    use crate::logic_json::{parse, Json};
    use crate::murmur::murmur3_32;
    use crate::settings::{presets, Value as V};
    use crate::slice::generate::Prep;

    const FLAGS: &str = include_str!("../../../../data/flags.json");
    const NO_LOGIC: &str = "no_logic";

    fn worlds() -> Vec<(String, Made)> {
        let souls = |mode: &str| -> Vec<(&str, V)> {
            vec![(crate::enemy_souls::SETTING, V::Bool(true)), (crate::enemy_souls::MODE_SETTING, V::s(mode)), (crate::gold_souls::SETTING, V::s(crate::gold_souls::ONE)), (crate::boss_souls::SETTING, V::s("dungeons"))]
        };
        let mut l1: Vec<(&str, V)> = souls(crate::enemy_souls::MODE_ENEMIES);
        l1.push((crate::enemy_insanity::plan::SETTING, V::s("all")));
        l1.push(("shuffle_mapcompass", V::s("keysanity")));
        let mut regional: Vec<(&str, V)> = wide();
        regional.extend(souls(crate::enemy_souls::MODE_REGIONAL));
        let open: Vec<(&str, V)> = vec![("zora_fountain", V::s("open")), (crate::triforce::SETTING, V::Bool(true))];
        let mut out: Vec<(String, Made)> = [("wide", wide()), ("L1", l1), ("regional", regional), ("open", open)].into_iter().map(|(n, v)| (n.to_string(), made(&v))).collect();
        for p in presets::builtin().unwrap() {
            let v: Vec<(&str, V)> = p.values.iter().map(|(k, x)| (k.as_str(), x.clone())).collect();
            out.push((p.id.clone(), made(&v)));
        }
        out
    }

    fn of(m: &Made, name: &str, need: u32) -> Res<Atom> {
        let w: &World = &m.prep().w;
        atom(m.data(), w, w.item(name).unwrap(), need)
    }

    fn producers(p: &Prep, i: ItemId) -> usize {
        (0..p.w.locs.len()).filter(|l| p.w.locs[*l].event == Some(i) || p.base.get(*l) == Some(i)).count()
    }

    fn check(a: &Atom, types: &HM<u32, String>, bad: &mut BS<String>) {
        let (name, want): (&str, &str) = match a {
            Atom::BoolFlag(n) => (n, "Bool"),
            Atom::IntAtLeast(n, _) => (n, "Int"),
            Atom::FixedSource(..) | Atom::LogicEvent(..) => return,
            Atom::Not(x) => return check(x, types, bad),
            Atom::AtLeast(_, v) => return v.iter().for_each(|x| check(x, types, bad)),
        };
        let ours: bool = name.to_lowercase().starts_with("ootrr_");
        if !ours && types.get(&murmur3_32(name.as_bytes(), 0)).map(String::as_str) != Some(want) {
            bad.insert(format!("{want} {name}"));
        }
    }

    #[test]
    fn feat_every_atom_of_every_world_reads_a_flag_the_game_has_or_a_source_the_seed_has() {
        let rows: Json = parse(FLAGS).unwrap();
        let types: HM<u32, String> = rows
            .get("flags")
            .and_then(Json::as_arr)
            .unwrap()
            .iter()
            .filter_map(|r| {
                let h: &str = r.get("hash").and_then(Json::as_str).unwrap();
                Some((u32::from_str_radix(h.trim_start_matches("0x"), 16).ok()?, r.get("type").and_then(Json::as_str)?.to_string()))
            })
            .collect();
        assert!(types.len() > 10_000, "{}", types.len());
        let (mut lost, mut bad, mut dry): (BS<String>, BS<String>, BM<String, BS<String>>) = (BS::new(), BS::new(), BM::new());
        let (mut never, mut seen): (BS<String>, BS<(String, u32)>) = (BS::new(), BS::new());
        for (id, m) in worlds() {
            let p: &Prep = m.prep();
            let asked: BS<(ItemId, u32)> = needs(&p.w).unwrap();
            println!("ATOMS {id} {}", asked.len());
            assert!(asked.len() > 250 || id == NO_LOGIC, "{id}: {}", asked.len());
            for (i, need) in asked {
                let name: &str = &p.w.items.names[i];
                seen.insert((name.to_string(), need));
                match atom(m.data(), &p.w, i, need) {
                    Err(e) => {
                        lost.insert(format!("{id}: {e}"));
                    }
                    Ok(Atom::FixedSource(_, k) | Atom::LogicEvent(_, k)) if producers(p, i) < k as usize => {
                        dry.entry(format!("{name} x{k}")).or_default().insert(id.clone());
                    }
                    Ok(Atom::AtLeast(_, v)) if v.is_empty() => {
                        assert_eq!(producers(p, i), 0, "{name}");
                        never.insert(name.to_string());
                    }
                    Ok(a) => check(&a, &types, &mut bad),
                }
            }
        }
        println!("ATOMS {} asked, never {never:?}", seen.len());
        println!("ATOMS without a source {dry:#?}");
        assert!(lost.is_empty(), "{} unmapped: {lost:#?}", lost.len());
        assert!(bad.is_empty(), "not in the game: {bad:#?}");
        assert!(never.iter().all(|n| n == NOT_IN_THE_GAME), "{never:?}");
        assert!(dry.keys().all(|k| k.starts_with(BUY) || k.starts_with("Bombchu Drop") || k.starts_with("Claim Check Given")), "{dry:#?}");
    }

    #[test]
    fn feat_stones_keys_silver_rupees_big_poes_and_tiers_read_the_flag_that_shows_them() {
        let m: Made = made(&[]);
        let b = |n: &str, need: u32| of(&m, n, need).unwrap();
        let int = |f: &str, n: i32| Atom::IntAtLeast(f.to_string(), n);
        assert_eq!(b("Kokiri Emerald", 1), flag("IsGet.Item_Stone_Forest"));
        assert_eq!(b("Goron Ruby", 1), flag("IsGet.Item_Stone_Fire"));
        assert_eq!(b("Zora Sapphire", 1), flag("IsGet.Item_Stone_Water"));
        assert_eq!(b("Small Key (Bottom of the Well)", 2), int("DungeonInfo.BottomOfTheWell.SmallKeyTotalNum", 2));
        assert_eq!(b("Boss Key (Ganons Castle)", 1), flag("DungeonInfo.InsideGanonCastle.IsGetBossKey"));
        assert_eq!(b("Silver Rupee (Ice Cavern Push Block)", 5), flag("IceCavern_Room06_SilverRupeeGet"));
        assert_eq!(b("Silver Rupee (Ice Cavern Spinning Scythe)", 5), flag("IceCavern_Room05_Unlocked"));
        assert!(of(&m, "Silver Rupee (Ice Cavern Push Block)", 3).is_err(), "no flag shows three of the five");
        assert_eq!(b("Bottle with Big Poe", 5), int("GhostShop_CouponNum", 500));
        assert_eq!(b("Gold Skulltula Token", 50), int("PouchData.Item_Token_Gold.StockNum", 50));
        assert_eq!(b("Progressive Hookshot", 1), Atom::AtLeast(1, vec![flag("IsGet.Item_Hookshot"), flag("IsGet.Item_Longshot")]));
        assert_eq!(b("Progressive Hookshot", 2), Atom::AtLeast(1, vec![flag("IsGet.Item_Longshot")]));
        assert!(of(&m, "Progressive Hookshot", 3).is_err());
        assert_eq!(b("Bunny Hood", 1), flag("IsGet.Armor_Child_Mask_Bunny"));
        assert_eq!(b("Hylian Shield", 1), int("PouchData.Weapon_Shield_Hylian.StockNum", 1));
        assert_eq!(b("Ganon Trial Clear", 6), Atom::LogicEvent("Ganon Trial Clear".to_string(), 6));
        assert_eq!(b("Deliver Letter", 1), Atom::LogicEvent("Deliver Letter".to_string(), 1));
        assert_eq!(b("Small Key (Treasure Chest Game)", 6), Atom::FixedSource("Small Key (Treasure Chest Game)".to_string(), 6));
        assert_eq!((age(Age::Child), age(Age::Adult)), (flag("Sequence_IsChildhood"), not(flag("Sequence_IsChildhood"))));
    }

    #[test]
    fn feat_the_letter_in_its_bottle_is_no_empty_bottle() {
        let letter: Atom = flag(LETTER_FLAG);
        assert_eq!(bottles(1), Atom::AtLeast(1, vec![all(vec![slots(1), not(letter)]), slots(2)]));
        assert_eq!(of(&made(&[]), "Bottle", 1).unwrap(), bottles(1));
    }
}
