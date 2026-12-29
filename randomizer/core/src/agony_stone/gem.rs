use std::path::Path as P;

use crate::agony_stone::{FIRST, FLAG, MODE, SECOND, WAS};
use crate::bfevfl::{Bf, Cont as Ct, Flow as Fl, Kind as Kd, Val as Vl};
use crate::byml::{Byml as By, Node as Nd};
use crate::dungeon_credit::{action_slot, push, set_bool, HOLDER, SET};
use crate::error::{Error as E, Res};
use crate::frost::trigger as tg;
use crate::msbt::{self, Msbt as Ms, Tok as Tk};
use crate::pickup_pack::actor::{own_name_ref, pouch_file, NAME_REF, POUCH_REF};
use crate::pickup_pack::closure::{actor_file, local, norm, COMPONENTS};
use crate::pickup_pack::rows::{self, ACTOR_INFO, GAME_ACTOR_INFO, POUCH_INFO};
use crate::pickup_pack::{pack_of, PACK_DICT};
use crate::qol::{edit_zs, Have as Hv};
use crate::romfs::Romfs as Rf;
use crate::sarc::{self, Entry as En};
use crate::slice::key_spots::Pick as Pk;
use crate::staging::Out as Ot;
use crate::zs;

pub const TABLES: [&str; 3] = [ACTOR_INFO, GAME_ACTOR_INFO, POUCH_INFO];
pub const TEXTS: [(&str, &str); 5] = [
    ("Name", "Treasure Echo Gem"),
    ("Caption", "Reacts near key items you have not collected yet."),
    ("ShopCaption", "Reacts near key items you have not collected yet."),
    ("GetMessage", "You got the Treasure Echo Gem!\nSelect it in the menu to discover Treasure instead of Skulltulas."),
    ("GetCaption", "You upgraded your Echo Gem! Unequip and\nre-equip it to switch between Skulltulas and key items."),
];
pub const GROUND: &str = "Obj_AgonyStone_Treasure";
const FLOWS: &str = "Event/EventFlow";
const FLOW_EXT: &str = ".bfevfl.zs";
const ADD: &str = "EventTriggerAddOrRemovePouchContent";
const NAMES: &str = "EventTriggerSetGameDataString64";
const NUM: &str = "Num";
const BUNDLE: &str = "BundleActor";
const BUNDLE_NUM: &str = "BundleActorNum";
const DEAL: &str = "PouchSpecialDeal";
const NONE_DEAL: &str = "None";

pub fn pick() -> Option<Pk> {
    let first: Pk = crate::slice::key_spots::pick(FIRST)?;
    Some(Pk { content: SECOND.to_string(), pack: GROUND.to_string(), args: first.args })
}

pub fn pick_of(content: &str) -> Option<Pk> {
    if content == SECOND { pick() } else { None }
}

pub fn by_pack(pack: &str) -> Option<Pk> {
    if pack == GROUND { pick() } else { None }
}

pub fn dry(actor: &str) -> &str {
    if actor == SECOND { FIRST } else { actor }
}

pub fn pack_peer(path: &str) -> Option<String> {
    [(SECOND, FIRST), (crate::agony_stone::mark::ACTOR, crate::agony_stone::mark::BASE)].iter().find(|x| path == pack_of(x.0)).map(|x| pack_of(x.1))
}

fn bad(m: String) -> E {
    E::Msg(format!("progressive stone of agony: {m}"))
}

fn text(x: &str) -> Nd {
    Nd::Str(x.to_string())
}

fn byml(es: &[En], path: &str) -> Res<By> {
    let e: &En = sarc::get(es, path).ok_or_else(|| bad(format!("the {FIRST} pack has no {path}")))?;
    By::parse(&e.data)
}

pub fn pack(first: &[En]) -> Res<Vec<En>> {
    let old: String = actor_file(FIRST);
    let mut a: By = byml(first, &old)?;
    let c: &mut Nd = a.root.get_mut(COMPONENTS).ok_or_else(|| bad(format!("{old} has no components")))?;
    let was: String = c.get(POUCH_REF).and_then(Nd::as_str).and_then(norm).ok_or_else(|| bad(format!("{old} has no {POUCH_REF}")))?;
    if c.get(NAME_REF).is_none() {
        return Err(bad(format!("{old} has no {NAME_REF}")));
    }
    c.set(NAME_REF, text(&own_name_ref(SECOND)));
    c.set(POUCH_REF, text(&local(&pouch_file(SECOND))));
    let mut p: By = byml(first, &was)?;
    p.root.set(BUNDLE, text(&crate::bombchu_bag::actor_path(FIRST)));
    p.root.set(BUNDLE_NUM, Nd::I32(1));
    p.root.set("IsBundle", Nd::Bool(true));
    p.root.set(crate::pickup_pack::actor::DEAL_PARAM, Nd::U32(crate::flags::hash_name(NONE_DEAL)));
    let mut out: Vec<En> = first.iter().filter(|e| e.name != old && e.name != was).cloned().collect();
    out.push(En { name: pouch_file(SECOND), data: p.write()? });
    out.push(En { name: actor_file(SECOND), data: a.write()? });
    Ok(out)
}

pub fn row(t: &mut By, table: &str) -> Res<()> {
    if rows::find(t, SECOND).is_some() {
        return Err(bad(format!("{SECOND} already has a row in {table}")));
    }
    let mut r: Nd = rows::pouch_row(rows::need(t, FIRST, table)?, SECOND);
    if table == ACTOR_INFO {
        r.set(rows::ACTOR_NAME, text(SECOND));
    }
    if table == POUCH_INFO {
        r.set(BUNDLE, text(&crate::bombchu_bag::actor_path(FIRST)));
        r.set(BUNDLE_NUM, Nd::I32(1));
        r.set(DEAL, text(NONE_DEAL));
    }
    rows::insert(t, r)?;
    Ok(())
}

pub fn say(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<En> = sarc::parse(raw)?;
    let file: &str = crate::bombchu_bag::text::MESSAGES;
    let b: Vec<u8> = sarc::get(&es, file).ok_or_else(|| bad(format!("a message archive has no {file}")))?.data.clone();
    let mut m: Ms = msbt::parse(&b)?;
    for (k, t) in TEXTS {
        m.put_tokens(&format!("{SECOND}_{k}"), &[Tk::Text(t.to_string())])?;
    }
    sarc::set(&mut es, file, m.write()?);
    sarc::write(&es)
}

pub fn stage(rf: &mut Rf, late: &mut Vec<Ot>, work: &P, on: bool) -> Res<()> {
    if !on {
        return Ok(());
    }
    let path: String = pack_of(SECOND);
    if rf.has(&path)? {
        return Err(bad(format!("the game already has {path}")));
    }
    let z: Vec<u8> = rf.read(&pack_of(FIRST))?;
    let first: Vec<En> = sarc::parse(&rf.zs.decompress(&z)?)?;
    let raw: Vec<u8> = sarc::write(&pack(&first)?)?;
    let id: u32 = crate::flow_locations::dict_id(&z).unwrap_or(PACK_DICT);
    late.push(Ot { path, old: 0, new: raw.len(), z: zs::compress_raw(&raw, Some(id))? });
    for t in TABLES {
        crate::story_skip::stage_late_file(rf, late, work, t, |b| {
            let mut y: By = By::parse(b)?;
            row(&mut y, t)?;
            y.write()
        })?;
    }
    for l in crate::hints::languages(rf)? {
        crate::story_skip::stage_late_file(rf, late, work, &l, say)?;
    }
    Ok(())
}

fn names(c: &Ct) -> bool {
    c.items.iter().any(|(_, v)| matches!(v, Vl::Str(s) | Vl::Actor(s, _) if s == SECOND))
}

pub(crate) fn gives(f: &Fl, k: &Kd) -> bool {
    match k {
        Kd::Sub { params: Some(c), .. } => names(c),
        Kd::Action { actor, act, params: Some(c), .. } => {
            let what: &str = f.actors.get(usize::from(*actor)).and_then(|a| a.actions.get(usize::from(*act))).map_or("", String::as_str);
            let taken: bool = what == ADD && matches!(c.get(NUM), Some(Vl::Int(n)) if *n <= 0);
            names(c) && what != NAMES && !taken
        }
        _ => false,
    }
}

pub fn credit_named(b: &mut Bf) -> Res<usize> {
    let mut n: usize = 0;
    for f in b.flows.iter_mut() {
        let sites: Vec<usize> = (0..f.events.len()).filter(|i| gives(f, &f.events[*i].kind)).collect();
        if sites.is_empty() {
            continue;
        }
        let (a, x): (u16, u16) = action_slot(f, HOLDER, SET)?;
        for i in sites {
            let Some(then) = crate::pickup_tiers::next_of(&f.events[i].kind) else {
                continue;
            };
            let set: u16 = push(f, Kd::Action { next: then, actor: a, act: x, params: Some(set_bool(FLAG.to_string())) })?;
            if let Kd::Action { next, .. } | Kd::Sub { next, .. } = &mut f.events[i].kind {
                *next = set;
            }
            n += 1;
        }
    }
    Ok(n)
}

pub fn shared() -> Vec<String> {
    let mut out: Vec<String> = [tg::GET_FILE, tg::GIVE_FILE, tg::SHOP_FILE].iter().map(|s| s.to_string()).collect();
    out.extend(tg::PICKUPS.iter().map(|f| format!("{FLOWS}/{f}{FLOW_EXT}")));
    out
}

pub fn credit_shared(b: &mut Bf, path: &str) -> Res<usize> {
    let ns: [String; 1] = [SECOND.to_string()];
    match path {
        tg::GET_FILE => tg::hook_get(b, &ns, FLAG),
        tg::GIVE_FILE => tg::hook_give(b, &ns, FLAG),
        tg::SHOP_FILE => tg::hook_shop(b, &ns, FLAG),
        _ => {
            let flow: &str = tg::PICKUPS.iter().copied().find(|f| path == format!("{FLOWS}/{f}{FLOW_EXT}")).ok_or_else(|| bad(format!("{path} is not a shared get flow")))?;
            tg::hook_pickup(b, flow, &ns, FLAG)
        }
    }
}

pub fn sets(k: &Kd, flag: &str) -> bool {
    matches!(k, Kd::Action { params: Some(c), .. } if *c == set_bool(flag.to_string()))
}

pub fn start_treasure(b: &mut Bf) -> Res<usize> {
    let mut n: usize = 0;
    for f in b.flows.iter_mut() {
        let sites: Vec<usize> = (0..f.events.len()).filter(|i| sets(&f.events[*i].kind, FLAG)).collect();
        if sites.is_empty() {
            continue;
        }
        let (qa, qq): (u16, u16) = crate::start_state::query_slot(f, HOLDER, "EventQueryIsGameDataBool")?;
        for i in sites {
            let Kd::Action { next: then, actor, act, .. } = f.events[i].kind else {
                continue;
            };
            let done: bool = f.events.get(usize::from(then)).is_some_and(|e| {
                sets(&e.kind, MODE)
                    || matches!(&e.kind, Kd::Switch { params: Some(p), .. } if p.items.iter().any(|(_, v)| matches!(v, Vl::Str(s) if s == WAS)))
            });
            if done {
                continue;
            }
            let mode: u16 = push(f, Kd::Action { next: then, actor, act, params: Some(set_bool(MODE.to_string())) })?;
            let mut cases: Vec<crate::bfevfl::Case> = vec![crate::bfevfl::Case { val: 0, ev: mode }];
            if then != crate::bfevfl::flow::NONE {
                cases.push(crate::bfevfl::Case { val: 1, ev: then });
            }
            let c: Ct = Ct { items: vec![("Index".to_string(), Vl::Int(-1)), ("GameDataName".to_string(), Vl::Str(WAS.to_string()))] };
            let ask: u16 = push(f, Kd::Switch { actor: qa, query: qq, cases, params: Some(c) })?;
            if let Kd::Action { next, .. } = &mut f.events[i].kind {
                *next = ask;
            }
            n += 1;
        }
    }
    Ok(n)
}

fn staged_flows(work: &P) -> Res<Vec<String>> {
    let dir: std::path::PathBuf = work.join(FLOWS);
    let mut out: Vec<String> = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    for e in std::fs::read_dir(&dir)? {
        let n: String = e?.file_name().to_string_lossy().into_owned();
        if n.ends_with(FLOW_EXT) {
            out.push(format!("{FLOWS}/{n}"));
        }
    }
    out.sort();
    Ok(out)
}

pub fn credit(rf: &mut Rf, have: Hv, work: &P) -> Res<Vec<Ot>> {
    let common: Vec<String> = shared();
    let mut files: Vec<String> = staged_flows(work)?;
    files.extend(common.iter().cloned());
    files.sort();
    files.dedup();
    let mut outs: Vec<Ot> = Vec::new();
    for path in files {
        let ours: bool = common.contains(&path);
        let mut n: usize = 0;
        let o: Ot = edit_zs(rf, have, &path, |raw| {
            if !ours && !raw.windows(SECOND.len()).any(|w| w == SECOND.as_bytes()) {
                return Ok(raw.to_vec());
            }
            let mut b: Bf = Bf::parse(raw)?;
            n = credit_named(&mut b)?;
            if ours {
                n += credit_shared(&mut b, &path)?;
            }
            if n == 0 {
                return Ok(raw.to_vec());
            }
            start_treasure(&mut b)?;
            b.write()
        })?;
        if n > 0 {
            outs.push(o);
        }
    }
    Ok(outs)
}
