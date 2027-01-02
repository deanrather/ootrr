use std::collections::{BTreeSet as BS, HashMap as HM};

use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Bf, Case, Cont, Entry as Start, Flow, Kind, Val};
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack::actor_param_with;
use crate::difficulty::ambush::{actor, fresh, link, list};
use crate::difficulty::enemy_seals::{self as seals, CHECK_ID, CHECK_PACK, REQ_ID, TEMPLATE_FLOW, TEMPLATE_LOGIC};
use crate::difficulty::flows::{self, DATA, IS_BOOL, PLAYER, SYSTEM};
use crate::difficulty::{gates, step};
use crate::error::{Error as E, Res};
use crate::flow_extra::analyzed;
use crate::flow_locations::{dict_id, path_of};
use crate::msbt::{self, Msbt};
use crate::pickup_pack::actor::{ANIM_REF, AS_INFO_REF, AS_REF, MODEL_REF};
use crate::pickup_pack::closure::{actor_file, chain, select, Chain, Pool};
use crate::pickup_pack::rows::{self, ACTOR_INFO, ACTOR_NAME, GAME_ACTOR_INFO, HEAP_MARGIN, ROW_ID};
use crate::pickup_pack::tag::{Table, TAG};
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::placement::hash_of;
use crate::progressive::{ANALYZED_TABLE, SETTING_TABLE};
use crate::qol::{navi_return, source, stack, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::slice::tcg_keys::MARKET;
use crate::staging::Out;
use crate::zs;

pub const PRICE: i32 = 150;
pub const BOARD: &str = "Shop_Board_Base";
pub const STAND: &str = "Shop_Mask_Truth";
pub const CHECK: &str = "Ootrr_MaskShelf_Check";
pub const CHECK_BASE: &str = "CheckAttentionActor";
pub const REQUEST: &str = "EventRequestActor";
pub const LOGIC: &str = "Logic/Ootrr_MaskShelf_Check.logic.module.ainb";
pub const MODULE: &str = "Logic/Module/Ootrr_MaskShelf_Check/Ootrr_MaskShelf_Check.logic.module.ain";
pub const MSG: &str = "EventFlowMsg/Npc_Hylia_023_Shop_Child.msbt";
pub const YES: &str = "9000";
pub const NO: &str = "9001";
pub const POOR: &str = "Ootrr_MaskShelf_NoRupees";
pub const POOR_TEXT: &str = "You don't have enough Rupees.";
pub const GROUPS: [&str; 2] = ["SimultaneousGroups", "FarDeleteGroups"];
pub const GIVE_FLOW: &str = "GetPouchContent";
pub const GIVE_ENTRY: &str = "GetPouchContentByActorName";
const ENTRY: &str = "EntryPoint0";
const SEED: &str = "ootrr mask shelf";
const POUCH: &str = "PouchSystemActor";
const TALKER: &str = "SystemTextNPC";
const JOIN: &str = "EventTriggerParticipateEvent";
const TALK: &str = "EventTalk";
const CHOICE: &str = "EventQueryTalkChoice2";
const HAS: &str = "EventQueryHasRuppe";
const PAY: &str = "EventTriggerIncreaseRupee";

#[derive(Clone, Copy, Debug)]
pub struct Shelf {
    pub item: &'static str,
    pub owned: &'static str,
    pub look: &'static str,
    pub shown: &'static str,
    pub flow: &'static str,
    pub label: &'static str,
    pub ask: &'static str,
    pub at: [f32; 3],
    pub check: [f32; 3],
    pub yaw: f32,
}

pub const SHELVES: [Shelf; 2] = [
    Shelf {
        item: "Armor_Child_Mask_Amiibo0",
        owned: "IsGet.Armor_Child_Mask_Amiibo0",
        look: "Obj_Mask_Amiibo0",
        shown: "Ootrr_MaskShelf_Amiibo0",
        flow: "Ootrr_MaskShelf_Buy_Amiibo0",
        label: "Ootrr_MaskShelf_Ask_Amiibo0",
        ask: "Fairy-Kid Mask — 150 Rupees\nBuy this mask?",
        at: [5.95, 101.153, -14.22],
        check: [6.35, 100.28, -14.20],
        yaw: 1.5708,
    },
    Shelf {
        item: "Armor_Child_Mask_Amiibo1",
        owned: "IsGet.Armor_Child_Mask_Amiibo1",
        look: "Obj_Mask_Amiibo1",
        shown: "Ootrr_MaskShelf_Amiibo1",
        flow: "Ootrr_MaskShelf_Buy_Amiibo1",
        label: "Ootrr_MaskShelf_Ask_Amiibo1",
        ask: "Princess Mask — 150 Rupees\nBuy this mask?",
        at: [12.20, 101.147, -15.49],
        check: [12.10, 100.26, -15.05],
        yaw: 0.0,
    },
];

fn bad(m: String) -> E {
    E::Msg(format!("mask shelf: {m}"))
}

pub fn flow_file(name: &str) -> String {
    path_of(&format!("{name}.bfevfl"))
}

pub fn peer(path: &str) -> Option<String> {
    if path == pack_of(CHECK) {
        return Some(CHECK_PACK.to_string());
    }
    SHELVES.iter().find(|s| path == pack_of(s.shown)).map(|s| pack_of(s.look))
}

pub fn sources() -> Vec<String> {
    let mut out: Vec<String> = [MARKET, CHECK_PACK, TEMPLATE_LOGIC, SETTING_TABLE, ANALYZED_TABLE, ACTOR_INFO, GAME_ACTOR_INFO, TAG].iter().map(|s| s.to_string()).collect();
    out.extend([BOARD, STAND].iter().map(|s| pack_of(s)));
    out.extend(SHELVES.iter().map(|s| pack_of(s.look)));
    out.extend([TEMPLATE_FLOW, GIVE_FLOW].iter().map(|s| flow_file(s)));
    out
}

fn comp(c: &Chain, who: &str, k: &str) -> Res<String> {
    c.comps.get(k).cloned().ok_or_else(|| bad(format!("{who} has no {k}")))
}

pub fn display_pack(packs: &[Vec<u8>], s: &Shelf) -> Res<Vec<u8>> {
    let mut p: Pool = Pool::default();
    for raw in packs {
        p.add_pack(&sarc::parse(raw)?)?;
    }
    let (look, stand): (Chain, Chain) = (chain(&p, s.look)?, chain(&p, STAND)?);
    let comps: [(&str, String); 4] = [
        (MODEL_REF, comp(&look, s.look, MODEL_REF)?),
        (ANIM_REF, comp(&look, s.look, ANIM_REF)?),
        (AS_REF, comp(&stand, STAND, AS_REF)?),
        (AS_INFO_REF, comp(&stand, STAND, AS_INFO_REF)?),
    ];
    p.add(&actor_file(s.shown), &actor_param_with(BOARD, &comps)?)?;
    let mut es: Vec<Entry> = Vec::new();
    for name in select(&p, s.shown)? {
        let data: Vec<u8> = p.get(&name).ok_or_else(|| bad(format!("{name} is not in the source packs")))?.to_vec();
        es.push(Entry { name, data });
    }
    sarc::write(&es)
}

pub fn info_rows(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    for s in SHELVES {
        if rows::find(&y, s.shown).is_some() {
            return Err(bad(format!("{ACTOR_INFO} already holds {}", s.shown)));
        }
        let room: i32 = rows::own_heap(&y, s.look)?.max(rows::own_heap(&y, STAND)?).max(rows::own_heap(&y, BOARD)?) + HEAP_MARGIN;
        let mut r: Node = rows::actor_row(rows::need(&y, s.look, ACTOR_INFO)?, s.shown, room);
        r.remove(ACTOR_NAME);
        rows::insert(&mut y, r)?;
    }
    y.write()
}

pub fn game_rows(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    for s in SHELVES {
        if rows::find(&y, s.shown).is_some() {
            return Err(bad(format!("{GAME_ACTOR_INFO} already holds {}", s.shown)));
        }
        let mut r: Node = rows::need(&y, BOARD, GAME_ACTOR_INFO)?.clone();
        r.set(ROW_ID, Node::Str(s.shown.to_string()));
        rows::insert(&mut y, r)?;
    }
    y.write()
}

fn tag_rows(raw: &[u8], own: &[String]) -> Res<Vec<u8>> {
    let mut t: Table = Table::parse(raw)?;
    for s in SHELVES {
        t.insert(s.shown, own)?;
    }
    t.write()
}

fn stage_displays(rf: &mut Romfs, outs: &mut Vec<Out>, have: Have) -> Res<()> {
    let mut shared: Vec<Vec<u8>> = Vec::new();
    for name in [BOARD, STAND] {
        let z: Vec<u8> = source(rf, have, &pack_of(name))?;
        shared.push(rf.zs.decompress(&z)?);
    }
    for s in SHELVES {
        let path: String = pack_of(s.shown);
        if rf.has(&path)? {
            return Err(bad(format!("the game already ships {}", s.shown)));
        }
        let z: Vec<u8> = source(rf, have, &pack_of(s.look))?;
        let id: u32 = dict_id(&z).unwrap_or(PACK_DICT);
        let mut packs: Vec<Vec<u8>> = shared.clone();
        packs.push(rf.zs.decompress(&z)?);
        let raw: Vec<u8> = display_pack(&packs, &s)?;
        outs.push(Out { path, old: 0, new: raw.len(), z: zs::compress_raw(&raw, Some(id))? });
    }
    stack(rf, outs, have, ACTOR_INFO, info_rows)?;
    stack(rf, outs, have, GAME_ACTOR_INFO, game_rows)?;
    let tags: Vec<u8> = match outs.iter().find(|o| o.path == TAG) {
        Some(o) => o.z.clone(),
        None => source(rf, have, TAG)?,
    };
    let own: Vec<String> = Table::parse(&rf.zs.decompress(&tags)?)?.tags_of(BOARD);
    if !own.is_empty() {
        stack(rf, outs, have, TAG, |raw| tag_rows(raw, &own))?;
    }
    Ok(())
}

fn stage_check(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let path: String = pack_of(CHECK);
    if rf.has(&path)? {
        return Err(bad(format!("the game already ships {CHECK}")));
    }
    let (raw, dict): (Vec<u8>, Option<u32>) = gates::read_zs(rf, have, CHECK_PACK)?;
    let mut es: Vec<Entry> = sarc::parse(&raw)?;
    let from: String = actor_file(CHECK_BASE);
    let e: &mut Entry = es.iter_mut().find(|e| e.name == from).ok_or_else(|| bad(format!("{CHECK_BASE} has no {from}")))?;
    e.name = actor_file(CHECK);
    let new: Vec<u8> = sarc::write(&es)?;
    let mut outs: Vec<Out> = vec![Out { path, old: 0, new: new.len(), z: zs::compress_raw(&new, dict)? }];
    outs.extend(gates::clone_actor_rsdb(rf, have, CHECK_BASE, CHECK, raw.len(), new.len())?);
    Ok(outs)
}

fn say(label: &str, choices: bool) -> Res<Cont> {
    let mut c: Cont = navi_return::talk(label);
    let pick = |id: &str| -> Res<i32> { id.parse().map_err(|_| bad(format!("{id} is not a choice label"))) };
    let (count, yes, no): (i32, i32, i32) = if choices { (2, pick(YES)?, pick(NO)?) } else { (0, 0, 0) };
    let stem: &str = MSG.strip_suffix(".msbt").unwrap_or(MSG);
    let set: [(&str, Val); 6] = [
        ("MessageId", Val::Str(format!("{stem}:{label}"))),
        ("ChoiceNumber", Val::Int(count)),
        ("ChoiceLabel1", Val::Int(yes)),
        ("ChoiceLabel2", Val::Int(no)),
        ("ChoiceCancelNo", Val::Int(i32::from(choices))),
        ("OverrideStyle", Val::Int(0)),
    ];
    for (k, v) in set {
        let slot: &mut (String, Val) = c.items.iter_mut().find(|x| x.0 == k).ok_or_else(|| bad(format!("the talk has no {k}")))?;
        slot.1 = v;
    }
    Ok(c)
}

fn ask(f: &mut Flow, name: &str, who: &str, what: &str, params: Option<Cont>, yes: u16, no: u16) -> Res<u16> {
    let (a, q): (u16, u16) = flows::query(f, who, what)?;
    f.push(name.to_string(), Kind::Switch { actor: a, query: q, cases: vec![Case { val: 0, ev: yes }, Case { val: 1, ev: no }], params })
}

pub fn buy_flow(base: &Bf, s: &Shelf) -> Res<Bf> {
    let mut bf: Bf = base.clone();
    bf.name = s.flow.to_string();
    let f: &mut Flow = bf.flows.first_mut().ok_or_else(|| bad(format!("{TEMPLATE_FLOW} holds no flow")))?;
    f.name = s.flow.to_string();
    f.events.clear();
    f.actors.retain(|a| [PLAYER, SYSTEM].contains(&a.name.as_str()));
    for a in &mut f.actors {
        a.actions.clear();
        a.queries.clear();
    }
    let give: u16 = f.push(
        "MaskShelf_Give".to_string(),
        Kind::Sub { next: NONE, params: flows::cont(vec![("ActorName", Val::Str(s.item.to_string()))]), flow: GIVE_FLOW.to_string(), entry: GIVE_ENTRY.to_string() },
    )?;
    let pay: u16 = flows::trigger(f, "MaskShelf_Pay".to_string(), give, POUCH, PAY, flows::cont(vec![("Value", Val::Int(-PRICE))]))?;
    let poor: u16 = flows::trigger(f, "MaskShelf_Poor".to_string(), NONE, TALKER, TALK, Some(say(POOR, false)?))?;
    let has: u16 = ask(f, "MaskShelf_Has", POUCH, HAS, flows::cont(vec![("Value", Val::Int(PRICE))]), pay, poor)?;
    let choice: u16 = ask(f, "MaskShelf_Choice", SYSTEM, CHOICE, None, has, NONE)?;
    let talk: u16 = flows::trigger(f, "MaskShelf_Ask".to_string(), choice, TALKER, TALK, Some(say(s.label, true)?))?;
    let join: u16 = flows::trigger(f, "MaskShelf_Join".to_string(), talk, PLAYER, JOIN, None)?;
    let guard: Option<Cont> = flows::cont(vec![("Index", Val::Int(-1)), ("GameDataName", Val::Str(s.owned.to_string()))]);
    let main: u16 = ask(f, "MaskShelf_Owned", DATA, IS_BOOL, guard, NONE, join)?;
    let e: &mut Start = f.entries.first_mut().ok_or_else(|| bad(format!("{TEMPLATE_FLOW} has no entry")))?;
    e.name = ENTRY.to_string();
    e.main = main;
    e.subs = vec![give];
    f.entries.truncate(1);
    let wrong: Vec<String> = crate::dungeon_credit::sound(f);
    if !wrong.is_empty() {
        return Err(bad(format!("{} is broken: {}", s.flow, wrong.join(", "))));
    }
    Ok(bf)
}

fn stage_flows(rf: &mut Romfs, outs: &mut Vec<Out>, have: Have) -> Res<()> {
    let z: Vec<u8> = source(rf, have, &flow_file(TEMPLATE_FLOW))?;
    let id: Option<u32> = dict_id(&z);
    let base: Bf = Bf::parse(&rf.zs.decompress(&z)?)?;
    let mut made: HM<String, Flow> = HM::new();
    for s in SHELVES {
        let bf: Bf = buy_flow(&base, &s)?;
        let raw: Vec<u8> = bf.write_checked()?;
        outs.push(Out { path: flow_file(s.flow), old: 0, new: raw.len(), z: zs::compress_raw(&raw, id)? });
        made.extend(bf.flows.into_iter().map(|f| (f.name.clone(), f)));
    }
    let names: BS<String> = SHELVES.iter().map(|s| s.flow.to_string()).collect();
    stack(rf, outs, have, SETTING_TABLE, |raw| seals::add_event_rows(raw, &names))?;
    stack(rf, outs, have, ANALYZED_TABLE, |raw| seals::add_analyzed_rows(raw, &names))?;
    step(rf, outs, have, |rf, h| Ok(analyzed::stage(rf, h, made)?.map(|(o, _)| o).into_iter().collect()))
}

pub fn texts(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let mut m: Msbt = msbt::parse(&sarc::get(&es, MSG).ok_or_else(|| bad(format!("the language archive has no {MSG}")))?.data)?;
    for l in [YES, NO] {
        if m.find(l).is_none() {
            return Err(bad(format!("{MSG} has no answer {l}")));
        }
    }
    for (label, line) in SHELVES.iter().map(|s| (s.label, s.ask)).chain([(POOR, POOR_TEXT)]) {
        if m.find(label).is_some() {
            return Err(bad(format!("{MSG} already holds {label}")));
        }
        m.put_markup(label, line)?;
    }
    sarc::set(&mut es, MSG, m.write()?);
    sarc::write(&es)
}

fn add_group(y: &mut Byml, key: &'static str, trio: [u64; 3]) -> Res<()> {
    let gs: &mut Vec<Node> = list(y, key)?;
    let at: usize = gs.iter().position(|g| g.as_arr().is_some_and(|a| a.len() < trio.len())).unwrap_or(gs.len());
    gs.insert(at, Node::Arr(trio.iter().map(|h| Node::U64(*h)).collect()));
    Ok(())
}

pub fn place(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    if list(&mut y, "Actors")?.iter().any(|a| a.get("Gyaml").and_then(Node::as_str) == Some(CHECK)) {
        return Err(bad(format!("{MARKET} already holds {CHECK}")));
    }
    for s in SHELVES {
        let id = |part: &str| -> u64 { fresh(&[raw], &format!("{SEED} {} {part}", s.shown)) };
        let (shown, check, req, group): (u64, u64, u64, u64) = (id("display"), id("check"), id("request"), id("group"));
        let rot: [f32; 3] = [0.0, s.yaw, 0.0];
        let mut a: Node = actor(s.shown, shown, s.at, rot);
        a.set("Presence", seals::neg_presence(s.owned));
        let mut c: Node = actor(CHECK, check, s.check, rot);
        c.set("Presence", seals::neg_presence(s.owned));
        let mut r: Node = actor(REQUEST, req, s.check, rot);
        r.set("Dynamic", Node::Map(vec![("RequestEventName".to_string(), Node::Str(s.flow.to_string()))]));
        list(&mut y, "Actors")?.extend([a, c, r]);
        let mut trio: [u64; 3] = [shown, check, req];
        trio.sort_unstable();
        for k in GROUPS {
            add_group(&mut y, k, trio)?;
        }
        let mut g: Node = Node::Map(Vec::new());
        g.set("Hash", Node::U64(group));
        g.set("Logic", Node::Str(MODULE.to_string()));
        g.set("References", Node::Arr(vec![link(CHECK_ID, check), link(REQ_ID, req)]));
        let gs: &mut Vec<Node> = list(&mut y, "AiGroups")?;
        let at: usize = gs.iter().position(|x| hash_of(x).is_some_and(|h| h > group)).unwrap_or(gs.len());
        gs.insert(at, g);
    }
    y.write()
}

pub fn stage(rf: &mut Romfs, outs: &mut Vec<Out>, have: Have) -> Res<()> {
    stage_displays(rf, outs, have)?;
    step(rf, outs, have, stage_check)?;
    outs.push(seals::build_logic(rf, have, LOGIC)?);
    stage_flows(rf, outs, have)?;
    for l in crate::hints::languages(rf)? {
        stack(rf, outs, have, &l, texts)?;
    }
    stack(rf, outs, have, MARKET, place)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::difficulty::ambush::vec3;
    use crate::flow_extra::sim::{self, Scene};
    use crate::flow_sim::ask::RUPEE;
    use crate::flow_sim::run::{End, Fin, Sim};
    use crate::pickup_pack::closure::dangling_with;
    use crate::qol::{self, bunny, Opts};
    use crate::rsizetable::{self, Rst};
    use crate::slice::data::Data;
    use crate::{required, staging};

    const LONGEST: usize = 159;

    fn root() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            return None;
        }
        Some(p)
    }

    fn game() -> Option<Romfs> {
        Some(Romfs::open(&root()?).unwrap())
    }

    fn shelf() -> Opts {
        Opts { mask_effects: true, ..Opts::default() }
    }

    fn staged(rf: &mut Romfs, o: &Opts) -> Vec<Out> {
        qol::stage(rf, o, &|_: &str| None).unwrap()
    }

    fn plain(rf: &mut Romfs, outs: &[Out], path: &str) -> Vec<u8> {
        let hits: Vec<&Out> = outs.iter().filter(|o| o.path == path).collect();
        assert_eq!(hits.len(), 1, "{path} is staged once");
        rf.zs.decompress(&hits[0].z).unwrap()
    }

    fn kind(n: &Node) -> &str {
        n.get("Gyaml").and_then(Node::as_str).unwrap_or("")
    }

    fn hashes(n: &Node) -> Vec<u64> {
        n.as_arr().unwrap().iter().map(|h| if let Node::U64(v) = h { *v } else { panic!("a group holds a value that is not a hash") }).collect()
    }

    fn arr<'a>(y: &'a Byml, k: &str) -> &'a [Node] {
        y.root.get(k).and_then(Node::as_arr).unwrap()
    }

    fn refs(g: &Node) -> Vec<(String, u64)> {
        g.get("References").and_then(Node::as_arr).unwrap().iter().map(|r| (r.get("Id").and_then(Node::as_str).unwrap().to_string(), if let Some(Node::U64(v)) = r.get("Reference") { *v } else { panic!("no reference") })).collect()
    }

    #[test]
    fn the_market_holds_both_shelves_that_vanish_once_bought() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, &shelf());
        let y: Byml = Byml::parse(&plain(&mut rf, &outs, MARKET)).unwrap();
        let was: Byml = Byml::parse(&rf.read_zs(MARKET).unwrap()).unwrap();
        let (now, old): (&[Node], &[Node]) = (arr(&y, "Actors"), arr(&was, "Actors"));
        assert_eq!(now.len(), old.len() + 6);
        assert_eq!(&now[..old.len()], old, "every actor of the game stays as it was");
        let all: BS<u64> = now.iter().filter_map(hash_of).collect();
        assert_eq!(all.len(), now.len(), "every hash is its own");
        for s in SHELVES {
            let shown: &Node = now.iter().find(|a| kind(a) == s.shown).unwrap();
            let request: &Node = now.iter().find(|a| a.get("Dynamic").and_then(|d| d.get("RequestEventName")).and_then(Node::as_str) == Some(s.flow)).unwrap();
            let group: &Node = arr(&y, "AiGroups").iter().find(|g| refs(g).contains(&(REQ_ID.to_string(), hash_of(request).unwrap()))).unwrap();
            assert_eq!(group.get("Logic").and_then(Node::as_str), Some(MODULE));
            let links: Vec<(String, u64)> = refs(group);
            assert_eq!(links.len(), 2);
            let check: &Node = now.iter().find(|a| hash_of(a) == links.iter().find(|l| l.0 == CHECK_ID).map(|l| l.1)).unwrap();
            assert_eq!((kind(check), kind(request)), (CHECK, REQUEST));
            for a in [shown, check] {
                let p: &Node = a.get("Presence").unwrap();
                assert_eq!(p.get("FlagName").and_then(Node::as_str), Some(s.owned));
                assert_eq!((p.get("IsNegation"), p.get("IsCheckLazy")), (Some(&Node::Bool(true)), Some(&Node::Bool(true))));
            }
            assert_eq!((vec3(shown, "Translate"), vec3(check, "Translate")), (Some(s.at), Some(s.check)));
            assert_eq!(vec3(shown, "Rotate"), Some([0.0, s.yaw, 0.0]));
            let mut trio: Vec<u64> = [shown, check, request].into_iter().filter_map(hash_of).collect();
            trio.sort_unstable();
            for k in GROUPS {
                assert_eq!(arr(&y, k).iter().filter(|g| hashes(g) == trio).count(), 1, "{} is one entry of {k}", s.shown);
            }
        }
    }

    #[test]
    fn no_load_group_is_mixed_or_split() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, &shelf());
        let y: Byml = Byml::parse(&plain(&mut rf, &outs, MARKET)).unwrap();
        let was: Byml = Byml::parse(&rf.read_zs(MARKET).unwrap()).unwrap();
        let of = |k: &str| -> Vec<Vec<u64>> { arr(&y, k).iter().map(hashes).collect() };
        assert_eq!(of(GROUPS[0]), of(GROUPS[1]), "both lists say the same");
        for k in GROUPS {
            let gs: Vec<Vec<u64>> = of(k);
            assert_eq!(gs.len(), arr(&was, k).len() + 2, "{k}");
            assert!(gs.iter().all(|g| g.windows(2).all(|w| w[0] < w[1])), "{k} entries are sorted");
            assert!(gs.windows(2).all(|w| w[0].len() >= w[1].len()), "{k} goes from long to short");
            let flat: Vec<u64> = gs.iter().flatten().copied().collect();
            assert_eq!(flat.iter().collect::<BS<&u64>>().len(), flat.len(), "{k} holds no actor twice");
            let at: HM<u64, usize> = gs.iter().enumerate().flat_map(|(i, g)| g.iter().map(move |h| (*h, i))).collect();
            let here: BS<u64> = arr(&y, "Actors").iter().filter_map(hash_of).collect();
            for g in arr(&y, "AiGroups") {
                let homes: BS<Option<&usize>> = refs(g).iter().filter(|r| here.contains(&r.1)).map(|r| at.get(&r.1)).collect();
                assert!(homes.len() <= 1, "{k}: the actors of one logic group load together");
            }
        }
        let ids: Vec<u64> = arr(&y, "AiGroups").iter().filter_map(hash_of).collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]), "the logic groups stay sorted");
        assert!(place(&plain(&mut rf, &outs, MARKET)).is_err(), "a second patch is refused");
    }

    #[test]
    fn without_mask_effects_the_market_and_every_text_stay_untouched() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, &Opts { gear_cycle: true, low_health: true, bunny: bunny::Mode::Jump, ..Opts::default() });
        assert!(!outs.is_empty());
        assert!(outs.iter().all(|o| o.path != MARKET && !o.path.starts_with("Mals/") && !o.path.contains("MaskShelf")));
    }

    #[test]
    fn the_shelf_stacks_with_every_other_option() {
        let Some(mut rf) = game() else { return };
        let o: Opts = Opts { navi: navi_return::Mode::Everywhere, big_chests: true, blocks: true, owls: true, dampe_day: true, gear_cycle: true, low_health: true, bunny: bunny::Mode::Jump, ..shelf() };
        let outs: Vec<Out> = staged(&mut rf, &o);
        staging::once("qol", outs.iter().map(|x| x.path.as_str())).unwrap();
        let alone: Vec<Out> = staged(&mut rf, &Opts { mask_effects: false, ..o });
        for t in [SETTING_TABLE, ANALYZED_TABLE] {
            let now: Byml = Byml::parse(&plain(&mut rf, &outs, t)).unwrap();
            let old: Byml = if alone.iter().any(|x| x.path == t) { Byml::parse(&plain(&mut rf, &alone, t)).unwrap() } else { rf.read_byml(t).unwrap() };
            let (a, b): (&[Node], &[Node]) = (now.root.as_arr().unwrap(), old.root.as_arr().unwrap());
            assert_eq!(a.len(), b.len() + 2, "{t}");
            assert!(b.iter().all(|r| rows::find(&now, rows::id(r).unwrap()) == Some(r)), "{t} keeps the rows of the other options");
        }
    }

    #[test]
    fn the_display_packs_show_the_mask_and_hold_no_ai() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, &shelf());
        for s in SHELVES {
            let es: Vec<Entry> = sarc::parse(&plain(&mut rf, &outs, &pack_of(s.shown))).unwrap();
            assert!(es.iter().all(|e| e.name.len() <= LONGEST && !e.name.ends_with(".ainb")), "{}", s.shown);
            assert!(es.iter().all(|e| Byml::parse(&e.data).is_ok()), "{}", s.shown);
            let mut p: Pool = Pool::default();
            p.add_pack(&es).unwrap();
            let c: Chain = chain(&p, s.shown).unwrap();
            assert_eq!(c.files, vec![actor_file(s.shown), actor_file(BOARD)]);
            assert!(!c.comps.contains_key("AIInfoRef"));
            let mut all: Pool = Pool::default();
            all.add_pack(&es).unwrap();
            for from in [BOARD, STAND, s.look] {
                all.add_pack(&sarc::parse(&rf.read_zs(&pack_of(from)).unwrap()).unwrap()).unwrap();
            }
            let (look, stand): (Chain, Chain) = (chain(&all, s.look).unwrap(), chain(&all, STAND).unwrap());
            for (k, from) in [(MODEL_REF, &look), (ANIM_REF, &look), (AS_REF, &stand), (AS_INFO_REF, &stand)] {
                assert_eq!(c.comps.get(k), from.comps.get(k), "{} {k}", s.shown);
            }
            let names: Vec<String> = es.iter().map(|e| e.name.clone()).collect();
            let known: BS<String> = all.files.keys().cloned().collect();
            assert!(dangling_with(&all, &names, &known, &c).unwrap().is_empty(), "{}", s.shown);
        }
    }

    #[test]
    fn the_check_pack_differs_from_the_game_only_in_its_name() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, &shelf());
        let now: Vec<Entry> = sarc::parse(&plain(&mut rf, &outs, &pack_of(CHECK))).unwrap();
        let old: Vec<Entry> = sarc::parse(&rf.read_zs(CHECK_PACK).unwrap()).unwrap();
        assert_eq!(now.len(), old.len());
        for e in &old {
            let name: String = if e.name == actor_file(CHECK_BASE) { actor_file(CHECK) } else { e.name.clone() };
            assert!(name.len() <= LONGEST);
            assert_eq!(sarc::get(&now, &name).unwrap().data, e.data, "{name}");
        }
        let logic: Vec<u8> = outs.iter().find(|o| o.path == LOGIC).unwrap().z.clone();
        assert!(audit(&Ainb::parse(&logic).unwrap()).is_empty());
    }

    #[test]
    fn every_new_actor_has_its_rows_and_sizes() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, &shelf());
        for t in [ACTOR_INFO, GAME_ACTOR_INFO] {
            let y: Byml = Byml::parse(&plain(&mut rf, &outs, t)).unwrap();
            assert!(rows::sorted(&y).unwrap(), "{t}");
            assert!(SHELVES.iter().map(|s| s.shown).chain([CHECK]).all(|n| rows::find(&y, n).is_some()), "{t}");
        }
        let info: Byml = Byml::parse(&plain(&mut rf, &outs, ACTOR_INFO)).unwrap();
        for s in SHELVES {
            let (r, look): (&Node, &Node) = (rows::find(&info, s.shown).unwrap(), rows::find(&info, s.look).unwrap());
            for k in ["FmdbName", "ModelProjectName", "AnimationResources", "ModelAabbMax", "ModelAabbMin"] {
                assert_eq!(r.get(k), look.get(k), "{} {k}", s.shown);
            }
            assert!(rows::own_heap(&info, s.shown).unwrap() > rows::own_heap(&info, s.look).unwrap());
        }
        let mut t: Rst = rsizetable::load(&mut rf).unwrap();
        for name in SHELVES.iter().map(|s| s.shown).chain([CHECK]) {
            let path: String = pack_of(name);
            assert!(t.get(&path).is_none() && t.get(&actor_file(name)).is_none());
            let o: &Out = outs.iter().find(|o| o.path == path).unwrap();
            staging::grow_out(&mut rf, &mut t, o).unwrap();
            assert!(t.get(&path).unwrap() as usize > o.new, "{path}");
            for e in sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap() {
                assert!(t.get(&e.name).unwrap() as usize > e.data.len(), "{}", e.name);
            }
        }
    }

    #[test]
    fn every_language_asks_and_answers() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, &shelf());
        let langs: Vec<String> = crate::hints::languages(&rf).unwrap();
        assert!(!langs.is_empty());
        for l in langs {
            let es: Vec<Entry> = sarc::parse(&plain(&mut rf, &outs, &l)).unwrap();
            let old: Vec<Entry> = sarc::parse(&rf.read_zs(&l).unwrap()).unwrap();
            let m: Msbt = msbt::parse(&sarc::get(&es, MSG).unwrap().data).unwrap();
            let was: Msbt = msbt::parse(&sarc::get(&old, MSG).unwrap().data).unwrap();
            for (label, line) in SHELVES.iter().map(|s| (s.label, s.ask)).chain([(POOR, POOR_TEXT)]) {
                let mut want: Msbt = was.clone();
                want.put_markup(label, line).unwrap();
                assert_eq!(m.raw(label), want.raw(label), "{l} {label}");
            }
            for c in [YES, NO] {
                assert!(m.raw(c).is_some() && m.raw(c) == was.raw(c), "{l} {c}");
            }
        }
    }

    #[test]
    fn the_purchase_flows_load_everything_they_call() {
        let Some(mut rf) = game() else { return };
        let outs: Vec<Out> = staged(&mut rf, &shelf());
        let files: Vec<(String, Vec<u8>)> = SHELVES.iter().map(|s| flow_file(s.flow)).map(|p| (p.clone(), outs.iter().find(|o| o.path == p).unwrap().z.clone())).collect();
        let made: HM<String, Flow> = analyzed::flows_of(&mut rf, &files).unwrap();
        assert_eq!(made.len(), 2);
        for f in made.values() {
            let calls: Vec<u16> = f.events.iter().enumerate().filter(|(_, e)| matches!(e.kind, Kind::Sub { .. })).map(|(i, _)| i as u16).collect();
            assert_eq!((f.entries.len(), &f.entries[0].subs, calls.len()), (1, &calls, 1));
        }
        let seen = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        assert!(analyzed::stage(&mut rf, &seen, made).unwrap().is_none(), "flow-loads finds nothing left to add");
        let y: Byml = Byml::parse(&plain(&mut rf, &outs, ANALYZED_TABLE)).unwrap();
        for s in SHELVES {
            let subs: &[Node] = rows::find(&y, s.flow).unwrap().get(analyzed::SUBS).and_then(Node::as_arr).unwrap();
            assert!(subs.iter().any(|n| n.as_str() == Some(GIVE_FLOW)));
        }
    }

    fn ends(s: &mut Sim, shelf: &Shelf, rupees: i32, owned: bool) -> Vec<(i64, bool)> {
        let sc: Scene = Scene { flow: shelf.flow.to_string(), entry: ENTRY.to_string(), set: vec![(RUPEE.to_string(), rupees.to_string()), (shelf.owned.to_string(), owned.to_string())], own: Vec::new() };
        let fins: Vec<Fin> = sim::run(s, &sc).unwrap();
        assert_eq!(sim::broken(&fins), 0);
        let key: u32 = s.db.reg(RUPEE);
        let mut out: Vec<(i64, bool)> = Vec::new();
        for f in &fins {
            assert!(matches!(f.end, End::Done), "{:?}", f.end);
            out.push((s.db.int(&f.m.st, key).unwrap(), sim::granted(f, shelf.item) > 0));
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    #[test]
    fn buying_takes_150_rupees_and_gives_the_mask_once() {
        let Some(dir) = root() else { return };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let base: Bf = Bf::parse(&rf.read_zs(&flow_file(TEMPLATE_FLOW)).unwrap()).unwrap();
        let mut made: HM<String, Flow> = HM::new();
        for s in SHELVES {
            let bf: Bf = buy_flow(&base, &s).unwrap();
            assert_eq!(Bf::parse(&bf.write_checked().unwrap()).unwrap(), bf);
            made.extend(bf.flows.into_iter().map(|f| (f.name.clone(), f)));
        }
        let mut m: Sim = sim::sim(&dir, made).unwrap();
        for s in SHELVES {
            assert_eq!(ends(&mut m, &s, 500, false), vec![(350, true), (500, false)], "{}", s.item);
            assert_eq!(ends(&mut m, &s, PRICE, false), vec![(0, true), (150, false)], "{}", s.item);
            assert_eq!(ends(&mut m, &s, PRICE - 1, false), vec![(149, false)], "{}", s.item);
            assert_eq!(ends(&mut m, &s, 500, true), vec![(500, false)], "{}", s.item);
        }
    }

    #[test]
    fn the_file_list_names_every_source_and_the_game_has_them_all() {
        let d: Data = Data::load().unwrap();
        let l: Vec<String> = required::list(&d);
        assert!(sources().iter().all(|p| l.contains(p)));
        let Some(dir) = root() else { return };
        assert!(required::missing(&dir, &d).is_empty());
    }
}
