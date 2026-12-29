use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::agony_stone::spots::{checks, is_bool, seat, Check, How, Kind, KINDS};
use crate::agony_stone::{got, FLAG, FLAGS, LABEL, MODE};
use crate::ainb::Ainb as Ai;
use crate::bool_exp::{self as bx, tok, OP_AND, OP_BOOL, OP_NOT};
use crate::byml::{Byml as By, Node as Nd};
use crate::chest_slot::LIST;
use crate::custom_enemies::kit::Graph as Gr;
use crate::difficulty::ambush::{actor, fresh, vec3};
use crate::difficulty::enemy_presence::{old_terms, KEY};
use crate::difficulty::saved_flags as sf;
use crate::enemy_rando::gate_lock::map_of;
use crate::error::{Error as E, Res};
use crate::flags::hash_name as hn;
use crate::pickup_pack::closure::{actor_file, local, norm, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO};
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::placement::hash_of;
use crate::progression_places::Opts as Po;
use crate::qol::{edit_zs, Have as Hv};
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry as En};
use crate::settings::seed::SeedFile as Sf;
use crate::slice::data::Data as D;
use crate::staging::Out as Ot;
use crate::zs;

pub const ACTOR: &str = "Obj_Ootrr_AgonyMark";
pub const BASE: &str = "Land_HidingHoleCover_Base";
pub const EXP: &str = "Ootrr_AgonyMark";
pub const GOLD_EXP: &str = "Ootrr_AgonyGold";
pub const SKULL: &str = "Enemy_Skulltula_Gold";
pub const FIELD: &str = "HyruleField";
pub const ID: &str = "InstanceID";
pub const IN_BOX: &str = "IsInBox";
pub const BASE_AI: &str = "AI/HidingHoleCover.root.ainb";
pub const BASE_AI_INFO: &str = "AI/AIInfo/HidingHoleCover.engine__actor__AIInfo.bgyml";
pub const AI: &str = "AI/Obj_Ootrr_AgonyMark.root.ainb";
pub const AI_INFO: &str = "AI/AIInfo/Obj_Ootrr_AgonyMark.engine__actor__AIInfo.bgyml";
pub const TITLE: &str = "Obj_Ootrr_AgonyMark.root";
pub const NODE: &str = "ExecuteAgonyStoneTarget";
pub const GOLD: &str = "IsGoldSkull";
pub const PAUSE: &str = "Sequence_IsSceneTransitionPause";
pub const SETTLE: f32 = 30.0;
pub const KEEP: [&str; 4] = ["AIInfoRef", "LODRef", "SystemSetting", "WorldInfoRef"];
pub const BOARD: &str = "BlackboardRef";
pub const BOARD_PACK: &str = "AgonyStoneReactArea";
pub const BOARD_ACTOR: &str = "DungeonRoomArea";
pub const BOARD_TABLES: &str = "BlackboardParamTables";
pub const MAPS: &str = "Banc/BancBasedResource/MapParam.byml.zs";
pub const SIGNS: &str = "CollectSign";
pub const CAP: usize = 16;
const LOOK: [&str; 5] = ["FmdbName", "ModelProjectName", "ModelAabbMax", "ModelAabbMin", "UsePreActorRenderer"];
const RENDER_HEAP: &str = "PreActorRenderInfoHeapSize";
const BODY: [&str; 2] = ["IsRespawn", "MainRigidBodyLayer"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub kinds: BM<Kind, usize>,
    pub marks: usize,
    pub maps: usize,
    pub capped: usize,
    pub silent: BM<Kind, usize>,
    pub placeless: usize,
    pub golds: usize,
    pub left: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gold {
    pub map: String,
    pub id: u64,
    pub at: [f32; 3],
    pub flag: String,
}

fn listed(m: &BM<Kind, usize>) -> String {
    KINDS.iter().filter_map(|(k, name)| m.get(k).filter(|n| **n > 0).map(|n| format!("{n} {name}"))).collect::<Vec<String>>().join(", ")
}

impl Tally {
    pub fn note(&self) -> String {
        let found: String = if self.kinds.is_empty() { "nothing".to_string() } else { listed(&self.kinds) };
        let capped: String = if self.capped == 0 { String::new() } else { format!(" {} more stay silent, because the game follows at most {CAP} spots in one map.", self.capped) };
        let silent: String = if self.silent.is_empty() { String::new() } else { format!(" Key items it can't follow: {}.", listed(&self.silent)) };
        let placeless: String = if self.placeless == 0 { String::new() } else { format!(" Key items at gifts, shops and other spots without a marker: {}.", self.placeless) };
        let left: String = if self.left == 0 { String::new() } else { format!(" {} Gold Skulltulas keep the game's own spot and react in both modes.", self.left) };
        format!("{LABEL}: the second one reacts to key items at {found} ({} markers in {} map files), or to {} Gold Skulltulas after the cursed man switches it.{capped}{silent}{placeless}{left}", self.marks, self.maps, self.golds)
    }
}

fn bad(m: String) -> E {
    E::Msg(format!("progressive stone of agony: {m}"))
}

pub fn formula(got: &str, old: Option<Vec<Nd>>) -> Vec<Nd> {
    let mut v: Vec<Nd> = vec![
        tok(OP_BOOL, Some(u64::from(hn(FLAG)))),
        tok(OP_BOOL, Some(u64::from(hn(MODE)))),
        tok(OP_AND, None),
        tok(OP_BOOL, Some(u64::from(hn(got)))),
        tok(OP_NOT, None),
        tok(OP_AND, None),
    ];
    if let Some(o) = old {
        v.extend(o);
        v.push(tok(OP_AND, None));
    }
    v
}

pub fn gold_formula(dead: &str) -> Vec<Nd> {
    vec![tok(OP_BOOL, Some(u64::from(hn(MODE)))), tok(OP_NOT, None), tok(OP_BOOL, Some(u64::from(hn(dead)))), tok(OP_NOT, None), tok(OP_AND, None)]
}

fn marker(name: &str, hash: u64, at: [f32; 3]) -> Nd {
    let mut m: Nd = actor(ACTOR, hash, at, [0.0; 3]);
    m.remove("Phive");
    m.set(KEY, sf::presence(name, true, false));
    m
}

pub fn mark(a: &Nd, c: &Check, hash: u64, list: &By) -> Res<(Nd, String, Vec<Nd>)> {
    let at: [f32; 3] = vec3(a, "Translate").ok_or_else(|| bad(format!("{} has no position", c.name)))?;
    let (name, terms): (String, Vec<Nd>) = match a.get(KEY) {
        None => (format!("{EXP}_{:016x}", c.hash), formula(&c.flag, None)),
        Some(p) => {
            let (old, terms): (String, Vec<Nd>) = old_terms(list, p)?;
            (format!("{EXP}_{:016x}_And_{old}", c.hash), formula(&c.flag, Some(terms)))
        }
    };
    Ok((marker(&name, hash, at), name, terms))
}

pub fn id_of(sign: &Nd) -> Option<u64> {
    match sign.get(ID) {
        Some(Nd::U64(h)) => Some(*h),
        _ => None,
    }
}

fn golds_of(name: &str, map: &Nd, list: &By) -> BM<u64, Gold> {
    let mut out: BM<u64, Gold> = BM::new();
    for s in signs(map) {
        let (Some(id), Some(at)) = (id_of(s), vec3(s, "Trans")) else {
            continue;
        };
        let flag: String = crate::debug_names::skull_flag(id);
        if is_bool(list, &flag) {
            out.insert(id, Gold { map: name.to_string(), id, at, flag });
        }
    }
    out
}

pub fn golds(rf: &mut Rf, have: Hv, params: &By, list: &By) -> Res<BM<String, Vec<Gold>>> {
    let Nd::Map(maps) = &params.root else {
        return Err(bad(format!("{MAPS} is not a map")));
    };
    let files: Vec<String> = crate::difficulty::extras::files(rf)?;
    let mut out: BM<String, Vec<Gold>> = BM::new();
    for (map, own) in maps {
        let mut want: BM<u64, Gold> = golds_of(map, own, list);
        let field: Option<String> = map.rsplit_once('_').map(|(_, age)| format!("{FIELD}_{age}"));
        let homes: Vec<&str> = [Some(map.as_str()), field.as_deref()].into_iter().flatten().collect();
        for f in files.iter().filter(|f| homes.contains(&map_of(f))) {
            if want.is_empty() {
                break;
            }
            let y: By = By::parse(&crate::difficulty::extras::raw(rf, have, f)?.0)?;
            for a in y.root.get("Actors").and_then(Nd::as_arr).unwrap_or(&[]) {
                if !a.get("Gyaml").and_then(Nd::as_str).is_some_and(|g| g.starts_with(SKULL)) {
                    continue;
                }
                if let Some(g) = hash_of(a).and_then(|h| want.remove(&h)) {
                    out.entry(f.clone()).or_default().push(g);
                }
            }
        }
    }
    Ok(out)
}

fn retarget(owner: &mut Nd, to: &BM<u64, u64>) -> usize {
    let mut n: usize = 0;
    for s in owner.get_mut(SIGNS).and_then(Nd::as_arr_mut).into_iter().flatten() {
        if let Some(h) = id_of(s).and_then(|id| to.get(&id)) {
            s.set(ID, Nd::U64(*h));
            s.set(IN_BOX, Nd::Bool(true));
            n += 1;
        }
    }
    n
}

pub fn turn_signs(y: &mut By, to: &BM<String, BM<u64, u64>>) -> Res<usize> {
    let mut n: usize = 0;
    for (name, ids) in to {
        let map: &mut Nd = y.root.get_mut(name).ok_or_else(|| bad(format!("{MAPS} has no {name}")))?;
        for f in map.get_mut("Floor").and_then(Nd::as_arr_mut).into_iter().flatten() {
            n += retarget(f, ids);
        }
        n += retarget(map, ids);
    }
    Ok(n)
}

pub fn sign(a: &Nd, hash: u64, name: &str) -> Res<Nd> {
    let at: [f32; 3] = vec3(a, "Translate").ok_or_else(|| bad(format!("{name} has no position")))?;
    let row = |v: [f32; 3]| -> Nd { Nd::Arr(v.iter().map(|x| Nd::F32(*x)).collect()) };
    Ok(Nd::Map(vec![
        (ID.to_string(), Nd::U64(hash)),
        (IN_BOX.to_string(), Nd::Bool(true)),
        ("IsUseOriginTrans".to_string(), Nd::Bool(false)),
        ("OriginTrans".to_string(), row([0.0; 3])),
        ("Trans".to_string(), row(at)),
    ]))
}

pub fn signs(map: &Nd) -> Vec<&Nd> {
    let floors: &[Nd] = map.get("Floor").and_then(Nd::as_arr).unwrap_or(&[]);
    floors.iter().chain([map]).filter_map(|x| x.get(SIGNS).and_then(Nd::as_arr)).flatten().collect()
}

pub fn add_signs(y: &mut By, new: &BM<String, Vec<Nd>>) -> Res<()> {
    for (name, v) in new {
        let map: &mut Nd = y.root.get_mut(name).ok_or_else(|| bad(format!("{MAPS} has no {name}")))?;
        let n: usize = signs(map).len() + v.len();
        if n > CAP {
            return Err(bad(format!("{name} would follow {n} spots, over the {CAP} the game reads")));
        }
        if map.get(SIGNS).is_none() {
            map.set(SIGNS, Nd::Arr(Vec::new()));
        }
        map.get_mut(SIGNS).and_then(Nd::as_arr_mut).ok_or_else(|| bad(format!("the {SIGNS} of {name} is not a list")))?.extend(v.iter().cloned());
    }
    Ok(())
}

fn board(donor: &[En]) -> Res<(Nd, Vec<En>)> {
    let get = |p: &str| -> Res<&En> { sarc::get(donor, p).ok_or_else(|| bad(format!("the {BOARD_PACK} pack has no {p}"))) };
    let a: By = By::parse(&get(&actor_file(BOARD_ACTOR))?.data)?;
    let r: &Nd = a.root.get(COMPONENTS).and_then(|c| c.get(BOARD)).ok_or_else(|| bad(format!("{BOARD_ACTOR} has no {BOARD}")))?;
    let path: String = r.as_str().and_then(norm).ok_or_else(|| bad(format!("the {BOARD} of {BOARD_ACTOR} names no file")))?;
    let info: &En = get(&path)?;
    let y: By = By::parse(&info.data)?;
    let tables: &[Nd] = y.root.get(BOARD_TABLES).and_then(Nd::as_arr).ok_or_else(|| bad(format!("{path} lists no tables")))?;
    let mut es: Vec<En> = vec![info.clone()];
    for t in tables {
        let p: String = t.as_str().and_then(norm).ok_or_else(|| bad(format!("a table of {path} names no file")))?;
        es.push(get(&p)?.clone());
    }
    Ok((r.clone(), es))
}

fn graph(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ai = Ai::parse(raw)?;
    let ids: Vec<usize> = a.find_els(NODE);
    let [i] = ids[..] else {
        return Err(bad(format!("{BASE_AI} has {} {NODE} nodes, not one", ids.len())));
    };
    a.set_bool_default(i, GOLD, true)?;
    let moving: usize = sf::read(&mut a, PAUSE, &format!("{EXP}#moving"))?;
    let mut g: Gr = Gr::from_ainb(a);
    let hold: usize = g.dummy(&format!("{EXP}#hold"))?;
    let settle: usize = g.dummy(&format!("{EXP}#settle"))?;
    let wait: usize = g.frame_counter(&format!("{EXP}#wait"), SETTLE, false, settle, i)?;
    let top: usize = g.bool_switch(&format!("{EXP}#top"), 0, moving, hold, wait)?;
    let mut a: Ai = g.set_root(top)?;
    crate::ainb::retitle(&mut a, TITLE);
    let faults: Vec<String> = crate::ainb::audit(&a);
    if !faults.is_empty() {
        return Err(bad(format!("{AI} does not check out: {}", faults.join(", "))));
    }
    a.write()
}

pub fn pack(base: &[En], donor: &[En]) -> Res<Vec<En>> {
    let old: String = actor_file(BASE);
    let get = |p: &str| -> Res<&En> { sarc::get(base, p).ok_or_else(|| bad(format!("the {BASE} pack has no {p}"))) };
    let (board_ref, boards): (Nd, Vec<En>) = board(donor)?;
    let mut info: By = By::parse(&get(BASE_AI_INFO)?.data)?;
    info.root.set("RootAIRef", Nd::Str(format!("Work/AI/Root/{TITLE}.ain")));
    let mut a: By = By::parse(&get(&old)?.data)?;
    let c: &mut Nd = a.root.get_mut(COMPONENTS).ok_or_else(|| bad(format!("{old} has no components")))?;
    let Nd::Map(m) = c else {
        return Err(bad(format!("the components of {old} are not a map")));
    };
    m.retain(|(k, _)| KEEP.contains(&k.as_str()));
    if m.len() != KEEP.len() {
        return Err(bad(format!("{old} has {} of the {} components a marker keeps", m.len(), KEEP.len())));
    }
    c.set("AIInfoRef", Nd::Str(local(AI_INFO)));
    c.set(BOARD, board_ref);
    let mut es: Vec<En> = vec![
        En { name: AI_INFO.to_string(), data: info.write()? },
        En { name: AI.to_string(), data: graph(&get(BASE_AI)?.data)? },
        En { name: actor_file(ACTOR), data: a.write()? },
    ];
    es.extend(boards);
    Ok(es)
}

pub fn row(t: &mut By, table: &str) -> Res<()> {
    if rows::find(t, ACTOR).is_some() {
        return Err(bad(format!("{ACTOR} already has a row in {table}")));
    }
    let mut r: Nd = rows::pouch_row(rows::need(t, BASE, table)?, ACTOR);
    if table == ACTOR_INFO {
        r.set(rows::ACTOR_NAME, Nd::Str(ACTOR.to_string()));
    }
    for k in LOOK.iter().chain(&BODY) {
        r.remove(k);
    }
    if r.get(RENDER_HEAP).is_some() {
        r.set(RENDER_HEAP, Nd::I32(0));
    }
    rows::insert(t, r)?;
    Ok(())
}

fn stage_pack(rf: &mut Rf, have: Hv) -> Res<Vec<Ot>> {
    let path: String = pack_of(ACTOR);
    if rf.has(&path)? {
        return Err(bad(format!("the game already has {path}")));
    }
    let z: Vec<u8> = rf.read(&pack_of(BASE))?;
    let base: Vec<En> = sarc::parse(&rf.zs.decompress(&z)?)?;
    let donor: Vec<En> = sarc::parse(&rf.read_zs(&pack_of(BOARD_PACK))?)?;
    let raw: Vec<u8> = sarc::write(&pack(&base, &donor)?)?;
    let id: u32 = crate::flow_locations::dict_id(&z).unwrap_or(PACK_DICT);
    let mut outs: Vec<Ot> = vec![Ot { path, old: 0, new: raw.len(), z: zs::compress_raw(&raw, Some(id))? }];
    for t in [ACTOR_INFO, GAME_ACTOR_INFO] {
        outs.push(edit_zs(rf, have, t, |b| {
            let mut y: By = By::parse(b)?;
            row(&mut y, t)?;
            y.write()
        })?);
    }
    Ok(outs)
}

pub fn staged_maps(rf: &Rf, have: Hv) -> Res<Vec<String>> {
    Ok(crate::difficulty::extras::files(rf)?.into_iter().filter(|f| have(f).is_some()).collect())
}

pub fn stage(rf: &mut Rf, have: Hv, d: &D, seed: &Sf, o: &Po) -> Res<(Vec<Ot>, Tally)> {
    let list: By = By::parse(&crate::difficulty::extras::raw(rf, have, LIST)?.0)?;
    let all: BM<String, Vec<Check>> = checks(d, seed, &list, o, &staged_maps(rf, have)?)?;
    let mut by: BM<&str, Vec<&Check>> = BM::new();
    for c in all.values().flatten() {
        for f in &c.files {
            by.entry(f.as_str()).or_default().push(c);
        }
    }
    let mut outs: Vec<Ot> = stage_pack(rf, have)?;
    let mut exps: BM<String, Vec<Nd>> = BM::new();
    let mut met: BS<&str> = BS::new();
    let mut over: BS<&str> = BS::new();
    let mut flags: BS<String> = FLAGS.iter().map(|f| f.to_string()).collect();
    let mut tags: got::Tags = got::Tags::default();
    let mut t: Tally = Tally::default();
    let params: By = By::parse(&crate::difficulty::extras::raw(rf, have, MAPS)?.0)?;
    let mut added: BM<String, Vec<Nd>> = BM::new();
    let gold: BM<String, Vec<Gold>> = golds(rf, have, &params, &list)?;
    let mut turned: BM<String, BM<u64, u64>> = BM::new();
    for f in gold.keys() {
        by.entry(f.as_str()).or_default();
    }
    for (file, cs) in &by {
        let map: &str = map_of(file);
        let Some(own) = params.root.get(map) else {
            continue;
        };
        let vanilla: usize = signs(own).len();
        let spots: &mut Vec<Nd> = added.entry(map.to_string()).or_default();
        let (raw, id): (Vec<u8>, Option<u32>) = crate::difficulty::extras::raw(rf, have, file)?;
        let mut y: By = By::parse(&raw)?;
        let mut used: BS<u64> = BS::new();
        let mut new: Vec<Nd> = Vec::new();
        let mut watch: got::Watch = got::Watch::new(file);
        for spot in cs {
            let Some((a, c)) = seat(&y, spot) else {
                continue;
            };
            let name: &str = spot.name.as_str();
            if vanilla + spots.len() >= CAP {
                t.capped += 1;
                over.insert(name);
                continue;
            }
            if c.how == How::Got {
                if !watch.add(rf, have, &y, &a, &c, &mut tags)? {
                    continue;
                }
                flags.insert(c.flag.clone());
            }
            let mut h: u64 = fresh(&[&raw], &format!("{ACTOR} {file} {:016x}", c.hash));
            while !used.insert(h) {
                h = fresh(&[&raw], &format!("{ACTOR} {file} {h:016x}"));
            }
            let (m, exp, terms): (Nd, String, Vec<Nd>) = mark(&a, &c, h, &list)?;
            if exps.insert(exp.clone(), terms.clone()).is_some_and(|was| was != terms) {
                return Err(bad(format!("two formulas are named {exp}")));
            }
            spots.push(sign(&m, h, name)?);
            new.push(m);
            met.insert(name);
        }
        t.marks += new.len();
        t.maps += usize::from(!new.is_empty());
        for g in gold.get(*file).into_iter().flatten() {
            let mut h: u64 = fresh(&[&raw], &format!("{GOLD_EXP} {file} {:016x}", g.id));
            while !used.insert(h) {
                h = fresh(&[&raw], &format!("{GOLD_EXP} {file} {h:016x}"));
            }
            let exp: String = format!("{GOLD_EXP}_{:016x}", g.id);
            new.push(marker(&exp, h, g.at));
            exps.insert(exp, gold_formula(&g.flag));
            turned.entry(g.map.clone()).or_default().insert(g.id, h);
            t.golds += 1;
        }
        if new.is_empty() {
            continue;
        }
        outs.extend(watch.finish(rf, &mut y, &raw, &mut tags)?);
        y.root.get_mut("Actors").and_then(Nd::as_arr_mut).ok_or_else(|| bad(format!("{file} has no actors")))?.extend(new);
        let b: Vec<u8> = y.write()?;
        outs.push(Ot { path: file.to_string(), old: raw.len(), new: b.len(), z: zs::compress_raw(&b, id)? });
    }
    for (name, cs) in &all {
        let Some(c) = cs.first() else {
            t.placeless += 1;
            continue;
        };
        if met.contains(name.as_str()) {
            *t.kinds.entry(c.kind).or_default() += 1;
        } else if !over.contains(name.as_str()) {
            *t.silent.entry(c.kind).or_default() += 1;
        }
    }
    added.retain(|_, v| !v.is_empty());
    outs.push(edit_zs(rf, have, MAPS, |raw| {
        let mut y: By = By::parse(raw)?;
        let all: usize = if let Nd::Map(m) = &y.root { m.iter().map(|(_, v)| signs(v).len()).sum() } else { 0 };
        t.left = all.saturating_sub(turn_signs(&mut y, &turned)?);
        add_signs(&mut y, &added)?;
        y.write()
    })?);
    let terms: Vec<(String, Vec<Nd>)> = exps.into_iter().collect();
    outs.push(edit_zs(rf, have, LIST, |raw| {
        let mut y: By = By::parse(raw)?;
        sf::register(&mut y, &flags.iter().map(String::as_str).collect::<Vec<&str>>())?;
        bx::add(&mut y, &terms, EXP)?;
        y.write()
    })?);
    Ok((outs, t))
}
