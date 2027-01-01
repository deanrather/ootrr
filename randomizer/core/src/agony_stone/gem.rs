use std::path::Path as P;

use crate::agony_stone::{credits, FIRST, FLAG, FLAGS, FLAG_3, SECOND, THIRD};
use crate::bfevfl::{Bf, Case as Cs, Cont as Ct, Flow as Fl, Kind as Kd, Val as Vl};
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
use crate::slice::seed_packs::{Kind::Free, Want as Wt};
use crate::staging::Out as Ot;
use crate::zs;

pub const TABLES: [&str; 3] = [ACTOR_INFO, GAME_ACTOR_INFO, POUCH_INFO];
pub const TEXTS: [(&str, &str); 5] = [
    ("Name", "Silver Echo Gem"),
    ("Caption", "Glows dimly near uncollected checks.\nPulses silver when close, and pulses\nfaster when right beside one."),
    ("ShopCaption", "Glows dimly near uncollected checks.\nPulses silver when close, and pulses\nfaster when right beside one."),
    ("GetMessage", "You got the Silver Echo Gem!\nPulses a soft silver near treasure."),
    ("GetCaption", "Glows dimly near uncollected checks.\nPulses silver when close, and pulses\nfaster when right beside one."),
];
pub const TEXTS_3: [(&str, &str); 5] = [
    ("Name", "Golden Echo Gem"),
    ("Caption", "Glows dimly near uncollected checks.\nPulses silver for ordinary checks,\nand bright gold for key items."),
    ("ShopCaption", "Glows dimly near uncollected checks.\nPulses silver for ordinary checks,\nand bright gold for key items."),
    ("GetMessage", "You got the Golden Echo Gem!\nPulses gold near treasure on the hero's path."),
    ("GetCaption", "Glows dimly near uncollected checks.\nPulses silver for ordinary checks,\nand bright gold for key items."),
];
pub const GROUND: &str = "Obj_AgonyStone_Silver";
pub const GROUND_3: &str = "Obj_AgonyStone_Golden";
pub const MADE: [(&str, &str, &[(&str, &str)]); 2] = [(SECOND, GROUND, &TEXTS), (THIRD, GROUND_3, &TEXTS_3)];
const OWNS: &str = "EventQueryCheckIsGet";
const IS_ON: &str = "EventQueryIsGameDataBool";
const WHO: &str = "ActorName";
const SPAWNED: &str = "ready to be spawned beside Link with a test tool";
const FLOWS: &str = "Event/EventFlow";
const FLOW_EXT: &str = ".bfevfl.zs";
const ADD: &str = "EventTriggerAddOrRemovePouchContent";
const NAMES: &str = "EventTriggerSetGameDataString64";
const NUM: &str = "Num";
const BUNDLE: &str = "BundleActor";
const BUNDLE_NUM: &str = "BundleActorNum";
const DEAL: &str = "PouchSpecialDeal";
const NONE_DEAL: &str = "None";
pub const TIER: &str = "Ootrr_AgonyStone_Tier";
pub const PLAIN: &str = "Ootrr_AgonyStone_01";
pub const SHOWN: [(&str, u16); 2] = [("Name", 3), ("Caption", 20)];
pub const SHOP: &str = "ShopCaption";
const LIKE: &str = "CurrentExpansionActor_Arrow";
const TEXT_TABLE: &str = "String64";

fn need_pick(item: &str) -> Res<Pk> {
    pick_of(item).ok_or_else(|| bad(format!("{FIRST} has no pickup to copy")))
}

pub fn wants() -> Res<Vec<Wt>> {
    MADE.iter().map(|(item, pack, _)| Ok(Wt { name: pack.to_string(), pick: need_pick(item)?, kind: Free, spots: vec![SPAWNED.to_string()], named: false })).collect()
}

pub fn names_shown(flag: &str) -> Res<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for (item, _, _) in MADE.iter().filter(|m| credits(m.0).contains(&flag)) {
        let p: Pk = need_pick(item)?;
        out.extend([item.to_string(), p.kit(), p.hang(), p.pack]);
    }
    out.sort();
    out.dedup();
    Ok(out)
}

pub fn pick_of(content: &str) -> Option<Pk> {
    let (item, pack, _): &(&str, &str, &[(&str, &str)]) = MADE.iter().find(|m| m.0 == content)?;
    let mut args: Vec<String> = crate::slice::key_spots::pick(FIRST)?.args;
    args.extend(["--name".to_string(), pack.to_string()]);
    Some(Pk { content: item.to_string(), pack: pack.to_string(), args })
}

pub fn by_pack(pack: &str) -> Option<Pk> {
    MADE.iter().find(|m| m.1 == pack).and_then(|m| pick_of(m.0))
}

pub fn dry(actor: &str) -> &str {
    if credits(actor).is_empty() { actor } else { FIRST }
}

pub fn pack_peer(path: &str) -> Option<String> {
    if crate::agony_stone::area::SIZES.iter().any(|s| path == pack_of(s.name)) {
        return Some(pack_of(crate::agony_stone::area::HOST));
    }
    [SECOND, THIRD].iter().any(|t| path == pack_of(t)).then(|| pack_of(FIRST))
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

pub fn pack(first: &[En], item: &str) -> Res<Vec<En>> {
    let old: String = actor_file(FIRST);
    let mut a: By = byml(first, &old)?;
    let c: &mut Nd = a.root.get_mut(COMPONENTS).ok_or_else(|| bad(format!("{old} has no components")))?;
    let was: String = c.get(POUCH_REF).and_then(Nd::as_str).and_then(norm).ok_or_else(|| bad(format!("{old} has no {POUCH_REF}")))?;
    if c.get(NAME_REF).is_none() {
        return Err(bad(format!("{old} has no {NAME_REF}")));
    }
    c.set(NAME_REF, text(&own_name_ref(item)));
    c.set(POUCH_REF, text(&local(&pouch_file(item))));
    let mut p: By = byml(first, &was)?;
    p.root.set(BUNDLE, text(&crate::bombchu_bag::actor_path(FIRST)));
    p.root.set(BUNDLE_NUM, Nd::I32(1));
    p.root.set("IsBundle", Nd::Bool(true));
    p.root.set(crate::pickup_pack::actor::DEAL_PARAM, Nd::U32(crate::flags::hash_name(NONE_DEAL)));
    let mut out: Vec<En> = first.iter().filter(|e| e.name != old && e.name != was).cloned().collect();
    out.push(En { name: pouch_file(item), data: p.write()? });
    out.push(En { name: actor_file(item), data: a.write()? });
    Ok(out)
}

pub fn row(t: &mut By, table: &str, item: &str) -> Res<()> {
    if rows::find(t, item).is_some() {
        return Err(bad(format!("{item} already has a row in {table}")));
    }
    let mut r: Nd = rows::pouch_row(rows::need(t, FIRST, table)?, item);
    if table == ACTOR_INFO {
        r.set(rows::ACTOR_NAME, text(item));
    }
    if table == POUCH_INFO {
        r.set(BUNDLE, text(&crate::bombchu_bag::actor_path(FIRST)));
        r.set(BUNDLE_NUM, Nd::I32(1));
        r.set(DEAL, text(NONE_DEAL));
    }
    rows::insert(t, r)?;
    Ok(())
}

pub fn tag(kind: u16) -> Tk {
    let mut args: Vec<u8> = (TIER.len() as u16).to_le_bytes().to_vec();
    args.extend(TIER.as_bytes());
    args.extend([0xff, 0xff]);
    Tk::Code { grp: 2, kind, args }
}

pub fn tier_flag(y: &mut By) -> Res<()> {
    let rows: &mut Vec<Nd> = y.root.get_mut("Data").and_then(|d| d.get_mut(TEXT_TABLE)).and_then(Nd::as_arr_mut).ok_or_else(|| bad(format!("the game data list has no {TEXT_TABLE} table")))?;
    let hash = |r: &Nd| -> Option<u32> {
        match r.get("Hash") {
            Some(Nd::U32(h)) => Some(*h),
            _ => None,
        }
    };
    let own: u32 = crate::flags::hash_name(TIER);
    if rows.iter().any(|r| hash(r) == Some(own)) {
        return Err(bad(format!("{TIER} is already in the game data list")));
    }
    let like: u32 = crate::flags::hash_name(LIKE);
    let mut r: Nd = rows.iter().find(|r| hash(r) == Some(like)).cloned().ok_or_else(|| bad(format!("the game data list has no {LIKE}")))?;
    r.set("Hash", Nd::U32(own));
    r.set("DefaultValue", text(PLAIN));
    rows.push(r);
    Ok(())
}

fn show_tier(m: &mut Ms) -> Res<()> {
    if m.find(&format!("{PLAIN}_{}", SHOWN[0].0)).is_some() {
        return Ok(());
    }
    let shop: Vec<Tk> = m.text(&format!("{FIRST}_{}", SHOWN[1].0))?;
    m.put_tokens(&format!("{PLAIN}_{SHOP}"), &shop)?;
    for (k, kind) in SHOWN {
        let own: String = format!("{FIRST}_{k}");
        let was: Vec<Tk> = m.text(&own)?;
        m.put_tokens(&format!("{PLAIN}_{k}"), &was)?;
        m.put_tokens(&own, &[tag(kind)])?;
    }
    Ok(())
}

pub fn say(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<En> = sarc::parse(raw)?;
    let file: &str = crate::bombchu_bag::text::MESSAGES;
    let b: Vec<u8> = sarc::get(&es, file).ok_or_else(|| bad(format!("a message archive has no {file}")))?.data.clone();
    let mut m: Ms = msbt::parse(&b)?;
    for (item, _, texts) in MADE {
        for (k, t) in texts {
            m.put_tokens(&format!("{item}_{k}"), &[Tk::Text(t.to_string())])?;
        }
    }
    show_tier(&mut m)?;
    sarc::set(&mut es, file, m.write()?);
    sarc::write(&es)
}

pub fn stage(rf: &mut Rf, late: &mut Vec<Ot>, work: &P, on: bool) -> Res<()> {
    if !on {
        return Ok(());
    }
    let z: Vec<u8> = rf.read(&pack_of(FIRST))?;
    let first: Vec<En> = sarc::parse(&rf.zs.decompress(&z)?)?;
    let id: u32 = crate::flow_locations::dict_id(&z).unwrap_or(PACK_DICT);
    for (item, _, _) in MADE {
        let path: String = pack_of(item);
        if rf.has(&path)? {
            return Err(bad(format!("the game already has {path}")));
        }
        let raw: Vec<u8> = sarc::write(&pack(&first, item)?)?;
        late.push(Ot { path, old: 0, new: raw.len(), z: zs::compress_raw(&raw, Some(id))? });
    }
    for t in TABLES {
        crate::story_skip::stage_late_file(rf, late, work, t, |b| {
            let mut y: By = By::parse(b)?;
            for (item, _, _) in MADE {
                row(&mut y, t, item)?;
            }
            y.write()
        })?;
    }
    for l in crate::hints::languages(rf)? {
        crate::story_skip::stage_late_file(rf, late, work, &l, say)?;
    }
    Ok(())
}

fn flags_in(c: &Ct) -> &'static [&'static str] {
    let held = |v: &Vl| -> &'static [&'static str] {
        match v {
            Vl::Str(s) | Vl::Actor(s, _) => credits(s),
            _ => &[],
        }
    };
    c.items.iter().map(|(_, v)| held(v)).max_by_key(|x| x.len()).unwrap_or(&[])
}

pub(crate) fn gives(f: &Fl, k: &Kd) -> &'static [&'static str] {
    match k {
        Kd::Sub { params: Some(c), .. } => flags_in(c),
        Kd::Action { actor, act, params: Some(c), .. } => {
            let what: &str = f.actors.get(usize::from(*actor)).and_then(|a| a.actions.get(usize::from(*act))).map_or("", String::as_str);
            let taken: bool = what == ADD && matches!(c.get(NUM), Some(Vl::Int(n)) if *n <= 0);
            if what == NAMES || taken { &[] } else { flags_in(c) }
        }
        _ => &[],
    }
}

fn asked(f: &Fl, k: &Kd) -> Option<&'static str> {
    let Kd::Switch { actor, query, params: Some(c), .. } = k else {
        return None;
    };
    let what: &str = f.actors.get(usize::from(*actor)).and_then(|a| a.queries.get(usize::from(*query))).map_or("", String::as_str);
    match c.get(WHO) {
        Some(Vl::Str(s)) if what == OWNS => credits(s).last().copied(),
        _ => None,
    }
}

pub fn ask_saved(b: &mut Bf) -> Res<usize> {
    let mut n: usize = 0;
    for f in b.flows.iter_mut() {
        let sites: Vec<(usize, &'static str)> = f.events.iter().enumerate().filter_map(|(i, e)| asked(f, &e.kind).map(|x| (i, x))).collect();
        if sites.is_empty() {
            continue;
        }
        let (a, q): (u16, u16) = crate::progressive::ensure(f, HOLDER, IS_ON)?;
        for (i, flag) in sites {
            if let Kd::Switch { actor, query, params, .. } = &mut f.events[i].kind {
                *actor = a;
                *query = q;
                *params = Some(Ct { items: vec![("Index".to_string(), Vl::Int(-1)), ("GameDataName".to_string(), Vl::Str(flag.to_string()))] });
                n += 1;
            }
        }
    }
    Ok(n)
}

pub(crate) fn tiered(f: &Fl) -> bool {
    f.events.iter().any(|e| e.name.starts_with(crate::pickup_tiers::PREFIX) && matches!(&e.kind, Kd::Switch { params: Some(c), .. } if !flags_in(c).is_empty()))
}

pub fn credit_named(b: &mut Bf) -> Res<usize> {
    let mut n: usize = 0;
    for f in b.flows.iter_mut() {
        let sites: Vec<(usize, &'static [&'static str])> = f.events.iter().enumerate().map(|(i, e)| (i, gives(f, &e.kind))).filter(|x| !x.1.is_empty()).collect();
        if sites.is_empty() {
            continue;
        }
        let (a, x): (u16, u16) = action_slot(f, HOLDER, SET)?;
        for (i, flags) in sites {
            let Some(mut set) = crate::pickup_tiers::next_of(&f.events[i].kind) else {
                continue;
            };
            for flag in flags.iter().rev() {
                set = push(f, Kd::Action { next: set, actor: a, act: x, params: Some(set_bool(flag.to_string())) })?;
            }
            if let Kd::Action { next, .. } | Kd::Sub { next, .. } = &mut f.events[i].kind {
                *next = set;
            }
            n += 1;
        }
    }
    Ok(n)
}

fn sets(f: &Fl, k: &Kd) -> Option<usize> {
    let Kd::Action { actor, act, params: Some(c), .. } = k else {
        return None;
    };
    let what: &str = f.actors.get(usize::from(*actor)).and_then(|a| a.actions.get(usize::from(*act))).map_or("", String::as_str);
    match c.get("GameDataName") {
        Some(Vl::Str(s)) if what == SET => FLAGS.iter().position(|x| x == s),
        _ => None,
    }
}

fn set_tier(item: &str) -> Ct {
    Ct { items: vec![("GameDataName".to_string(), Vl::Str(TIER.to_string())), ("Value".to_string(), Vl::Str(item.to_string())), ("Index".to_string(), Vl::Int(-1))] }
}

pub fn name_tier(b: &mut Bf) -> Res<usize> {
    let mut n: usize = 0;
    for f in b.flows.iter_mut() {
        let sites: Vec<(usize, usize)> = f.events.iter().enumerate().filter_map(|(i, e)| sets(f, &e.kind).map(|t| (i, t))).collect();
        if sites.is_empty() {
            continue;
        }
        let (a, x): (u16, u16) = action_slot(f, HOLDER, NAMES)?;
        let (qa, q): (u16, u16) = crate::progressive::ensure(f, HOLDER, IS_ON)?;
        for &(i, tier) in &sites {
            let then: u16 = match &f.events[i].kind {
                Kd::Action { next, .. } => *next,
                _ => continue,
            };
            if sites.iter().any(|s| s.0 == usize::from(then) && s.1 > tier) {
                continue;
            }
            let item: &str = MADE[tier].0;
            let mut to: u16 = push(f, Kd::Action { next: then, actor: a, act: x, params: Some(set_tier(item)) })?;
            if FLAGS[tier] == FLAG {
                let top: Ct = Ct { items: vec![("Index".to_string(), Vl::Int(-1)), ("GameDataName".to_string(), Vl::Str(FLAG_3.to_string()))] };
                to = push(f, Kd::Switch { actor: qa, query: q, cases: vec![Cs { val: 0, ev: then }, Cs { val: 1, ev: to }], params: Some(top) })?;
            }
            if let Kd::Action { next, .. } = &mut f.events[i].kind {
                *next = to;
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

fn credit_flag(b: &mut Bf, path: &str, flag: &str) -> Res<usize> {
    let ns: Vec<String> = names_shown(flag)?;
    match path {
        tg::GET_FILE => tg::hook_get(b, &ns, flag),
        tg::GIVE_FILE => tg::hook_give(b, &ns, flag),
        tg::SHOP_FILE => tg::hook_shop(b, &ns, flag),
        _ => {
            let flow: &str = tg::PICKUPS.iter().copied().find(|f| path == format!("{FLOWS}/{f}{FLOW_EXT}")).ok_or_else(|| bad(format!("{path} is not a shared get flow")))?;
            if b.flows.iter().any(|f| f.name == flow && tiered(f)) {
                return Ok(0);
            }
            tg::hook_pickup(b, flow, &ns, flag)
        }
    }
}

pub fn credit_shared(b: &mut Bf, path: &str) -> Res<usize> {
    let mut n: usize = 0;
    for flag in FLAGS.into_iter().rev() {
        n += credit_flag(b, path, flag)?;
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
            if !ours && !MADE.iter().any(|m| raw.windows(m.0.len()).any(|w| w == m.0.as_bytes())) {
                return Ok(raw.to_vec());
            }
            let mut b: Bf = Bf::parse(raw)?;
            n = credit_named(&mut b)? + ask_saved(&mut b)?;
            if ours {
                n += credit_shared(&mut b, &path)?;
            }
            n += name_tier(&mut b)?;
            if n == 0 {
                return Ok(raw.to_vec());
            }
            b.write()
        })?;
        if n > 0 {
            outs.push(o);
        }
    }
    Ok(outs)
}
