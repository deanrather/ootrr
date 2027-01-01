use crate::bombchu_bag::{CAPACITY, CHU, ITEM as CHU_BAG};
use crate::bool_exp::{add, row_hash, tok};
use crate::boss_souls::of_item as soul;
use crate::byml::{Byml, Node};
use crate::chest_slot::LIST;
use crate::dungeon_credit::flag;
use crate::dungeon_grant::{merge, struct_of, Kind};
use crate::error::{Error as E, Res};
use crate::flags::hash_name;
use crate::item_pool::nut::ITEM as NUT;
use crate::item_pool::upgrades::{major, roams};
use crate::item_pool::Mode;
use crate::progressive::{family_of, owners};
use crate::romfs::Romfs;
use crate::settings::seed::SeedFile;
use crate::slice::data::{Data, Item};
use crate::slice::support::Plan;
use crate::staging::Out;
use crate::start_items::table::{Bag, Recipe, BOMBS, BOW, GROUPS, NUTS, SLING, SONGS, STICKS};

pub const EMPTY_BOTTLE: &str = "OOTRR_HasEmptyBottle";
const DONOR: &str = "HasAnyBottle_BigPoe";
const DONOR_CONTENT: &str = "BigPoe";
const EMPTY: &str = "Empty";
const BOTTLES: usize = 5;
const OP_LITERAL: u64 = 2;
const SCRUB_SEED: &str = "Item_ScrubBusinessSeed";
const SCRUB_SEEDS: i32 = 30;
const SCRUB_SEED_STOCK: i32 = 5;
const BIG: &str = "Rupees (200)";
const REFILLED: &str = "Rupees (50)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmmoKind {
    Bomb,
    Arrow,
    Bombchu { own_bag: bool },
    DekuStick,
    DekuNut,
    DekuSeed,
    ScrubSeed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmmoBound {
    AtMostHalf,
    AtMostThreeQuarters,
    AtMostQuarter,
    BelowMax,
    Below(i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cap {
    Flag(String),
    Fixed(i32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owned {
    Flag(String),
    Stock(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NeedRule {
    HasEmptyBottle { require_magic: bool },
    LifeAtMostHalf,
    MagicAtMostHalf,
    LifeOrMagicAtMostHalf,
    LifeBelowMax,
    MagicBelowMax,
    MissingShield(&'static str),
    AmmoBelow { kind: AmmoKind, bound: AmmoBound },
    MissingSingleton { owned: Owned },
    UpgradeNotMaxed { top: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairSpec {
    pub primary: String,
    pub fallback: String,
    pub rule: NeedRule,
    pub refill_ammo: Option<AmmoKind>,
}

pub fn stock_flag(actor: &str) -> String {
    format!("PouchData.{actor}.StockNum")
}

fn got_flag(actor: &str) -> String {
    format!("IsGet.{actor}")
}

impl AmmoKind {
    fn bag(self) -> Option<Bag> {
        match self {
            AmmoKind::Bomb | AmmoKind::Bombchu { own_bag: false } => Some(BOMBS),
            AmmoKind::Arrow => Some(BOW),
            AmmoKind::DekuStick => Some(STICKS),
            AmmoKind::DekuNut => Some(NUTS),
            AmmoKind::DekuSeed => Some(SLING),
            AmmoKind::Bombchu { own_bag: true } | AmmoKind::ScrubSeed => None,
        }
    }

    pub fn actor(self) -> &'static str {
        match self {
            AmmoKind::Bomb => BOMBS.ammo,
            AmmoKind::Arrow => BOW.ammo,
            AmmoKind::Bombchu { .. } => CHU,
            AmmoKind::DekuStick => STICKS.ammo,
            AmmoKind::DekuNut => NUTS.ammo,
            AmmoKind::DekuSeed => SLING.ammo,
            AmmoKind::ScrubSeed => SCRUB_SEED,
        }
    }

    pub fn stock(self) -> String {
        stock_flag(self.actor())
    }

    pub fn cap(self) -> Cap {
        match (self.bag(), self) {
            (Some(b), _) => Cap::Flag(format!("PouchContentMaxNum.{}", b.kind)),
            (None, AmmoKind::ScrubSeed) => Cap::Fixed(SCRUB_SEEDS),
            (None, _) => Cap::Fixed(CAPACITY),
        }
    }

    pub fn bags(self) -> Vec<String> {
        match (self.bag(), self) {
            (Some(b), _) => b.tiers.iter().map(|a| got_flag(a)).collect(),
            (None, AmmoKind::ScrubSeed) => Vec::new(),
            (None, _) => vec![got_flag(CHU)],
        }
    }

    pub fn tiers(self) -> Vec<(String, i32)> {
        match self.bag() {
            Some(b) => self.bags().into_iter().zip(b.caps).collect(),
            None => self.bags().into_iter().map(|f| (f, CAPACITY)).collect(),
        }
    }

    pub fn bagless(self) -> Option<i32> {
        (self == AmmoKind::ScrubSeed).then_some(SCRUB_SEEDS)
    }
}

impl AmmoBound {
    pub fn most(self, cap: i32) -> i32 {
        match self {
            AmmoBound::AtMostHalf => cap / 2,
            AmmoBound::AtMostThreeQuarters => cap * 3 / 4,
            AmmoBound::AtMostQuarter => cap / 4,
            AmmoBound::BelowMax => cap - 1,
            AmmoBound::Below(n) => n - 1,
        }
    }
}

fn junk_rule(item: &str, own_bag: bool) -> Option<NeedRule> {
    let ammo = |kind: AmmoKind, bound: AmmoBound| NeedRule::AmmoBelow { kind, bound };
    let chu: AmmoKind = AmmoKind::Bombchu { own_bag };
    Some(match item {
        "Blue Potion Refill" | "Red Potion Refill" | "Milk Refill" | "Fairy Refill" => NeedRule::HasEmptyBottle { require_magic: false },
        "Green Potion Refill" => NeedRule::HasEmptyBottle { require_magic: true },
        "Full Heal + Magic" => NeedRule::LifeOrMagicAtMostHalf,
        "Full Heal" => NeedRule::LifeAtMostHalf,
        "Full Magic" | "Magic Jar (Large)" => NeedRule::MagicAtMostHalf,
        "Recovery Heart" => NeedRule::LifeBelowMax,
        "Small Magic Jar" => NeedRule::MagicBelowMax,
        "Hylian Shield" => NeedRule::MissingShield("Weapon_Shield_Hylian"),
        "Deku Shield" => NeedRule::MissingShield("Weapon_Shield_Deku"),
        "Bombs (20)" => ammo(AmmoKind::Bomb, AmmoBound::AtMostHalf),
        "Arrows (30)" => ammo(AmmoKind::Arrow, AmmoBound::AtMostHalf),
        "Bombchus (10)" => ammo(chu, AmmoBound::AtMostHalf),
        "Bombs (10)" => ammo(AmmoKind::Bomb, AmmoBound::AtMostThreeQuarters),
        "Arrows (10)" => ammo(AmmoKind::Arrow, AmmoBound::AtMostThreeQuarters),
        "Bombchus (5)" => ammo(chu, AmmoBound::AtMostThreeQuarters),
        "Deku Sticks (3)" => ammo(AmmoKind::DekuStick, AmmoBound::AtMostThreeQuarters),
        "Deku Nuts (10)" => ammo(AmmoKind::DekuNut, AmmoBound::AtMostThreeQuarters),
        "Business Scrub Seed" => ammo(AmmoKind::ScrubSeed, AmmoBound::Below(SCRUB_SEED_STOCK)),
        "Bombs (5)" => ammo(AmmoKind::Bomb, AmmoBound::AtMostHalf),
        "Arrows (5)" => ammo(AmmoKind::Arrow, AmmoBound::AtMostHalf),
        "Deku Nuts (5)" => ammo(AmmoKind::DekuNut, AmmoBound::AtMostHalf),
        "Deku Stick (1)" => ammo(AmmoKind::DekuStick, AmmoBound::AtMostHalf),
        "Deku Seeds (5)" => ammo(AmmoKind::DekuSeed, AmmoBound::AtMostQuarter),
        NUT => ammo(AmmoKind::DekuNut, AmmoBound::AtMostQuarter),
        _ => return None,
    })
}

fn owner(i: &Item) -> Option<&str> {
    match i.name.as_str() {
        "Kokiri Sword" => Some("Weapon_Sword_Kokiri"),
        "Master Sword" => Some("Weapon_Sword_Master"),
        "Biggoron Sword" => Some("Weapon_Sword_Biggoron"),
        CHU_BAG => Some(CHU),
        n => GROUPS
            .iter()
            .filter(|g| g.logic == n)
            .find_map(|g| match g.recipe {
                Recipe::Grant(v) => v.last().copied(),
                _ => None,
            })
            .or(i.actor.as_deref()),
    }
}

fn duplicate_rule(i: &Item) -> Option<NeedRule> {
    if !i.tiers.is_empty() {
        let top: &str = owners(family_of(&i.tiers)?).ok()?.last()?;
        return Some(NeedRule::UpgradeNotMaxed { top: got_flag(top) });
    }
    let owned: Owned = match i.kind.as_str() {
        "BossKey" | "GanonBossKey" => Owned::Flag(flag(struct_of(i.dungeon.as_deref()?)?, Kind::Boss.member())),
        "BossSoul" | "EnemySoul" => Owned::Flag(soul(&i.name)?.flag.to_string()),
        "Song" => Owned::Flag(SONGS.iter().find(|s| s.1 == i.name)?.2.to_string()),
        "DungeonReward" => Owned::Flag(got_flag(i.actor.as_deref()?)),
        "Item" => match i.name.as_str() {
            "Mirror Shield" => return Some(NeedRule::MissingShield("Weapon_Shield_Mirror")),
            "Goron Tunic" | "Zora Tunic" => Owned::Stock(stock_flag(owner(i)?)),
            _ => Owned::Flag(got_flag(owner(i)?)),
        },
        _ => return None,
    };
    Some(NeedRule::MissingSingleton { owned })
}

fn refill(item: &str) -> Option<AmmoKind> {
    match item {
        "Bomb Bag" => Some(AmmoKind::Bomb),
        "Bow" | "Quiver" => Some(AmmoKind::Arrow),
        "Slingshot" | "Bullet Bag" => Some(AmmoKind::DekuSeed),
        _ => None,
    }
}

pub fn for_junk(primary: &str, fallback: &str, bombchu_bag: bool) -> Option<PairSpec> {
    let rule: NeedRule = junk_rule(primary, bombchu_bag)?;
    Some(PairSpec { primary: primary.to_string(), fallback: fallback.to_string(), rule, refill_ammo: None })
}

pub fn for_duplicate(d: &Data, p: &Plan, item: &str) -> Option<PairSpec> {
    if !matches!(p.item_pool, Mode::Plentiful | Mode::Ludicrous) {
        return None;
    }
    let i: &Item = d.item(item).filter(|i| major(i) && roams(p, &i.kind))?;
    let rule: NeedRule = duplicate_rule(i)?;
    let refill_ammo: Option<AmmoKind> = refill(item);
    let fallback: &str = if refill_ammo.is_some() { REFILLED } else { BIG };
    Some(PairSpec { primary: item.to_string(), fallback: fallback.to_string(), rule, refill_ammo })
}

pub fn for_check(d: &Data, p: &Plan, seed: &SeedFile, loc: &str, item: &str) -> Option<PairSpec> {
    match seed.junk.get(loc) {
        Some(m) => for_junk(item, &m.fallback, p.bag.on()),
        None => for_duplicate(d, p, item),
    }
}

fn formula(y: &Byml) -> Res<Vec<Node>> {
    let k: u64 = u64::from(hash_name(DONOR));
    let rows: Option<&[Node]> = y.root.get("Data").and_then(|d| d.get("BoolExp")).and_then(Node::as_arr);
    let row: Option<&Node> = rows.and_then(|v| v.iter().find(|r| row_hash(r) == Some(k)));
    let mut out: Vec<Node> = row.and_then(|r| r.get("Values")).and_then(Node::as_arr).ok_or_else(|| E::Msg(format!("empty bottle: the game has no {DONOR} formula")))?.to_vec();
    let [from, to]: [Node; 2] = [DONOR_CONTENT, EMPTY].map(|n| tok(OP_LITERAL, Some(u64::from(hash_name(n)))));
    let mut n: usize = 0;
    for t in out.iter_mut().filter(|t| **t == from) {
        *t = to.clone();
        n += 1;
    }
    if n != BOTTLES {
        return Err(E::Msg(format!("empty bottle: {DONOR} asks about {n} bottles instead of {BOTTLES}, the game files differ")));
    }
    Ok(out)
}

pub fn add_empty_bottle(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let terms: Vec<Node> = formula(&y)?;
    add(&mut y, &[(EMPTY_BOTTLE.to_string(), terms)], "empty bottle")?;
    y.write()
}

pub fn stage_empty_bottle(rf: &mut Romfs, more: &mut Vec<Out>) -> Res<()> {
    merge(rf, more, LIST, add_empty_bottle)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet as BS;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::flags::{from_json, FlagList};
    use crate::flow_sim::db::Db;
    use crate::flow_sim::expr::truth;
    use crate::flow_sim::state::{State, V};
    use crate::item_pool::junk_fill::{fallback, tier_of, JunkMark, Tier};
    use crate::item_pool::SETTING;
    use crate::settings::{Settings, Value};
    use crate::slice::support::plan;

    const HALF: AmmoBound = AmmoBound::AtMostHalf;
    const MOST: AmmoBound = AmmoBound::AtMostThreeQuarters;
    const FEW: AmmoBound = AmmoBound::AtMostQuarter;
    const ANY: AmmoBound = AmmoBound::BelowMax;

    fn plan_of(mode: Mode) -> Plan {
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::s(mode.as_str())).unwrap();
        for k in ["shuffle_smallkeys", "shuffle_bosskeys", "shuffle_ganon_bosskey"] {
            s.set(k, Value::s("keysanity")).unwrap();
        }
        s.set("shuffle_songs", Value::s("anywhere")).unwrap();
        let mut p: Plan = plan(&s.finish().unwrap()).unwrap();
        p.rewards.dungeon_rewards = true;
        p.rewards.dungeon_own = false;
        p
    }

    fn ammo(kind: AmmoKind, bound: AmmoBound) -> Option<NeedRule> {
        Some(NeedRule::AmmoBelow { kind, bound })
    }

    fn junk_table(own_bag: bool) -> Vec<(&'static str, &'static str, Option<NeedRule>)> {
        let bottle = |require_magic: bool| Some(NeedRule::HasEmptyBottle { require_magic });
        let chu: AmmoKind = AmmoKind::Bombchu { own_bag };
        vec![
            ("Blue Potion Refill", "Rupees (200)", bottle(false)),
            ("Full Heal + Magic", "Rupees (200)", Some(NeedRule::LifeOrMagicAtMostHalf)),
            ("Hylian Shield", "Rupees (200)", Some(NeedRule::MissingShield("Weapon_Shield_Hylian"))),
            ("Deku Shield", "Rupees (200)", Some(NeedRule::MissingShield("Weapon_Shield_Deku"))),
            ("Rupees (200)", "Rupees (200)", None),
            ("Red Potion Refill", "Rupees (50)", bottle(false)),
            ("Green Potion Refill", "Rupees (50)", bottle(true)),
            ("Full Heal", "Rupees (50)", Some(NeedRule::LifeAtMostHalf)),
            ("Full Magic", "Rupees (50)", Some(NeedRule::MagicAtMostHalf)),
            ("Bombs (20)", "Rupees (50)", ammo(AmmoKind::Bomb, HALF)),
            ("Arrows (30)", "Rupees (50)", ammo(AmmoKind::Arrow, HALF)),
            ("Bombchus (10)", "Rupees (50)", ammo(chu, HALF)),
            ("Rupees (50)", "Rupees (50)", None),
            ("Fairy Refill", "Rupees (20)", bottle(false)),
            ("Milk Refill", "Rupees (20)", bottle(false)),
            ("Bombs (10)", "Rupees (20)", ammo(AmmoKind::Bomb, MOST)),
            ("Arrows (10)", "Rupees (20)", ammo(AmmoKind::Arrow, MOST)),
            ("Bombchus (5)", "Rupees (20)", ammo(chu, MOST)),
            ("Deku Sticks (3)", "Rupees (20)", ammo(AmmoKind::DekuStick, MOST)),
            ("Deku Nuts (10)", "Rupees (20)", ammo(AmmoKind::DekuNut, MOST)),
            ("Rupees (20)", "Rupees (20)", None),
            ("Magic Jar (Large)", "Rupees (5)", Some(NeedRule::MagicAtMostHalf)),
            ("Recovery Heart", "Rupees (5)", Some(NeedRule::LifeBelowMax)),
            ("Business Scrub Seed", "Rupees (5)", ammo(AmmoKind::ScrubSeed, AmmoBound::Below(5))),
            ("Bombs (5)", "Rupees (5)", ammo(AmmoKind::Bomb, HALF)),
            ("Arrows (5)", "Rupees (5)", ammo(AmmoKind::Arrow, HALF)),
            ("Deku Nuts (5)", "Rupees (5)", ammo(AmmoKind::DekuNut, HALF)),
            ("Deku Stick (1)", "Rupees (5)", ammo(AmmoKind::DekuStick, HALF)),
            ("Rupees (5)", "Rupees (5)", None),
            ("Deku Seeds (5)", "Rupees (5)", ammo(AmmoKind::DekuSeed, FEW)),
            ("Deku Nut (1)", "Rupees (5)", ammo(AmmoKind::DekuNut, FEW)),
            ("Small Magic Jar", "Rupees (5)", Some(NeedRule::MagicBelowMax)),
            ("Rupee (1)", "Rupee (1)", None),
        ]
    }

    fn names(r: &NeedRule) -> Vec<String> {
        match r {
            NeedRule::MissingShield(a) => vec![stock_flag(a)],
            NeedRule::MissingSingleton { owned: Owned::Flag(f) | Owned::Stock(f) } => vec![f.clone()],
            NeedRule::UpgradeNotMaxed { top } => vec![top.clone()],
            NeedRule::AmmoBelow { kind, .. } => {
                let mut v: Vec<String> = kind.bags();
                v.push(kind.stock());
                if let Cap::Flag(f) = kind.cap() {
                    v.push(f);
                }
                v
            }
            _ => Vec::new(),
        }
    }

    #[test]
    fn feat_every_junk_item_has_its_approved_need_and_fallback() {
        let d: Data = Data::load().unwrap();
        for own_bag in [false, true] {
            let t: Vec<(&str, &str, Option<NeedRule>)> = junk_table(own_bag);
            let listed: BS<&str> = t.iter().map(|r| r.0).collect();
            let rolled: BS<&str> = d.items.iter().map(|i| i.name.as_str()).filter(|n| tier_of(n).is_some()).collect();
            assert_eq!(listed, rolled);
            for (item, other, rule) in t {
                let tier: Tier = tier_of(item).unwrap();
                assert_eq!(fallback(tier, item), other, "{item}");
                let want: Option<PairSpec> = rule.map(|rule| PairSpec { primary: item.to_string(), fallback: other.to_string(), rule, refill_ammo: None });
                assert_eq!(for_junk(item, other, own_bag), want, "{item}");
            }
        }
        assert_eq!(for_junk("Boomerang", BIG, false), None);
    }

    #[test]
    fn feat_every_extra_copy_of_a_major_item_has_its_need_and_fallback() {
        let d: Data = Data::load().unwrap();
        let single: [(&str, &str); 39] = [
            ("Boomerang", "Item_Boomerang"),
            ("Lens of Truth", "Armor_GlassTruth"),
            ("Megaton Hammer", "Item_Hammer"),
            ("Iron Boots", "Armor_Adult_HeavyBoot"),
            ("Hover Boots", "Armor_Adult_HoverBoot"),
            ("Biggoron Sword", "Weapon_Sword_Biggoron"),
            ("Kokiri Sword", "Weapon_Sword_Kokiri"),
            ("Master Sword", "Weapon_Sword_Master"),
            ("Fire Arrows", "Item_Arrow_Fire"),
            ("Ice Arrows", "Item_Arrow_Ice"),
            ("Light Arrows", "Item_Arrow_Light"),
            ("Dins Fire", "Item_DinFire"),
            ("Farores Wind", "Item_FaroreWind"),
            ("Nayrus Love", "Item_NayruLove"),
            ("Stone of Agony", "Item_AgonyStone"),
            ("Gerudo Membership Card", "Item_Token_Gerudo"),
            ("Double Defense", "Item_FairyBless_DefenseDouble"),
            ("Bombchu Bag", "Item_Bombchu"),
            ("Zeldas Letter", "Item_ZeldaLetter"),
            ("Weird Egg", "Item_WeirdEgg"),
            ("Chicken", "Item_AlarmCucco"),
            ("Pocket Egg", "Item_PocketEgg"),
            ("Pocket Cucco", "Item_PocketCucco"),
            ("Cojiro", "Item_CojiroCucco"),
            ("Odd Mushroom", "Item_OddMushroom"),
            ("Odd Potion", "Item_OddPowder"),
            ("Poachers Saw", "Item_PoacherSaw"),
            ("Broken Sword", "Item_BrokenSword"),
            ("Prescription", "Item_Prescription"),
            ("Eyeball Frog", "Item_EyeballFrog"),
            ("Eyedrops", "Item_EyeDrop"),
            ("Claim Check", "Item_ClaimCheck"),
            ("Kokiri Emerald", "Item_Stone_Forest"),
            ("Goron Ruby", "Item_Stone_Fire"),
            ("Zora Sapphire", "Item_Stone_Water"),
            ("Light Medallion", "Item_Medal_Light"),
            ("Spirit Medallion", "Item_Medal_Spirit"),
            ("Zeldas Lullaby", "Item_Melody_ZeldaLullaby"),
            ("Prelude of Light", "Item_Melody_LightPrelude"),
        ];
        let family: [(&str, &str, Option<AmmoKind>); 11] = [
            ("Progressive Hookshot", "Item_Longshot", None),
            ("Progressive Strength Upgrade", "Armor_Adult_Gauntlet_Gold", None),
            ("Progressive Scale", "Item_Scale_Gold", None),
            ("Progressive Wallet", "Item_Wallet_Large", None),
            ("Magic Meter", "Item_FairyBless_MPDouble", None),
            ("Ocarina", "Item_Ocarina_Time", None),
            ("Deku Stick Capacity", "Item_StickBag_Large", None),
            ("Deku Nut Capacity", "Item_NutBag_Large", None),
            ("Bomb Bag", "Item_BombBag_Large", Some(AmmoKind::Bomb)),
            ("Bow", "Item_Quiver_Large", Some(AmmoKind::Arrow)),
            ("Slingshot", "Item_BulletBag_Large", Some(AmmoKind::DekuSeed)),
        ];
        for m in [Mode::Plentiful, Mode::Ludicrous] {
            let p: Plan = plan_of(m);
            let of = |item: &str| for_duplicate(&d, &p, item);
            let gold = |item: &str, rule: NeedRule| Some(PairSpec { primary: item.to_string(), fallback: "Rupees (200)".to_string(), rule, refill_ammo: None });
            let has = |f: &str| NeedRule::MissingSingleton { owned: Owned::Flag(f.to_string()) };
            for (item, actor) in single {
                assert_eq!(of(item), gold(item, has(&format!("IsGet.{actor}"))), "{item}");
            }
            for (item, actor) in [("Goron Tunic", "Armor_Adult_Goron"), ("Zora Tunic", "Armor_Adult_Zora")] {
                assert_eq!(of(item), gold(item, NeedRule::MissingSingleton { owned: Owned::Stock(format!("PouchData.{actor}.StockNum")) }), "{item}");
            }
            assert_eq!(of("Mirror Shield"), gold("Mirror Shield", NeedRule::MissingShield("Weapon_Shield_Mirror")));
            assert_eq!(of("Boss Key (Forest Temple)"), gold("Boss Key (Forest Temple)", has("DungeonInfo.ForestTemple.IsGetBossKey")));
            assert_eq!(of("Boss Key (Ganons Castle)"), gold("Boss Key (Ganons Castle)", has("DungeonInfo.InsideGanonCastle.IsGetBossKey")));
            for i in d.items.iter().filter(|i| i.kind == "BossSoul" || i.kind == "EnemySoul") {
                assert_eq!(of(&i.name), gold(&i.name, has(soul(&i.name).unwrap().flag)), "{}", i.name);
            }
            for (item, top, refill_ammo) in family {
                let fallback: String = if refill_ammo.is_some() { "Rupees (50)" } else { "Rupees (200)" }.to_string();
                let want: PairSpec = PairSpec { primary: item.to_string(), fallback, rule: NeedRule::UpgradeNotMaxed { top: format!("IsGet.{top}") }, refill_ammo };
                assert_eq!(of(item), Some(want), "{item}");
            }
            let counted: [&str; 5] = ["SmallKey", "SmallKeyRing", "TCGSmallKey", "TCGSmallKeyRing", "SilverRupee"];
            for i in d.items.iter().filter(|i| major(i) && roams(&p, &i.kind) && i.name != "Boss Key") {
                assert_eq!(of(&i.name).is_none(), counted.contains(&i.kind.as_str()), "{}", i.name);
            }
            for item in ["Gold Skulltula Token", "Triforce Piece", "Bottle", "Rutos Letter", "Heart Container", "Piece of Heart", "Rupees (5)"] {
                assert_eq!(of(item), None, "{item}");
            }
        }
        for m in [Mode::Generous, Mode::Balanced, Mode::Scarce, Mode::Minimal] {
            let p: Plan = plan_of(m);
            assert!(d.items.iter().all(|i| for_duplicate(&d, &p, &i.name).is_none()), "{m:?}");
        }
    }

    #[test]
    fn feat_items_that_stay_in_their_own_places_get_no_fallback() {
        let d: Data = Data::load().unwrap();
        let mut p: Plan = plan(&Settings::default()).unwrap();
        p.item_pool = Mode::Plentiful;
        p.rewards.dungeon_rewards = false;
        for i in d.items.iter().filter(|i| ["Song", "BossKey", "GanonBossKey", "DungeonReward"].contains(&i.kind.as_str())) {
            assert_eq!(for_duplicate(&d, &p, &i.name).is_some(), roams(&p, &i.kind), "{}", i.name);
        }
        assert_eq!(for_duplicate(&d, &p, "Kokiri Emerald"), None);
    }

    #[test]
    fn feat_a_check_uses_its_junk_mark_before_the_duplicate_rule() {
        let d: Data = Data::load().unwrap();
        let mut p: Plan = plan_of(Mode::Plentiful);
        let mut seed: SeedFile = SeedFile::new("need", &Settings::default(), "test", Default::default()).unwrap();
        seed.junk.insert("A".to_string(), JunkMark { tier: Tier::B, fallback: "Rupees (20)".to_string() });
        assert_eq!(for_check(&d, &p, &seed, "A", "Bombchus (5)"), for_junk("Bombchus (5)", "Rupees (20)", false));
        p.bag = crate::bombchu_bag::Bag::One;
        assert_eq!(for_check(&d, &p, &seed, "A", "Bombchus (5)"), for_junk("Bombchus (5)", "Rupees (20)", true));
        assert_eq!(for_check(&d, &p, &seed, "A", "Rupees (20)"), None);
        assert_eq!(for_check(&d, &p, &seed, "B", "Bombchus (5)"), None);
        assert_eq!(for_check(&d, &p, &seed, "B", "Boomerang"), for_duplicate(&d, &p, "Boomerang"));
        assert!(for_check(&d, &p, &seed, "B", "Boomerang").is_some());
    }

    #[test]
    fn feat_ammo_limits_follow_the_bag_and_the_bombchu_bag() {
        let shared: AmmoKind = AmmoKind::Bombchu { own_bag: false };
        let own: AmmoKind = AmmoKind::Bombchu { own_bag: true };
        assert_eq!(shared.cap(), Cap::Flag("PouchContentMaxNum.Bomb".to_string()));
        assert_eq!(shared.bags(), AmmoKind::Bomb.bags());
        assert_eq!((own.cap(), own.bags()), (Cap::Fixed(40), vec!["IsGet.Item_Bombchu".to_string()]));
        assert_eq!((AmmoKind::ScrubSeed.cap(), AmmoKind::ScrubSeed.bags()), (Cap::Fixed(30), Vec::new()));
        for b in [BOW, SLING, BOMBS, STICKS, NUTS] {
            assert_eq!(format!("0x{:08x}", hash_name(&format!("PouchContentMaxNum.{}", b.kind))), b.max);
        }
        for cap in 1..=50 {
            for stock in 0..=cap {
                assert_eq!(stock <= HALF.most(cap), stock * 2 <= cap, "{stock}/{cap}");
                assert_eq!(stock <= MOST.most(cap), stock * 4 <= cap * 3, "{stock}/{cap}");
                assert_eq!(stock <= FEW.most(cap), stock * 4 <= cap, "{stock}/{cap}");
                assert_eq!(stock <= ANY.most(cap), stock < cap, "{stock}/{cap}");
                assert_eq!(stock <= AmmoBound::Below(5).most(cap), stock < 5, "{stock}/{cap}");
            }
        }
    }

    #[test]
    fn feat_every_flag_a_need_reads_is_a_named_game_flag() {
        let d: Data = Data::load().unwrap();
        let p: Plan = plan_of(Mode::Plentiful);
        let l: FlagList = from_json(&crate::json::parse(include_str!("../../../../data/flags.json")).unwrap()).unwrap();
        let mut rules: Vec<NeedRule> = [false, true].into_iter().flat_map(junk_table).filter_map(|r| r.2).collect();
        rules.extend(d.items.iter().filter(|i| !i.kind.ends_with("Soul")).filter_map(|i| for_duplicate(&d, &p, &i.name)).map(|s| s.rule));
        let all: BS<String> = rules.iter().flat_map(names).chain(["Life", "MaxLife", "MP", "MPMax"].map(|n| format!("PlayerStatus.{n}"))).collect();
        assert!(all.len() > 80, "{}", all.len());
        for n in &all {
            let want: &str = if n.starts_with("IsGet.") || n.starts_with("DungeonInfo.") { "Bool" } else { "Int" };
            assert_eq!(l.find(n).unwrap_or_else(|| panic!("{n} is not in flags.json")).ty, want, "{n}");
        }
    }

    #[test]
    fn feat_the_empty_bottle_formula_is_true_only_with_an_empty_bottle_in_the_game_files() {
        let r: PB = ootrr_game::test_romfs::path();
        if !r.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", r.display());
            return;
        }
        let raw: Vec<u8> = Romfs::open(&r).unwrap().read_zs(LIST).unwrap();
        let old: Byml = Byml::parse(&raw).unwrap();
        let made: Vec<u8> = add_empty_bottle(&raw).unwrap();
        let mut new: Byml = Byml::parse(&made).unwrap();
        assert_eq!(new.write().unwrap(), made);
        let db: Db = Db::from_list(&new).unwrap();
        let ask = |full: &[(usize, &str)]| {
            let mut s: State = State::new();
            for (k, x) in ["A", "B", "C", "D", "E"].iter().enumerate() {
                let held: Option<&(usize, &str)> = full.iter().find(|h| h.0 == k);
                let at: String = format!("PlayerStatus.AssignableItem.BottleInfo.Bottle{x}");
                s.v.insert(hash_name(&format!("{at}.IsValid")), V::B(held.is_some()));
                s.v.insert(hash_name(&format!("{at}.BottleItem")), V::E(hash_name(held.map_or(EMPTY, |h| h.1))));
            }
            truth(&db, &s, hash_name(EMPTY_BOTTLE), 0)
        };
        assert_eq!(hash_name(EMPTY), 3194609225);
        assert_eq!(ask(&[]), Some(false));
        for k in 0..BOTTLES {
            assert_eq!(ask(&[(k, EMPTY)]), Some(true), "{k}");
            assert_eq!(ask(&[(k, "Fairy")]), Some(false), "{k}");
            assert_eq!(ask(&[(k, DONOR_CONTENT), ((k + 1) % BOTTLES, EMPTY)]), Some(true), "{k}");
        }
        let exps: &mut Vec<Node> = new.root.get_mut("Data").and_then(|x| x.get_mut("BoolExp")).and_then(Node::as_arr_mut).unwrap();
        let row: Node = exps.pop().unwrap();
        assert_eq!(row_hash(&row), Some(u64::from(hash_name(EMPTY_BOTTLE))));
        let donor: &Node = exps.iter().find(|x| row_hash(x) == Some(u64::from(hash_name(DONOR)))).unwrap();
        for k in ["ResetTypeValue", "SaveFileIndex"] {
            assert_eq!(row.get(k), donor.get(k), "{k}");
        }
        assert_eq!(new.root, old.root);
        assert!(add_empty_bottle(&made).is_err());
    }
}
