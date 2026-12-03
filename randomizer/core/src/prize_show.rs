use std::collections::BTreeSet as BS;
use std::fmt::Write as W;
use std::fs;
use std::path::{Path as P, PathBuf as PB};

use crate::bfevfl::{Bf, Flow, Kind};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::flow_locations::{dict_id, edit_bytes, path_of, Req};
use crate::modpack::{Host, Pack};
use crate::murmur::murmur3_32;
use crate::pickup_pack::closure::{actor_file, chain, dangling_with, select, Chain, Pool, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO};
use crate::pickup_pack::write::start;
use crate::pickup_pack::{pack_of, sizes, Layers, Spec, PACK_DICT};
use crate::placement::hash_of;
use crate::prize_dig::{show, Show, HEART};
use crate::romfs::Romfs;
use crate::rsizetable::{self, Rst, TABLE_PATH};
use crate::sarc::{self, Entry};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::slice::edit::Built;
use crate::staging::{BANC_DICT, MARGIN};
use crate::zs;
use crate::TITLE_ID;

pub const TALON: &str = "LLR Talons Chickens";
pub const POTION: &str = crate::flow_extra::potion::BOTTLE;
pub const MILK: &str = "Item_OrnamentalBottle_Milk";
pub const BOTTLE: &str = "Weapon_Bottle";
pub const WON: &str = "IsClear_Minigame_FindOutCucco";
const TALON_FLOW: &str = "Minigame_FindOutCucco.bfevfl";
const TALON_LOOK: (usize, &str, &str) = (233, "Event340", "TurnTargetActorName");
const POTION_FLOW: &str = "Npc_Hylia_020_Shop_Child.bfevfl";
const TAKE: &str = "Event133";
const OFFSTAGE: &str = "EventGoOffstageForUser";
const DROPPED: &str = "AnimationResources";
const PERFORMER: &str = "EventPerformerRef";
const MEMBER: &str = "EventMemberRef";
const PERFORMER_FROM: &str = "Item_Ocarina_Fairy";
const SEED: &str = "ootrr prize show";
const SONG: &str = "Item_Melody_";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub loc: &'static str,
    pub name: &'static str,
    pub map: &'static str,
    pub hash: u64,
    pub old: &'static str,
    pub top: f32,
    pub yaw: f32,
    pub until: Option<&'static str>,
    pub acts: bool,
}

pub const SPOTS: [Spot; 2] = [
    Spot {
        loc: TALON,
        name: "Obj_TalonPrize",
        map: "Banc/HyruleField/HyruleField_Child_Static.bcett.byml.zs",
        hash: 11457557478267217151,
        old: MILK,
        top: 151.7,
        yaw: -1.189_243_4,
        until: Some(WON),
        acts: false,
    },
    Spot {
        loc: POTION,
        name: "Obj_PotionShopPrize",
        map: "Banc/Market/Market_Child_Dynamic.bcett.byml.zs",
        hash: 6177505292770218128,
        old: BOTTLE,
        top: 101.08,
        yaw: -std::f32::consts::FRAC_PI_2,
        until: None,
        acts: true,
    },
];

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub model: String,
    pub item: String,
}

fn built(content: &str, s: &Spec, l: &Layers) -> Look {
    Look { model: l.model.clone().unwrap_or_else(|| s.item.clone()), item: content.to_string() }
}

pub fn look(d: &Data, item: &str) -> Option<Look> {
    match show(d, item, None) {
        Show::Heart => Some(Look { model: HEART.to_string(), item: HEART.to_string() }),
        Show::Shipped(a) => Some(Look { model: a.to_string(), item: a.to_string() }),
        Show::Built(p) => p.spec().ok().map(|(s, l)| built(&p.content, &s, &l)),
        Show::Nothing(_) => {
            let a: String = d.item(item)?.actor.clone()?;
            let t: &crate::shops::Table = crate::shops::table().ok()?;
            Some(Look { model: crate::shops::jobs::donor(t, &a).unwrap_or_else(|| a.clone()), item: a })
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub spot: Spot,
    pub item: String,
    pub look: Look,
}

pub fn plan(d: &Data, seed: &SeedFile) -> (Vec<Shown>, Vec<String>) {
    let mut out: Vec<Shown> = Vec::new();
    let mut left: Vec<String> = Vec::new();
    for s in SPOTS {
        let Some(item) = seed.placements.get(s.loc) else {
            continue;
        };
        if d.vanilla_of(s.loc) == Some(item.as_str()) {
            continue;
        }
        match look(d, item) {
            Some(l) => out.push(Shown { spot: s, item: item.clone(), look: l }),
            None => left.push(format!("{} ({item}): no model to show", s.loc)),
        }
    }
    (out, left)
}

#[derive(Clone, Debug)]
pub struct Made {
    pub name: String,
    pub look: String,
    pub pack: Vec<u8>,
    pub fresh: (String, usize),
    pub peers: Vec<(String, usize)>,
    pub project: Option<String>,
}

fn s(x: &str) -> Node {
    Node::Str(x.to_string())
}

fn load(rf: &mut Romfs, base: Option<&PB>, name: &str) -> Res<Vec<Entry>> {
    sarc::parse(&start(rf, base, &pack_of(name))?)
}

pub fn make(rf: &mut Romfs, base: Option<&PB>, spot: &Spot, look: &Look) -> Res<Made> {
    if rf.has(&pack_of(spot.name))? {
        return Err(E::Msg(format!("the game already ships {}", spot.name)));
    }
    let mut names: Vec<&str> = vec![MILK, look.model.as_str()];
    if spot.acts {
        names.push(PERFORMER_FROM);
    }
    if look.item.starts_with(SONG) {
        names.push(look.item.as_str());
    }
    let mut p: Pool = Pool::default();
    for n in names {
        p.add_pack(&load(rf, base, n)?)?;
    }
    let peers: Vec<(String, usize)> = p.files.iter().map(|e| (e.0.clone(), e.1.len())).collect();
    let lk: Chain = chain(&p, &look.model)?;
    let tint: Option<(String, String)> = crate::shelf::actor::tinted_harp(&p, &look.item, &look.model);
    let plain: &str = lk.comps.get("ModelInfoRef").map(|v| v.as_str()).ok_or_else(|| E::Msg(format!("{} has no model to show", look.model)))?;
    let model: &str = tint.as_ref().map_or(plain, |t| t.0.as_str());
    let tpl: Byml = p.byml(&actor_file(MILK))?;
    let mut root: Node = tpl.root.clone();
    let comps: &mut Node = root.get_mut(COMPONENTS).ok_or_else(|| E::Msg(format!("{MILK} has no components, the game files differ")))?;
    if !comps.set("ModelInfoRef", s(model)) {
        return Err(E::Msg(format!("{MILK} has no model reference, the game files differ")));
    }
    if let Some(n) = lk.comps.get("ActorNameRef") {
        comps.set("ActorNameRef", s(n));
    }
    if spot.acts {
        let c: Chain = chain(&p, PERFORMER_FROM)?;
        let r: &String = c.comps.get(PERFORMER).ok_or_else(|| E::Msg(format!("{PERFORMER_FROM} takes no part in events, the game files differ")))?;
        comps.set(PERFORMER, s(r));
        comps.remove(MEMBER);
    }
    let a: Vec<u8> = Byml { root, version: tpl.version, big: false }.write()?;
    let fresh: (String, usize) = (actor_file(spot.name), a.len());
    p.add(&fresh.0, &a)?;
    let files: Vec<String> = select(&p, spot.name)?;
    let c: Chain = chain(&p, spot.name)?;
    let known: BS<String> = p.files.keys().cloned().collect();
    if let Some(f) = dangling_with(&p, &files, &known, &c)?.first() {
        return Err(E::Msg(format!("{f} is referenced by the prize display {} but left out", spot.name)));
    }
    let es: Vec<Entry> = files
        .iter()
        .map(|f| p.get(f).map(|x| Entry { name: f.clone(), data: x.to_vec() }).ok_or_else(|| E::Msg(format!("the prize display {} has no data for {f}", spot.name))))
        .collect::<Res<Vec<Entry>>>()?;
    Ok(Made { name: spot.name.to_string(), look: look.model.clone(), pack: sarc::write(&es)?, fresh, peers, project: tint.map(|t| t.1) })
}

pub fn add_rows(info: &mut Byml, game: &mut Byml, m: &Made) -> Res<()> {
    let heap: i32 = rows::own_heap(info, MILK)?.max(rows::own_heap(info, &m.look)?).max(rows::own_heap(info, PERFORMER_FROM)?).checked_add(rows::HEAP_MARGIN).ok_or(E::Format("prize display: the heap size does not fit"))?;
    let mut a: Node = rows::actor_row(rows::need(info, &m.look, ACTOR_INFO)?, &m.name, (heap + 7) / 8 * 8);
    a.remove(DROPPED);
    if let Some(x) = &m.project {
        a.set("ModelProjectName", s(x));
    }
    let g: Node = rows::game_row(rows::need(game, MILK, GAME_ACTOR_INFO)?, rows::need(game, &m.look, GAME_ACTOR_INFO)?, &m.name);
    let i: usize = rows::insert(info, a)?;
    let j: usize = rows::insert(game, g)?;
    if i != j {
        return Err(E::Msg(format!("the display row {} sits at {i} in the actor table and at {j} in the game actor table", m.name)));
    }
    Ok(())
}

pub fn fresh_hash(raw: &[u8], key: &str) -> u64 {
    let b: &[u8] = key.as_bytes();
    let mut h: u64 = (u64::from(murmur3_32(b, 1)) << 32) | u64::from(murmur3_32(b, 2));
    while h == 0 || raw.windows(8).any(|w| w == h.to_le_bytes()) {
        h = h.wrapping_add(1);
    }
    h
}

fn f32s(v: &[f32]) -> Node {
    Node::Arr(v.iter().map(|x| Node::F32(*x)).collect())
}

fn when(flag: &str, not: bool) -> Node {
    Node::Map(vec![("FlagName".to_string(), s(flag)), ("IsCheckLazy".to_string(), Node::Bool(false)), ("IsNegation".to_string(), Node::Bool(not))])
}

fn bottom(info: &Byml, look: &str) -> Res<f32> {
    let y: Option<f32> = match rows::need(info, look, ACTOR_INFO)?.get("ModelAabbMin").and_then(|m| m.get("Y")) {
        Some(Node::F32(v)) => Some(*v),
        Some(Node::F64(v)) => Some(*v as f32),
        Some(Node::I32(v)) => Some(*v as f32),
        _ => None,
    };
    y.ok_or_else(|| E::Msg(format!("{look} has no model size in the actor table")))
}

pub fn edit_map(raw: &[u8], x: &Shown, low: f32) -> Res<Vec<u8>> {
    let sp: &Spot = &x.spot;
    let mut y: Byml = Byml::parse(raw)?;
    let list: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()).ok_or_else(|| E::Msg(format!("{} has no actor list", sp.map)))?;
    let a: &mut Node = list.iter_mut().find(|a| hash_of(a) == Some(sp.hash)).ok_or_else(|| E::Msg(format!("{} has no actor {}, the game files differ", sp.map, sp.hash)))?;
    if a.get("Gyaml").and_then(|v| v.as_str()) != Some(sp.old) {
        return Err(E::Msg(format!("actor {} in {} is not {}, the game files differ", sp.hash, sp.map, sp.old)));
    }
    let mut after: Node = a.clone();
    let at: &mut Vec<Node> = a.get_mut("Translate").and_then(|t| t.as_arr_mut()).ok_or(E::Format("prize display: the vanilla display has no position"))?;
    let Some(h) = at.get_mut(1) else {
        return Err(E::Format("prize display: the vanilla display's position is cut short"));
    };
    *h = Node::F32(sp.top - low);
    a.set("Gyaml", s(sp.name));
    a.set("Rotate", f32s(&[0.0, sp.yaw, 0.0]));
    a.set("IsPhysicsStable", Node::Bool(true));
    if let Some(flag) = sp.until {
        a.set("Presence", when(flag, true));
        let h: u64 = fresh_hash(raw, &format!("{SEED} {}", sp.loc));
        after.remove("Name");
        after.set("Hash", Node::U64(h));
        after.set("Phive", Node::Map(vec![("Placement".to_string(), Node::Map(vec![("ID".to_string(), Node::U64(h))]))]));
        after.set("SRTHash", Node::U32(murmur3_32(&h.to_le_bytes(), 0)));
        after.set("Presence", when(flag, false));
        list.push(after);
    }
    let out: Vec<u8> = y.write()?;
    if Byml::parse(&out)?.root != y.root {
        return Err(E::Msg(format!("prize display: {} does not read back", sp.map)));
    }
    Ok(out)
}

pub fn talon_req(old: &str, new: &str) -> Req {
    Req { index: TALON_LOOK.0, event: TALON_LOOK.1.to_string(), param: TALON_LOOK.2.to_string(), old: old.to_string(), new: new.to_string() }
}

fn takes(f: &Flow) -> Option<usize> {
    let hits: Vec<usize> = f.events.iter().filter(|e| e.name == TAKE).filter_map(|e| match &e.kind {
        Kind::Action { actor, act, .. } => {
            let a: &crate::bfevfl::Actor = f.actors.get(*actor as usize)?;
            a.actions.get(*act as usize).is_some_and(|x| x == OFFSTAGE).then_some(*actor as usize)
        }
        _ => None,
    }).collect();
    match hits.as_slice() {
        [i] => Some(*i),
        _ => None,
    }
}

pub fn retake(raw: &[u8], name: &str) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    let mut n: usize = 0;
    for f in &mut b.flows {
        if let Some(i) = takes(f).filter(|i| f.actors[*i].name == BOTTLE) {
            f.actors[i].name = name.to_string();
            n += 1;
        }
    }
    if n != 1 {
        return Err(E::Msg(format!("prize display: {n} scenes take the bottle off the potion shop's counter instead of 1")));
    }
    let out: Vec<u8> = b.write()?;
    if Bf::parse(&out)? != b {
        return Err(E::Format("prize display: the potion shop flow does not read back"));
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct Done {
    pub root: PB,
    pub files: usize,
    pub report: String,
}

struct File {
    path: String,
    raw: Vec<u8>,
    old: usize,
}

fn read(rf: &mut Romfs, base: Option<&PB>, modded: bool, path: &str, edit: impl FnOnce(&[u8]) -> Res<Vec<u8>>) -> Res<File> {
    let first: Vec<u8> = start(rf, base, path)?;
    let raw: Vec<u8> = edit(&first)?;
    let old: usize = if modded { first.len() } else { rf.read_zs(path)?.len() };
    Ok(File { path: path.to_string(), raw, old })
}

fn dict(rf: &Romfs, path: &str) -> Res<Option<u32>> {
    let id: Option<u32> = dict_id(&rf.read(path)?);
    Ok(if path.starts_with("Banc/") { Some(id.unwrap_or(BANC_DICT)) } else { id })
}

pub fn run(romfs: &P, base: Option<&P>, load: &P, mod_name: &str, host: Host, shown: &[Shown]) -> Res<Done> {
    let b: Option<PB> = base.map(|x| x.to_path_buf()).filter(|x| x.is_dir());
    let mut rf: Romfs = Romfs::open(romfs)?;
    let (mut rst, modded): (Rst, bool) = match b.as_ref().map(|x| x.join(TABLE_PATH)).filter(|p| p.is_file()) {
        Some(p) => (Rst::parse(&rf.zs.decompress(&fs::read(p)?)?)?, true),
        None => (rsizetable::load(&mut rf)?, false),
    };
    let mut made: Vec<Made> = Vec::new();
    for x in shown {
        made.push(make(&mut rf, b.as_ref(), &x.spot, &x.look).map_err(|e| E::Msg(format!("the prize display for {} cannot be built: {e}", x.item)))?);
    }
    let firsts: Vec<Vec<u8>> = [ACTOR_INFO, GAME_ACTOR_INFO].iter().map(|t| start(&mut rf, b.as_ref(), t)).collect::<Res<Vec<Vec<u8>>>>()?;
    let (mut info, mut game): (Byml, Byml) = (Byml::parse(&firsts[0])?, Byml::parse(&firsts[1])?);
    for m in &made {
        add_rows(&mut info, &mut game, m)?;
    }
    let mut files: Vec<File> = Vec::new();
    for (i, (t, y)) in [(ACTOR_INFO, &info), (GAME_ACTOR_INFO, &game)].into_iter().enumerate() {
        let old: usize = if modded { firsts[i].len() } else { rf.read_zs(t)?.len() };
        files.push(File { path: t.to_string(), raw: y.write()?, old });
    }
    for x in shown {
        let low: f32 = bottom(&info, &x.look.model)?;
        files.push(read(&mut rf, b.as_ref(), modded, x.spot.map, |r: &[u8]| edit_map(r, x, low))?);
        let file: File = if x.spot.acts {
            read(&mut rf, b.as_ref(), modded, &path_of(POTION_FLOW), |r: &[u8]| retake(r, x.spot.name))?
        } else {
            read(&mut rf, b.as_ref(), modded, &path_of(TALON_FLOW), |r: &[u8]| edit_bytes(r, &[talon_req(MILK, x.spot.name)]))?
        };
        files.push(file);
    }
    let pk: Pack = Pack::create_for(load, TITLE_ID, mod_name, host)?;
    let id: u32 = dict_id(&rf.read(&pack_of(MILK))?).unwrap_or(PACK_DICT);
    for m in &made {
        let path: String = pack_of(&m.name);
        rst.set_size(&path, sizes::pack_size(m.pack.len())?)?;
        let n: u32 = sizes::file_size(&rst, &m.peers, &m.fresh.0, m.fresh.1)?;
        rst.set_size(&m.fresh.0, n)?;
        pk.write_romfs(&path, &zs::compress_raw(&m.pack, Some(id))?)?;
    }
    for f in &files {
        pk.write_romfs(&f.path, &zs::compress_raw(&f.raw, dict(&rf, &f.path)?)?)?;
        if f.raw.len() > f.old {
            rst.grow(&f.path, f.old as u64, f.raw.len() as u64, MARGIN)?;
        }
    }
    pk.write_romfs(TABLE_PATH, &rst.to_zs()?)?;
    let mut note: String = String::new();
    for x in shown {
        let _ = writeln!(note, "  {} | {} | {} with the {} model", x.spot.loc, x.item, x.spot.name, x.look.model);
    }
    Ok(Done { root: pk.root, files: files.len() + made.len() + 1, report: note })
}

pub fn after(seed: &SeedFile, romfs: &P, load: &P, mod_name: &str, host: Host, mut b: Built) -> Res<Built> {
    if !crate::prize_dig::reveal(seed)? {
        return Ok(b);
    }
    let d: Data = Data::load()?;
    let (shown, left): (Vec<Shown>, Vec<String>) = plan(&d, seed);
    if !shown.is_empty() {
        let base: PB = b.root.join("romfs");
        let done: Done = run(romfs, Some(&base), load, mod_name, host, &shown)?;
        if done.root != b.root {
            return Err(E::Msg(format!("the prize displays went to {} and not to the seed mod {}", done.root.display(), b.root.display())));
        }
        b.counts.files += done.files;
        let _ = writeln!(b.report, "Prizes that stand on a counter as their real item, not tested in the game:");
        b.report.push_str(&done.report);
    }
    for l in left {
        let _ = writeln!(b.report, "  prize display skipped: {l}");
    }
    Ok(b)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap as BM;

    use super::*;
    use crate::settings::{Settings, Value};
    use crate::slice::generate::{generate_data, GenOpts, Generated};

    fn real() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Some(p)
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn seed(pairs: &[(&str, &str)]) -> SeedFile {
        let m: BM<String, String> = pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        SeedFile::new("s", &Settings::default(), "g", m).unwrap()
    }

    fn file(rf: &mut Romfs, out: &P, rel: &str) -> Vec<u8> {
        match fs::read(out.join(rel)) {
            Ok(z) => rf.zs.decompress(&z).unwrap(),
            Err(_) => rf.read_zs(rel).unwrap(),
        }
    }

    fn actors(raw: &[u8]) -> Vec<Node> {
        Byml::parse(raw).unwrap().root.get("Actors").unwrap().as_arr().unwrap().to_vec()
    }

    fn class(a: &Node) -> &str {
        a.get("Gyaml").and_then(|v| v.as_str()).unwrap_or("")
    }

    fn stands(rf: &mut Romfs, out: &P, sp: &Spot) -> Vec<Node> {
        let raw: Vec<u8> = file(rf, out, sp.map);
        actors(&raw).into_iter().filter(|a| class(a) == sp.name || class(a) == sp.old).collect()
    }

    fn camera(rf: &mut Romfs, out: &P, name: &str) -> bool {
        let raw: Vec<u8> = file(rf, out, &path_of(TALON_FLOW));
        edit_bytes(&raw, &[talon_req(name, "x")]).is_ok()
    }

    fn taken(rf: &mut Romfs, out: &P) -> Vec<String> {
        let b: Bf = Bf::parse(&file(rf, out, &path_of(POTION_FLOW))).unwrap();
        b.flows.iter().filter_map(|f| takes(f).map(|i| f.actors[i].name.clone())).collect()
    }

    fn model(rf: &mut Romfs, out: &P, sp: &Spot) -> Option<String> {
        let es: Vec<Entry> = sarc::parse(&file(rf, out, &pack_of(sp.name))).unwrap();
        let y: Byml = Byml::parse(&sarc::get(&es, &actor_file(sp.name)).unwrap().data).unwrap();
        y.root.get(COMPONENTS).and_then(|c| c.get("ModelInfoRef")).and_then(|v| v.as_str()).map(|x| x.to_string())
    }

    fn comps(rf: &mut Romfs, out: &P, name: &str) -> (Node, Vec<Entry>) {
        let es: Vec<Entry> = sarc::parse(&file(rf, out, &pack_of(name))).unwrap();
        let y: Byml = Byml::parse(&sarc::get(&es, &actor_file(name)).unwrap().data).unwrap();
        (y.root.get(COMPONENTS).unwrap().clone(), es)
    }

    fn performs(rf: &mut Romfs, out: &P, sp: &Spot) {
        let (got, es): (Node, Vec<Entry>) = comps(rf, out, sp.name);
        let (from, _): (Node, Vec<Entry>) = comps(rf, out, if sp.acts { PERFORMER_FROM } else { MILK });
        assert_eq!(got.get(PERFORMER), from.get(PERFORMER), "{} does not perform events as it should", sp.name);
        let (milk, _): (Node, Vec<Entry>) = comps(rf, out, MILK);
        assert!(milk.get(MEMBER).is_some());
        assert_eq!(got.get(MEMBER).is_some(), !sp.acts, "{}", sp.name);
        if sp.acts {
            let r: &str = got.get(PERFORMER).and_then(|v| v.as_str()).unwrap();
            let data: &[u8] = &sarc::get(&es, r.trim_start_matches('?')).unwrap().data;
            assert!(!data.is_empty(), "{r}");
        }
    }

    fn sized(rf: &mut Romfs, out: &P, plain: &P, sp: &Spot) {
        let rst: Rst = Rst::parse(&file(rf, out, TABLE_PATH)).unwrap();
        let was: Rst = Rst::parse(&file(rf, plain, TABLE_PATH)).unwrap();
        let flow: String = path_of(if sp.acts { POTION_FLOW } else { TALON_FLOW });
        for path in [ACTOR_INFO, GAME_ACTOR_INFO, sp.map, flow.as_str()] {
            let (now, before): (usize, usize) = (file(rf, out, path).len(), file(rf, plain, path).len());
            let (entry, old): (usize, usize) = (rst.get(path).unwrap() as usize, was.get(path).unwrap() as usize);
            assert!(entry >= now, "{path}: entry {entry}, file {now}");
            assert!(now > before || path == flow, "{path}: {now} and {before}, the edit does not grow it");
            assert!(entry >= old + now.saturating_sub(before), "{path}: entry {old} to {entry}, file {before} to {now}");
        }
        let es: Vec<Entry> = sarc::parse(&file(rf, out, &pack_of(sp.name))).unwrap();
        let whole: usize = file(rf, out, &pack_of(sp.name)).len();
        assert!(rst.get(&pack_of(sp.name)).unwrap() as usize >= whole, "{} pack", sp.name);
        for e in &es {
            let entry: usize = rst.get(&e.name).unwrap_or_else(|| panic!("{} has no size table entry", e.name)) as usize;
            assert!(entry >= e.data.len(), "{}: entry {entry}, file {}", e.name, e.data.len());
        }
    }

    fn build(g: &SeedFile, root: &P, tag: &str) -> Built {
        let dir: PB = std::env::temp_dir().join(format!("ootrr_prize_show_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        crate::slice::edit::build_for(g, root, &dir, "show", Host::Longshot).unwrap()
    }

    fn on(flag: bool) -> Settings {
        let mut st: Settings = Settings::default();
        st.set("shuffle_rewards", Value::s("supported")).unwrap();
        st.set(crate::flow_extra::potion::SETTING, Value::Bool(true)).unwrap();
        st.set(crate::prize_text::SETTING, Value::Bool(flag)).unwrap();
        st.set(crate::prize_text::REVEAL, Value::Bool(flag)).unwrap();
        st
    }

    fn generated(st: &Settings, pairs: &[(&str, &str)]) -> SeedFile {
        let o: GenOpts = GenOpts { plando: pairs.iter().map(|(l, i)| crate::slice::plando::parse(&format!("{l}={i}")).unwrap()).collect(), ..GenOpts::default() };
        let g: Generated = generate_data(&Data::load().unwrap(), st, "prize show", &o).unwrap();
        g.seed_file
    }

    #[test]
    fn the_vanilla_prize_and_an_unshuffled_spot_keep_the_vanilla_display() {
        let d: Data = Data::load().unwrap();
        assert!(plan(&d, &seed(&[])).0.is_empty());
        for sp in SPOTS {
            let v: &str = d.vanilla_of(sp.loc).unwrap();
            assert_eq!(plan(&d, &seed(&[(sp.loc, v)])), (Vec::new(), Vec::new()), "{}", sp.loc);
            let (x, left): (Vec<Shown>, Vec<String>) = plan(&d, &seed(&[(sp.loc, "Boomerang")]));
            assert!(left.is_empty());
            assert_eq!(x[0].look.model, "Item_Boomerang");
        }
        assert_eq!(look(&d, "Progressive Hookshot").unwrap().model, "Item_Hookshot");
        assert_eq!(look(&d, "Minuet of Forest").unwrap().model, crate::song_models::DONOR);
        assert_eq!(look(&d, "no such item"), None);
    }

    #[test]
    fn every_item_either_spot_can_hold_builds_its_display() {
        let Some(root) = real() else {
            return;
        };
        let d: Data = Data::load().unwrap();
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let info: Byml = rf.read_byml(ACTOR_INFO).unwrap();
        for sp in SPOTS {
            let mut none: Vec<String> = Vec::new();
            let mut bad: Vec<String> = Vec::new();
            let mut n: usize = 0;
            for i in d.items.iter().filter(|i| crate::slice::flow_rules::allows(&d, sp.loc, i) || i.dungeon.is_some()) {
                let Some(l) = look(&d, &i.name) else {
                    none.push(i.name.clone());
                    continue;
                };
                n += 1;
                if let Err(e) = make(&mut rf, None, &sp, &l) {
                    bad.push(format!("{} as {l:?}: {e}", i.name));
                } else if let Err(e) = bottom(&info, &l.model) {
                    bad.push(format!("{}: {e}", i.name));
                }
            }
            eprintln!("{}: {n} shown, none {none:?}, bad {bad:#?}", sp.loc);
            assert!(n > 90, "{n}");
            assert!(bad.is_empty(), "{bad:#?}");
            assert!(none.is_empty(), "{none:?}");
        }
    }

    #[test]
    fn talon_s_camera_looks_at_the_table_only_before_the_first_win() {
        let Some(root) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let b: Bf = Bf::parse(&rf.read_zs(&path_of(TALON_FLOW)).unwrap()).unwrap();
        let f: &Flow = &b.flows[0];
        let reach = |case: u32| -> bool {
            let mut todo: Vec<usize> = f.entries.iter().map(|e| usize::from(e.main)).collect();
            let mut seen: BS<usize> = BS::new();
            while let Some(i) = todo.pop() {
                if i >= f.events.len() || !seen.insert(i) {
                    continue;
                }
                match &f.events[i].kind {
                    Kind::Action { next, .. } | Kind::Sub { next, .. } | Kind::Join { next } => todo.push(usize::from(*next)),
                    Kind::Fork { join, forks } => {
                        todo.push(usize::from(*join));
                        todo.extend(forks.iter().map(|x| usize::from(*x)));
                    }
                    Kind::Label { .. } => {}
                    Kind::SubSwitch { cases, .. } => todo.extend(cases.iter().map(|c| usize::from(c.ev))),
                    Kind::Switch { cases, params, .. } => {
                        let asks: bool = params.as_ref().and_then(|c| c.get("GameDataName")) == Some(&crate::bfevfl::Val::Str(WON.to_string()));
                        todo.extend(cases.iter().filter(|c| !asks || c.val == case).map(|c| usize::from(c.ev)));
                    }
                }
            }
            seen.contains(&TALON_LOOK.0)
        };
        assert!(reach(1));
        assert!(!reach(0));
    }

    fn displays(sp: &Spot, item: &str, info_file: &str) -> Option<(Vec<Node>, Vec<Node>)> {
        let root: PB = real()?;
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let sf: SeedFile = generated(&on(true), &[(sp.loc, item)]);
        let b: Built = build(&sf, &root, &format!("on_{}", sp.name));
        let mut off: SeedFile = sf.clone();
        off.settings_string = on(false).encode().unwrap();
        let o: Built = build(&off, &root, &format!("off_{}", sp.name));
        let (out, plain): (PB, PB) = (b.root.join("romfs"), o.root.join("romfs"));
        let before: Vec<Node> = stands(&mut rf, &plain, sp);
        assert_eq!(before.iter().map(class).collect::<Vec<&str>>(), [sp.old]);
        assert!(!plain.join(pack_of(sp.name)).exists());
        let all: Vec<Node> = stands(&mut rf, &out, sp);
        let x: &Node = all.iter().find(|a| hash_of(a) == Some(sp.hash)).unwrap();
        assert_eq!(class(x), sp.name, "{} holds {item} and the counter still shows the vanilla prize", sp.loc);
        assert_eq!(x.get("Name"), before[0].get("Name"));
        let info: Byml = Byml::parse(&file(&mut rf, &out, ACTOR_INFO)).unwrap();
        let game: Byml = Byml::parse(&file(&mut rf, &out, GAME_ACTOR_INFO)).unwrap();
        assert!(rows::sorted(&info).unwrap() && rows::sorted(&game).unwrap());
        let rst: Rst = Rst::parse(&file(&mut rf, &out, TABLE_PATH)).unwrap();
        assert!(rst.get(&pack_of(sp.name)).is_some() && rst.get(&actor_file(sp.name)).is_some());
        performs(&mut rf, &out, sp);
        sized(&mut rf, &out, &plain, sp);
        let l: Look = look(&Data::load().unwrap(), &sf.placements[sp.loc]).unwrap();
        assert_eq!(x.get("Translate").unwrap().as_arr().unwrap()[1], Node::F32(sp.top - bottom(&info, &l.model).unwrap()));
        assert_eq!(model(&mut rf, &out, sp), Some(format!("?Component/ModelInfo/{info_file}.engine__component__ModelInfo.bgyml")));
        assert_eq!(rows::find(&info, sp.name).unwrap().get("FmdbName"), rows::find(&info, &l.model).unwrap().get("FmdbName"));
        assert_eq!(rows::find(&game, sp.name).unwrap().get("ModelVariationAnims"), rows::find(&game, &l.model).unwrap().get("ModelVariationAnims"));
        if sp.loc == TALON {
            assert!(camera(&mut rf, &out, sp.name) && !camera(&mut rf, &out, MILK));
        } else {
            assert_eq!(taken(&mut rf, &out), [sp.name]);
        }
        assert!(camera(&mut rf, &plain, MILK));
        assert_eq!(taken(&mut rf, &plain), [BOTTLE]);
        for r in [&b.root, &o.root] {
            let _ = fs::remove_dir_all(r.parent().unwrap());
        }
        Some((before, all))
    }

    fn tree(dir: &P, at: &str, out: &mut BM<String, Vec<u8>>) {
        for e in fs::read_dir(dir).unwrap() {
            let p: PB = e.unwrap().path();
            let name: String = format!("{at}/{}", p.file_name().unwrap().to_string_lossy());
            if p.is_dir() {
                tree(&p, &name, out);
            } else {
                out.insert(name, fs::read(&p).unwrap());
            }
        }
    }

    #[test]
    fn the_counters_keep_the_vanilla_look_unless_the_reward_is_told_and_nothing_else_differs() {
        let Some(root) = real() else {
            return;
        };
        let mut hidden: Settings = on(true);
        hidden.set(crate::prize_text::REVEAL, Value::Bool(false)).unwrap();
        let pairs: [(&str, &str); 2] = [(SPOTS[0].loc, "Lens of Truth"), (SPOTS[1].loc, "Rupees (20)")];
        let sf: SeedFile = generated(&on(true), &pairs);
        let mut quiet: SeedFile = sf.clone();
        quiet.settings_string = hidden.encode().unwrap();
        let told: Built = build(&sf, &root, "told");
        let silent: Built = build(&quiet, &root, "silent");
        let (a, b): (PB, PB) = (told.root.join("romfs"), silent.root.join("romfs"));
        for sp in SPOTS.iter().take(2) {
            assert!(a.join(pack_of(sp.name)).exists(), "{}", sp.name);
            assert!(!b.join(pack_of(sp.name)).exists(), "{}", sp.name);
        }
        let (mut x, mut y): (BM<String, Vec<u8>>, BM<String, Vec<u8>>) = (BM::new(), BM::new());
        tree(&a, "", &mut x);
        tree(&b, "", &mut y);
        let mut apart: Vec<&String> = x.keys().chain(y.keys()).filter(|k| x.get(*k) != y.get(*k)).collect();
        apart.sort();
        apart.dedup();
        println!("files that differ: {apart:#?}");
        let fine = |k: &str| k.starts_with("/Mals/") || k.starts_with("/Event/EventFlow/") || k.starts_with("/Pack/Actor/Obj_") || k.starts_with("/RSDB/") || k.starts_with("/System/Resource/ResourceSizeTable") || k == "/Banc/Market/Market_Child_Dynamic.bcett.byml.zs" || k == "/Banc/HyruleField/HyruleField_Child_Static.bcett.byml.zs";
        let odd: Vec<&&String> = apart.iter().filter(|k| !fine(k)).collect();
        assert!(odd.is_empty(), "{odd:#?}");
        assert!(!apart.is_empty());
        for r in [&told.root, &silent.root] {
            let _ = fs::remove_dir_all(r.parent().unwrap());
        }
    }

    #[test]
    fn talon_s_table_shows_the_real_prize_until_the_first_win_and_milk_after() {
        let Some((_, all)) = displays(&SPOTS[0], "Lens of Truth", "Item_GlassTruth") else {
            return;
        };
        assert_eq!(all.len(), 2);
        for a in &all {
            let p: &Node = a.get("Presence").unwrap();
            assert_eq!(p.get("FlagName").and_then(|v| v.as_str()), Some(WON));
            assert_eq!(p.get("IsNegation"), Some(&Node::Bool(class(a) != MILK)));
        }
        assert_ne!(hash_of(&all[0]), hash_of(&all[1]));
    }

    #[test]
    fn the_potion_shop_counter_shows_the_real_item_until_the_scene_takes_it() {
        let Some((before, all)) = displays(&SPOTS[1], "Rupees (20)", "Obj_Rupee_Red") else {
            return;
        };
        assert_eq!(all.len(), 1);
        assert!(before[0].get("Presence").is_some());
        assert_eq!(all[0].get("Presence"), before[0].get("Presence"));
    }

    #[test]
    fn a_song_on_the_table_shows_the_harp_in_its_song_colour() {
        let Some(root) = real() else {
            return;
        };
        let mut st: Settings = on(true);
        st.set("shuffle_songs", Value::s("anywhere")).unwrap();
        st.set(crate::song_models::SETTING, Value::Bool(true)).unwrap();
        let sf: SeedFile = generated(&st, &[(TALON, "Minuet of Forest")]);
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let b: Built = build(&sf, &root, "song");
        let item: String = look(&Data::load().unwrap(), "Minuet of Forest").unwrap().item;
        let song: &str = crate::song_models::song_of_item(&item).unwrap();
        assert_eq!(model(&mut rf, &b.root.join("romfs"), &SPOTS[0]), Some(format!("?{}", crate::song_models::info_of(song))));
        let _ = fs::remove_dir_all(b.root.parent().unwrap());
    }

    #[test]
    fn a_second_patch_is_refused() {
        let Some(root) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for sp in SPOTS {
            let x: Shown = Shown { spot: sp, item: "Boomerang".to_string(), look: look(&Data::load().unwrap(), "Boomerang").unwrap() };
            let once: Vec<u8> = edit_map(&rf.read_zs(sp.map).unwrap(), &x, 0.0).unwrap();
            assert!(edit_map(&once, &x, 0.0).is_err());
        }
        let once: Vec<u8> = retake(&rf.read_zs(&path_of(POTION_FLOW)).unwrap(), SPOTS[1].name).unwrap();
        assert!(retake(&once, SPOTS[1].name).is_err());
    }
}
