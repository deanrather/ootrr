use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::agony_stone::{FLAG, LABEL};
use crate::ap::export::Detect as De;
use crate::bool_exp::{self as bx, row_hash, tok, OP_AND, OP_BOOL, OP_NOT};
use crate::byml::{Byml as By, Node as Nd};
use crate::catalog::Loc as Lo;
use crate::chest_slot::LIST;
use crate::difficulty::ambush::{actor, fresh, vec3};
use crate::difficulty::enemy_presence::{old_terms, KEY};
use crate::difficulty::saved_flags as sf;
use crate::error::{Error as E, Res};
use crate::flags::hash_name as hn;
use crate::pickup_pack::closure::{actor_file, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO};
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::placement::hash_of;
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
pub const AI: &str = "AI/HidingHoleCover.root.ainb";
pub const AI_INFO: &str = "AI/AIInfo/HidingHoleCover.engine__actor__AIInfo.bgyml";
pub const KEEP: [&str; 4] = ["AIInfoRef", "LODRef", "SystemSetting", "WorldInfoRef"];
const LOOK: [&str; 5] = ["FmdbName", "ModelProjectName", "ModelAabbMax", "ModelAabbMin", "UsePreActorRenderer"];
const RENDER_HEAP: &str = "PreActorRenderInfoHeapSize";
const BODY: [&str; 2] = ["IsRespawn", "MainRigidBodyLayer"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub hash: u64,
    pub files: Vec<String>,
    pub flag: String,
    pub chest: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub chests: usize,
    pub loose: usize,
    pub marks: usize,
    pub maps: usize,
    pub lost: Vec<String>,
}

impl Tally {
    pub fn note(&self) -> String {
        let lost: String = if self.lost.is_empty() { String::new() } else { format!(" Not in the maps, so without a marker: {}.", self.lost.join(", ")) };
        format!(
            "{LABEL}: the second one reacts to {} chests and {} freestanding heart pieces and keys ({} markers in {} map files).{lost}",
            self.chests, self.loose, self.marks, self.maps
        )
    }
}

fn bad(m: String) -> E {
    E::Msg(format!("progressive stone of agony: {m}"))
}

fn is_bool(list: &By, name: &str) -> bool {
    let k: u64 = u64::from(hn(name));
    list.root.get("Data").and_then(|d| d.get("Bool")).and_then(Nd::as_arr).is_some_and(|v| v.iter().any(|r| row_hash(r) == Some(k)))
}

pub fn checks(d: &D, seed: &Sf, list: &By) -> Res<Vec<Check>> {
    let det: De = De::load()?;
    let mut out: Vec<Check> = Vec::new();
    for name in seed.placements.keys() {
        let Some(l) = d.cat.by_name(name) else {
            continue;
        };
        let l: &Lo = l;
        let chest: bool = l.kind == "chest";
        if !chest && !crate::slice::pickups::is_world(l) {
            continue;
        }
        let (flags, _): (BS<String>, BS<String>) = det.of(d, name)?;
        let mut it: std::collections::btree_set::IntoIter<String> = flags.into_iter();
        let (Some(flag), None) = (it.next(), it.next()) else {
            continue;
        };
        if !is_bool(list, &flag) {
            continue;
        }
        for r in &l.refs {
            out.push(Check { name: name.clone(), hash: r.hash, files: r.files.clone(), flag: flag.clone(), chest });
        }
    }
    Ok(out)
}

pub fn formula(got: &str, old: Option<Vec<Nd>>) -> Vec<Nd> {
    let mut v: Vec<Nd> = vec![tok(OP_BOOL, Some(u64::from(hn(FLAG)))), tok(OP_BOOL, Some(u64::from(hn(got)))), tok(OP_NOT, None), tok(OP_AND, None)];
    if let Some(o) = old {
        v.extend(o);
        v.push(tok(OP_AND, None));
    }
    v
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
    let mut m: Nd = actor(ACTOR, hash, at, [0.0; 3]);
    m.remove("Phive");
    m.set(KEY, sf::presence(&name, true, false));
    Ok((m, name, terms))
}

pub fn pack(base: &[En]) -> Res<Vec<En>> {
    let old: String = actor_file(BASE);
    let get = |p: &str| -> Res<&En> { sarc::get(base, p).ok_or_else(|| bad(format!("the {BASE} pack has no {p}"))) };
    let mut a: By = By::parse(&get(&old)?.data)?;
    let c: &mut Nd = a.root.get_mut(COMPONENTS).ok_or_else(|| bad(format!("{old} has no components")))?;
    let Nd::Map(m) = c else {
        return Err(bad(format!("the components of {old} are not a map")));
    };
    m.retain(|(k, _)| KEEP.contains(&k.as_str()));
    if m.len() != KEEP.len() {
        return Err(bad(format!("{old} has {} of the {} components a marker keeps", m.len(), KEEP.len())));
    }
    Ok(vec![get(AI_INFO)?.clone(), get(AI)?.clone(), En { name: actor_file(ACTOR), data: a.write()? }])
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
    let raw: Vec<u8> = sarc::write(&pack(&base)?)?;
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

pub fn stage(rf: &mut Rf, have: Hv, d: &D, seed: &Sf) -> Res<(Vec<Ot>, Tally)> {
    let list: By = By::parse(&crate::difficulty::extras::raw(rf, have, LIST)?.0)?;
    let all: Vec<Check> = checks(d, seed, &list)?;
    let mut by: BM<&str, Vec<&Check>> = BM::new();
    for c in &all {
        for f in &c.files {
            by.entry(f.as_str()).or_default().push(c);
        }
    }
    let mut outs: Vec<Ot> = stage_pack(rf, have)?;
    let mut exps: BM<String, Vec<Nd>> = BM::new();
    let mut met: BS<&str> = BS::new();
    let mut t: Tally = Tally::default();
    for (file, cs) in &by {
        let mut n: usize = 0;
        let o: Ot = edit_zs(rf, have, file, |raw| {
            let mut y: By = By::parse(raw)?;
            let acts: &mut Vec<Nd> = y.root.get_mut("Actors").and_then(Nd::as_arr_mut).ok_or_else(|| bad(format!("{file} has no actors")))?;
            let mut used: BS<u64> = BS::new();
            let mut new: Vec<Nd> = Vec::new();
            for c in cs {
                let Some(a) = acts.iter().find(|a| hash_of(a) == Some(c.hash)) else {
                    continue;
                };
                let mut h: u64 = fresh(&[raw], &format!("{ACTOR} {file} {:016x}", c.hash));
                while !used.insert(h) {
                    h = fresh(&[raw], &format!("{ACTOR} {file} {h:016x}"));
                }
                let (m, name, terms): (Nd, String, Vec<Nd>) = mark(a, c, h, &list)?;
                if exps.insert(name.clone(), terms.clone()).is_some_and(|was| was != terms) {
                    return Err(bad(format!("two formulas are named {name}")));
                }
                new.push(m);
                met.insert(c.name.as_str());
            }
            n = new.len();
            acts.extend(new);
            y.write()
        })?;
        if n > 0 {
            t.marks += n;
            t.maps += 1;
            outs.push(o);
        }
    }
    let kinds: BM<&str, bool> = all.iter().map(|c| (c.name.as_str(), c.chest)).collect();
    t.chests = kinds.iter().filter(|(k, chest)| **chest && met.contains(*k)).count();
    t.loose = kinds.iter().filter(|(k, chest)| !**chest && met.contains(*k)).count();
    t.lost = kinds.keys().filter(|k| !met.contains(*k)).map(|k| k.to_string()).collect();
    let terms: Vec<(String, Vec<Nd>)> = exps.into_iter().collect();
    outs.push(edit_zs(rf, have, LIST, |raw| {
        let mut y: By = By::parse(raw)?;
        sf::register(&mut y, &[FLAG])?;
        bx::add(&mut y, &terms, EXP)?;
        y.write()
    })?);
    Ok((outs, t))
}
