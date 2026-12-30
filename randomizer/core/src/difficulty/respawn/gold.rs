use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, retitle, Ainb, Input};
use crate::ap::saved;
use crate::byml::{Byml, Node};
use crate::custom_enemies::gerudo::{DROP_SUB_NONE, DROP_TABLE_NONE};
use crate::difficulty::ambush::list;
use crate::difficulty::gates::id_for;
use crate::difficulty::respawn::killer::{DEAD_PREFIX, GEN_PREFIX};
use crate::difficulty::respawn::logic::{eq_s32, get_int, set_int_sum, ALIVE, CREATE, DEAD, DELETE, INST, RESPAWN};
use crate::difficulty::respawn::stage::{logic_path, module_ref_of};
use crate::difficulty::surprises::{work, LISTS};
use crate::enemy_insanity::give::no_drop;
use crate::error::{Error as E, Res};
use crate::gerudo_card::{multi_node, AND, BOOL, OR, TRUE_OUT};
use crate::murmur::murmur3_32;
use crate::placement::hash_of;
use crate::pot_slice::twin::logic::unused;
use crate::pot_slice::twin::place::{extend, ids, GROUPS, LINKS};
use crate::pots::DROP;
use crate::sarc::{self, Entry};
use crate::slice::skull_edit::SKULL;

pub const FAMILY: &str = "Skulltula";
pub const PACK: &str = "Pack/Actor/Enemy_Skulltula_Gold.pack.zs";
pub const NONE_DONOR: &str = "Pack/Actor/Enemy_Skullwalltula.pack.zs";
pub const DROP_PARAM: &str = "Component/DropParam/Enemy_Skulltula_Gold.game__component__DropParam.bgyml";
pub const GOLD_ACTOR: &str = "ActorLogicEnemySkulltulaGold";
pub const SOIL: &str = "Enemy_Skulltula_Gold_IsMagicBeanSoil";
pub const WARP: &str = "Enemy_Skulltula_Gold_AppearMessageWarp";
pub const HINT: &str = "AgonyStone";
pub const SKIP_SOIL: &str = "in soft soil";
pub const SKIP_UNGROUPED: &str = "in no logic group";
pub const SKIP_WARP: &str = "waits for a message sent to the original";
pub const SKIP_NESTED: &str = "inside a nested graph that does not tell when the original is alive";
pub const SKIP_CIRCULAR: &str = "comes out of an actor that is removed once the original is dead";
pub const SKIP_NEVER: &str = "never created by its logic group";
const STR: usize = 3;
const KINDS: usize = 6;
const MULTI_AT: i32 = -100;
const MULTI_LEN: usize = 8;

#[derive(Debug, Default)]
pub struct Gold {
    pub slots: BM<u64, i32>,
    pub skipped: BM<u64, &'static str>,
}

struct Home {
    group: u64,
    module: String,
    id: String,
}

pub fn twin_hash(h: u64) -> u64 {
    let a: u32 = saved::hash(&format!("Ootrr_RespawnGold_{h:016x}_a"));
    let b: u32 = saved::hash(&format!("Ootrr_RespawnGold_{h:016x}_b"));
    ((a as u64) << 32) | (b as u64) | 1
}

pub fn twin_stem(map: &str, h: u64) -> String {
    format!("Ootrr_Respawn_{map}_GS_{h:016x}")
}

fn dynamic_on(a: &Node, key: &str) -> bool {
    a.get("Dynamic").and_then(|d| d.get(key)) == Some(&Node::Bool(true))
}

pub fn twin_actor(from: &Node, twin: u64) -> Node {
    let mut t: Node = from.clone();
    t.set("Hash", Node::U64(twin));
    t.set("Phive", Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(twin))]))]));
    t.set("SRTHash", Node::U32(murmur3_32(&twin.to_le_bytes(), 0)));
    if let Some(ls) = t.get_mut(LINKS).and_then(Node::as_arr_mut) {
        for l in ls.iter_mut() {
            l.set("Src", Node::U64(twin));
        }
    }
    if let Some(Node::Map(d)) = t.get_mut("Dynamic") {
        d.retain(|e| e.0 != DROP && !e.0.contains(HINT));
    }
    no_drop(&mut t);
    t
}

pub fn with_none_table(raw: &[u8], donor: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let from: Vec<Entry> = sarc::parse(donor)?;
    let param: &Entry = sarc::get(&es, DROP_PARAM).ok_or(E::Format("respawn gold: the Gold Skulltula pack has no drop file"))?;
    let mut y: Byml = Byml::parse(&param.data)?;
    let tables: &mut Vec<Node> = y.root.get_mut(LISTS).and_then(Node::as_arr_mut).ok_or(E::Format("respawn gold: the Gold Skulltula drop file lists no tables"))?;
    let none: Node = Node::Str(work(DROP_TABLE_NONE));
    if tables.contains(&none) {
        return Err(E::Format("respawn gold: the Gold Skulltula pack already has the empty drop table"));
    }
    tables.push(none);
    sarc::set(&mut es, DROP_PARAM, y.write()?);
    for f in [DROP_TABLE_NONE, DROP_SUB_NONE] {
        let e: &Entry = sarc::get(&from, f).ok_or_else(|| E::Msg(format!("respawn gold: {NONE_DONOR} has no {f}")))?;
        sarc::set(&mut es, f, e.data.clone());
    }
    sarc::write(&es)
}

fn home(y: &Byml, h: u64) -> Option<Home> {
    for g in y.root.get(GROUPS).and_then(Node::as_arr).unwrap_or(&[]) {
        for r in g.get("References").and_then(Node::as_arr).unwrap_or(&[]) {
            let at: Option<u64> = match r.get("Reference") {
                Some(Node::U64(x)) => Some(*x),
                Some(Node::I64(x)) => Some(*x as u64),
                _ => None,
            };
            if at == Some(h)
                && let (Some(group), Some(module), Some(id)) = (hash_of(g), g.get("Logic").and_then(Node::as_str), r.get("Id").and_then(Node::as_str))
            {
                return Some(Home { group, module: module.to_string(), id: id.to_string() });
            }
        }
    }
    None
}

pub fn feeds(a: &Ainb, k: usize, g: usize) -> Vec<usize> {
    let Some(x) = a.input(k, g) else {
        return Vec::new();
    };
    if let Ok(el) = usize::try_from(x.src) {
        return vec![el];
    }
    let Ok(start) = usize::try_from(MULTI_AT - i32::from(x.src)) else {
        return Vec::new();
    };
    let n: usize = usize::try_from(x.plug).unwrap_or(0);
    (start..start + n).filter_map(|j| a.multi.get(j * MULTI_LEN..j * MULTI_LEN + 2)).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]]))).collect()
}

pub fn upstream(a: &Ainb, from: Vec<usize>) -> BS<usize> {
    let mut seen: BS<usize> = BS::new();
    let mut todo: Vec<usize> = from;
    while let Some(el) = todo.pop() {
        if el >= a.els.len() || !seen.insert(el) {
            continue;
        }
        for k in 0..KINDS {
            for g in a.input_ids(el, k) {
                todo.extend(feeds(a, k, g));
            }
        }
    }
    seen
}

fn circular(a: &Ainb, orig: usize) -> bool {
    let Some(create) = a.find_in(orig, BOOL, CREATE) else {
        return false;
    };
    upstream(a, feeds(a, BOOL, create)).into_iter().any(|el| a.find_in(el, BOOL, DELETE).is_some_and(|g| upstream(a, feeds(a, BOOL, g)).contains(&orig)))
}

fn node_of(a: &Ainb, id: &str) -> Option<usize> {
    a.find_els(GOLD_ACTOR).into_iter().find(|&i| a.prop_str(i, INST) == Some(id))
}

fn source(a: &Ainb, el: usize, name: &str) -> Res<Result<(usize, u16), bool>> {
    let g: usize = a.find_in(el, BOOL, name).ok_or_else(|| E::Msg(format!("respawn gold: the Gold Skulltula node has no {name}")))?;
    let x: Input = a.input(BOOL, g).ok_or(E::Format("respawn gold: an input is out of range"))?;
    match (usize::try_from(x.src), u16::try_from(x.plug)) {
        (Ok(src), Ok(plug)) => Ok(Ok((src, plug))),
        _ if x.src == -1 => Ok(Err(x.val.iter().any(|b| *b != 0))),
        _ => Err(E::Msg(format!("respawn gold: {name} of the Gold Skulltula is wired in an unknown way"))),
    }
}

pub fn wire(a: &mut Ainb, orig: usize, inst: &str, slot: i32, seed: &str) -> Res<usize> {
    unused(a, inst)?;
    let gen_flag: String = format!("{GEN_PREFIX}{FAMILY}");
    let dead_flag: String = format!("{DEAD_PREFIX}{FAMILY}");
    let create: Result<(usize, u16), bool> = source(a, orig, CREATE)?;
    let delete: Result<(usize, u16), bool> = source(a, orig, DELETE)?;
    let alive: i16 = a.read_out(orig, BOOL, ALIVE)?;
    let dead: i16 = a.read_out(orig, BOOL, DEAD)?;
    let gone: (usize, u16) = (orig, u16::try_from(dead).map_err(|_| E::Format("respawn gold: negative Dead output"))?);
    let gen_el: usize = get_int(a, &gen_flag, -1, &format!("{seed} gen"))?;
    let slot_el: usize = get_int(a, &dead_flag, slot, &format!("{seed} dead"))?;
    let beaten: usize = eq_s32(a, slot_el, Some(gen_el), &format!("{seed} beaten"))?;
    let fresh: usize = eq_s32(a, slot_el, None, &format!("{seed} fresh"))?;
    set_int_sum(a, &dead_flag, slot, None, orig, alive, &format!("{seed} original alive"))?;
    let taken: usize = multi_node(a, AND, &format!("{seed} taken"), &[gone, (fresh, 0)])?;
    set_int_sum(a, &dead_flag, slot, Some(gen_el), taken, TRUE_OUT, &format!("{seed} original taken"))?;
    let make: (usize, i16) = match create {
        Ok(src) => (multi_node(a, AND, &format!("{seed} create"), &[gone, src])?, TRUE_OUT),
        Err(true) => (orig, dead),
        Err(false) => return Err(E::Format("respawn gold: the original is never created")),
    };
    let mut ends: Vec<(usize, u16)> = vec![(fresh, 0), (beaten, 0)];
    ends.extend(delete.ok());
    let end: usize = multi_node(a, OR, &format!("{seed} delete"), &ends)?;
    let zero: Vec<u8> = 0u32.to_le_bytes().to_vec();
    let name: Vec<u8> = a.pool.add(inst).to_le_bytes().to_vec();
    let node_seed: String = format!("{seed} twin");
    let mut s: Spec = Spec::node(GOLD_ACTOR, &node_seed)
        .prop(STR, INST, name)
        .idle(BOOL, "IsBoomerangInvincible", zero.clone())
        .linked(BOOL, CREATE, make.0, make.1)
        .linked(BOOL, DELETE, end, TRUE_OUT)
        .idle(BOOL, "RequestPartyMemberClient", zero.clone())
        .idle(BOOL, RESPAWN, zero)
        .out(BOOL, DEAD)
        .spare(BOOL, "IsBattle")
        .spare(BOOL, "IsDelete")
        .spare(BOOL, "IsNotBattle")
        .spare(BOOL, ALIVE);
    s.role = QUERY;
    let twin: usize = a.add_node(&s)?;
    set_int_sum(a, &dead_flag, slot, Some(gen_el), twin, 0, &format!("{seed} twin beaten"))?;
    Ok(twin)
}

fn written(a: &Ainb, what: &str) -> Res<Vec<u8>> {
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("respawn gold {what}: failed audit: {}", bad.join("; "))));
    }
    let out: Vec<u8> = a.write()?;
    if Ainb::parse(&out)?.write()? != out {
        return Err(E::Msg(format!("respawn gold {what}: does not read back")));
    }
    Ok(out)
}

fn unfit(a: &Ainb, id: &str) -> Res<Result<usize, &'static str>> {
    let Some(orig) = node_of(a, id) else {
        return Ok(Err(SKIP_NESTED));
    };
    if source(a, orig, CREATE)? == Err(false) {
        return Ok(Err(SKIP_NEVER));
    }
    if circular(a, orig) {
        return Ok(Err(SKIP_CIRCULAR));
    }
    Ok(Ok(orig))
}

pub fn stage_map(gold: &mut Gold, y: &mut Byml, raw: &[u8], map: &str, slots: &mut BM<String, usize>, read: &mut dyn FnMut(&str) -> Res<Vec<u8>>) -> Res<Vec<(String, Vec<u8>)>> {
    let all: Vec<Node> = y.root.get("Actors").and_then(Node::as_arr).unwrap_or(&[]).iter().filter(|a| a.get("Gyaml").and_then(Node::as_str) == Some(SKULL)).cloned().collect();
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    for from in &all {
        let h: u64 = hash_of(from).ok_or(E::Format("respawn gold: a Gold Skulltula has no hash"))?;
        if dynamic_on(from, SOIL) {
            gold.skipped.insert(h, SKIP_SOIL);
            continue;
        }
        if dynamic_on(from, WARP) {
            gold.skipped.insert(h, SKIP_WARP);
            continue;
        }
        let Some(at) = home(y, h) else {
            gold.skipped.insert(h, SKIP_UNGROUPED);
            continue;
        };
        let path: String = logic_path(&at.module).ok_or_else(|| E::Msg(format!("respawn gold: {} is not a logic module", at.module)))?;
        let mut a: Ainb = Ainb::parse(&read(&path)?)?;
        let orig: usize = match unfit(&a, &at.id)? {
            Ok(el) => el,
            Err(why) => {
                gold.skipped.insert(h, why);
                continue;
            }
        };
        let twin: u64 = twin_hash(h);
        let bytes: [u8; 8] = twin.to_le_bytes();
        if raw.windows(bytes.len()).any(|w| w == bytes) {
            return Err(E::Msg(format!("respawn gold: the hash made for {h:016x} is already used in {map}")));
        }
        let slot: i32 = match gold.slots.get(&h) {
            Some(s) => *s,
            None => {
                let n: &mut usize = slots.entry(FAMILY.to_string()).or_insert(0);
                let s: i32 = i32::try_from(*n).map_err(|_| E::Format("respawn gold: too many slots"))?;
                *n += 1;
                gold.slots.insert(h, s);
                s
            }
        };
        let stem: String = twin_stem(map, h);
        let seed: String = format!("ootrr respawn gold {map} {h:016x}");
        let inst: String = id_for(SKULL, &seed, &ids(y, at.group));
        wire(&mut a, orig, &inst, slot, &seed)?;
        retitle(&mut a, &format!("{stem}.logic.module"));
        out.push((format!("Logic/{stem}.logic.module.ainb"), written(&a, &stem)?));
        extend(y, at.group, &at.module, &module_ref_of(&stem), &[(inst, twin)])?;
        list(y, "Actors")?.push(twin_actor(from, twin));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::respawn::stage::sanitize_family;
    use crate::difficulty::surprises::{DROP_TABLE_KEY, SUBS};
    use crate::gerudo_card::multi_of;
    use crate::romfs::Romfs;
    use std::path::PathBuf as PB;

    const ALL_DAY: &str = "Logic/Gimmick_AllDay_Skulltula_115c.logic.module.ainb";
    const NIGHT: &str = "Logic/Gimmick_Nighttime_Skulltula_Gold_Appear_05a9.logic.module.ainb";
    const TREE: &str = "Logic/Gimmick_SwayingTree_Skulltula_Gold_00_8dca.logic.module.ainb";
    const BOX: &str = "Logic/Gimmick_BoxBroken_Skulltula_ed23.logic.module.ainb";
    const HOLE: &str = "Logic/HidingHole_Level_Hole_07_Prefab_ca1f.logic.module.ainb";

    fn game() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::env_os().map(PB::from)?;
        if p.is_dir() { Some(Romfs::open(&p).unwrap()) } else { None }
    }

    fn placed() -> Node {
        Node::Map(vec![
            ("Dynamic".to_string(), Node::Map(vec![
                (DROP.to_string(), Node::Str("Obj_Key".to_string())),
                ("Enemy_Skulltula_Gold_AppearPopOut".to_string(), Node::Bool(true)),
                ("Enemy_Skulltula_Gold_IsAgonyStoneBoxConnect".to_string(), Node::Bool(true)),
                ("Enemy_Skulltula_Gold_IsAgonyStoneDungeonRoomLimit".to_string(), Node::Bool(true)),
                ("Enemy_Skulltula_Gold_IsOverwriteAgonyStonePos".to_string(), Node::Bool(true)),
            ])),
            ("Gyaml".to_string(), Node::Str(SKULL.to_string())),
            ("Hash".to_string(), Node::U64(7)),
            ("Links".to_string(), Node::Arr(vec![Node::Map(vec![("Dst".to_string(), Node::U64(9)), ("Src".to_string(), Node::U64(7))])])),
            ("Presence".to_string(), Node::Str("soul".to_string())),
        ])
    }

    #[test]
    fn a_twin_keeps_its_place_and_soul_but_no_drop_and_no_hint() {
        let from: Node = placed();
        let t: Node = twin_actor(&from, twin_hash(7));
        let d: &Node = t.get("Dynamic").unwrap();
        assert_eq!(d, &Node::Map(vec![("Drop__DropTable".to_string(), Node::Str("None".to_string())), ("Enemy_Skulltula_Gold_AppearPopOut".to_string(), Node::Bool(true))]));
        assert_eq!(t.get("Presence"), from.get("Presence"));
        assert_eq!(t.get("Links").unwrap().as_arr().unwrap()[0].get("Src"), Some(&Node::U64(twin_hash(7))));
        assert_eq!(hash_of(&t), Some(twin_hash(7)));
        assert_ne!(twin_hash(7), twin_hash(8));
    }

    fn tables(es: &[Entry]) -> Vec<(Option<String>, Vec<Node>)> {
        let open = |n: &str| -> Byml { Byml::parse(&sarc::get(es, n).unwrap_or_else(|| panic!("no {n}")).data).unwrap() };
        let named = |y: &Byml, key: &str| -> Vec<String> {
            y.root.get(key).and_then(Node::as_arr).unwrap().iter().map(|n| n.as_str().unwrap().strip_prefix("Work/").unwrap().replace(".gyml", ".bgyml")).collect()
        };
        named(&open(DROP_PARAM), LISTS)
            .iter()
            .map(|t| {
                let y: Byml = open(t);
                let items: Vec<Node> = named(&y, SUBS).iter().flat_map(|s| open(s).root.get("Items").and_then(Node::as_arr).unwrap().to_vec()).collect();
                (y.root.get("DropTableName").and_then(Node::as_str).map(str::to_string), items)
            })
            .collect()
    }

    #[test]
    fn the_pack_gains_an_empty_none_table_and_keeps_the_token_table_first() {
        let Some(mut rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let raw: Vec<u8> = rf.read_zs(PACK).unwrap();
        let donor: Vec<u8> = rf.read_zs(NONE_DONOR).unwrap();
        let old: Vec<Entry> = sarc::parse(&raw).unwrap();
        let before: Vec<(Option<String>, Vec<Node>)> = tables(&old);
        assert_eq!(before.len(), 1);
        assert_eq!(before[0].0, None);
        assert_eq!(before[0].1.len(), 1);
        assert_eq!(before[0].1[0].get("DropActorName").and_then(Node::as_str), Some("Work/Actor/Obj_Token_Gold.engine__actor__ActorParam.gyml"));

        let out: Vec<u8> = with_none_table(&raw, &donor).unwrap();
        let new: Vec<Entry> = sarc::parse(&out).unwrap();
        let twin: Node = twin_actor(&placed(), twin_hash(7));
        let asked: Option<String> = twin.get("Dynamic").and_then(|d| d.get(DROP_TABLE_KEY)).and_then(Node::as_str).map(str::to_string);
        assert_eq!(tables(&new), vec![before[0].clone(), (asked, Vec::new())]);
        assert_eq!(new.len(), old.len() + 2);
        for e in old.iter().filter(|e| e.name != DROP_PARAM) {
            assert_eq!(sarc::get(&new, &e.name).unwrap().data, e.data, "{}", e.name);
        }
        assert!(with_none_table(&out, &donor).is_err());
    }

    #[test]
    fn the_family_is_the_one_the_enemy_data_names() {
        let d: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data().unwrap();
        assert_eq!(sanitize_family(&d.kinds.get(SKULL).unwrap().family), FAMILY);
    }

    #[test]
    fn a_twin_waits_for_the_original_and_keeps_the_night_and_tree_rules() {
        let Some(rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        for (path, extra_create, extra_delete) in [(ALL_DAY, false, false), (NIGHT, false, true), (TREE, true, false)] {
            let mut a: Ainb = Ainb::parse(&rf.read(path).unwrap()).unwrap();
            let orig: usize = a.find_els(GOLD_ACTOR)[0];
            let old_create: Result<(usize, u16), bool> = source(&a, orig, CREATE).unwrap();
            let old_delete: Result<(usize, u16), bool> = source(&a, orig, DELETE).unwrap();
            assert_eq!((old_create.is_ok(), old_delete.is_ok()), (extra_create, extra_delete), "{path}");
            let twin: usize = wire(&mut a, orig, "Enemy_Skulltula_Gold_twin", 5, "test").unwrap();
            written(&a, path).unwrap();
            assert_eq!(source(&a, orig, CREATE).unwrap(), old_create, "{path}");
            assert_eq!(source(&a, orig, DELETE).unwrap(), old_delete, "{path}");
            let create: (usize, u16) = source(&a, twin, CREATE).unwrap().unwrap();
            match old_create {
                Ok(o) => assert_eq!(multi_of(&a, create.0), vec![(orig as u16, 0), (o.0 as u16, o.1)], "{path}"),
                Err(_) => assert_eq!(create, (orig, 0), "{path}"),
            }
            let delete: (usize, u16) = source(&a, twin, DELETE).unwrap().unwrap();
            assert_eq!(a.el_name(delete.0), OR);
            let ends: Vec<(u16, u16)> = multi_of(&a, delete.0);
            assert_eq!(ends.len(), 2 + usize::from(extra_delete), "{path}");
            assert_eq!(a.in_s32(ends[0].0 as usize, "IntBase"), Some(0));
            let sets: Vec<usize> = a.find_els(crate::difficulty::respawn::logic::SET_INT_SUM);
            assert_eq!(sets.len(), 3, "{path}");
            assert_eq!(source(&a, sets[0], "IsDrive").unwrap(), Ok((orig, 4)), "the original alive clears the slot");
            assert_eq!(a.in_s32(sets[0], "SetValue"), Some(0));
            let taken: (usize, u16) = source(&a, sets[1], "IsDrive").unwrap().unwrap();
            assert_eq!(multi_of(&a, taken.0), vec![(orig as u16, 0), (ends[0].0, 0)]);
            assert_eq!(source(&a, sets[2], "IsDrive").unwrap(), Ok((twin, 0)));
            assert!(sets.iter().all(|&s| a.in_s32(s, "GameDataArrayIndex") == Some(5)));
        }
    }

    #[test]
    fn box_and_nested_graphs_are_refused() {
        let Some(rf) = game() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let boxed: Ainb = Ainb::parse(&rf.read(BOX).unwrap()).unwrap();
        assert_eq!(unfit(&boxed, "Enemy_Skulltula_Gold_1316").unwrap(), Err(SKIP_CIRCULAR));
        let hole: Ainb = Ainb::parse(&rf.read(HOLE).unwrap()).unwrap();
        assert_eq!(unfit(&hole, "Enemy_Skulltula_Gold_e916").unwrap(), Err(SKIP_NESTED));
    }
}
