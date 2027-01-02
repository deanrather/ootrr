use std::collections::{BTreeMap as BM, BTreeSet as BS};

use crate::ainb::Ainb;
use crate::ap::saved;
use crate::bfevfl::flow::NONE;
use crate::bfevfl::{idx16, Bf, Cont, Entry as FlowEntry, Flow, Kind as Ev, Val};
use crate::byml::{Byml, Node};
use crate::dungeon_credit::{action_slot, push, set_bool, sound, talk, DROP, HOLDER, SET, TALK, TALKER};
use crate::dungeon_grant::{merge, OURS, ROOT_ENTRY};
use crate::dungeon_text::{FILE, FILE_ID};
use crate::error::{Error as E, Res};
use crate::flags_build::LIST_PATH;
use crate::hints::languages;
use crate::msbt::{self, Msbt};
use crate::npc_hints::layout;
use crate::placement::hash_of;
use crate::progressive::{add_rows, Size, ANALYZED_TABLE, BIG_FLOW, SETTING_TABLE, SMALL_FLOW};
use crate::progressive_compasses::{area_of_item, area_of_tag, AreaItem, AREAS};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::settings::seed::SeedFile;
use crate::slice::data::Data;
use crate::slice::edit::Edited;
use crate::slice::support::{Keep, Plan};
use crate::staging::Out;

pub const ENTRY_PREFIX: &str = "Success_Area";
const MAP_CAPTION: &str = "Clears the clouds and reveals these lands. Pair with the Compass to mark treasure.";
const COMPASS_CAPTION: &str = "Reveals remaining treasure. Fades if none is obtainable yet.";
const DUNGEON_COMPASS_CAP: &str = "Item_Dungeon_Compass_GetCaption";
const READ_FLAG: &str = "HoldGameDataGetBoolSimple";
const FLAG_NAME: &str = "GameDataNameBool";
pub const OWLS: [(&str, &str, &str); 2] = [
    ("Logic/HyruleField_Child_Prefab_445a.logic.module.ainb", "IsVisitLocation.GerudoValley", "HavePlayedEvent.Dm_HrlField_0040"),
    ("Logic/HyruleField_Child_Prefab_b9db.logic.module.ainb", "IsVisitLocation.LakeHylia", "HavePlayedEvent.Dm_HrlField_0050"),
];

pub fn caption(a: &AreaItem) -> String {
    layout(if a.map { MAP_CAPTION } else { COMPASS_CAPTION }, "")
}

fn found(a: &AreaItem) -> String {
    format!("You found the {} for {}!", a.kind(), a.place)
}

pub fn area_line(a: &AreaItem) -> String {
    layout(&found(a), "")
}

fn message(a: &AreaItem) -> String {
    layout(&format!("{}|{}", found(a), if a.map { MAP_CAPTION } else { COMPASS_CAPTION }), "")
}

pub fn sources() -> Vec<String> {
    OWLS.iter().map(|(p, _, _)| p.to_string()).collect()
}

pub fn area_label(tag: &str) -> String {
    format!("{OURS}Area{tag}")
}

pub fn area_message_id(tag: &str) -> String {
    format!("{FILE_ID}:{}", area_label(tag))
}

pub fn area_entry_name(tag: &str) -> String {
    format!("{ENTRY_PREFIX}{tag}")
}

pub fn area_event_name(tag: &str, size: Size) -> String {
    let s: &str = match size {
        Size::Small => "Small",
        Size::Big => "Big",
    };
    format!("{OURS}Area{tag}_{s}")
}

pub fn patch_owl(a: &mut Ainb, visit: &str, played: &str) -> Res<()> {
    let at: Vec<usize> = a.find_els(READ_FLAG).into_iter().filter(|&i| a.in_str(i, FLAG_NAME) == Some(visit)).collect();
    let [i] = at[..] else {
        return Err(E::Msg(format!("enhanced maps: {} nodes read {visit} where one was expected", at.len())));
    };
    let _: bool = a.force_str(i, FLAG_NAME, played)?;
    Ok(())
}

pub fn stage_owls(rf: &mut Romfs, more: &mut Vec<Out>, on: bool) -> Res<()> {
    if !on {
        return Ok(());
    }
    for (path, visit, played) in OWLS {
        if more.iter().any(|o| o.path == path) {
            return Err(E::Msg(format!("enhanced maps: {path} was already edited")));
        }
        more.push(crate::medal_gate::module(rf, path, |a| patch_owl(a, visit, played))?);
    }
    Ok(())
}

pub fn stage_flags(rf: &mut Romfs, more: &mut Vec<Out>, p: &Plan) -> Res<()> {
    if !p.compasses {
        return Ok(());
    }
    let default: bool = p.keys.map == Keep::Start;
    let pairs: Vec<(String, bool)> = AREAS.iter().map(|a| (a.flag.to_string(), default)).collect();
    merge(rf, more, LIST_PATH, |raw: &[u8]| {
        let mut y: Byml = Byml::parse(raw)?;
        let _: usize = saved::add_bools_with(&mut y, &pairs)?;
        y.write()
    })
}

fn msbt_of(es: &[Entry], n: &str) -> Res<Msbt> {
    let e: &Entry = sarc::get(es, n).ok_or_else(|| E::Msg(format!("enhanced maps: language archive has no {n}")))?;
    msbt::parse(&e.data)
}

pub fn text_file(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let mut get: Msbt = msbt_of(&es, FILE)?;
    for a in &AREAS {
        get.put_markup(&area_label(a.tag), &message(a))?;
    }
    let cap: String = layout(COMPASS_CAPTION, "");
    let page: &str = crate::npc_hints::PAGE;
    for d in crate::slice::dungeon_items::MAP_DUNGEONS {
        let lbl: String = format!("{OURS}Compass_{d}");
        if let Ok(toks) = get.text(&lbl) {
            let line: String = msbt::to_markup(&toks);
            if !line.contains(page) {
                get.put_markup(&lbl, &format!("{line}{page}{cap}"))?;
            }
        }
    }
    sarc::set(&mut es, FILE, get.write()?);
    let pouch_path: &str = crate::triforce_look::POUCH_MSG;
    if sarc::get(&es, pouch_path).is_some() {
        let mut pouch: Msbt = msbt_of(&es, pouch_path)?;
        if pouch.raw(DUNGEON_COMPASS_CAP).is_some() {
            pouch.put_markup(DUNGEON_COMPASS_CAP, &cap)?;
        }
        for d in crate::slice::dungeon_items::MAP_DUNGEONS {
            let lbl: String = format!("Obj_Compass_{d}_GetCaption");
            if pouch.raw(&lbl).is_some() {
                pouch.put_markup(&lbl, &cap)?;
            }
        }
        sarc::set(&mut es, pouch_path, pouch.write()?);
    }
    sarc::write(&es)
}

pub fn stage_text(rf: &mut Romfs, more: &mut Vec<Out>, on: bool) -> Res<()> {
    if !on {
        return Ok(());
    }
    for l in languages(rf)? {
        merge(rf, more, &l, text_file)?;
    }
    Ok(())
}

pub fn grants(d: &Data, seed: &SeedFile) -> Res<BM<u64, &'static str>> {
    let mut out: BM<u64, &'static str> = BM::new();
    for (loc, item) in &seed.placements {
        let Some(a) = area_of_item(item) else {
            continue;
        };
        let Some(c) = d.cat.by_name(loc).filter(|c| c.kind == "chest") else {
            continue;
        };
        if loc == crate::slice::treasure::LOC || c.refs.iter().any(|r| d.events.keep.contains(&r.hash)) {
            continue;
        }
        for x in &c.refs {
            out.insert(x.hash, a.tag);
        }
    }
    Ok(out)
}

fn text<'a>(n: &'a Node, k: &str) -> &'a str {
    n.get(k).and_then(|v| v.as_str()).unwrap_or("")
}

pub fn mark(y: &mut Byml, g: &BM<u64, &'static str>, used: &mut BS<&'static str>, hit: &mut BS<u64>) -> Res<usize> {
    let Some(list) = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()) else {
        return Ok(0);
    };
    let mut n: usize = 0;
    for a in list.iter_mut() {
        let Some((h, tag)) = hash_of(a).and_then(|h| g.get(&h).map(|t| (h, *t))) else {
            continue;
        };
        let size: Size = Size::of_gyaml(text(a, "Gyaml"));
        let Some(dy) = a.get_mut("Dynamic").filter(|d| d.get(DROP).is_some()) else {
            continue;
        };
        let want: &str = area_of_tag(tag).map_or("", |a| a.actor());
        let got: &str = text(dy, DROP);
        if got != want {
            return Err(E::Msg(format!("enhanced maps: chest {h} holds {got} where {want} was expected")));
        }
        dy.set("GetEventName", Node::Str(area_event_name(tag, size)));
        used.insert(tag);
        hit.insert(h);
        n += 1;
    }
    Ok(n)
}

pub fn apply(file: &str, raw: &[u8], prev: Option<Edited>, g: &BM<u64, &'static str>, used: &mut BS<&'static str>, hit: &mut BS<u64>) -> Res<Option<Edited>> {
    if g.is_empty() {
        return Ok(prev);
    }
    let mut y: Byml = match &prev {
        Some(e) => Byml::parse(&e.bytes)?,
        None => Byml::parse(raw)?,
    };
    if mark(&mut y, g, used, hit)? == 0 {
        return Ok(prev);
    }
    let bytes: Vec<u8> = y.write()?;
    Ok(Some(match prev {
        Some(mut e) => {
            e.bytes = bytes;
            e
        }
        None => Edited { file: file.to_string(), old_len: raw.len(), bytes, hits: Vec::new(), used: Vec::new(), hearts: Vec::new(), wraps: Vec::new(), touched: Vec::new() },
    }))
}

pub fn all_found(g: &BM<u64, &'static str>, hit: &BS<u64>) -> Res<()> {
    match g.keys().find(|h| !hit.contains(h)) {
        Some(h) => Err(E::Msg(format!("chest {h} that holds a regional Map or Compass was not found in the scenes, the game files differ"))),
        None => Ok(()),
    }
}

fn give(next: u16, actor: &str) -> Ev {
    let c: Cont = Cont {
        items: vec![
            ("ContentName".to_string(), Val::Str(actor.to_string())),
            ("IsMiniGame".to_string(), Val::Bool(0)),
        ],
    };
    Ev::Sub { next, params: Some(c), flow: String::new(), entry: ROOT_ENTRY.to_string() }
}

pub fn credit(f: &mut Flow, a: &AreaItem) -> Res<()> {
    let name: String = area_entry_name(a.tag);
    if f.entries.iter().any(|e| e.name == name) {
        return Ok(());
    }
    let pad: u16 = f
        .entries
        .iter()
        .find(|e| e.name == ROOT_ENTRY)
        .map(|e| e.pad)
        .ok_or(E::Format("enhanced maps: chest flow has no Success_ entry"))?;
    let (h, set): (u16, u16) = action_slot(f, HOLDER, SET)?;
    let (t, say): (u16, u16) = action_slot(f, TALKER, TALK)?;
    let main: u16 = idx16(f.events.len())?;
    let mut sub: u16 = main;
    for flag in a.sets() {
        sub += 1;
        push(f, Ev::Action { next: sub, actor: h, act: set, params: Some(set_bool(flag)) })?;
    }
    push(f, give(sub + 1, a.actor()))?;
    push(f, Ev::Action { next: NONE, actor: t, act: say, params: Some(talk(area_message_id(a.tag))) })?;
    f.entries.push(FlowEntry { name, subs: vec![sub], vars: Vec::new(), main, pad });
    Ok(())
}

fn flow_file(raw: &[u8], used: &BS<&'static str>) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    let f: &mut Flow = b.flows.first_mut().ok_or(E::Format("enhanced maps: chest flow file has no flow"))?;
    for tag in used {
        let a: &AreaItem = area_of_tag(tag).ok_or_else(|| E::Msg(format!("enhanced maps: unknown area tag {tag}")))?;
        credit(f, a)?;
    }
    if let Some(m) = sound(f).first() {
        return Err(E::Msg(format!("enhanced maps: chest flow broken after the region entries, {m}")));
    }
    b.write_checked()
}

pub fn stage_chests(rf: &mut Romfs, outs: &mut Vec<Out>, used: &BS<&'static str>) -> Res<()> {
    if used.is_empty() {
        return Ok(());
    }
    merge(rf, outs, BIG_FLOW, |raw: &[u8]| flow_file(raw, used))?;
    merge(rf, outs, SMALL_FLOW, |raw: &[u8]| flow_file(raw, used))?;
    for table in [SETTING_TABLE, ANALYZED_TABLE] {
        let analyzed: bool = table == ANALYZED_TABLE;
        merge(rf, outs, table, |raw: &[u8]| {
            let mut y: Byml = Byml::parse(raw)?;
            for size in [Size::Small, Size::Big] {
                let rows: Vec<(String, Option<String>)> =
                    used.iter().map(|t| (area_event_name(t, size), if analyzed { None } else { Some(area_entry_name(t)) })).collect();
                add_rows(&mut y, size.template(), &rows)?;
            }
            y.write()
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon_packs::{Kind as Pk, Pack};
    use crate::dungeon_text::{place_label, PLACES};
    use crate::slice::dungeon_items::MAP_DUNGEONS;
    use std::path::PathBuf as PB;

    fn real() -> Option<Romfs> {
        let r: String = std::env::var("OOTRR_ROMFS").ok()?;
        let p: PB = PB::from(r);
        p.exists().then(|| Romfs::open(&p).unwrap())
    }

    fn boxes(m: &Msbt, label: &str) -> Vec<String> {
        let t: String = msbt::to_markup(&m.text(label).unwrap());
        let out: Vec<String> = t.split(crate::npc_hints::PAGE).map(|p| p.to_string()).collect();
        for p in &out {
            let lines: Vec<&str> = p.split('\n').collect();
            assert!(lines.len() <= crate::npc_hints::LINES && lines.iter().all(|l| crate::npc_hints::visible(l) <= crate::npc_hints::WIDTH), "{label}: {p}");
        }
        out.iter().map(|p| p.replace('\n', " ")).collect()
    }

    fn packs() -> BS<Pack> {
        AREAS.iter().map(|a| Pack { kind: Pk::AreaItem, dungeon: a.tag }).collect()
    }

    fn sets_from(f: &Flow, first: u16) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut at: u16 = first;
        while let Some(Ev::Action { next, params: Some(c), .. }) = f.events.get(at as usize).map(|e| &e.kind) {
            let Some(Val::Str(s)) = c.items.iter().find(|(k, _)| k == "GameDataName").map(|(_, v)| v) else { break };
            out.push(s.clone());
            at = *next;
        }
        out
    }

    #[test]
    fn feat_real_romfs_every_region_message_fits_its_boxes() {
        let Some(mut rf) = real() else {
            return;
        };
        let l: String = languages(&mut rf).unwrap().into_iter().find(|l| l.contains("USen")).unwrap();
        let raw: Vec<u8> = rf.read_zs(&l).unwrap();
        let es: Vec<Entry> = sarc::parse(&text_file(&raw).unwrap()).unwrap();
        let get: Msbt = msbt_of(&es, FILE).unwrap();
        let pouch: Msbt = msbt_of(&es, crate::triforce_look::POUCH_MSG).unwrap();
        assert_eq!(boxes(&pouch, DUNGEON_COMPASS_CAP), [COMPASS_CAPTION]);
        let places: Msbt = msbt_of(&es, PLACES).unwrap();
        assert!(MAP_DUNGEONS.iter().all(|d| places.text(place_label(d)).is_ok()));
        let sold: Vec<Entry> = sarc::parse(&crate::dungeon_packs::text_file(&raw, &packs(), true, None).unwrap()).unwrap();
        let names: Msbt = msbt_of(&sold, crate::triforce_look::POUCH_MSG).unwrap();
        for a in &AREAS {
            let cap: &str = if a.map { MAP_CAPTION } else { COMPASS_CAPTION };
            assert_eq!(boxes(&get, &area_label(a.tag)), [found(a), cap.to_string()], "{}", a.tag);
            let own: String = Pack { kind: Pk::AreaItem, dungeon: a.tag }.name();
            assert_eq!(boxes(&names, &format!("{own}_GetMessage")), [found(a)]);
            for label in [format!("{own}_GetCaption"), crate::shelf::text::caption(&own)] {
                assert_eq!(boxes(&names, &label), [cap], "{label}");
            }
        }
    }

    #[test]
    fn feat_real_romfs_chests_gifts_and_shops_set_the_region_flag_and_clear_only_that_regions_fog() {
        let Some(mut rf) = real() else {
            return;
        };
        for path in [SMALL_FLOW, BIG_FLOW] {
            let mut bf: Bf = Bf::parse(&rf.read_zs(path).unwrap()).unwrap();
            let f: &mut Flow = bf.flows.first_mut().unwrap();
            for a in &AREAS {
                credit(f, a).unwrap();
                let at: u16 = f.entries.iter().find(|e| e.name == area_entry_name(a.tag)).unwrap().main;
                assert_eq!(sets_from(f, at), a.sets(), "{}", a.tag);
                let gift: u16 = crate::gift_keys::credit(f, crate::gift_keys::Item::AreaItem(a.tag), a.tag, NONE).unwrap();
                assert_eq!(sets_from(f, gift), a.sets(), "{}", a.tag);
                let pack: u16 = crate::dungeon_packs::credit(f, Pack { kind: Pk::AreaItem, dungeon: a.tag }, NONE).unwrap();
                let got: BS<String> = sets_from(f, pack).into_iter().collect();
                assert_eq!(got, a.sets().into_iter().collect::<BS<String>>(), "{}", a.tag);
            }
            assert!(sound(f).is_empty());
            assert!(bf.write_checked().is_ok());
        }
        let shop: Vec<u8> = rf.read_zs(crate::dungeon_packs::SHOP_FLOW).unwrap();
        assert!(Bf::parse(&crate::dungeon_packs::shop_file(&shop, &packs()).unwrap()).is_ok());
    }

    #[test]
    fn feat_real_romfs_the_two_field_owls_no_longer_ask_whether_their_area_was_visited() {
        let Some(mut rf) = real() else {
            return;
        };
        let mut off: Vec<Out> = Vec::new();
        stage_owls(&mut rf, &mut off, false).unwrap();
        assert!(off.is_empty());
        let mut on: Vec<Out> = Vec::new();
        stage_owls(&mut rf, &mut on, true).unwrap();
        assert_eq!(on.len(), OWLS.len());
        for (o, (path, visit, played)) in on.iter().zip(OWLS) {
            assert_eq!(o.path, path);
            let was: Ainb = Ainb::parse(&rf.read(path).unwrap()).unwrap();
            let now: Ainb = Ainb::parse(&o.z).unwrap();
            let reads = |a: &Ainb, flag: &str| -> usize { a.find_els(READ_FLAG).into_iter().filter(|&i| a.in_str(i, FLAG_NAME) == Some(flag)).count() };
            assert_eq!((reads(&was, visit), reads(&now, visit)), (1, 0), "{path}");
            assert_eq!(reads(&now, played), reads(&was, played) + 1, "{path}");
            assert_eq!(was.els.len(), now.els.len(), "{path}");
            let event: &str = played.trim_start_matches("HavePlayedEvent.");
            assert!(now.find_els("HoldGameDataHavePlayedEvent").into_iter().any(|i| now.in_str(i, "EventName") == Some(event)), "{path} does not already stop on {event}");
        }
    }
}
