use std::collections::BTreeSet as BS;
use std::path::Path as P;

use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Bf, Case, Cont, Flow, Kind, Val};
use crate::bombchu_bag::actor::{int, put3, same_int, vec3};
use crate::bombchu_bag::text::MESSAGES;
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flags::hash_name;
use crate::item_pool::flask;
use crate::msbt::{self, Msbt, Tok};
use crate::pickup_pack::actor::{own_name_ref, pouch_file, ANIM_REF, ELINK_REF, MODEL_REF, NAME_REF, POUCH_ACTOR, POUCH_REF};
use crate::pickup_pack::closure::{actor_file, chain, local, norm, select, Chain, Pool, COMPONENTS};
use crate::pickup_pack::kit::{hang_of, name_of, AT_MAX, MANY};
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO, HEAP, HEAP_MARGIN, POUCH_INFO, VARIATION};
use crate::pickup_pack::tag::{Table, TAG};
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::pickup_tiers::NAME;
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::settings::seed::SeedFile;
use crate::slice::key_spots::Pick;
use crate::staging::Out;
use crate::zs;

pub const BASE: &str = "Tbox_MagicJar_Large";
pub const PREFIX: &str = "OOTRR_Cure";
pub const FLOW: &str = "Dm_SY_Get";
pub const ENTRY: &str = "CheckHeart";
pub const PICKUP_HEAP: &str = "199928";
pub const TABLES: [&str; 3] = [ACTOR_INFO, GAME_ACTOR_INFO, POUCH_INFO];
pub const MAX_PATH: usize = 159;
const BASE_JAR: &str = "Obj_MagicJar_Large";
const TABLE_REF: &str = "GameParameterTableRef";
pub const ENTRY_SHOP: &str = "CheckHeart_Shop";
pub const CURE: &str = "CureParam";
const HEAL: &str = "HitPointRecover";
const MAGIC: &str = "MPRecover";
const SCALE: &str = "DebugModelScale";
const OFFSET: &str = "GetDemoOffsetPos";
const HIDE_COUNT: &str = "IsNotOpenStockNumDisplay";
const USABLE: &str = "IsUsable";
const CATEGORY: &str = "Category";
const ROW_CATEGORY: &str = "PouchCategory";
const MATERIAL: &str = "Material";
const BOXES: [&str; 2] = ["ModelAabbMin", "ModelAabbMax"];
const PROJECT: &str = "ModelProjectName";
const TINT_NAME: &str = "ModelVariationFmabName";
const LOOK: [&str; 7] = ["FmdbName", PROJECT, "PreActorRenderInfoHeapSize", "AnimationResources", "ELinkUserName", TINT_NAME, "ModelVariationFmabFrame"];
const DATA: &str = "GameDataActor";
const ASK: &str = "EventQueryIsGameDataString64";
const POUCH: &str = "PouchSystemActor";
const FIRST: &str = "EventQueryIsMaxLifeUpPouchContent";
const EMPTY: &str = "EventQueryIsAnyBottleEmpty";
const POUR: &str = "EventTriggerPushToEmptyBottle";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    Recover { life: i64, magic: i64 },
    Pour(i32),
}

#[derive(Clone, Copy, Debug)]
pub struct Cure {
    pub item: &'static str,
    pub actor: &'static str,
    pub ground: &'static str,
    pub model: &'static str,
    pub scale: f32,
    pub hold: f32,
    pub gives: Gives,
    pub tags: Option<&'static str>,
    pub got: &'static str,
    pub effect: &'static str,
    pub about: &'static str,
}

const JAR: &str = "Obj_MagicJar_Small";

pub const CURES: [Cure; 9] = [
    Cure {
        item: "Small Magic Jar",
        actor: "OOTRR_Item_Cure_SmallMagic",
        ground: JAR,
        model: JAR,
        scale: 1.0,
        hold: 0.2,
        gives: Gives::Recover { life: 0, magic: 60 },
        tags: None,
        got: "You got a Small Magic Jar!",
        effect: "It restored some of your magic.",
        about: "Restores some of your magic.",
    },
    Cure {
        item: "Full Heal",
        actor: "OOTRR_Item_Cure_FullLife",
        ground: "Obj_Cure_FullLife",
        model: "Item_Bottle_RedPotion",
        scale: 1.0,
        hold: 0.2,
        gives: Gives::Recover { life: 80, magic: 0 },
        tags: Some("Obj_Heart"),
        got: "You got a Full Heal!",
        effect: "Your health is fully restored.",
        about: "Fully restores your health.",
    },
    Cure {
        item: "Full Magic",
        actor: "OOTRR_Item_Cure_FullMagic",
        ground: "Obj_Cure_FullMagic",
        model: "Item_Bottle_GreenPotion",
        scale: 1.0,
        hold: 0.2,
        gives: Gives::Recover { life: 0, magic: 480 },
        tags: Some(BASE_JAR),
        got: "You got a Full Magic!",
        effect: "Your magic is fully restored.",
        about: "Fully restores your magic.",
    },
    Cure {
        item: "Full Heal + Magic",
        actor: "OOTRR_Item_Cure_FullAll",
        ground: "Obj_Cure_FullAll",
        model: "Item_Bottle_BluePotion",
        scale: 1.0,
        hold: 0.2,
        gives: Gives::Recover { life: 80, magic: 480 },
        tags: Some(BASE_JAR),
        got: "You got a Full Heal + Magic!",
        effect: "Your health and magic are fully restored.",
        about: "Fully restores your health and magic.",
    },
    Cure {
        item: "Red Potion Refill",
        actor: "OOTRR_Item_Refill_Red",
        ground: "Obj_Refill_Red",
        model: "Shop_Bottle_RedPotion",
        scale: 1.0,
        hold: 0.0,
        gives: Gives::Pour(0),
        tags: None,
        got: "You got a Red Potion refill!",
        effect: "It filled your empty bottle.",
        about: "Fills an empty bottle with Red Potion.",
    },
    Cure {
        item: "Green Potion Refill",
        actor: "OOTRR_Item_Refill_Green",
        ground: "Obj_Refill_Green",
        model: "Shop_Bottle_GreenPotion",
        scale: 1.0,
        hold: 0.0,
        gives: Gives::Pour(1),
        tags: None,
        got: "You got a Green Potion refill!",
        effect: "It filled your empty bottle.",
        about: "Fills an empty bottle with Green Potion.",
    },
    Cure {
        item: "Blue Potion Refill",
        actor: flask::ACTOR,
        ground: "Obj_Refill_Blue",
        model: flask::SHELF,
        scale: 1.0,
        hold: 0.0,
        gives: Gives::Pour(2),
        tags: None,
        got: "You got a Blue Potion refill!",
        effect: "It filled your empty bottle.",
        about: "Fills an empty bottle with Blue Potion.",
    },
    Cure {
        item: "Milk Refill",
        actor: "OOTRR_Item_Refill_Milk",
        ground: "Obj_Refill_Milk",
        model: "Shop_Bottle_HalfMilk",
        scale: 1.0,
        hold: 0.0,
        gives: Gives::Pour(10),
        tags: None,
        got: "You got a Milk refill!",
        effect: "It filled your empty bottle.",
        about: "Fills an empty bottle with Milk.",
    },
    Cure {
        item: "Fairy Refill",
        actor: "OOTRR_Item_Refill_Fairy",
        ground: "Obj_Refill_Fairy",
        model: "Shop_Bottle_Fairy",
        scale: 1.0,
        hold: 0.0,
        gives: Gives::Pour(9),
        tags: None,
        got: "You got a Fairy refill!",
        effect: "It flew into your empty bottle.",
        about: "Fills an empty bottle with a Fairy.",
    },
];

fn bad(m: String) -> E {
    E::Msg(format!("cures: {m}"))
}

fn s(x: &str) -> Node {
    Node::Str(x.to_string())
}

impl Cure {
    pub fn built(&self) -> bool {
        self.ground != JAR
    }

    fn cobalt(&self) -> bool {
        self.actor == flask::ACTOR
    }

    pub fn own(&self) -> Vec<String> {
        self.names().into_iter().take(if self.built() { 4 } else { 1 }).collect()
    }

    pub fn pick(&self) -> Pick {
        let built: bool = self.built();
        let mut args: Vec<String> = vec!["--name".to_string(), self.ground.to_string()];
        if built {
            args.extend(["--heap".to_string(), PICKUP_HEAP.to_string()]);
        }
        Pick { content: if built { self.actor } else { JAR }.to_string(), pack: self.ground.to_string(), args }
    }

    pub fn names(&self) -> [String; 4] {
        [self.actor.to_string(), self.ground.to_string(), name_of(self.ground), hang_of(self.ground)]
    }

    fn recovers(&self) -> Vec<(&'static str, i64)> {
        match self.gives {
            Gives::Recover { life, magic } => [(HEAL, life), (MAGIC, magic)].into_iter().filter(|x| x.1 > 0).collect(),
            Gives::Pour(_) => Vec::new(),
        }
    }
}

pub fn picks() -> Vec<Pick> {
    CURES.iter().map(|c| c.pick()).collect()
}

pub fn by_item(item: &str) -> Option<&'static Cure> {
    CURES.iter().find(|c| c.item == item)
}

pub fn is_cure_item(item: &str) -> bool {
    by_item(item).is_some()
}

pub fn pick_of(content: &str) -> Option<Pick> {
    CURES.iter().find(|c| c.actor == content).map(|c| c.pick())
}

pub fn by_pack(pack: &str) -> Option<Pick> {
    CURES.iter().find(|c| c.built() && c.ground == pack).map(|c| c.pick())
}

pub fn is_pickup(name: &str) -> bool {
    CURES.iter().filter(|c| c.built()).any(|c| c.names()[1..].iter().any(|n| n == name))
}

pub fn wanted(seed: &SeedFile, received: &[String]) -> bool {
    [&seed.placements, &seed.named, &seed.kits].into_iter().flat_map(|m| m.values()).chain(received).any(|i| is_cure_item(i))
}

pub fn dry(actor: &str) -> &str {
    if CURES.iter().any(|c| c.built() && c.actor == actor) { BASE } else { actor }
}

pub fn param(p: &Pool, item: &Chain, name: &str) -> Res<Option<String>> {
    if !CURES.iter().any(|c| !c.recovers().is_empty() && c.names().iter().any(|n| n == name)) {
        return Ok(None);
    }
    let table: Byml = p.byml(&held(p, item, name, TABLE_REF)?)?;
    let r: &str = table.root.get(COMPONENTS).and_then(|c| c.get(CURE)).and_then(|v| v.as_str()).ok_or_else(|| bad(format!("the item of {name} names no {CURE}")))?;
    Ok(Some(r.to_string()))
}

pub fn sources() -> Vec<String> {
    let mut out: BS<String> = CURES.iter().map(|c| pack_of(c.model)).collect();
    out.insert(pack_of(BASE));
    out.extend(flask::sources());
    out.extend(TABLES.iter().map(|t| t.to_string()));
    out.insert(TAG.to_string());
    out.insert(format!("Event/EventFlow/{FLOW}.bfevfl.zs"));
    out.into_iter().collect()
}

pub fn pack_peer(path: &str) -> Option<String> {
    CURES.iter().any(|c| pack_of(c.actor) == path).then(|| pack_of(BASE))
}

pub fn cure_file(name: &str) -> String {
    format!("GameParameter/CureParam/{name}.game__pouchcontent__CureParam.bgyml")
}

pub fn table_file(name: &str) -> String {
    format!("GameParameter/GameParameterTable/{name}.engine__actor__GameParameterTable.bgyml")
}

pub fn info_file(name: &str) -> String {
    format!("Component/ModelInfo/{name}.engine__component__ModelInfo.bgyml")
}

fn held(p: &Pool, c: &Chain, who: &str, k: &str) -> Res<String> {
    let r: &str = c.comps.get(k).map(|v| v.as_str()).ok_or_else(|| bad(format!("{who} has no {k}")))?;
    norm(r).filter(|f| p.get(f).is_some()).ok_or_else(|| bad(format!("{who} keeps its {k} outside its pack")))
}

pub fn pack(c: &Cure, base: &[Entry], model: &[Entry]) -> Res<Vec<Entry>> {
    let mut p: Pool = Pool::default();
    p.add_pack(base)?;
    p.add_pack(model)?;
    let (own, look): (Chain, Chain) = (chain(&p, BASE)?, chain(&p, c.model)?);
    let old_pouch: String = held(&p, &own, BASE, POUCH_REF)?;
    let old_table: String = held(&p, &own, BASE, TABLE_REF)?;
    let old_cure: String = cure_file(BASE_JAR);
    let gone: Vec<String> = vec![actor_file(BASE), held(&p, &own, BASE, ANIM_REF)?, held(&p, &own, BASE, MODEL_REF)?, held(&p, &own, BASE, ELINK_REF)?, old_pouch.clone(), old_table.clone(), old_cure.clone()];
    let anim: String = held(&p, &look, c.model, ANIM_REF)?;
    let mut info: Byml = p.byml(&held(&p, &look, c.model, MODEL_REF)?)?;
    if c.scale != 1.0 {
        info.root.set(SCALE, put3([f64::from(c.scale); 3]));
    }
    if c.cobalt() {
        info.root.set(PROJECT, s(flask::PROJECT));
        flask::repoint(&mut info.root)?;
    }
    let mut pouch: Byml = p.byml(&old_pouch)?;
    if pouch.root.get(POUCH_ACTOR).is_some() ||pouch.root.get(OFFSET).is_none() {
        return Err(bad(format!("{old_pouch} is not the plain chest jar's, the game files differ")));
    }
    pouch.root.set(OFFSET, put3([0.0, f64::from(c.hold), 0.0]));
    for k in [HIDE_COUNT, MANY, AT_MAX] {
        pouch.root.set(k, Node::Bool(true));
    }
    let mut actor: Byml = p.byml(&actor_file(BASE))?;
    let m: &mut Node = actor.root.get_mut(COMPONENTS).ok_or_else(|| bad(format!("{BASE} has no components")))?;
    m.set(NAME_REF, s(&own_name_ref(c.actor)));
    m.set(MODEL_REF, s(&local(&info_file(c.actor))));
    m.set(ANIM_REF, s(&local(&anim)));
    m.set(POUCH_REF, s(&local(&pouch_file(c.actor))));
    match look.comps.get(ELINK_REF) {
        Some(v) => {
            m.set(ELINK_REF, s(v));
        }
        None => {
            m.remove(ELINK_REF);
        }
    }
    let mut made: Vec<(String, Byml)> = Vec::new();
    let gives: Vec<(&str, i64)> = c.recovers();
    if gives.is_empty() {
        m.remove(TABLE_REF);
        pouch.root.set(CATEGORY, Node::U32(hash_name(MATERIAL)));
    } else {
        m.set(TABLE_REF, s(&local(&table_file(c.actor))));
        let mut cure: Byml = p.byml(&old_cure)?;
        let like: Node = cure.root.get(MAGIC).cloned().ok_or_else(|| bad(format!("{old_cure} has no {MAGIC}")))?;
        cure.root.remove(MAGIC);
        for (k, v) in gives {
            cure.root.set(k, same_int(Some(&like), v));
        }
        let mut table: Byml = p.byml(&old_table)?;
        table.root.get_mut(COMPONENTS).filter(|t| t.get(CURE).is_some()).ok_or_else(|| bad(format!("{old_table} names no {CURE}")))?.set(CURE, s(&local(&cure_file(c.actor))));
        made.push((cure_file(c.actor), cure));
        made.push((table_file(c.actor), table));
    }
    made.push((info_file(c.actor), info));
    made.push((pouch_file(c.actor), pouch));
    made.push((actor_file(c.actor), actor));
    for (f, y) in &made {
        p.add(f, &y.write()?)?;
    }
    let mut names: BS<String> = base.iter().map(|e| e.name.clone()).filter(|n| !gone.contains(n)).collect();
    names.extend(select(&p, c.actor)?);
    let mut out: Vec<Entry> = Vec::new();
    for n in names {
        if n.len() > MAX_PATH {
            return Err(bad(format!("{n} is {} bytes long, the game loads no path above {MAX_PATH}", n.len())));
        }
        let data: Vec<u8> = p.get(&n).ok_or_else(|| bad(format!("{n} is not in the source packs")))?.to_vec();
        out.push(Entry { name: n, data });
    }
    Ok(out)
}

fn boxed(r: &mut Node, look: &Node, scale: f32) -> Res<()> {
    for k in BOXES {
        let v: [f64; 3] = vec3(look.get(k)).ok_or_else(|| bad(format!("the model row has no {k}")))?;
        r.set(k, put3(v.map(|x| x * f64::from(scale))));
    }
    Ok(())
}

pub fn row(t: &mut Byml, i: usize, c: &Cure) -> Res<()> {
    let name: &str = TABLES[i];
    if rows::find(t, c.actor).is_some() {
        return Err(bad(format!("{} already has a row in {name}", c.actor)));
    }
    let mut r: Node = rows::pouch_row(rows::need(t, BASE, name)?, c.actor);
    let look: Node = rows::need(t, c.model, name)?.clone();
    match i {
        0 => {
            r.set(rows::ACTOR_NAME, s(c.actor));
            for k in LOOK {
                match look.get(k) {
                    Some(v) => {
                        r.set(k, v.clone());
                    }
                    None => {
                        r.remove(k);
                    }
                }
            }
            if c.cobalt() {
                r.set(PROJECT, s(flask::PROJECT));
                r.set(TINT_NAME, s(flask::TINT));
            }
            boxed(&mut r, &look, c.scale)?;
            let heap: i64 = (int(&r, HEAP).max(int(&look, HEAP)) + HEAP_MARGIN as i64 + 7) / 8 * 8;
            let v: Node = same_int(r.get(HEAP), heap);
            r.set(HEAP, v);
        }
        1 => {
            if let Some(v) = look.get(VARIATION) {
                r.set(VARIATION, v.clone());
            }
            if c.cobalt() {
                flask::repoint(&mut r)?;
            }
        }
        _ => {
            let like: Node = r.get(MAGIC).cloned().ok_or_else(|| bad(format!("the {BASE} row has no {MAGIC}")))?;
            r.remove(MAGIC);
            r.set(HIDE_COUNT, Node::Bool(true));
            rows::quiet(&mut r);
            let gives: Vec<(&str, i64)> = c.recovers();
            if gives.is_empty() {
                r.set(ROW_CATEGORY, s(MATERIAL));
                r.remove(USABLE);
            }
            for (k, v) in gives {
                r.set(k, same_int(Some(&like), v));
            }
        }
    }
    rows::insert(t, r)?;
    Ok(())
}

pub fn tag(t: &mut Table) -> Res<()> {
    for c in CURES.iter().filter(|c| !c.recovers().is_empty()) {
        let own: Vec<String> = t.tags_of(BASE);
        t.insert(c.actor, &own)?;
        let Some(like) = c.tags else {
            continue;
        };
        let tags: Vec<String> = t.tags_of(like);
        if tags.is_empty() {
            return Err(bad(format!("{like} has no tags, the game files differ")));
        }
        for n in &c.names()[1..] {
            t.insert(n, &tags)?;
        }
    }
    Ok(())
}

pub fn texts(c: &Cure) -> [(&'static str, &'static str); 5] {
    [("Name", c.item), ("Caption", c.about), ("ShopCaption", c.about), ("GetMessage", c.got), ("GetCaption", c.effect)]
}

pub fn words(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let b: Vec<u8> = sarc::get(&es, MESSAGES).ok_or_else(|| bad(format!("a message archive has no {MESSAGES}")))?.data.clone();
    let mut m: Msbt = msbt::parse(&b)?;
    for c in &CURES {
        for n in c.own() {
            for (sfx, t) in texts(c) {
                m.put_tokens(&format!("{n}_{sfx}"), &[Tok::Text(t.to_string())])?;
            }
        }
    }
    sarc::set(&mut es, MESSAGES, m.write()?);
    sarc::write(&es)
}

fn ask(f: &mut Flow, value: &str, hit: u16, miss: u16) -> Res<u16> {
    let (a, q): (u16, u16) = crate::progressive::ensure(f, DATA, ASK)?;
    let c: Cont = Cont { items: vec![("GameDataName".to_string(), Val::Str(NAME.to_string())), ("Index".to_string(), Val::Int(-1)), ("Value".to_string(), Val::Str(value.to_string()))] };
    f.push_as(PREFIX, Kind::Switch { actor: a, query: q, cases: vec![Case { val: 0, ev: hit }, Case { val: 1, ev: miss }], params: Some(c) })
}

pub fn pour(f: &mut Flow, content: i32, next: u16) -> Res<u16> {
    let (a, x): (u16, u16) = crate::start_state::slot(f, POUCH, POUR)?;
    let c: Cont = Cont {
        items: vec![
            ("IsSetMessageTargetActorName".to_string(), Val::Bool(0)),
            ("Item".to_string(), Val::Int(content)),
            ("IsPushToSelectedBottle".to_string(), Val::Bool(0)),
            ("BigPoeFenceId".to_string(), Val::Int(0)),
        ],
    };
    let push: u16 = f.push_as(PREFIX, Kind::Action { next, actor: a, act: x, params: Some(c) })?;
    let (a, q): (u16, u16) = crate::progressive::ensure(f, POUCH, EMPTY)?;
    let mut cases: Vec<Case> = vec![Case { val: 0, ev: push }];
    if next != NONE {
        cases.push(Case { val: 1, ev: next });
    }
    f.push_as(PREFIX, Kind::Switch { actor: a, query: q, cases, params: None })
}

fn starts_vanilla(f: &Flow, at: u16) -> bool {
    match f.events.get(usize::from(at)).map(|e| &e.kind) {
        Some(Kind::Switch { actor, query, .. }) => f.actors.get(usize::from(*actor)).is_some_and(|a| a.name == POUCH && a.queries.get(usize::from(*query)).is_some_and(|q| q == FIRST)),
        _ => false,
    }
}

pub fn patch(f: &mut Flow) -> Res<bool> {
    if f.events.iter().any(|e| e.name.starts_with(PREFIX)) {
        return Ok(false);
    }
    let k: usize = f.entries.iter().position(|e| e.name == ENTRY).ok_or_else(|| bad(format!("{} has no {ENTRY}", f.name)))?;
    let old: u16 = f.entries[k].main;
    if !starts_vanilla(f, old) {
        return Err(bad(format!("{ENTRY} no longer starts with {FIRST}, the game files differ")));
    }
    let mut at: u16 = old;
    for c in CURES.iter().rev() {
        let Gives::Pour(content) = c.gives else {
            continue;
        };
        let hit: u16 = pour(f, content, NONE)?;
        for n in c.names().iter().rev() {
            at = ask(f, n, hit, at)?;
        }
    }
    f.entries[k].main = at;
    Ok(true)
}

fn flow_mut(b: &mut Bf) -> Res<&mut Flow> {
    b.flows.iter_mut().find(|f| f.name == FLOW).ok_or_else(|| bad(format!("no {FLOW} flow")))
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &P) -> Res<()> {
    let z: Vec<u8> = rf.read(&pack_of(BASE))?;
    let id: u32 = crate::flow_locations::dict_id(&z).unwrap_or(PACK_DICT);
    let base: Vec<Entry> = sarc::parse(&rf.zs.decompress(&z)?)?;
    late.extend(flask::make(rf)?);
    for c in &CURES {
        let path: String = pack_of(c.actor);
        if rf.has(&path)? || late.iter().any(|o| o.path == path) {
            return Err(bad(format!("{path} exists already")));
        }
        let model: Vec<Entry> = sarc::parse(&rf.read_zs(&pack_of(c.model))?)?;
        let raw: Vec<u8> = sarc::write(&pack(c, &base, &model)?)?;
        late.push(Out { path, z: zs::compress_raw(&raw, Some(id))?, old: 0, new: raw.len() });
    }
    for (i, t) in TABLES.iter().enumerate() {
        crate::story_skip::stage_late_file(rf, late, work, t, |b| {
            let mut y: Byml = Byml::parse(b)?;
            for c in &CURES {
                row(&mut y, i, c)?;
            }
            y.write()
        })?;
    }
    crate::story_skip::stage_late_file(rf, late, work, TAG, |b| {
        let mut t: Table = Table::parse(b)?;
        tag(&mut t)?;
        t.write()
    })?;
    for l in crate::hints::languages(rf)? {
        crate::story_skip::stage_late_file(rf, late, work, &l, words)?;
    }
    crate::story_skip::stage_late(rf, late, work, FLOW, |b| patch(flow_mut(b)?).map(|_| ()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow_extra::sim::{broken, called, granted, run_args, sim, Scene};
    use crate::flow_sim::run::{End, Fin, Sim};
    use crate::pickup_pack::batch::{run as build, Job};
    use crate::pickup_pack::closure::dangling_with;
    use crate::pickup_pack::{Layers, Spec};
    use crate::pickup_persist::Extra;
    use std::collections::HashMap as HM;
    use std::path::PathBuf as PB;
    use std::sync::OnceLock;

    const TAG_ASK: &str = "EventQueryCheckTagOnPouchActor";
    const POURED: [(&str, &str); 5] = [
        ("Red Potion Refill", "push Item_Bottle_RedPotion"),
        ("Green Potion Refill", "push Item_Bottle_GreenPotion"),
        ("Blue Potion Refill", "push Item_Bottle_BluePotion"),
        ("Milk Refill", "push Item_Bottle_Milk"),
        ("Fairy Refill", "push Item_Bottle_Fairy"),
    ];

    fn root() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            return Some(p);
        }
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        None
    }

    fn by(item: &str) -> &'static Cure {
        CURES.iter().find(|c| c.item == item).unwrap()
    }

    fn refills() -> Vec<&'static Cure> {
        CURES.iter().filter(|c| matches!(c.gives, Gives::Pour(_))).collect()
    }

    fn staged(r: &P) -> (Romfs, &'static [Out]) {
        static DONE: OnceLock<Vec<Out>> = OnceLock::new();
        let late: &'static Vec<Out> = DONE.get_or_init(|| {
            let mut late: Vec<Out> = Vec::new();
            stage(&mut Romfs::open(r).unwrap(), &mut late, &std::env::temp_dir().join("ootrr_cures_no_work")).unwrap();
            late
        });
        (Romfs::open(r).unwrap(), late)
    }

    fn raw(rf: &mut Romfs, late: &[Out], path: &str) -> Vec<u8> {
        rf.zs.decompress(&late.iter().find(|o| o.path == path).unwrap_or_else(|| panic!("{path} is not staged")).z).unwrap()
    }

    fn table(rf: &mut Romfs,late: &[Out], t: &str) -> Byml {
        Byml::parse(&raw(rf, late, t)).unwrap()
    }

    fn text<'a>(n: &'a Node, k: &str) -> Option<&'a str> {
        n.get(k).and_then(|v| v.as_str())
    }

    #[test]
    fn feat_the_nine_items_have_their_own_names_and_plain_words() {
        let names: BS<String> = CURES.iter().flat_map(|c| c.names()).collect();
        assert_eq!(names.len(), 9 * 4);
        assert!(names.iter().all(|n| crate::pickup_pack::is_actor_name(n)));
        for c in &CURES {
            for (_, t) in texts(c) {
                assert!(!t.is_empty() && !t.contains([';', '\u{2014}']), "{t}");
            }
            assert!(c.effect.ends_with('.') && c.got.starts_with("You got a "), "{}", c.item);
        }
        for p in sources() {
            assert!(p.ends_with(".zs"), "{p}");
        }
        assert_eq!(pack_peer("Pack/Actor/OOTRR_Item_Refill_Red.pack.zs"), Some(pack_of(BASE)));
        assert_eq!(pack_peer(&pack_of(BASE)), None);
    }

    #[test]
    fn feat_cures_show_bottled_potions_and_refills_show_shop_shelf_goods() {
        let want: [(&str, &str, f32); 8] = [
            ("Full Heal", "Item_Bottle_RedPotion", 0.2),
            ("Full Magic", "Item_Bottle_GreenPotion", 0.2),
            ("Full Heal + Magic", "Item_Bottle_BluePotion", 0.2),
            ("Red Potion Refill", "Shop_Bottle_RedPotion", 0.0),
            ("Green Potion Refill", "Shop_Bottle_GreenPotion", 0.0),
            ("Blue Potion Refill", "Shop_Bottle_RedPotion", 0.0),
            ("Milk Refill", "Shop_Bottle_HalfMilk", 0.0),
            ("Fairy Refill", "Shop_Bottle_Fairy", 0.0),
        ];
        for (item, model, hold) in want {
            let c: &Cure = by(item);
            assert_eq!((c.model, c.scale, c.hold, c.cobalt()), (model, 1.0, hold, item == "Blue Potion Refill"), "{item}");
        }
    }

    #[test]
    fn feat_a_seed_with_a_cure_anywhere_stages_the_items() {
        let mut seed: SeedFile = SeedFile::new("s", &crate::settings::Settings::default(), "g", Default::default()).unwrap();
        assert!(!wanted(&seed, &[]));
        seed.placements.insert("KF Midos Top Left Chest".to_string(), "Recovery Heart".to_string());
        assert!(!wanted(&seed, &["Bombs (5)".to_string()]));
        assert!(wanted(&seed, &["Bombs (5)".to_string(), "Milk Refill".to_string()]), "an item another world sends");
        seed.placements.insert("KF Midos Top Right Chest".to_string(), "Milk Refill".to_string());
        assert!(wanted(&seed, &[]));
        for c in &CURES {
            assert_eq!(dry(c.actor), if c.built() { BASE } else { c.actor }, "{}", c.item);
        }
    }

    #[test]
    fn feat_every_source_is_in_the_game_and_the_stage_needs_no_other_pack() {
        let Some(r) = root() else { return };
        let rf: Romfs = Romfs::open(&r).unwrap();
        for p in sources() {
            assert!(rf.has(&p).unwrap(), "{p}");
        }
        for c in &CURES {
            assert!(sources().contains(&pack_of(c.model)), "{}", c.item);
        }
    }

    #[test]
    fn feat_every_item_pack_is_whole_and_shows_its_own_look_name_and_recovery() {
        let Some(r) = root() else { return };
        let (mut rf, late) = staged(&r);
        for c in &CURES {
            let es: Vec<Entry> = sarc::parse(&raw(&mut rf,&late, &pack_of(c.actor))).unwrap();
            assert!(es.iter().all(|e| e.name.len() <= MAX_PATH), "{}", c.item);
            let mut p: Pool = Pool::default();
            p.add_pack(&es).unwrap();
            let files: Vec<String> = es.iter().map(|e| e.name.clone()).collect();
            let ch: Chain = chain(&p, c.actor).unwrap();
            let mut known: BS<String> = files.iter().cloned().collect();
            for d in [BASE, c.model] {
                known.extend(sarc::parse(&rf.read_zs(&pack_of(d)).unwrap()).unwrap().into_iter().map(|e| e.name));
            }
            assert_eq!(dangling_with(&p, &files, &known, &ch).unwrap(), Vec::<String>::new(), "{}", c.item);
            assert_eq!(ch.comps["ASInfoRef"], "?Component/ASInfo/Item_GetDemo.engine__component__ASInfo.bgyml");
            assert!(files.contains(&"Component/ASInfo/Item_GetDemo.engine__component__ASInfo.bgyml".to_string()));
            assert_eq!(ch.comps[NAME_REF], own_name_ref(c.actor));
            let info: Byml = p.byml(&info_file(c.actor)).unwrap();
            let shown: Byml = rf.read_byml(ACTOR_INFO).unwrap();
            let look: &Node = rows::need(&shown, c.model, ACTOR_INFO).unwrap();
            assert_eq!(text(&info.root, "FmdbName"), text(look, "FmdbName"), "{}", c.item);
            let project: Option<&str> = if c.cobalt() { Some(flask::PROJECT) } else { text(look, PROJECT) };
            assert_eq!(text(&info.root, PROJECT), project, "{}", c.item);
            if c.scale != 1.0 {
                assert_eq!(info.root.get(SCALE), Some(&put3([f64::from(c.scale); 3])));
            }
            let pouch: Byml = p.byml(&pouch_file(c.actor)).unwrap();
            assert_eq!(pouch.root.get("SpecialDeal"), Some(&Node::U32(hash_name(rows::QUIET_DEAL))), "{}", c.item);
            assert_eq!(pouch.root.get("IsFairy"), None);
            assert!([MANY, AT_MAX].iter().all(|k| pouch.root.get(k) == Some(&Node::Bool(true))));
            let cure: Option<Byml> = p.get(&cure_file(c.actor)).map(|b| Byml::parse(b).unwrap());
            match c.gives {
                Gives::Recover { life, magic } => {
                    let y: Byml = cure.unwrap();
                    assert_eq!((int(&y.root, HEAL), int(&y.root, MAGIC)), (life, magic), "{}", c.item);
                    let t: Byml = p.byml(&norm(&ch.comps[TABLE_REF]).unwrap()).unwrap();
                    assert_eq!(t.root.get(COMPONENTS).and_then(|x| text(x, CURE)), Some(local(&cure_file(c.actor)).as_str()));
                }
                Gives::Pour(_) => assert!(cure.is_none() && !ch.comps.contains_key(TABLE_REF), "{}", c.item),
            }
            assert!(!files.contains(&cure_file(BASE_JAR)), "{}", c.item);
        }
    }

    #[test]
    fn feat_the_peer_pack_gives_every_new_file_a_size() {
        let Some(r) = root() else { return };
        let (mut rf, late) = staged(&r);
        let mut t: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
        for o in late {
            crate::staging::grow_out(&mut rf, &mut t, o).unwrap();
        }
        for c in &CURES {
            let path: String = pack_of(c.actor);
            let whole: Vec<u8> = raw(&mut rf, late, &path);
            assert!(t.get(&path).is_some_and(|n| n as usize > whole.len()), "{path}");
            for e in sarc::parse(&whole).unwrap() {
                assert!(t.get(&e.name).is_some_and(|n| n as usize > e.data.len()), "{}", e.name);
            }
        }
    }

    #[test]
    fn feat_no_row_adds_a_bottle_or_counts_as_a_fairy() {
        let Some(r) = root() else { return };
        let (mut rf, late) = staged(&r);
        for (i, t) in TABLES.iter().enumerate() {
            let y: Byml = table(&mut rf,&late, t);
            assert!(rows::sorted(&y).unwrap());
            let old: Byml = rf.read_byml(t).unwrap();
            assert_eq!(y.root.as_arr().unwrap().len(), old.root.as_arr().unwrap().len() + 9);
            for n in old.root.as_arr().unwrap() {
                let id: &str = text(n, rows::ROW_ID).unwrap();
                assert_eq!(rows::find(&y, id), Some(n), "{id}");
            }
            for c in &CURES {
                let x: &Node = rows::need(&y, c.actor, t).unwrap();
                match i {
                    0 => {
                        assert_eq!(text(x, rows::ACTOR_NAME), Some(c.actor));
                        assert!(int(x, HEAP) <= PICKUP_HEAP.parse::<i64>().unwrap(), "{} {}", c.item, int(x, HEAP));
                    }
                    1 => {
                        let mut look: Node = rows::need(&old, c.model, t).unwrap().clone();
                        if c.cobalt() {
                            flask::repoint(&mut look).unwrap();
                        }
                        assert_eq!(x.get(VARIATION), look.get(VARIATION), "{}", c.item);
                    }
                    _ => {
                        assert_eq!(text(x, rows::DEAL), Some(rows::QUIET_DEAL), "{}", c.item);
                        assert!(["BottleItem", "AssignableItem", "IsFairy", rows::STOCK].iter().all(|k| x.get(k).is_none()), "{}", c.item);
                        let (life, magic): (i64, i64) = match c.gives {
                            Gives::Recover { life, magic } => (life, magic),
                            Gives::Pour(_) => (0, 0),
                        };
                        assert_eq!((int(x, HEAL), int(x, MAGIC)), (life, magic), "{}", c.item);
                        assert_eq!(text(x, ROW_CATEGORY), Some(if life + magic > 0 { "CureItem" } else { MATERIAL }));
                    }
                }
            }
        }
        let y: Byml = rf.read_byml(POUCH_INFO).unwrap();
        let (heart, jar): (&Node, &Node) = (rows::need(&y, "Obj_Heart", POUCH_INFO).unwrap(), rows::need(&y, BASE, POUCH_INFO).unwrap());
        assert_eq!(std::mem::discriminant(heart.get(HEAL).unwrap()), std::mem::discriminant(jar.get(MAGIC).unwrap()));
    }

    #[test]
    fn feat_every_cure_carries_the_tags_of_the_pickup_it_copies() {
        let Some(r) = root() else { return };
        let (mut rf, late) = staged(&r);
        let old: Table = Table::parse(&rf.read_zs(TAG).unwrap()).unwrap();
        let new: Table = Table::parse(&raw(&mut rf,&late, TAG)).unwrap();
        assert_eq!(new.paths.len(), old.paths.len() + 4 + 3 * 3);
        for c in &CURES {
            if c.recovers().is_empty() {
                assert!(new.find(c.actor).is_none(), "{}", c.item);
                continue;
            }
            assert_eq!(new.tags_of(c.actor), old.tags_of(BASE), "{}", c.item);
            if let Some(like) = c.tags {
                assert!(c.names()[1..].iter().all(|n| new.tags_of(n) == old.tags_of(like)), "{}", c.item);
            }
        }
        for p in &old.paths {
            assert_eq!(new.tags_of(&p[1]), old.tags_of(&p[1]), "{}", p[1]);
        }
    }

    #[test]
    fn feat_every_language_has_every_text() {
        let Some(r) = root() else { return };
        let (mut rf, late) = staged(&r);
        let ls: Vec<String> = crate::hints::languages(&rf).unwrap();
        assert!(!ls.is_empty());
        for l in ls {
            let es: Vec<Entry> = sarc::parse(&raw(&mut rf,&late, &l)).unwrap();
            let m: Msbt = msbt::parse(&sarc::get(&es, MESSAGES).unwrap().data).unwrap();
            for c in &CURES {
                assert_eq!(c.own().len(), if c.item == "Small Magic Jar" { 1 } else { 4 });
                for n in c.own() {
                    for (sfx, t) in texts(c) {
                        assert_eq!(m.text(&format!("{n}_{sfx}")).unwrap(), vec![Tok::Text(t.to_string())], "{l} {n}");
                    }
                }
            }
        }
    }

    #[test]
    fn feat_the_ground_and_skulltula_packs_build_from_the_picks() {
        let Some(r) = root() else { return };
        let (mut rf, late) = staged(&r);
        let base: PB = std::env::temp_dir().join(format!("ootrr_cures_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for o in late {
            let p: PB = base.join(&o.path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, &o.z).unwrap();
        }
        let job = |(spec, l): (Spec, Layers), kit: bool| Job { spec, layers: Layers { spin: true, ..l }, kit };
        let mut jobs: Vec<Job> = Vec::new();
        for (c, p) in CURES.iter().zip(picks()) {
            assert_eq!(p.pack, c.ground);
            if c.ground != JAR {
                jobs.push(job(p.spec().unwrap(), false));
            }
            jobs.push(job(p.kit_with().unwrap(), true));
            jobs.push(job(p.hang_with().unwrap(), true));
        }
        assert_eq!(jobs.len(), 8 * 3 + 2);
        let x: Extra = build(&r, Some(&base), &jobs).unwrap();
        let pouches: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(base.join(POUCH_INFO)).unwrap()).unwrap()).unwrap();
        for c in &CURES {
            let ground: [String; 4] = c.names();
            for n in ground[1..].iter().filter(|n| n.as_str() != JAR) {
                let es: &Vec<Entry> = &x.packs[n];
                assert!(es.iter().all(|e| e.name.len() <= MAX_PATH), "{n}");
                let mut p: Pool = Pool::default();
                p.add_pack(es).unwrap();
                let got: Option<(i64, i64)> = chain(&p, n).unwrap().comps.get(TABLE_REF).and_then(|t| {
                    let y: Byml = p.byml(&norm(t).unwrap()).unwrap();
                    let f: String = norm(text(y.root.get(COMPONENTS)?, CURE)?).unwrap();
                    let v: Byml = p.byml(&f).unwrap();
                    Some((int(&v.root, HEAL), int(&v.root, MAGIC)))
                });
                let want: Option<(i64, i64)> = match c.gives {
                    Gives::Recover { life, magic } => Some((life, magic)),
                    Gives::Pour(_) => None,
                };
                assert_eq!(got, want, "{n}");
                let w: &Node = rows::need(&pouches, n, POUCH_INFO).unwrap();
                assert_eq!(text(w, rows::DEAL), Some(rows::QUIET_DEAL), "{n}");
                let own: &Node = rows::need(&pouches, c.actor, POUCH_INFO).unwrap();
                assert_eq!((int(w, HEAL), int(w, MAGIC)), (int(own, HEAL), int(own, MAGIC)), "{n}");
                assert!(w.get("BottleItem").is_none() && w.get("IsFairy").is_none(), "{n}");
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn feat_every_item_builds_its_shelf_from_the_staged_pack() {
        let Some(r) = root() else { return };
        let (mut rf, late) = staged(&r);
        let base: PB = std::env::temp_dir().join(format!("ootrr_cures_shelf_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        for o in late {
            let p: PB = base.join(&o.path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, &o.z).unwrap();
        }
        let langs: Vec<String> = crate::hints::languages(&rf).unwrap();
        let mals: Vec<u8> = raw(&mut rf, late, &langs[0]);
        for c in &CURES {
            let n: String = crate::shelf::shelf_name(c.actor, 100);
            let sh: crate::shelf::actor::Shelf = crate::shelf::actor::make(&mut rf, Some(&base), c.actor, None, &n, 100).unwrap_or_else(|e| panic!("{}: {e}", c.item));
            assert_eq!(sh.who, c.actor);
            let es: Vec<Entry> = sarc::parse(&sh.pack).unwrap();
            assert!(es.iter().all(|e| e.name.len() <= MAX_PATH), "{n}");
            assert_eq!(es.iter().any(|e| e.name == cure_file(c.actor)), !c.recovers().is_empty(), "{n}");
            crate::shelf::text::archive(&mals, &[sh.who]).unwrap_or_else(|e| panic!("{}: {e}", c.item));
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    fn patched(r: &P) -> Flow {
        let (mut rf, late) = staged(r);
        let mut b: Bf = Bf::parse(&raw(&mut rf, &late, &format!("Event/EventFlow/{FLOW}.bfevfl.zs"))).unwrap();
        b.flows.remove(0)
    }

    fn sims(r: &P, empty: bool) -> Sim {
        let mut x: Sim = sim(r, HM::from([(FLOW.to_string(), patched(r))])).unwrap();
        x.opts.bottles = true;
        x.opts.answers.insert(EMPTY.to_string(), u32::from(!empty));
        x.opts.answers.insert(TAG_ASK.to_string(), 4);
        x
    }

    fn scene(flow: &str, entry: &str, item: &str) -> Scene {
        Scene { flow: flow.to_string(), entry: entry.to_string(), set: vec![(NAME.to_string(), item.to_string())], own: Vec::new() }
    }

    fn poured(f: &Fin) -> i64 {
        POURED.iter().map(|p| granted(f, p.1)).sum()
    }

    #[test]
    fn feat_the_flow_keeps_every_vanilla_event_and_takes_the_patch_once() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let old: Flow = Bf::parse(&rf.read_zs(&format!("Event/EventFlow/{FLOW}.bfevfl.zs")).unwrap()).unwrap().flows.remove(0);
        let mut new: Flow = patched(&r);
        assert_eq!(new.events[..old.events.len()], old.events[..]);
        for (a, b) in old.entries.iter().zip(&new.entries) {
            assert_eq!((&a.name, &a.subs), (&b.name, &b.subs));
            assert_eq!(a.main == b.main, a.name != ENTRY, "{}", a.name);
        }
        assert_eq!(new.events.len(), old.events.len() + 5 * (4 + 2));
        assert!(new.events[old.events.len()..].iter().all(|e| !matches!(e.kind, Kind::Sub { .. })));
        assert!(!patch(&mut new).unwrap());
        let mut other: Flow = old.clone();
        let k: usize = other.entries.iter().position(|e| e.name == ENTRY).unwrap();
        other.entries[k].main = 0;
        assert!(patch(&mut other).is_err());
    }

    #[test]
    fn feat_a_refill_pours_its_own_drink_once_and_only_into_an_empty_bottle() {
        let Some(r) = root() else { return };
        let (mut yes, mut no): (Sim, Sim) = (sims(&r, true), sims(&r, false));
        for (item, drink) in POURED {
            for n in by(item).names() {
                let sc: Scene = scene(FLOW, ENTRY, &n);
                let a: Vec<Fin> = run_args(&mut yes, &sc, &[("ActorName", n.as_str())]).unwrap();
                assert!(!a.is_empty() && a.iter().all(|f| f.end == End::Done && granted(f, drink) == 1 && poured(f) == 1), "{n}");
                let b: Vec<Fin> = run_args(&mut no, &sc, &[("ActorName", n.as_str())]).unwrap();
                assert!(!b.is_empty() && b.iter().all(|f| poured(f) == 0), "{n}");
                assert_eq!(broken(&b), 0, "{n}");
            }
        }
    }

    #[test]
    fn feat_a_cure_and_a_plain_heart_take_the_vanilla_heal_and_pour_nothing() {
        let Some(r) = root() else { return };
        let mut new: Sim = sims(&r, true);
        let mut old: Sim = sim(&r, HM::new()).unwrap();
        for s in [&mut new, &mut old] {
            s.opts.verbose = true;
            s.opts.answers.extend([(FIRST.to_string(), 1), ("EventQueryIsHeartPiece".to_string(), 1), ("EventQueryIsFairy".to_string(), 1), ("EventQueryIsRecoverHeartOrMpActor".to_string(), 0)]);
        }
        let cures: Vec<&str> = CURES.iter().filter(|c| !c.recovers().is_empty()).map(|c| c.actor).collect();
        assert_eq!(cures.len(), 4);
        for n in cures.into_iter().chain(["Obj_Heart", BASE]) {
            let sc: Scene = scene(FLOW, ENTRY, n);
            let a: Vec<Fin> = run_args(&mut new, &sc, &[("ActorName", n)]).unwrap();
            let b: Vec<Fin> = run_args(&mut old, &sc, &[("ActorName", n)]).unwrap();
            let healed = |v: &[Fin]| v.iter().filter(|f| crate::flow_sim::run::lines(&f.m.log).iter().any(|(_, t)| t.contains("EventTriggerRecoverByCureItem"))).count();
            assert!(!a.is_empty() && healed(&a) == a.len(), "{n}");
            assert_eq!((a.len(), broken(&a)), (b.len(), broken(&b)), "{n}");
            assert!(a.iter().all(|f| poured(f) == 0), "{n}");
        }
    }

    #[test]
    fn feat_the_ground_the_chest_and_the_gift_each_pour_a_refill_once() {
        let Some(r) = root() else { return };
        let places: [(&str, &str, &str); 5] = [
            (FLOW, FLOW, "ActorName"),
            ("Dm_SY_Get_WithoutPlayer", "Dm_SY_Get_WithoutPlayer", "ActorName"),
            ("Dm_SY_TreasureboxSmall", "Success_", "ContentName"),
            ("Dm_SY_Treasurebox", "Success_Leave", "ContentName"),
            ("Dm_SY_GetInEvent", "GetInEvent", "ActorName"),
        ];
        for (flow, entry, arg) in places {
            let mut a: Sim = sims(&r, true);
            a.opts.answers.insert(crate::qol::chest_anim::KIND_QUERY.to_string(), 4);
            let mut v: Sim = sim(&r, HM::new()).unwrap();
            v.opts.answers = a.opts.answers.clone();
            v.opts.bottles = true;
            for c in refills() {
                let sc: Scene = scene(flow, entry, c.actor);
                let new: Vec<Fin> = run_args(&mut a, &sc, &[(arg, c.actor)]).unwrap();
                let old: Vec<Fin> = run_args(&mut v, &sc, &[(arg, c.actor)]).unwrap();
                let done: Vec<&Fin> = new.iter().filter(|f| f.end == End::Done).collect();
                assert!(!done.is_empty(), "{flow} {}", c.item);
                for f in done {
                    assert!(called(f, &format!("{FLOW}:{ENTRY}")), "{flow} {}", c.item);
                    assert_eq!(poured(f), 1, "{flow} {}", c.item);
                }
                assert!(old.iter().all(|f| poured(f) == 0), "{flow} {}", c.item);
                assert!(broken(&new) <= broken(&old), "{flow} {}", c.item);
            }
        }
    }
}
