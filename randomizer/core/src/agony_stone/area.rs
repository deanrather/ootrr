use std::collections::{BTreeMap as BM, BTreeSet as BS};
use std::path::Path as P;

use crate::agony_stone::mark;
use crate::agony_stone::spots::{self, Check, Density as De, How, Kind, KINDS, Tracked};
use crate::agony_stone::worn::pick;
use crate::agony_stone::{got, FLAG, LABEL};
use crate::ainb::build::Spec as Sp;
use crate::ainb::{audit, graft, retitle, Ainb as Ai};
use crate::ap::saved::row_with;
use crate::bool_exp::{self as bx, tok, OP_AND, OP_BOOL, OP_NOT};
use crate::byml::{Byml as By, Node as Nd};
use crate::chest_slot::LIST;
use crate::custom_enemies::kit::Graph as Gr;
use crate::difficulty::ambush::{fresh, vec3};
use crate::difficulty::enemy_presence::{terms, KEY};
use crate::difficulty::extras;
use crate::difficulty::saved_flags as sf;
use crate::enemy_rando::gate_lock::map_of;
use crate::error::{Error as E, Res};
use crate::flags::hash_name as hn;
use crate::pickup_pack::closure::{actor_file, local, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO, HEAP};
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::placement::hash_of;
use crate::progression_places::Opts as Po;
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry as En};
use crate::settings::seed::SeedFile as Sf;
use crate::slice::data::Data as D;
use crate::slice::skull_day::FLAG as NIGHT_ONLY;
use crate::staging::Out as Ot;
use crate::story_skip::stage_late_file as late;
use crate::zs;

pub const BASE: &str = mark::BOARD_PACK;
pub const HEAD: &str = "Obj_Ootrr_AgonyArea_";
pub const EXP: &str = "Ootrr_AgonyArea";
pub const FORCE: &str = "AgonyStone_ForceReact";
pub const ANY_MAP: &str = "Ootrr_Agony_AnyMap";
pub const ANY_NEAR: &str = "Ootrr_Agony_AnyNear";
pub const KEY_NEAR: &str = "Ootrr_Agony_KeyNear";
pub const RINGS: [&str; 3] = [ANY_MAP, ANY_NEAR, KEY_NEAR];
pub const ROOM: f32 = 100.0;
pub const RADII: [(&str, f32); 3] = [("CalcRadius", 600.0), ("LoadRadius", 700.0), ("DisplayRadius", 600.0)];
pub const AWAKE: &str = "IgnoreSystemCullingMgr";
pub const EVERY: &str = "ExecuteEveryFrame";
pub const LOD: &str = "LODRef";
pub const LOD_PACK: &str = "Animal_Kokiri_Insect_A";
pub const LOD_FILE: &str = "Component/LODParam/DisableForbidPushJob_NoCalcSkip.engine__component__LODParam.bgyml";
pub const CLOCK: &str = "QueryTimeDivision";
const AREA_HEAP: i32 = 0x1000;
const NIGHT_HEAP: i32 = 0x1000;
const RESET: &str = "ResetTypeValue";
const TAG: &str = "OOTRRAgonyArea";
const BOOL: usize = 1;
const STR: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub name: &'static str,
    pub density: De,
    pub near: f32,
    pub key: Option<f32>,
    pub night: bool,
}

pub const SIZES: [Size; 12] = [
    Size { name: "Obj_Ootrr_AgonyArea_Dense", density: De::Dense, near: 2.5, key: None, night: false },
    Size { name: "Obj_Ootrr_AgonyArea_Medium", density: De::Medium, near: 5.0, key: None, night: false },
    Size { name: "Obj_Ootrr_AgonyArea_Isolated", density: De::Isolated, near: 10.0, key: None, night: false },
    Size { name: "Obj_Ootrr_AgonyArea_KeyDense", density: De::Dense, near: 2.5, key: Some(6.0), night: false },
    Size { name: "Obj_Ootrr_AgonyArea_KeyMedium", density: De::Medium, near: 5.0, key: Some(9.0), night: false },
    Size { name: "Obj_Ootrr_AgonyArea_KeyIsolated", density: De::Isolated, near: 10.0, key: Some(12.0), night: false },
    Size { name: "Obj_Ootrr_AgonyArea_NightDense", density: De::Dense, near: 2.5, key: None, night: true },
    Size { name: "Obj_Ootrr_AgonyArea_NightMedium", density: De::Medium, near: 5.0, key: None, night: true },
    Size { name: "Obj_Ootrr_AgonyArea_NightIsolated", density: De::Isolated, near: 10.0, key: None, night: true },
    Size { name: "Obj_Ootrr_AgonyArea_NightKeyDense", density: De::Dense, near: 2.5, key: Some(6.0), night: true },
    Size { name: "Obj_Ootrr_AgonyArea_NightKeyMedium", density: De::Medium, near: 5.0, key: Some(9.0), night: true },
    Size { name: "Obj_Ootrr_AgonyArea_NightKeyIsolated", density: De::Isolated, near: 10.0, key: Some(12.0), night: true },
];

impl Size {
    pub fn rings(&self) -> Vec<(f32, &'static str)> {
        let mut v: Vec<(f32, &'static str)> = vec![(ROOM, ANY_MAP), (self.near, ANY_NEAR)];
        v.extend(self.key.map(|r| (r, KEY_NEAR)));
        v
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub placed: usize,
    pub maps: BM<String, usize>,
    pub skipped: BM<Kind, usize>,
    pub unseen: BM<Kind, usize>,
}

fn kinds(n: &BM<Kind, usize>) -> String {
    KINDS.iter().filter_map(|(k, what)| n.get(k).map(|c| format!("{c} {what}"))).collect::<Vec<String>>().join(", ")
}

impl Tally {
    pub fn notes(&self) -> Vec<String> {
        let most: String = self.maps.iter().max_by_key(|x| x.1).map(|(m, n)| format!(" The most on one map is {n}, in {m}.")).unwrap_or_default();
        let mut out: Vec<String> = vec![format!("{LABEL}: {} areas sense the random checks.{most}", self.placed)];
        if !self.skipped.is_empty() {
            out.push(format!("{LABEL}: the gems do not sense {}, which have no spot in a map file or no collected flag.", kinds(&self.skipped)));
        }
        if !self.unseen.is_empty() {
            out.push(format!("{LABEL}: the gems do not sense {}, because the mod cannot tell when they are collected.", kinds(&self.unseen)));
        }
        out
    }
}

pub fn bad(m: String) -> E {
    E::Msg(format!("progressive stone of agony: {m}"))
}

pub fn night_only(source: &Nd) -> bool {
    source.get("Gyaml").and_then(Nd::as_str) == Some(mark::SKULL) && source.get("Dynamic").and_then(|d| d.get(NIGHT_ONLY)) == Some(&Nd::Bool(true))
}

pub fn size_of(key: bool, density: De, night: bool) -> Res<&'static Size> {
    SIZES.iter().find(|s| s.key.is_some() == key && s.density == density && s.night == night).ok_or_else(|| bad(format!("no area is made for {density:?}")))
}

pub fn sources() -> Vec<String> {
    vec![pack_of(LOD_PACK)]
}

fn puts(a: &Ai, on: bool) -> Vec<usize> {
    let value = |i: usize| -> Option<bool> { a.find_in(i, BOOL, "Value").and_then(|g| a.input(BOOL, g)).map(|x| x.val[0] == 1) };
    a.find_els(sf::PUT).into_iter().filter(|i| a.in_str(*i, "GameDataFullName") == Some(FORCE) && value(*i) == Some(on)).collect()
}

pub fn at_plug(n: usize) -> Res<u32> {
    u32::try_from(n).map_err(|_| bad("a graph is too large".to_string()))
}

fn timing(vanilla: &[u8]) -> Res<(Ai, [usize; 4], [usize; 2])> {
    let mut v: Ai = Ai::parse(vanilla)?;
    let ([hot], colds) = (&puts(&v, true)[..], puts(&v, false)) else {
        return Err(bad(format!("the {BASE} graph does not write {FORCE} on just once")));
    };
    let (hit, _): (usize, usize) = v.parent_of(*hot)?;
    let (both, check): (usize, usize) = v.parent_of(hit)?;
    let (split, _): (usize, usize) = v.parent_of(both)?;
    let busy: Vec<usize> = v.params[both].group(2).iter().map(|p| p.a as usize).filter(|k| *k != hit).collect();
    let [body] = busy[..] else {
        return Err(bad(format!("the {BASE} graph runs {} nodes beside its check, not one", busy.len())));
    };
    let (_, hold): (usize, usize) = v.parent_of(body)?;
    let kids: Vec<usize> = v.params[split].group(2).iter().map(|p| p.a as usize).filter(|k| *k != both).collect();
    let [enter, leave] = kids[..] else {
        return Err(bad(format!("the {BASE} graph has {} other branches, not two", kids.len())));
    };
    if !colds.contains(&leave) {
        return Err(bad(format!("the {BASE} graph does not write {FORCE} off when it ends")));
    }
    for p in [check, hold] {
        v.params[both].plugs[p].a = at_plug(enter)?;
    }
    Ok((v, [split, both, enter, leave], [check, hold]))
}

pub fn area_graph(host: &[u8], vanilla: &[u8], size: &Size) -> Res<Vec<u8>> {
    let (name, rings): (&str, Vec<(f32, &str)>) = (size.name, size.rings());
    let (v, ids, [check, hold]): (Ai, [usize; 4], [usize; 2]) = timing(vanilla)?;
    let mut a: Ai = Ai::parse(host)?;
    let made: Vec<usize> = graft(&mut a, &v, &ids, &format!("{TAG}#timing"))?;
    let [split, both, _, leave] = made[..] else {
        return Err(bad("the area graph lost its root".to_string()));
    };
    let (up, last): (usize, usize) = a.parent_of(leave)?;
    let named: usize = a.find_in(leave, STR, "GameDataFullName").ok_or_else(|| bad(format!("the last write of the {BASE} graph names no flag")))?;
    let first: Vec<u8> = a.pool.add(ANY_MAP).to_le_bytes().to_vec();
    a.set_in_val(STR, named, &first)?;
    let mut ends: Vec<usize> = vec![leave];
    let mut sides: Vec<[usize; 2]> = Vec::new();
    let mut idles: Vec<usize> = Vec::new();
    let mut days: Vec<usize> = Vec::new();
    for (_, flag) in &rings {
        let hot: usize = sf::write(&mut a, flag, &format!("{TAG}#in {flag}"), true)?;
        a.set_prop_bool(hot, EVERY, true)?;
        let cold: usize = sf::write(&mut a, flag, &format!("{TAG}#out {flag}"), false)?;
        if *flag != ANY_MAP {
            ends.push(sf::write(&mut a, flag, &format!("{TAG}#end {flag}"), false)?);
        }
        if size.night {
            days.push(sf::write(&mut a, flag, &format!("{TAG}#day {flag}"), false)?);
        }
        sides.push([hot, cold]);
    }
    let mut g: Gr = Gr::from_ainb(a);
    for (_, flag) in &rings {
        idles.push(g.dummy(&format!("{TAG}#set {flag}"))?);
    }
    let mut a: Ai = g.set_root(split)?;
    for ((s, idle), (_, flag)) in sides.iter_mut().zip(idles).zip(&rings) {
        let have: usize = sf::read(&mut a, flag, &format!("{TAG}#have {flag}"))?;
        s[0] = pick(&mut a, &format!("area have {flag}"), have, idle, s[0])?;
    }
    let mut g: Gr = Gr::from_ainb(a);
    let link: usize = g.player_pos(&format!("{TAG}#link"))?;
    let me: usize = g.actor_pos(&format!("{TAG}#me"))?;
    let far: usize = g.dist_to_target(&format!("{TAG}#far"), me, (link, 0))?;
    let mut tests: Vec<usize> = Vec::new();
    for ((reach, flag), s) in rings.iter().zip(sides) {
        tests.push(g.less_or_equal_f32(&format!("{TAG}#ring {flag}"), (far, 0), *reach, false, s[0], s[1])?);
    }
    let mut top: usize = g.parallel(&format!("{TAG}#rings"), 0, 0, &tests)?;
    let end: usize = g.parallel(&format!("{TAG}#ends"), 0, 0, &ends)?;
    let idle: usize = g.dummy(&format!("{TAG}#idle"))?;
    let quiet: Option<usize> = if size.night { Some(g.parallel(&format!("{TAG}#days"), 0, 0, &days)?) } else { None };
    let mut a: Ai = g.set_root(split)?;
    if let Some(quiet) = quiet {
        let day: usize = a.add_node(&Sp::query(CLOCK, &format!("{TAG}#clock")).out(BOOL, "IsDayTime").spare(BOOL, "IsNightTime"))?;
        top = pick(&mut a, "area by day", day, quiet, top)?;
    }
    a.params[both].plugs[check].a = at_plug(top)?;
    a.params[both].plugs[hold].a = at_plug(idle)?;
    a.params[up].plugs[last].a = at_plug(end)?;
    retitle(&mut a, &format!("{name}.root"));
    let faults: Vec<String> = audit(&a);
    if !faults.is_empty() {
        return Err(bad(format!("{name} does not check out: {}", faults.join(", "))));
    }
    a.write()
}

pub fn area_pack(base: &[En], donor: &[En], lod: &En, size: &Size) -> Res<Vec<En>> {
    let name: &str = size.name;
    let body: Vec<En> = mark::pack(base, donor)?;
    let old: [String; 3] = [actor_file(mark::ACTOR), mark::AI_INFO.to_string(), mark::AI.to_string()];
    let get = |es: &[En], p: &str| -> Res<Vec<u8>> { sarc::get(es, p).map(|e| e.data.clone()).ok_or_else(|| bad(format!("a pack for {name} has no {p}"))) };
    let info_path: String = format!("AI/AIInfo/{name}.engine__actor__AIInfo.bgyml");
    let mut a: By = By::parse(&get(&body, &old[0])?)?;
    let c: &mut Nd = a.root.get_mut(COMPONENTS).ok_or_else(|| bad(format!("{} has no components", old[0])))?;
    c.set("AIInfoRef", Nd::Str(local(&info_path)));
    c.set(LOD, Nd::Str(local(&lod.name)));
    let mut info: By = By::parse(&get(&body, &old[1])?)?;
    info.root.set("RootAIRef", Nd::Str(format!("Work/AI/Root/{name}.root.ain")));
    let graph: Vec<u8> = area_graph(&get(base, mark::BASE_AI)?, &get(donor, &format!("AI/{BASE}.root.ainb"))?, size)?;
    let mut es: Vec<En> = body.iter().filter(|e| !old.contains(&e.name)).cloned().collect();
    es.push(En { name: actor_file(name), data: a.write()? });
    es.push(En { name: info_path, data: info.write()? });
    es.push(En { name: format!("AI/{name}.root.ainb"), data: graph });
    es.push(lod.clone());
    Ok(es)
}

pub fn more_heap(r: &mut Nd, more: i32, what: &str) -> Res<()> {
    let Some(Nd::I32(n)) = r.get(HEAP).cloned() else {
        return Err(bad(format!("{what} has no {HEAP}")));
    };
    r.set(HEAP, Nd::I32(n + more));
    Ok(())
}

pub fn row(t: &mut By, table: &str, size: &Size) -> Res<()> {
    let name: &str = size.name;
    let mut r: Nd = rows::pouch_row(rows::need(t, mark::ACTOR, table)?, name);
    if table == ACTOR_INFO {
        more_heap(&mut r, if size.night { AREA_HEAP + NIGHT_HEAP } else { AREA_HEAP }, mark::ACTOR)?;
        r.set(rows::ACTOR_NAME, Nd::Str(name.to_string()));
        for (key, reach) in RADII {
            if !matches!(r.get(key), Some(Nd::F32(_))) {
                return Err(bad(format!("{} has no {key}", mark::ACTOR)));
            }
            r.set(key, Nd::F32(reach));
        }
    } else {
        r.set(AWAKE, Nd::Bool(true));
    }
    rows::insert(t, r)?;
    Ok(())
}

pub fn flags(y: &mut By) -> Res<()> {
    let bools: &mut Vec<Nd> = y.root.get_mut("Data").and_then(|d| d.get_mut("Bool")).and_then(Nd::as_arr_mut).ok_or_else(|| bad("the game data list has no Bool table".to_string()))?;
    let like: Nd = bools.iter().find(|r| bx::row_hash(r) == Some(u64::from(hn(FORCE)))).and_then(|r| r.get(RESET)).cloned().ok_or_else(|| bad(format!("the game data list has no {FORCE}")))?;
    for n in RINGS {
        if bools.iter().any(|r| bx::row_hash(r) == Some(u64::from(hn(n)))) {
            return Err(bad(format!("{n} is already in the game data list")));
        }
        let mut r: Nd = row_with(n, false);
        r.set(RESET, like.clone());
        r.set("SaveFileIndex", Nd::I32(-1));
        bools.push(r);
    }
    Ok(())
}

pub fn formula(got: &str, own: Option<Vec<Nd>>) -> Vec<Nd> {
    let mut v: Vec<Nd> = vec![tok(OP_BOOL, Some(u64::from(hn(FLAG)))), tok(OP_BOOL, Some(u64::from(hn(got)))), tok(OP_NOT, None), tok(OP_AND, None)];
    if let Some(o) = own {
        v.extend(o);
        v.push(tok(OP_AND, None));
    }
    v
}

pub fn area(source: &Nd, c: &Check, hash: u64, list: &By) -> Res<(Nd, String, Vec<Nd>)> {
    let at: [f32; 3] = vec3(source, "Translate").ok_or_else(|| bad(format!("{} has no position", c.name)))?;
    let (name, all): (String, Vec<Nd>) = match source.get(KEY) {
        None => (format!("{EXP}_{:016x}", c.hash), formula(&c.flag, None)),
        Some(p) => {
            let (old, own): (String, Vec<Nd>) = terms(list, p)?;
            (format!("{EXP}_{:016x}_And_{old}", c.hash), formula(&c.flag, Some(own)))
        }
    };
    let mut n: Nd = mark::marker(&name, hash, at);
    n.set("Gyaml", Nd::Str(size_of(c.key, c.density, night_only(source))?.name.to_string()));
    Ok((n, name, all))
}

fn stage_packs(rf: &mut Rf, outs: &mut Vec<Ot>, work: &P) -> Res<()> {
    let z: Vec<u8> = rf.read(&pack_of(mark::BASE))?;
    let base: Vec<En> = sarc::parse(&rf.zs.decompress(&z)?)?;
    let donor: Vec<En> = sarc::parse(&rf.read_zs(&pack_of(BASE))?)?;
    let awake: Vec<En> = sarc::parse(&rf.read_zs(&pack_of(LOD_PACK))?)?;
    let lod: &En = sarc::get(&awake, LOD_FILE).ok_or_else(|| bad(format!("{LOD_PACK} has no {LOD_FILE}")))?;
    let id: u32 = crate::flow_locations::dict_id(&z).unwrap_or(PACK_DICT);
    for s in &SIZES {
        let path: String = pack_of(s.name);
        if rf.has(&path)? {
            return Err(bad(format!("the game already has {path}")));
        }
        let raw: Vec<u8> = sarc::write(&area_pack(&base, &donor, lod, s)?)?;
        outs.push(Ot { path, old: 0, new: raw.len(), z: zs::compress_raw(&raw, Some(id))? });
    }
    for t in [ACTOR_INFO, GAME_ACTOR_INFO] {
        late(rf, outs, work, t, |b| {
            let mut y: By = By::parse(b)?;
            for s in &SIZES {
                row(&mut y, t, s)?;
            }
            y.write()
        })?;
    }
    Ok(())
}

pub fn staged_maps(rf: &Rf, have: Hv) -> Res<Vec<String>> {
    Ok(extras::files(rf)?.into_iter().filter(|f| have(f).is_some()).collect())
}

#[derive(Default)]
struct Plan {
    exps: BM<String, Vec<Nd>>,
    flags: BS<String>,
    tags: got::Tags,
    tally: Tally,
}

impl Plan {
    fn place(&mut self, rf: &Rf, have: Hv, raw: &[u8], file: &str, cs: &[&Check], list: &By) -> Res<(Vec<u8>, Vec<Ot>)> {
        let mut y: By = By::parse(raw)?;
        let mut used: BS<u64> = BS::new();
        let mut new: Vec<Nd> = Vec::new();
        let mut watch: got::Watch = got::Watch::new(file);
        for c in cs {
            let source: Nd = spots::source(&y, c).ok_or_else(|| bad(format!("{} has no actor in {file}", c.name)))?;
            if c.how == How::Got {
                if !watch.add(rf, have, &y, &source, c, &mut self.tags)? {
                    *self.tally.unseen.entry(c.kind).or_default() += 1;
                    continue;
                }
                self.flags.insert(c.flag.clone());
            }
            let mut h: u64 = fresh(&[raw], &format!("{EXP} {file} {:016x}", c.hash));
            while !used.insert(h) {
                h = fresh(&[raw], &format!("{EXP} {file} {h:016x}"));
            }
            let (n, exp, all): (Nd, String, Vec<Nd>) = area(&source, c, h, list)?;
            if self.exps.insert(exp.clone(), all.clone()).is_some_and(|was| was != all) {
                return Err(bad(format!("two formulas are named {exp}")));
            }
            new.push(n);
        }
        self.tally.placed += new.len();
        *self.tally.maps.entry(map_of(file).to_string()).or_default() += new.len();
        let list: &mut Vec<Nd> = y.root.get_mut("Actors").and_then(Nd::as_arr_mut).ok_or_else(|| bad(format!("{file} has no actors")))?;
        if let Some(n) = new.iter().find(|n| list.iter().any(|x| hash_of(x) == hash_of(n))) {
            return Err(bad(format!("{file} already uses the ID {:?} of an area", hash_of(n))));
        }
        list.extend(new);
        let extra: Vec<Ot> = watch.finish(rf, &mut y, raw, &mut self.tags)?;
        Ok((y.write()?, extra))
    }
}

pub fn tracked(rf: &mut Rf, have: Hv, d: &D, seed: &Sf, o: &Po) -> Res<(Tracked, By)> {
    let list: By = By::parse(&extras::raw(rf, have, LIST)?.0)?;
    let staged: Vec<String> = staged_maps(rf, have)?;
    let t: Tracked = spots::tracked(d, seed, &list, o, &staged, |f| By::parse(&extras::raw(rf, have, f)?.0))?;
    Ok((t, list))
}

pub fn stage(rf: &mut Rf, outs: &mut Vec<Ot>, work: &P, d: &D, seed: &Sf, o: &Po) -> Res<Tally> {
    let (t, list): (Tracked, By) = crate::staging::with_staged(work, |have| tracked(rf, have, d, seed, o))?;
    stage_packs(rf, outs, work)?;
    let mut by: BM<&str, Vec<&Check>> = BM::new();
    for c in &t.checks {
        for f in &c.files {
            by.entry(f.as_str()).or_default().push(c);
        }
    }
    let game: Rf = rf.again()?;
    let mut unseen: BM<Kind, usize> = BM::new();
    for (kind, _) in &t.unseen {
        *unseen.entry(*kind).or_default() += 1;
    }
    let mut plan: Plan = Plan { tally: Tally { skipped: t.skipped.clone(), unseen, ..Tally::default() }, ..Plan::default() };
    for (file, cs) in &by {
        let mut extra: Vec<Ot> = Vec::new();
        late(rf, outs, work, file, |raw| {
            let (b, more): (Vec<u8>, Vec<Ot>) = crate::staging::with_staged(work, |have| plan.place(&game, have, raw, file, cs, &list))?;
            extra = more;
            Ok(b)
        })?;
        outs.extend(extra);
    }
    let named: Vec<(String, Vec<Nd>)> = plan.exps.into_iter().collect();
    let saved: Vec<&str> = plan.flags.iter().map(String::as_str).collect();
    late(rf, outs, work, LIST, |raw| {
        let mut y: By = By::parse(raw)?;
        flags(&mut y)?;
        sf::register(&mut y, &saved)?;
        bx::add(&mut y, &named, EXP)?;
        y.write()
    })?;
    Ok(plan.tally)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;

    fn game() -> Option<Rf> {
        let r: PB = ootrr_game::test_romfs::path();
        if r.join("Pack").join("ZsDic.pack.zs").is_file() {
            return Some(Rf::open(&r).unwrap());
        }
        eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
        None
    }

    fn entries(rf: &mut Rf, name: &str) -> Vec<En> {
        sarc::parse(&rf.read_zs(&pack_of(name)).unwrap()).unwrap()
    }

    #[test]
    fn agony_stone_areas_have_the_ring_sizes_of_the_spec() {
        let got: Vec<(&str, Vec<f32>)> = SIZES.iter().map(|s| (s.name.strip_prefix(HEAD).unwrap(), s.rings().iter().map(|r| r.0).collect())).collect();
        let want: Vec<(&str, Vec<f32>)> = vec![
            ("Dense", vec![100.0, 2.5]),
            ("Medium", vec![100.0, 5.0]),
            ("Isolated", vec![100.0, 10.0]),
            ("KeyDense", vec![100.0, 2.5, 6.0]),
            ("KeyMedium", vec![100.0, 5.0, 9.0]),
            ("KeyIsolated", vec![100.0, 10.0, 12.0]),
            ("NightDense", vec![100.0, 2.5]),
            ("NightMedium", vec![100.0, 5.0]),
            ("NightIsolated", vec![100.0, 10.0]),
            ("NightKeyDense", vec![100.0, 2.5, 6.0]),
            ("NightKeyMedium", vec![100.0, 5.0, 9.0]),
            ("NightKeyIsolated", vec![100.0, 10.0, 12.0]),
        ];
        assert_eq!(got, want);
        for s in &SIZES {
            assert_eq!(s.night, s.name.contains("_Night"));
            assert_eq!(size_of(s.key.is_some(), s.density, s.night).unwrap(), s);
        }
    }

    #[test]
    fn agony_stone_areas_stay_awake_across_the_whole_map() {
        let Some(mut rf) = game() else {
            return;
        };
        let mut info: By = By::parse(&rf.read_zs(ACTOR_INFO).unwrap()).unwrap();
        let mut rules: By = By::parse(&rf.read_zs(GAME_ACTOR_INFO).unwrap()).unwrap();
        for (t, y) in [(ACTOR_INFO, &mut info), (GAME_ACTOR_INFO, &mut rules)] {
            mark::row(y, t).unwrap();
            for s in &SIZES {
                row(y, t, s).unwrap();
            }
        }
        for s in &SIZES {
            let r: &Nd = info.root.as_arr().unwrap().iter().find(|r| rows::id(r) == Some(s.name)).unwrap();
            for (k, reach) in RADII {
                assert_eq!(r.get(k), Some(&Nd::F32(reach)), "{} {k}", s.name);
                assert!(reach > 5.0 * ROOM);
            }
            let g: &Nd = rules.root.as_arr().unwrap().iter().find(|r| rows::id(r) == Some(s.name)).unwrap();
            assert_eq!(g.get(AWAKE), Some(&Nd::Bool(true)));
        }
    }

    #[test]
    fn agony_stone_areas_never_have_their_work_put_off() {
        let Some(mut rf) = game() else {
            return;
        };
        let (base, donor, awake): (Vec<En>, Vec<En>, Vec<En>) = (entries(&mut rf, mark::BASE), entries(&mut rf, BASE), entries(&mut rf, LOD_PACK));
        let lod: &En = sarc::get(&awake, LOD_FILE).unwrap();
        let rules: By = By::parse(&lod.data).unwrap();
        assert_eq!(rules.root.get("ForbidPushJobDistance"), Some(&Nd::F32(0.0)));
        assert_eq!(rules.root.get("AlwaysForbidPushJob"), Some(&Nd::Bool(false)));
        for s in &SIZES {
            let es: Vec<En> = area_pack(&base, &donor, lod, s).unwrap();
            let a: By = By::parse(&sarc::get(&es, &actor_file(s.name)).unwrap().data).unwrap();
            assert_eq!(a.root.get(COMPONENTS).and_then(|c| c.get(LOD)).and_then(Nd::as_str), Some(local(LOD_FILE).as_str()), "{}", s.name);
            assert_eq!(sarc::get(&es, LOD_FILE).unwrap().data, lod.data);
        }
    }

    #[test]
    fn agony_stone_area_checks_each_flag_before_it_writes_and_clears_it_on_leaving() {
        let Some(mut rf) = game() else {
            return;
        };
        let (base, donor, awake): (Vec<En>, Vec<En>, Vec<En>) = (entries(&mut rf, mark::BASE), entries(&mut rf, BASE), entries(&mut rf, LOD_PACK));
        let lod: &En = sarc::get(&awake, LOD_FILE).unwrap();
        for s in &SIZES {
            let es: Vec<En> = area_pack(&base, &donor, lod, s).unwrap();
            let a: Ai = Ai::parse(&sarc::get(&es, &format!("AI/{}.root.ainb", s.name)).unwrap().data).unwrap();
            assert!(audit(&a).is_empty());
            assert!(puts(&a, true).is_empty() && puts(&a, false).is_empty(), "{} still writes the vanilla flag", s.name);
            assert_eq!(a.find_els("SelectorMathLessOrEqualF32").len(), s.rings().len());
            let mut ends: BS<usize> = BS::new();
            for (reach, want) in s.rings() {
                let all: Vec<usize> = a.find_els(sf::PUT).into_iter().filter(|i| a.in_str(*i, "GameDataFullName") == Some(want)).collect();
                assert_eq!(all.len(), if s.night { 4 } else { 3 }, "{} {want}", s.name);
                let hot: Vec<usize> = all.iter().copied().filter(|i| a.prop_bool(*i, EVERY) == Some(true)).collect();
                assert_eq!(hot.len(), 1);
                let (guard, _): (usize, usize) = a.parent_of(hot[0]).unwrap();
                let get: usize = usize::try_from(a.input(BOOL, a.find_in(guard, BOOL, "Input").unwrap()).unwrap().src).unwrap();
                assert_eq!(a.in_str(get, "GameDataFullName"), Some(want));
                let (ring, _): (usize, usize) = a.parent_of(guard).unwrap();
                assert_eq!(a.input(2, a.find_in(ring, 2, "F32Base").unwrap()).unwrap().val[..4], reach.to_le_bytes());
                assert_eq!(a.prop_bool(ring, "SelectChildOnEnterOnly"), Some(false));
                assert_eq!(a.prop_bool(ring, "NoChangeWhenChildIsBusy"), Some(false));
                let off = |i: &usize| -> bool { a.input(BOOL, a.find_in(*i, BOOL, "Value").unwrap()).unwrap().val[0] == 0 };
                let kids: Vec<usize> = a.params[ring].group(2).iter().map(|p| p.a as usize).collect();
                assert!(kids[0] == guard && all.contains(&kids[1]) && off(&kids[1]), "{} {want} is not cleared outside its ring", s.name);
                let end: Vec<usize> = all.iter().copied().filter(|i| *i != hot[0] && *i != kids[1]).collect();
                assert!(end.iter().all(off));
                ends.extend(end.iter().map(|i| a.parent_of(*i).unwrap().0));
            }
            assert_eq!(ends.len(), if s.night { 2 } else { 1 });
        }
    }

    fn clock(a: &Ai) -> (usize, usize) {
        let [q] = a.find_els(CLOCK)[..] else {
            panic!("the graph does not ask the clock just once");
        };
        let reads = |i: &usize| -> bool { a.find_in(*i, BOOL, "Input").and_then(|g| a.input(BOOL, g)).is_some_and(|x| usize::try_from(x.src) == Ok(q) && x.plug == 0) };
        let gates: Vec<usize> = (0..a.els.len()).filter(reads).collect();
        let [gate] = gates[..] else {
            panic!("{} nodes read the first output of the clock", gates.len());
        };
        (q, gate)
    }

    fn shape(a: &Ai, i: usize) -> Vec<(usize, usize, String, u32, Vec<u8>)> {
        a.slots(i).iter().enumerate().flat_map(|(n, v)| v.iter().map(move |x| (n, x.k, x.name.to_string(), x.flags, x.val.clone()))).collect()
    }

    fn below(a: &Ai, from: usize) -> BS<usize> {
        let mut seen: BS<usize> = BS::new();
        let mut next: Vec<usize> = vec![from];
        while let Some(i) = next.pop() {
            if seen.insert(i) {
                next.extend(a.params[i].group(2).iter().map(|p| p.a as usize));
            }
        }
        seen
    }

    fn written(a: &Ai, at: &BS<usize>, on: bool) -> BS<String> {
        let value = |i: usize| -> bool { a.input(BOOL, a.find_in(i, BOOL, "Value").unwrap()).unwrap().val[0] == 1 };
        a.find_els(sf::PUT).into_iter().filter(|i| at.contains(i) && value(*i) == on).map(|i| a.in_str(i, "GameDataFullName").unwrap().to_string()).collect()
    }

    #[test]
    fn agony_stone_night_areas_ask_the_clock_of_a_gold_skulltula_before_they_light_up() {
        let Some(mut rf) = game() else {
            return;
        };
        let skull: Ai = Ai::parse(&sarc::get(&entries(&mut rf, mark::SKULL), "AI/Enemy_Skulltula_Gold.utility.root.ainb").unwrap().data).unwrap();
        let theirs: usize = clock(&skull).0;
        let (base, donor, awake): (Vec<En>, Vec<En>, Vec<En>) = (entries(&mut rf, mark::BASE), entries(&mut rf, BASE), entries(&mut rf, LOD_PACK));
        let lod: &En = sarc::get(&awake, LOD_FILE).unwrap();
        for s in &SIZES {
            let es: Vec<En> = area_pack(&base, &donor, lod, s).unwrap();
            let a: Ai = Ai::parse(&sarc::get(&es, &format!("AI/{}.root.ainb", s.name)).unwrap().data).unwrap();
            assert_eq!(audit(&a), Vec::<String>::new(), "{}", s.name);
            if !s.night {
                assert!(a.find_els(CLOCK).is_empty(), "{} asks the clock", s.name);
                continue;
            }
            let (ours, gate): (usize, usize) = clock(&a);
            assert_eq!(shape(&a, ours), shape(&skull, theirs), "{}", s.name);
            assert_eq!(a.prop_bool(gate, "IsNoSelectWhenChildBusy"), Some(false));
            let kids: Vec<usize> = a.params[gate].group(2).iter().map(|p| p.a as usize).collect();
            let [day, night] = kids[..] else {
                panic!("{} has {} branches at its clock", s.name, kids.len());
            };
            let rings: BS<String> = s.rings().iter().map(|r| r.1.to_string()).collect();
            let (by_day, at_night): (BS<usize>, BS<usize>) = (below(&a, day), below(&a, night));
            assert_eq!((written(&a, &by_day, true), written(&a, &by_day, false)), (BS::new(), rings.clone()), "{}", s.name);
            assert_eq!((written(&a, &at_night, true), written(&a, &at_night, false)), (rings.clone(), rings), "{}", s.name);
            let rest: BS<usize> = (0..a.els.len()).filter(|i| !at_night.contains(i)).collect();
            assert!(written(&a, &rest, true).is_empty(), "{} lights up without asking the clock", s.name);
        }
    }

    #[test]
    fn agony_stone_night_areas_go_only_to_night_only_gold_skulltulas() {
        let list: By = By { root: Nd::Map(Vec::new()), version: 7, big: false };
        let c: Check = Check { name: "A".to_string(), hash: 1, files: Vec::new(), flag: "Got".to_string(), kind: Kind::Skulltula, how: How::Game, key: true, density: De::Medium };
        let pack = |gyaml: &str, night: Option<bool>| -> String {
            let mut n: Nd = crate::difficulty::ambush::actor(gyaml, 1, [1.0, 2.0, 3.0], [0.0; 3]);
            if let Some(v) = night {
                n.set("Dynamic", Nd::Map(vec![(NIGHT_ONLY.to_string(), Nd::Bool(v))]));
            }
            area(&n, &c, 2, &list).unwrap().0.get("Gyaml").and_then(Nd::as_str).unwrap().to_string()
        };
        assert_eq!(pack(mark::SKULL, Some(true)), "Obj_Ootrr_AgonyArea_NightKeyMedium");
        for (gyaml, night) in [(mark::SKULL, Some(false)), (mark::SKULL, None), ("Enemy_Guay", Some(true))] {
            assert_eq!(pack(gyaml, night), "Obj_Ootrr_AgonyArea_KeyMedium", "{gyaml}");
        }
    }

    #[test]
    fn agony_stone_area_waits_for_the_silver_gem_the_check_and_its_source() {
        let b = |n: &str| -> Nd { tok(OP_BOOL, Some(u64::from(hn(n)))) };
        assert_eq!(formula("Got", None), [b(FLAG), b("Got"), tok(OP_NOT, None), tok(OP_AND, None)]);
        let night: Vec<Nd> = vec![b("Night")];
        assert_eq!(formula("Got", Some(night)), [b(FLAG), b("Got"), tok(OP_NOT, None), tok(OP_AND, None), b("Night"), tok(OP_AND, None)]);
    }

    #[test]
    fn agony_stone_area_notes_count_areas_and_name_what_is_left_out() {
        let t: Tally = Tally { placed: 7, maps: BM::from([("A".to_string(), 5), ("B".to_string(), 2)]), skipped: BM::from([(Kind::Chest, 3)]), unseen: BM::from([(Kind::Loose, 1)]) };
        let n: Vec<String> = t.notes();
        assert!(n[0].contains("7 areas") && n[0].contains("5, in A"));
        assert!(n[1].contains("3 chests") && n[2].contains("1 loose pickups"));
        assert!(n.iter().all(|x| !x.contains(';')));
    }
}
