use crate::ap::saved;
use crate::bfevfl::idx16;
use std::collections::{BTreeMap as BM, BTreeSet as BS, HashSet as HS};
use std::sync::OnceLock as Once;

use crate::bfevfl::flow::NONE;
use crate::bfevfl::{Bf, Case, Cont, Entry, Flow, Kind as Ev, Val};
use crate::byml::{Byml, Node};
use crate::dungeon_credit::{action_slot, add_int, flag, push, set_bool, sound, unlisted_subs, DROP, HOLDER, SET};
use crate::dungeon_grant::{merge, OURS, ROOT_ENTRY};
use crate::dungeon_text::NAMES;
use crate::enemy_rando::data::{Silver, SilverHold};
use crate::error::{Error as E, Res};
use crate::gates as gs;
use crate::hints::languages;
use crate::logic_items::{escape, ItemId};
use crate::logic_json::Json as LJ;
use crate::msbt::{self, Msbt};
use crate::placement::hash_of;
use crate::progressive::{add_rows, Size, ANALYZED_TABLE, BIG_FLOW, SETTING_TABLE, SMALL_FLOW};
use crate::romfs::Romfs;
use crate::sarc;
use crate::settings::seed::SeedFile;
use crate::settings::Settings;
use crate::silver_rooms::{self as sr, Mode as RoomMode, SilverRoom};
use crate::slice::data::Data;
use crate::slice::edit::{Edited, Target};
use crate::slice::silver_rooms::Hold;
use crate::slice::support::{Mode, Plan};
use crate::staging::Out;
use crate::world::{LocId, Placement, Spec, World};

pub const SETTING: &str = "shuffle_silver_rupees";
pub const KIND: &str = "SilverRupee";
pub const TOKEN: &str = "Obj_RupeeToken_Silver";
pub const CONTENT: &str = "TBox_Rupee_Green";
pub const ASK: &str = "EventQueryIsGameDataBool";
pub const ENTRY: &str = "Success_Silver_";
pub const NOTE: &str = "Silver rupees are shuffled in the Forest, Fire, Light and Spirit Trials of Ganon's Castle, the Ice Cavern spinning scythe and push block rooms, the Bottom of the Well basement, the Gerudo Training Ground slopes, lava and water rooms, the Shadow Temple scythe shortcut, huge pit and invisible spikes room, and the Spirit Temple child side torch room, sun block room and adult side boulder room. Each room has five Silver Rupee items, found anywhere the seed shuffles: chests, characters, freestanding spots, shops, Gold Skulltulas, breakables and enemies. Each one is held up with its own Silver Rupee line and no other text, adds no rupee, and counts on a saved flag, and the fifth sets the flag that opens the room. The spots where these silver rupees hung hold rupees, and the room's own logic no longer lets its counter set the flag or start the door scene, so picking up the rupees does not open the room and nothing happens on arrival. The counters are removed, except in the two Ice Cavern rooms, the Gerudo Training Ground water room and the Shadow Temple scythe shortcut, where the counter is the gate and stays until the fifth item. The Ice Cavern and Shadow Temple gates light one gem for each Silver Rupee held, and the water room gate stays dark. The slopes room door to the next room in the Gerudo Training Ground stays locked from inside until the fifth item. The Bottom of the Well basement door stays locked from inside until the fifth item as well, and Return with Navi is the way out. The locked doors show their bars, the pause menu counts each room's Silver Rupees, the item looks like a silver rupee, and those gates no longer count the plain rupees. Only partly tested in the game.";
pub const NEEDS_CHESTS: &str = "shuffle_silver_rupees needs shuffle_chests on, because the spots where the 80 silver rupees hung take rupees, and the shuffled chests are what gives them";
pub const NEEDS_NAVI: &str = "shuffle_silver_rupees needs navi_return on, because the Bottom of the Well basement door stays locked from inside until the fifth Silver Rupee item and Return with Navi is the way out";
pub const LEFT: &str = "silver rupee spot is not in the logic world";
pub const COPIES: usize = 5;
pub const TOO_FEW_CHESTS: &str = "shuffle_silver_rupees: too few shuffled chests for the Silver Rupee items";
pub const TOO_FEW_SPOTS: &str = "shuffle_silver_rupees: too few shuffled spots for the Silver Rupee items";
pub const TOO_FEW_JUNK: &str = "shuffle_silver_rupees: too few junk items in the pool for the extra Silver Rupee items";
pub const CUSTOM: &str = "Custom_";
pub const ITEM_HEAD: &str = "Silver Rupee (";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credit {
    pub tag: String,
    pub item: String,
    pub text: String,
    pub got: Vec<String>,
    pub won: Vec<String>,
    pub count: Option<String>,
}

pub type Used = BM<String, Credit>;

impl Credit {
    pub fn of_room(r: &Room) -> Res<Credit> {
        Ok(Credit {
            tag: r.tag.to_string(),
            item: r.item.to_string(),
            text: r.text.to_string(),
            got: r.spare.iter().map(|s| s.to_string()).collect(),
            won: r.solved.iter().map(|s| s.to_string()).collect(),
            count: Some(count_flag(r.tag)?),
        })
    }

    pub fn of_custom(r: &SilverRoom) -> Credit {
        let item: String = custom_item(&r.label);
        Credit { tag: custom_tag(r), text: format!("You found a {item}."), item, got: sr::got_flags(r).to_vec(), won: vec![sr::won_flag(r)], count: None }
    }
}

pub fn custom_tag(r: &SilverRoom) -> String {
    format!("{CUSTOM}{}", r.id)
}

pub fn is_any(item: &str) -> bool {
    is_item(item) || (item.starts_with(ITEM_HEAD) && item.ends_with(')'))
}

pub fn credits(seed: &SeedFile) -> Res<Vec<Credit>> {
    let mut out: Vec<Credit> = rooms()?.iter().map(Credit::of_room).collect::<Res<Vec<Credit>>>()?;
    if seed.placements.values().any(|i| is_any(i) && !is_item(i)) {
        let s: Settings = seed.settings()?.settings;
        out.extend(customs(&s, &sr::load_rooms()?)?.iter().map(Credit::of_custom));
    }
    Ok(out)
}

pub const SPOTS: usize = 5;
pub const SPARES: usize = 4;

#[derive(Debug, PartialEq, Eq)]
pub struct Room {
    pub tag: &'static str,
    pub item: &'static str,
    pub text: &'static str,
    pub files: Vec<&'static str>,
    pub spots: [(&'static str, &'static [u64]); SPOTS],
    pub solved: Vec<&'static str>,
    pub spare: [&'static str; SPARES],
    pub logic: &'static str,
    pub cut: Vec<&'static str>,
    pub request: bool,
    pub hold: Hold,
    pub shutter: Option<&'static str>,
}

fn strs(v: &'static [String]) -> Vec<&'static str> {
    v.iter().map(String::as_str).collect()
}

fn view(s: &'static Silver) -> Res<Room> {
    let bad = |what: &str| -> E { E::Msg(format!("silver: {} should have {what}", s.tag)) };
    let spots: Vec<(&'static str, &'static [u64])> = s.spots.iter().map(|(n, h)| (n.as_str(), h.as_slice())).collect();
    Ok(Room {
        tag: &s.tag,
        item: &s.item,
        text: &s.text,
        files: strs(&s.files),
        spots: spots.try_into().map_err(|_| bad("five spots"))?,
        solved: strs(&s.solved),
        spare: strs(&s.spare).try_into().map_err(|_| bad("four spare flags"))?,
        logic: &s.logic,
        cut: strs(&s.cut),
        request: s.request,
        hold: match &s.hold {
            SilverHold::Game(input) => Hold::Game(input),
            SilverHold::Counter { flag, group } => Hold::Gate(flag, group.as_deref()),
            SilverHold::Lock { logic, input, also, .. } => Hold::Lock(logic, input, strs(also)),
            SilverHold::Net => Hold::Net,
        },
        shutter: match &s.hold {
            SilverHold::Lock { instance, .. } => instance.as_deref(),
            _ => None,
        },
    })
}

fn build() -> Res<Vec<Room>> {
    let mut all: Vec<&'static Silver> = gs::all()?.values().filter_map(|g| g.silver.as_ref()).collect();
    all.sort_by_key(|s| s.order);
    if all.iter().enumerate().any(|(i, s)| usize::from(s.order) != i + 1) {
        return Err(E::Msg("silver: the rooms' order numbers should run 1, 2, 3 and on with no gap".to_string()));
    }
    all.into_iter().map(view).collect()
}

pub fn rooms() -> Res<&'static [Room]> {
    static R: Once<Result<Vec<Room>, String>> = Once::new();
    match R.get_or_init(|| build().map_err(|e| e.to_string())) {
        Ok(r) => Ok(r),
        Err(e) => Err(E::Msg(e.clone())),
    }
}

pub fn mode(s: &Settings, chests: Mode, navi: crate::qol::navi_return::Mode, bad: &mut Vec<String>) -> bool {
    let on: bool = s.flag(SETTING).unwrap_or_else(|e| {
        bad.push(e.to_string());
        false
    });
    if on && chests == Mode::Off {
        bad.push(NEEDS_CHESTS.to_string());
    }
    if on && navi == crate::qol::navi_return::Mode::Off {
        bad.push(NEEDS_NAVI.to_string());
    }
    on
}

pub fn room(tag: &str) -> Option<&'static Room> {
    rooms().unwrap_or_default().iter().find(|r| r.tag == tag)
}

pub fn room_of_item(item: &str) -> Option<&'static Room> {
    rooms().unwrap_or_default().iter().find(|r| r.item == item)
}

pub fn spot(loc: &str) -> Option<(&'static Room, &'static [u64])> {
    rooms().unwrap_or_default().iter().find_map(|r| r.spots.iter().find(|s| s.0 == loc).map(|s| (r, s.1)))
}

pub fn is_spot(loc: &str) -> bool {
    spot(loc).is_some()
}

pub fn is_item(item: &str) -> bool {
    room_of_item(item).is_some()
}

pub fn junk(item: &str) -> Option<&'static str> {
    crate::slice::pickups::world_actor(item).filter(|a| a.starts_with("Obj_Rupee_"))
}

pub fn chest_ok(d: &Data, name: &str) -> bool {
    d.cat.by_name(name).is_some_and(|c| c.kind == "chest" && !c.refs.is_empty() && c.refs.iter().all(|r| !d.events.keep.contains(&r.hash) && crate::special::of(r.hash).is_none()))
        && d.flow.by_name(name).is_none()
        && !crate::slice::pickups::is_held(name)
        && !crate::shops::is_loc(name)
        && crate::slice::dungeon_items::chest_ok(d, name)
}

pub fn at(d: &Data, w: &World, p: &Plan, it: ItemId, l: LocId) -> Option<bool> {
    if !p.silver {
        return None;
    }
    let name: &str = &w.locs[l].name;
    let item: &str = &w.items.names[it];
    if is_spot(name) {
        return Some(junk(item).is_some());
    }
    if is_custom(&p.silver_custom, item) {
        return Some(chest_ok(d, name));
    }
    (is_item(item) && !takes(d, p, name)).then_some(false)
}

fn takes(d: &Data, p: &Plan, name: &str) -> bool {
    let shelf: bool = !crate::shops::is_loc(name) || (p.shops.on() && p.shops.deals());
    home(d, name) && shelf
}

pub fn home(d: &Data, name: &str) -> bool {
    crate::boss_souls::carrier::lost(d, name) || crate::boss_souls::carrier::of(d, name).is_some()
}

pub fn shown(d: &Data, name: &str) -> bool {
    crate::boss_souls::carrier::of(d, name).is_some_and(crate::boss_souls::carrier::shown)
}

pub fn custom_item(label: &str) -> String {
    format!("Silver Rupee ({})", label.trim())
}

pub fn is_custom(rooms: &[SilverRoom], item: &str) -> bool {
    item.strip_prefix("Silver Rupee (").and_then(|x| x.strip_suffix(')')).is_some_and(|l| rooms.iter().any(|r| r.label.trim() == l))
}

fn missing_chest(key: &str, hash: u64) -> E {
    E::Msg(format!("{key}: chest {hash} is not a chest of the catalog"))
}

fn unshuffled_chest(key: &str, loc: &str, why: &str) -> E {
    E::Msg(format!("{key}: target chest {loc} is not shuffled ({why})"))
}

fn gate_opens<'a>(ed: &'a crate::enemy_rando::data::Data, r: &SilverRoom, gate_id: &str, shutter_hash: Option<u64>, lock: Option<&str>) -> Res<&'a crate::enemy_rando::data::Opens> {
    if shutter_hash.is_some() != lock.is_some() {
        return Err(E::Msg(format!("{}: room {} gate {gate_id} mixes a shutter_hash and a missing lock", r.key, r.id)));
    }
    if shutter_hash.is_some() {
        return Err(E::Msg(format!("silver rupees: shuffled room {} opens a door, only chests or barriers are shuffled", r.id)));
    }
    let dg: &crate::enemy_rando::data::Gate = ed.gates.get(gate_id).ok_or_else(|| E::Msg(format!("{}: room {} names unknown gate {gate_id}", r.key, r.id)))?;
    if !sr::gate_matches_map(gate_id, &dg.map, dg.barrier.as_ref().map(|b| b.map.as_str()), &r.map) {
        return Err(E::Msg(format!("{}: room {} in {} cannot target gate {gate_id} on {}", r.key, r.id, r.map, dg.map)));
    }
    if !dg.barrier.as_ref().is_some_and(|b| !b.walls.is_empty()) {
        return Err(E::Msg(format!("{}: room {} gate {gate_id} has no barrier walls", r.key, r.id)));
    }
    let Some(o) = &dg.opens else {
        return Err(E::Msg(format!("{}: room {} gate {gate_id} has no opens logic", r.key, r.id)));
    };
    if o.locations.is_empty() && o.exits.is_empty() && o.entries.is_empty() {
        return Err(E::Msg(format!("{}: room {} gate {gate_id} has empty opens logic", r.key, r.id)));
    }
    Ok(o)
}

pub fn customs(s: &Settings, rooms: &[SilverRoom]) -> Res<Vec<SilverRoom>> {
    let out: Vec<SilverRoom> = sr::active_rooms(s, rooms)?.into_iter().filter(|a| a.mode == RoomMode::Shuffled).map(|a| a.room).collect();
    for r in &out {
        let item: String = custom_item(&r.label);
        if room_of_item(&item).is_some() {
            return Err(E::Msg(format!("{}: {item} is already a vanilla silver rupee room item", r.key)));
        }
    }
    if out.iter().any(|r| matches!(r.target, sr::Target::Chest { .. })) {
        let d: Data = Data::load()?;
        for r in &out {
            if let sr::Target::Chest { chest_hash } = &r.target {
                let loc: &str = chest_loc(&d, *chest_hash).ok_or_else(|| missing_chest(&r.key, *chest_hash))?;
                if let Some(why) = crate::slice::pick::chest_reason(&d, s, loc)? {
                    return Err(unshuffled_chest(&r.key, loc, &why));
                }
            }
        }
    }
    if out.iter().any(|r| matches!(r.target, sr::Target::Gate { .. })) {
        let ed: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data()?;
        for r in &out {
            if let sr::Target::Gate { gate_id, shutter_hash, lock } = &r.target {
                gate_opens(ed, r, gate_id, *shutter_hash, lock.as_deref())?;
            }
        }
    }
    Ok(out)
}

pub fn check_free(d: &Data, w: &World, p: &Plan, free: &[LocId]) -> Res<()> {
    for r in &p.silver_custom {
        if let sr::Target::Chest { chest_hash } = &r.target {
            let loc: &str = chest_loc(d, *chest_hash).ok_or_else(|| missing_chest(&r.key, *chest_hash))?;
            if !w.loc(loc).is_some_and(|l| free.contains(&l)) {
                let why: String = crate::slice::pick::world_chest_reason(d, w, p, loc).unwrap_or_else(|| "not in the picked location pool".to_string());
                return Err(unshuffled_chest(&r.key, loc, &why));
            }
        }
    }
    Ok(())
}

pub fn plan_customs(s: &Settings, on: bool, bad: &mut Vec<String>) -> Vec<SilverRoom> {
    if !on {
        return Vec::new();
    }
    match sr::load_rooms().and_then(|rs| customs(s, &rs)) {
        Ok(v) => v,
        Err(e) => {
            bad.push(e.to_string());
            Vec::new()
        }
    }
}

pub fn custom_note(rooms: &[SilverRoom]) -> Option<String> {
    if rooms.is_empty() {
        return None;
    }
    let names: Vec<String> = rooms.iter().map(|r| custom_item(&r.label)).collect();
    Some(format!("Silver rupees are also shuffled for {} more rooms: {}. Each has {COPIES} items, found only in chests, and the fifth opens the room's prize.", rooms.len(), names.join(", ")))
}

pub fn chest_loc(d: &Data, hash: u64) -> Option<&str> {
    d.cat.locs.iter().find(|l| l.kind == "chest" && l.refs.iter().any(|r| r.hash == hash)).map(|l| l.name.as_str())
}

fn and_rule(files: &mut [LJ], loc: &str, need: &str) -> usize {
    let mut n: usize = 0;
    for f in files.iter_mut() {
        let LJ::Arr(regions) = f else { continue };
        for r in regions.iter_mut() {
            let LJ::Obj(fields) = r else { continue };
            for (k, v) in fields.iter_mut() {
                if k != "locations" {
                    continue;
                }
                let LJ::Obj(locs) = v else { continue };
                for (name, rule) in locs.iter_mut() {
                    if name == loc
                        && let LJ::Str(t) = rule
                    {
                        *t = format!("({t}) and {need}");
                        n += 1;
                    }
                }
            }
        }
    }
    n
}

pub fn patch_logic(d: &Data, s: &mut Spec, rooms: &[SilverRoom]) -> Res<()> {
    let ed: Option<&crate::enemy_rando::data::Data> = if rooms.iter().any(|r| matches!(r.target, sr::Target::Gate { .. })) {
        Some(crate::enemy_rando::data::data()?)
    } else {
        None
    };
    for r in rooms {
        let item: String = custom_item(&r.label);
        if s.items.iter().any(|i| i.name == item) {
            return Err(E::Msg(format!("{}: {item} is already an item of the logic", r.key)));
        }
        s.add_item(&item, true, 0);
        let need: String = format!("({}, {COPIES})", escape(&item));
        match &r.target {
            sr::Target::Chest { chest_hash } => {
                let loc: &str = chest_loc(d, *chest_hash).ok_or_else(|| missing_chest(&r.key, *chest_hash))?;
                if and_rule(&mut s.regions, loc, &need) == 0 {
                    return Err(E::Msg(format!("{}: {loc} is not a location of the logic", r.key)));
                }
            }
            sr::Target::Gate { gate_id, shutter_hash, lock } => {
                let ed: &crate::enemy_rando::data::Data = ed.ok_or_else(|| E::Msg(format!("{}: missing enemy data for {gate_id}", r.key)))?;
                let o: &crate::enemy_rando::data::Opens = gate_opens(ed, r, gate_id, *shutter_hash, lock.as_deref())?;
                let mut exits: Vec<(String, String)> = Vec::new();
                for raw in o.exits.iter().chain(o.entries.iter()) {
                    let (from, to): (&str, &str) = raw.split_once(crate::slice::enemy_rules::ARROW).ok_or_else(|| E::Msg(format!("{}: gate {gate_id} exit {raw} has no arrow", r.key)))?;
                    exits.push((from.to_string(), to.to_string()));
                }
                let age: crate::enemy_rando::data::Age = ed.gates.get(gate_id).map_or(crate::enemy_rando::data::Age::Both, |g| crate::slice::enemy_rules::gate_age(ed, g));
                let term: crate::slice::enemy_rules::Term = crate::slice::enemy_rules::Term { gate: gate_id.clone(), term: need, locations: o.locations.clone(), exits, age };
                crate::slice::enemy_rules::apply(&mut s.regions, &[term])?;
            }
        }
    }
    Ok(())
}

pub fn fits(spots: usize, chests: usize, vanilla: usize, customs: usize) -> Res<()> {
    let own: usize = COPIES * customs;
    if own > chests {
        return Err(E::Msg(format!("{TOO_FEW_CHESTS}: {own} Silver Rupee items need a chest each and these settings shuffle {chests} chests that can hold one. Shuffle more chests or shuffle fewer silver rupee rooms")));
    }
    let want: usize = vanilla + own;
    if want > spots {
        return Err(E::Msg(format!("{TOO_FEW_SPOTS}: {want} Silver Rupee items need a spot each and these settings shuffle {spots} spots that can hold one. Shuffle more spots or shuffle fewer silver rupee rooms")));
    }
    Ok(())
}

pub fn pool(d: &Data, w: &World, p: &Plan, free: &[LocId], base: &mut Placement) -> Res<Vec<String>> {
    if !p.silver || p.silver_custom.is_empty() {
        return Ok(Vec::new());
    }
    let chests: usize = free.iter().filter(|l| chest_ok(d, &w.locs[**l].name)).count();
    let homes: usize = free.iter().filter(|l| takes(d, p, &w.locs[**l].name)).count();
    let vanilla: usize = free.iter().filter_map(|l| base.get(*l)).filter(|i| is_item(&w.items.names[*i])).count();
    fits(homes, chests, vanilla, p.silver_custom.len())?;
    let spots: Vec<LocId> = crate::boss_souls::pool::spots(d, w, free, base);
    let want: usize = COPIES * p.silver_custom.len();
    if spots.len() < want {
        return Err(E::Msg(format!("{TOO_FEW_JUNK}: {want} needed and the pool holds {}", spots.len())));
    }
    let mut at: std::vec::IntoIter<LocId> = spots.into_iter();
    for r in &p.silver_custom {
        let item: String = custom_item(&r.label);
        let it: ItemId = w.item(&item).ok_or_else(|| E::Msg(format!("{item} is not a logic item")))?;
        for _ in 0..COPIES {
            let l: LocId = at.next().ok_or_else(|| E::Msg(TOO_FEW_JUNK.to_string()))?;
            base.put(l, it);
        }
    }
    Ok(vec![format!("Silver rupees: {want} junk items of the pool became the Silver Rupee items of {} more rooms.", p.silver_custom.len())])
}

pub fn select(w: &World, p: &Plan, free: &mut Vec<LocId>, left: &mut BM<String, usize>) -> usize {
    if !p.silver {
        return 0;
    }
    let mut n: usize = 0;
    for r in rooms().unwrap_or_default() {
        for (name, _) in &r.spots {
            n += 1;
            match w.loc(name) {
                Some(x) => free.push(x),
                None => *left.entry(LEFT.to_string()).or_insert(0) += 1,
            }
        }
    }
    n
}

pub fn delta(seed: &SeedFile, item: &str) -> isize {
    -(seed.placements.iter().filter(|(l, i)| is_spot(l) && i.as_str() == item).count() as isize)
}

pub fn targets(loc: &str, item: &str) -> Res<Option<Vec<Target>>> {
    let Some((r, hashes)) = spot(loc) else {
        return Ok(None);
    };
    let new: &str = junk(item).ok_or_else(|| E::Msg(format!("{item} cannot lie at the silver rupee spot {loc}, only rupees can")))?;
    Ok(Some(
        hashes
            .iter()
            .map(|h| Target {
                name: loc.to_string(),
                hash: *h,
                files: r.files.iter().map(|f| f.to_string()).collect(),
                old_item: r.item.to_string(),
                new_item: item.to_string(),
                old_actor: TOKEN.to_string(),
                new_actor: new.to_string(),
                ev: None,
                family: None,
                key: None,
                heart_chest: false,
            })
            .collect(),
    ))
}

pub fn grants(d: &Data, seed: &SeedFile) -> Res<BM<u64, Credit>> {
    let mut out: BM<u64, Credit> = BM::new();
    if !seed.placements.values().any(|i| is_any(i)) {
        return Ok(out);
    }
    let cs: Vec<Credit> = credits(seed)?;
    for (loc, item) in &seed.placements {
        if !is_any(item) {
            continue;
        }
        let c: &Credit = cs.iter().find(|c| &c.item == item).ok_or_else(|| E::Msg(format!("{item} at {loc} is not the item of a silver rupee room these settings shuffle")))?;
        let gives: bool = if is_item(item) { home(d, loc) } else { chest_ok(d, loc) };
        if !gives {
            return Err(E::Msg(format!("{item} at {loc} is at a spot this build cannot give a Silver Rupee from")));
        }
        if !chest_ok(d, loc) {
            continue;
        }
        for x in &d.cat.by_name(loc).ok_or_else(|| E::Msg(format!("{loc} is not in the catalog")))?.refs {
            out.insert(x.hash, c.clone());
        }
    }
    Ok(out)
}

pub fn entry_name(tag: &str) -> String {
    format!("{ENTRY}{tag}")
}

pub fn event_name(tag: &str, size: Size) -> String {
    let s: &str = match size {
        Size::Small => "Small",
        Size::Big => "Big",
    };
    format!("{OURS}Silver_{tag}_{s}")
}

fn text<'a>(n: &'a Node, k: &str) -> &'a str {
    n.get(k).and_then(|v| v.as_str()).unwrap_or("")
}

pub fn trap_hashes(d: &Data, seed: &SeedFile) -> Vec<u64> {
    seed.placements
        .iter()
        .filter(|(_, i)| is_any(i))
        .filter(|(l, _)| chest_ok(d, l))
        .filter_map(|(l, _)| d.cat.by_name(l))
        .filter(|c| c.item == crate::slice::trap_chests::ACTOR)
        .flat_map(|c| c.refs.iter().map(|r| r.hash))
        .collect()
}

pub fn mark(y: &mut Byml, g: &BM<u64, Credit>, used: &mut Used, hit: &mut BS<u64>) -> Res<usize> {
    let traps: Vec<u64> = y
        .root
        .get("Actors")
        .and_then(|a| a.as_arr())
        .map(|l| l.iter().filter(|a| text(a, "Gyaml") == crate::slice::trap_chests::ACTOR).filter_map(hash_of).filter(|h| g.contains_key(h)).collect())
        .unwrap_or_default();
    for h in traps {
        crate::slice::trap_chests::open(y, h, CONTENT)?;
    }
    let Some(list) = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()) else {
        return Ok(0);
    };
    let mut n: usize = 0;
    for a in list.iter_mut() {
        let Some((h, c)) = hash_of(a).and_then(|h| g.get(&h).map(|c| (h, c))) else {
            continue;
        };
        let size: Size = Size::of_gyaml(text(a, "Gyaml"));
        let default: bool = crate::slice::banc::default_drop(h).is_some();
        let Some(dy) = a.get_mut("Dynamic").filter(|d| d.get(DROP).is_some() || default) else {
            continue;
        };
        let own: String = crate::slice::silver_box::name(&c.tag);
        dy.set(DROP, Node::Str(own.clone()));
        if dy.get("Drop__DropActor_Substitute").is_some() {
            dy.set("Drop__DropActor_Substitute", Node::Str(own));
        }
        dy.set("GetEventName", Node::Str(event_name(&c.tag, size)));
        used.insert(c.tag.clone(), c.clone());
        hit.insert(h);
        n += 1;
    }
    Ok(n)
}

pub fn apply(file: &str, raw: &[u8], prev: Option<Edited>, g: &BM<u64, Credit>, used: &mut Used, hit: &mut BS<u64>) -> Res<Option<Edited>> {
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

pub fn all_found(g: &BM<u64, Credit>, hit: &BS<u64>) -> Res<()> {
    match g.keys().find(|h| !hit.contains(h)) {
        Some(h) => Err(E::Msg(format!("chest {h} that holds a Silver Rupee was not found in the scenes, the game files differ"))),
        None => Ok(()),
    }
}

fn ask(name: &str) -> Cont {
    Cont { items: vec![("Index".to_string(), Val::Int(-1)), ("GameDataName".to_string(), Val::Str(name.to_string()))] }
}

fn query_slot(f: &mut Flow, actor: u16) -> Res<u16> {
    let a = f.actors.get_mut(actor as usize).ok_or(E::Format("silver: the flag actor vanished"))?;
    let j: usize = match a.queries.iter().position(|q| q == ASK) {
        Some(j) => j,
        None => {
            a.queries.push(ASK.to_string());
            a.queries.len() - 1
        }
    };
    idx16(j)
}

pub const ADD: &str = "EventTriggerAddOrSubGameDataInt";
pub const COUNTS: [(&str, &str); 5] = [("Forest", "InsideTheDekuTree"), ("Light", "DodongoCavern"), ("IceBlock", "InsideJabuJabuBelly"), ("Well", "IceCavern"), ("GtgSlopes", "FinalBattleField")];
pub const COUNT_MEMBER: &str = "SmallKeyTotalNum";

pub const SAVED: &str = "Ootrr_Silver_";

pub fn is_saved(tag: &str) -> bool {
    COUNTS.iter().all(|c| c.0 != tag)
}

pub fn count_flag(tag: &str) -> Res<String> {
    if let Some((_, d)) = COUNTS.iter().find(|c| c.0 == tag) {
        return Ok(flag(d, COUNT_MEMBER));
    }
    let r: &Room = room(tag).ok_or_else(|| E::Msg(format!("{tag} has no silver rupee count")))?;
    Ok(format!("{SAVED}{}_Count", r.tag))
}

pub fn add_flags(raw: &[u8]) -> Res<Vec<u8>> {
    let own: Vec<&Room> = rooms()?.iter().filter(|r| is_saved(r.tag)).collect();
    let bools: Vec<String> = own.iter().flat_map(|r| r.spare.iter().map(|s| s.to_string())).collect();
    let ints: Vec<String> = own.iter().map(|r| count_flag(r.tag)).collect::<Res<Vec<String>>>()?;
    let mut y: Byml = Byml::parse(raw)?;
    saved::add_bools(&mut y, &bools)?;
    saved::add_ints(&mut y, &ints)?;
    y.write()
}

pub fn credit(f: &mut Flow, r: &Credit) -> Res<()> {
    let name: String = entry_name(&r.tag);
    if f.entries.iter().any(|e| e.name == name) {
        return Ok(());
    }
    let pad: u16 = f.entries.iter().find(|e| e.name == ROOT_ENTRY).map(|e| e.pad).ok_or(E::Format("silver: the chest flow has no Success_ entry"))?;
    let c: Cont = Cont { items: vec![("ContentName".to_string(), Val::Str(crate::slice::silver_box::name(&r.tag))), ("IsMiniGame".to_string(), Val::Bool(0))] };
    let give: u16 = push(f, Ev::Sub { next: NONE, params: Some(c), flow: String::new(), entry: ROOT_ENTRY.to_string() })?;
    let main: u16 = count(f, r, give)?;
    f.entries.push(Entry { name, subs: vec![give], vars: Vec::new(), main, pad });
    Ok(())
}

pub fn count_of(f: &mut Flow, tag: &str, end: u16) -> Res<u16> {
    let r: &Room = room(tag).ok_or_else(|| E::Msg(format!("{tag} is not a silver rupee room")))?;
    count(f, &Credit::of_room(r)?, end)
}

pub fn count(f: &mut Flow, r: &Credit, end: u16) -> Res<u16> {
    let (a, set): (u16, u16) = action_slot(f, HOLDER, SET)?;
    let q: u16 = query_slot(f, a)?;
    let first: u16 = idx16(f.events.len())?;
    let solved: u16 = first + 2 * r.got.len() as u16;
    for (i, s) in r.got.iter().enumerate() {
        let here: u16 = first + 2 * i as u16;
        let next: u16 = if i + 1 < r.got.len() { here + 2 } else { solved };
        push(f, Ev::Switch { actor: a, query: q, cases: vec![Case { val: 0, ev: next }, Case { val: 1, ev: here + 1 }], params: Some(ask(s)) })?;
        push(f, Ev::Action { next: end, actor: a, act: set, params: Some(set_bool(s.to_string())) })?;
    }
    for (j, s) in r.won.iter().enumerate() {
        let next: u16 = if j + 1 < r.won.len() { solved + j as u16 + 1 } else { end };
        push(f, Ev::Action { next, actor: a, act: set, params: Some(set_bool(s.to_string())) })?;
    }
    let Some(cf) = &r.count else {
        return Ok(first);
    };
    let (_, add): (u16, u16) = action_slot(f, HOLDER, ADD)?;
    let one: u16 = push(f, Ev::Action { next: first, actor: a, act: add, params: Some(add_int(cf.clone())) })?;
    let done: &str = r.won.first().ok_or(E::Format("silver: a room has no solved flag"))?;
    push(f, Ev::Switch { actor: a, query: q, cases: vec![Case { val: 0, ev: first }, Case { val: 1, ev: one }], params: Some(ask(done)) })
}

pub fn edit_flow(f: &mut Flow, used: &Used) -> Res<()> {
    let loose: Vec<String> = unlisted_subs(f);
    for c in used.values() {
        credit(f, c)?;
    }
    if let Some(m) = sound(f).first() {
        return Err(E::Msg(format!("silver: the chest flow is broken after the new entries, {m}")));
    }
    if let Some(m) = unlisted_subs(f).iter().find(|m| !loose.contains(m)) {
        return Err(E::Msg(format!("silver: a new entry calls a sub-flow it does not list, {m}")));
    }
    Ok(())
}

fn flow_file(raw: &[u8], used: &Used) -> Res<Vec<u8>> {
    let mut b: Bf = Bf::parse(raw)?;
    let f: &mut Flow = b.flows.first_mut().ok_or(E::Format("silver: the flow file has no flow"))?;
    edit_flow(f, used)?;
    let out: Vec<u8> = b.write_checked()?;
    Ok(out)
}

pub fn stage(rf: &mut Romfs, outs: &mut Vec<Out>, used: &Used) -> Res<()> {
    if used.is_empty() {
        return Ok(());
    }
    for path in [BIG_FLOW, SMALL_FLOW] {
        merge(rf, outs, path, |raw: &[u8]| flow_file(raw, used))?;
    }
    for table in [SETTING_TABLE, ANALYZED_TABLE] {
        let analyzed: bool = table == ANALYZED_TABLE;
        merge(rf, outs, table, |raw: &[u8]| {
            let mut y: Byml = Byml::parse(raw)?;
            for size in [Size::Small, Size::Big] {
                let rows: Vec<(String, Option<String>)> = used.keys().map(|t| (event_name(t, size), if analyzed { None } else { Some(entry_name(t)) })).collect();
                add_rows(&mut y, size.template(), &rows)?;
            }
            y.write()
        })?;
    }
    Ok(())
}

pub fn text_file(raw: &[u8], used: &Used) -> Res<Vec<u8>> {
    let mut es: Vec<sarc::Entry> = sarc::parse(raw)?;
    let e: &sarc::Entry = sarc::get(&es, NAMES).ok_or_else(|| E::Msg(format!("the language archive has no {NAMES}")))?;
    let mut m: Msbt = msbt::parse(&e.data)?;
    for c in used.values() {
        crate::slice::silver_box::put_texts(&mut m, c)?;
    }
    sarc::set(&mut es, NAMES, m.write()?);
    sarc::write(&es)
}

pub fn stage_rooms(rf: &mut Romfs, pk: &crate::modpack::Pack, rooms: &[SilverRoom], late: &mut Vec<Out>) -> Res<()> {
    if rooms.is_empty() {
        return Ok(());
    }
    let root: std::path::PathBuf = pk.work.join("romfs");
    let outs: Vec<Out> = {
        let have = |p: &str| -> Option<Vec<u8>> { late.iter().rev().find(|x| x.path == p).map(|x| x.z.clone()).or_else(|| std::fs::read(p.split('/').fold(root.clone(), |a, s| a.join(s))).ok()) };
        crate::difficulty::gems::stage_shuffled(rf, &have, rooms)?
    };
    crate::difficulty::merge(late, outs);
    Ok(())
}

pub fn stage_text(rf: &mut Romfs, more: &mut Vec<Out>, used: &Used) -> Res<()> {
    if used.is_empty() {
        return Ok(());
    }
    for l in languages(rf)? {
        merge(rf, more, &l, |raw: &[u8]| text_file(raw, used))?;
    }
    Ok(())
}

pub fn spare_flags() -> Vec<&'static str> {
    rooms().unwrap_or_default().iter().filter(|r| !is_saved(r.tag)).flat_map(|r| r.spare.iter().copied()).collect()
}

fn parts(run: &str, f: &mut dyn FnMut(&str)) {
    for tok in run.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        if tok.is_empty() {
            continue;
        }
        let cuts: Vec<usize> = std::iter::once(0).chain(tok.match_indices('_').map(|(i, _)| i + 1)).collect();
        let ends: Vec<usize> = tok.match_indices('_').map(|(i, _)| i).chain(std::iter::once(tok.len())).collect();
        for a in &cuts {
            for b in &ends {
                if b > a {
                    f(&tok[*a..*b]);
                }
            }
        }
    }
}

pub fn refs(rf: &mut Romfs, names: &[String]) -> Res<BM<String, BS<String>>> {
    let want: HS<&str> = names.iter().map(|s| s.as_str()).collect();
    let mut out: BM<String, BS<String>> = BM::new();
    crate::flags_scan::walk(rf, &mut |p: &str, b: &[u8]| {
        if p.starts_with("GameData/") || p.starts_with("Mals/") {
            return;
        }
        crate::flags_scan::runs(b, 6, &mut |r: &str| {
            parts(r, &mut |t: &str| {
                if want.contains(t) {
                    out.entry(t.to_string()).or_default().insert(p.to_string());
                }
            });
        });
    })?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap as HM;
    use std::path::PathBuf as PB;

    use super::*;
    use crate::bfevfl::{Actor, Event};
    use crate::settings::Value;
    use crate::slice::generate::{allowed, generate_data, GenOpts, Generated};
    use crate::slice::logic::world_with;
    use crate::slice::support::plan;
    use crate::world::Placement;

    const FLAGS: &str = include_str!("../../../../data/flags.json");
    const EXTRA: &str = include_str!("../../../../data/flow_extra.json");

    fn root() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Some(p)
        } else {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", p.display());
            None
        }
    }

    fn with(on: bool) -> Settings {
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(on)).unwrap();
        s
    }

    fn roomy() -> Settings {
        let mut s: Settings = with(true);
        s.set("shuffle_freestanding_items", Value::s("all")).unwrap();
        s
    }

    fn base() -> Flow {
        let a = |n: &str, acts: &[&str]| Actor {
            name: n.to_string(),
            sub: String::new(),
            arg: String::new(),
            actions: acts.iter().map(|s| s.to_string()).collect(),
            queries: Vec::new(),
            params: None,
            ep: 0xFFFF,
            cut: 1,
        };
        Flow {
            name: "Dm_SY_Treasurebox".to_string(),
            actors: vec![a("GameSystemActor", &["EventWait"])],
            events: vec![Event { name: "Event0".to_string(), kind: Ev::Action { next: NONE, actor: 0, act: 0, params: None } }],
            entries: vec![Entry { name: ROOT_ENTRY.to_string(), subs: Vec::new(), vars: Vec::new(), main: 0, pad: 3 }],
        }
    }

    fn name_of(c: &Option<Cont>) -> String {
        match c.as_ref().and_then(|c| c.get("GameDataName")) {
            Some(Val::Str(s)) => s.clone(),
            _ => panic!("no GameDataName"),
        }
    }

    fn walk(f: &Flow, entry: &str, st: &mut BS<String>, added: &mut Vec<String>) -> usize {
        let mut i: u16 = f.entries.iter().find(|e| e.name == entry).unwrap().main;
        let mut gave: usize = 0;
        let mut steps: usize = 0;
        while i != NONE {
            steps += 1;
            assert!(steps < 100, "the entry loops");
            match &f.events[i as usize].kind {
                Ev::Switch { actor, query, cases, params } => {
                    assert_eq!(f.actors[*actor as usize].queries[*query as usize], ASK);
                    let v: i64 = if st.contains(&name_of(params)) { 0 } else { 1 };
                    i = cases.iter().find(|c| c.val as i64 == v).unwrap().ev;
                }
                Ev::Action { next, actor, act, params } => {
                    let a: &Actor = &f.actors[*actor as usize];
                    if a.name == HOLDER && a.actions[*act as usize] == ADD {
                        assert_eq!(params.as_ref().and_then(|c| c.get("Value")), Some(&Val::Int(1)));
                        added.push(name_of(params));
                    } else if a.name == HOLDER {
                        assert_eq!(a.actions[*act as usize], SET);
                        assert_eq!(params.as_ref().and_then(|c| c.get("Value")), Some(&Val::Bool(1)));
                        st.insert(name_of(params));
                    } else {
                        panic!("{} {} says a line after the get window", a.name, a.actions[*act as usize]);
                    }
                    i = *next;
                }
                Ev::Sub { next, entry, flow, params } => {
                    assert!(flow.is_empty() && entry == ROOT_ENTRY);
                    assert!(matches!(params.as_ref().and_then(|c| c.get("ContentName")), Some(Val::Str(n)) if n.starts_with(crate::slice::silver_box::PREFIX)));
                    assert_eq!(*next, NONE, "the chest entry ends on the game's own Success_ call");
                    gave += 1;
                    i = *next;
                }
                k => panic!("unexpected event {k:?}"),
            }
        }
        gave
    }

    #[test]
    fn each_grant_sets_the_next_spare_flag_and_only_the_fifth_sets_the_solved_flags() {
        for r in rooms().unwrap() {
            let mut f: Flow = base();
            edit_flow(&mut f, &BM::from([(r.tag.to_string(), Credit::of_room(r).unwrap())])).unwrap();
            assert!(sound(&f).is_empty(), "{}", r.tag);
            let e: &Entry = f.entries.iter().find(|e| e.name == entry_name(r.tag)).unwrap();
            assert_eq!(e.pad, 3);
            assert!(matches!(f.events[e.subs[0] as usize].kind, Ev::Sub { .. }));
            let mut st: BS<String> = BS::new();
            let mut added: Vec<String> = Vec::new();
            for k in 1..=5 {
                assert_eq!(walk(&f, &entry_name(r.tag), &mut st, &mut added), 1, "{} grant {k}", r.tag);
                assert_eq!(added, vec![count_flag(r.tag).unwrap(); k], "{} grant {k} counts once", r.tag);
                let spare: usize = r.spare.iter().filter(|s| st.contains(**s)).count();
                assert_eq!(spare, k.min(4), "{} grant {k}", r.tag);
                assert!(r.spare[..k.min(4)].iter().all(|s| st.contains(*s)), "{} grant {k} sets the flags in order", r.tag);
                let solved: bool = r.solved.iter().all(|s| st.contains(*s));
                assert_eq!(solved, k == 5, "{} grant {k}", r.tag);
                assert!(r.solved.iter().all(|s| st.contains(*s) == solved), "{} grant {k}", r.tag);
                assert_eq!(st.len(), spare + if solved { r.solved.len() } else { 0 }, "{} grant {k} writes nothing else", r.tag);
            }
            let before: BS<String> = st.clone();
            assert_eq!(walk(&f, &entry_name(r.tag), &mut st, &mut added), 1, "{} a sixth grant still plays the get", r.tag);
            assert_eq!(added.len(), 5, "{} a sixth grant does not count", r.tag);
            assert_eq!(st, before, "{} a sixth grant changes nothing", r.tag);
            let again: Flow = f.clone();
            edit_flow(&mut f, &used_of(&[r])).unwrap();
            assert_eq!(f, again);
        }
        let mut f: Flow = base();
        edit_flow(&mut f, &used_of(&rooms().unwrap().iter().collect::<Vec<&Room>>())).unwrap();
        assert!(sound(&f).is_empty());
        assert_eq!(f.entries.len(), 1 + rooms().unwrap().len());
        assert_eq!(f.actors.iter().filter(|a| a.name == HOLDER).count(), 1);
    }

    fn used_of(rs: &[&Room]) -> Used {
        rs.iter().map(|r| (r.tag.to_string(), Credit::of_room(r).unwrap())).collect()
    }

    fn kokiri(id: u64) -> SilverRoom {
        let r: SilverRoom = sr::load_rooms().unwrap().into_iter().find(|r| matches!(r.target, sr::Target::Chest { .. })).unwrap();
        SilverRoom { id, shuffle: true, label: "Kokiri Sword Chest".to_string(), ..r }
    }

    #[test]
    fn a_custom_room_entry_sets_got1_to_got4_then_won_and_counts_nothing() {
        let room: SilverRoom = kokiri(1);
        let c: Credit = Credit::of_custom(&room);
        assert_eq!(c.tag, "Custom_1");
        assert_eq!(entry_name(&c.tag), "Success_Silver_Custom_1");
        assert!(crate::slice::silver_box::name(&c.tag).len() <= crate::slice::silver_box::MAX_NAME);
        assert_eq!(c.item, "Silver Rupee (Kokiri Sword Chest)");
        assert!(is_any(&c.item) && !is_item(&c.item));
        let got: [String; 4] = sr::got_flags(&room);
        let won: String = sr::won_flag(&room);
        let mut f: Flow = base();
        let used: Used = BM::from([(c.tag.clone(), c.clone())]);
        edit_flow(&mut f, &used).unwrap();
        assert!(sound(&f).is_empty());
        assert!(unlisted_subs(&f).is_empty());
        let mut st: BS<String> = BS::new();
        let mut added: Vec<String> = Vec::new();
        for k in 1..=5 {
            assert_eq!(walk(&f, &entry_name(&c.tag), &mut st, &mut added), 1, "grant {k}");
            let mut want: BS<String> = got[..k.min(4)].iter().cloned().collect();
            if k == 5 {
                want.insert(won.clone());
            }
            assert_eq!(st, want, "grant {k}");
        }
        assert!(added.is_empty(), "a custom room uses no SmallKeyTotalNum count");
        let before: BS<String> = st.clone();
        assert_eq!(walk(&f, &entry_name(&c.tag), &mut st, &mut added), 1);
        assert_eq!(st, before, "a sixth grant changes nothing");
        assert!(count_flag(&c.tag).is_err(), "a custom room has no count flag");
    }

    #[test]
    fn a_custom_room_entry_has_no_unlisted_sub_flow_in_the_real_chest_flows() {
        let Some(game) = root() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&game).unwrap();
        let c: Credit = Credit::of_custom(&kokiri(1));
        let mut used: Used = used_of(&rooms().unwrap().iter().collect::<Vec<&Room>>());
        used.insert(c.tag.clone(), c);
        for path in [BIG_FLOW, SMALL_FLOW] {
            let raw: Vec<u8> = rf.read_zs(path).unwrap();
            let before: Vec<String> = unlisted_subs(&Bf::parse(&raw).unwrap().flows[0]);
            let out: Vec<u8> = flow_file(&raw, &used).unwrap();
            let b: Bf = Bf::parse(&out).unwrap();
            let f: &Flow = &b.flows[0];
            assert!(f.entries.iter().any(|e| e.name == "Success_Silver_Custom_1"), "{path}");
            assert!(unlisted_subs(f).iter().all(|m| before.contains(m)), "{path}");
        }
    }

    #[test]
    fn a_shuffled_chest_room_hides_its_chest_until_won_with_no_switch_counter_or_token() {
        let Some(game) = root() else {
            return;
        };
        use crate::difficulty::gems;
        let mut rf: Romfs = Romfs::open(&game).unwrap();
        let room: SilverRoom = kokiri(1);
        let sr::Target::Chest { chest_hash } = room.target else {
            panic!("not a chest room");
        };
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let outs: Vec<Out> = gems::stage_shuffled(&mut rf, &none, &[room.clone()]).unwrap();
        let list: &Out = outs.iter().find(|o| o.path == crate::chest_slot::LIST).unwrap();
        let gl: Byml = Byml::parse(&rf.zs.decompress(&list.z).unwrap()).unwrap();
        let vanilla: Byml = Byml::parse(&rf.read_zs(crate::chest_slot::LIST).unwrap()).unwrap();
        let mut five: Vec<String> = sr::got_flags(&room).to_vec();
        five.push(sr::won_flag(&room));
        for n in &five {
            assert!(crate::difficulty::saved_flags::has(&gl, n), "{n} is not in the game data list");
            assert!(!crate::difficulty::saved_flags::has(&vanilla, n), "{n} is a game flag");
        }
        let stat: &Out = outs.iter().find(|o| o.path == gems::file_of(&room.map, "Static")).unwrap();
        let y: Byml = Byml::parse(&rf.zs.decompress(&stat.z).unwrap()).unwrap();
        let acts: &[Node] = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
        let chest: &Node = acts.iter().find(|a| hash_of(a) == Some(chest_hash)).unwrap();
        assert!(text(chest, "Gyaml").ends_with("_NoBake"));
        for k in [gems::SWITCH, gems::TOKEN, gems::TOKEN_BASE, gems::COUNTER, gems::COUNTER_BASE, TOKEN] {
            assert!(acts.iter().all(|a| text(a, "Gyaml") != k), "{k} placed in a shuffled room");
        }
        let events: Vec<&str> = acts.iter().filter(|a| text(a, "Gyaml") == gems::REQUEST).filter_map(|a| a.get("Dynamic").and_then(|d| d.get(gems::REQUEST_KEY)).and_then(|v| v.as_str())).collect();
        assert_eq!(events.iter().filter(|e| **e == gems::APPEAR_EVENT).count(), 1);
        let graphs: Vec<&Out> = outs.iter().filter(|o| o.path.ends_with(".logic.module.ainb")).collect();
        assert_eq!(graphs.len(), 1);
        let a: crate::ainb::Ainb = crate::ainb::Ainb::parse(&graphs[0].z).unwrap();
        assert!(crate::ainb::audit(&a).is_empty());
        let won_name: String = sr::won_flag(&room);
        let opened_name: String = format!("{}{chest_hash}", gems::OPENED);
        let is_won = |i: usize| -> bool { a.el_name(i) == crate::difficulty::saved_flags::LOGIC_GET && a.in_str(i, crate::difficulty::saved_flags::LOGIC_NAME) == Some(won_name.as_str()) };
        let is_opened = |i: usize| -> bool { a.el_name(i) == gems::GAME_BOOL && a.in_str(i, "GameDataNameBool") == Some(opened_name.as_str()) };
        let chests: Vec<usize> = a.find_els(gems::CHEST_NODE);
        assert_eq!(chests.len(), 1);
        let present: (usize, i16) = pin(&a, chests[0], crate::difficulty::gates::CREATE);
        assert_eq!((a.el_name(present.0), present.1), (gems::OR, 1), "the chest exists while shown, opened or won at load");
        let here: Vec<(usize, i16)> = multi(&a, present.0);
        assert_eq!(here.len(), 2);
        let (shown, prior): ((usize, i16), (usize, i16)) = (here[0], here[1]);
        assert_eq!((a.el_name(shown.0), shown.1), (gems::LATCH, 1));
        assert_eq!((a.el_name(prior.0), prior.1), (gems::OR, 1));
        let q: (usize, i16) = pin(&a, chests[0], "isSpawnAct");
        assert_eq!(a.el_name(q.0), gems::REQUEST_NODE);
        assert_eq!(multi(&a, shown.0), vec![(q.0, gems::EVENT_BOOL)], "shown latches once the appear event ran");
        let fire: (usize, i16) = pin(&a, q.0, "EventRequestTrigger");
        assert_eq!((a.el_name(fire.0), fire.1), (gems::AND, 1));
        let f: Vec<(usize, i16)> = multi(&a, fire.0);
        assert_eq!(f.len(), 3);
        assert!(is_won(f[0].0) && f[0].1 == 0, "the appear event needs Won");
        let (settled, at_load): ((usize, i16), (usize, i16)) = (f[1], f[2]);
        assert_eq!((a.el_name(settled.0), settled.1), (gems::DELAY, 0), "after the settle delay");
        assert_eq!((a.el_name(at_load.0), at_load.1), (gems::LATCH, 0), "and not when Won was already true at load");
        let p: Vec<(usize, i16)> = multi(&a, prior.0);
        assert_eq!(p.len(), 2);
        assert!(is_opened(p[0].0) && p[0].1 == 0, "an opened chest stays");
        assert_eq!(p[1], (at_load.0, 1), "a room won before this load keeps its chest with no replay");
        let early: Vec<(usize, i16)> = multi(&a, at_load.0);
        assert_eq!(early.len(), 1);
        assert_eq!((a.el_name(early[0].0), early[0].1), (gems::AND, 1));
        let e: Vec<(usize, i16)> = multi(&a, early[0].0);
        assert_eq!(e.len(), 2);
        assert!(is_won(e[0].0) && e[0].1 == 0, "at load latches Won");
        assert_eq!((a.el_name(e[1].0), e[1].1), (gems::OR, 0));
        assert_eq!(multi(&a, e[1].0), vec![(settled.0, 0)], "only before the settle delay ends");
        assert!(gems::stage_shuffled(&mut rf, &none, &[]).unwrap().is_empty());
    }

    fn pin(a: &crate::ainb::Ainb, i: usize, name: &str) -> (usize, i16) {
        let k: usize = crate::difficulty::gates::BOOL;
        let x: crate::ainb::Input = a.input(k, a.find_in(i, k, name).unwrap()).unwrap();
        (x.src as usize, x.plug)
    }

    fn multi(a: &crate::ainb::Ainb, i: usize) -> Vec<(usize, i16)> {
        let k: usize = crate::difficulty::gates::BOOL;
        let x: crate::ainb::Input = a.input(k, a.find_in(i, k, "BoolMulti").unwrap()).unwrap();
        if x.src >= 0 {
            return vec![(x.src as usize, x.plug)];
        }
        let start: usize = (-100 - x.src as i32) as usize;
        (start..start + x.plug as usize).map(|j| (u16::from_le_bytes([a.multi[8 * j], a.multi[8 * j + 1]]) as usize, i16::from_le_bytes([a.multi[8 * j + 2], a.multi[8 * j + 3]]))).collect()
    }

    #[test]
    fn the_table_is_rooms_of_five_spots_with_distinct_hashes_and_flags() {
        let d: Data = Data::load().unwrap();
        let mut hashes: BS<u64> = BS::new();
        let mut flags: BS<&str> = BS::new();
        let mut n: usize = 0;
        for r in rooms().unwrap() {
            assert!(d.item(r.item).is_some_and(|i| i.kind == "SilverRupee" && i.adv && i.actor.is_none()), "{}", r.item);
            for (name, hs) in &r.spots {
                assert_eq!(d.vanilla_of(name), Some(r.item), "{name}");
                assert!(hs.len() == 1 || r.tag == "GtgSlopes", "{name}");
                for h in *hs {
                    assert!(hashes.insert(*h), "{h}");
                    n += 1;
                }
            }
            for f in r.spare.iter().chain(r.solved.iter()) {
                assert!(flags.insert(f), "{f}");
            }
            assert!(event_name(r.tag, Size::Small).len() <= 29);
        }
        assert_eq!(n, 15 * 5 + 2 * 5);
        let w: World = world_with(&d, &plan(&with(true)).unwrap().logic()).unwrap();
        let game: BS<&str> = w.locs.iter().filter_map(|l| d.vanilla_of(&l.name)).filter(|n| d.item(n).is_some_and(|i| i.kind == KIND)).collect();
        assert_eq!(rooms().unwrap().iter().map(|r| r.item).collect::<BS<&str>>(), game, "every silver rupee item of the logic has its room");
        assert_eq!(room_of_item("Silver Rupee (Shadow Temple Scythe Shortcut)").map(|r| r.tag), Some("Shortcut"));
        assert_eq!(spot("Shadow Temple Scythe Shortcut Silver Rupee Ledge").map(|s| s.0.tag), Some("Shortcut"));
        assert!(spot("Gerudo Training Ground Water Room Silver Rupee Top").is_none());
    }

    #[test]
    fn a_room_past_the_first_five_counts_on_its_own_saved_flags_and_the_five_keep_their_names() {
        let first: Vec<&str> = rooms().unwrap().iter().filter(|r| !is_saved(r.tag)).map(|r| r.tag).collect();
        assert_eq!(first, COUNTS.map(|c| c.0));
        for (tag, d) in COUNTS {
            assert_eq!(count_flag(tag).unwrap(), format!("DungeonInfo.{d}.SmallKeyTotalNum"));
        }
        assert!(count_flag("NoSuchRoom").is_err());
        let own: Vec<&Room> = rooms().unwrap().iter().filter(|r| is_saved(r.tag)).collect();
        assert!(!own.is_empty());
        for r in &own {
            assert_eq!(r.spare.map(str::to_string), [1, 2, 3, 4].map(|k| format!("Ootrr_Silver_{}_Got{k}", r.tag)));
            assert_eq!(count_flag(r.tag).unwrap(), format!("Ootrr_Silver_{}_Count", r.tag));
        }
        let Some(root) = root() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let raw: Vec<u8> = rf.read_zs(crate::chest_slot::LIST).unwrap();
        let out: Vec<u8> = add_flags(&raw).unwrap();
        let (a, b): (Byml, Byml) = (Byml::parse(&raw).unwrap(), Byml::parse(&out).unwrap());
        let rows = |y: &Byml, k: &str| -> Vec<Node> { y.root.get("Data").and_then(|d| d.get(k)).and_then(|v| v.as_arr()).unwrap().to_vec() };
        let bools: Vec<Node> = own.iter().flat_map(|r| r.spare.iter().map(|f| saved::row(f))).collect();
        let ints: Vec<Node> = own.iter().map(|r| saved::int_row(&count_flag(r.tag).unwrap())).collect();
        assert_eq!(rows(&b, "Bool"), [rows(&a, "Bool"), bools].concat());
        assert_eq!(rows(&b, "Int"), [rows(&a, "Int"), ints].concat());
        assert!(add_flags(&out).is_err(), "a second patch is refused");
    }

    #[test]
    fn a_spot_with_its_own_logic_rule_stands_by_the_object_the_rule_names() {
        let Some(root) = root() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let place = |a: &Node| -> Option<[f32; 3]> {
            let v: Vec<f32> = a.get("Translate")?.as_arr()?.iter().filter_map(|x| if let Node::F32(f) = x { Some(*f) } else { None }).collect();
            <[f32; 3]>::try_from(v).ok()
        };
        let mut near = |name: &str, kind: &str| -> f32 {
            let (r, hs): (&Room, &[u64]) = spot(name).unwrap();
            let mut actors: Vec<Node> = Vec::new();
            for f in [r.files[0].to_string(), r.files[0].replace("_Static", "_Dynamic")] {
                actors.extend(Byml::parse(&rf.read_zs(&f).unwrap()).unwrap().root.get("Actors").and_then(|a| a.as_arr()).unwrap().iter().cloned());
            }
            let at: [f32; 3] = actors.iter().find(|a| hash_of(a) == Some(hs[0])).and_then(place).unwrap();
            actors
                .iter()
                .filter(|a| a.get("Gyaml").and_then(|g| g.as_str()).is_some_and(|g| g.starts_with(kind)))
                .filter_map(place)
                .map(|p| p.iter().zip(at).map(|(x, y)| (x - y).powi(2)).sum::<f32>().sqrt())
                .fold(f32::MAX, f32::min)
        };
        let lava: &str = "Gerudo Training Ground Lava Room Silver Rupee";
        assert!(near(&format!("{lava} Hookshot Target"), "Obj_HookShotTarget") < 4.0);
        assert!(near(&format!("{lava} Center Right"), "Obj_HookShotTarget") > 8.0);
        assert!(near(&format!("{lava} Flame Circle"), "Obj_GerudoTrainingGround_FireWall") < 1.0);
        for (head, top) in [("Gerudo Training Ground Underwater Silver Rupee", "Top"), ("Ice Cavern Spinning Scythe Silver Rupee", "Ledge"), ("Shadow Temple Scythe Shortcut Silver Rupee", "Ledge")] {
            let r: &Room = rooms().unwrap().iter().find(|r| r.spots.iter().any(|s| s.0.starts_with(head))).unwrap();
            let y: Byml = Romfs::open(&root).unwrap().read_byml(r.files[0]).unwrap();
            let actors: &[Node] = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
            let high = |s: &(&str, &[u64])| -> f32 { actors.iter().find(|a| hash_of(a) == Some(s.1[0])).and_then(place).unwrap()[1] };
            let best: &(&str, &[u64]) = r.spots.iter().max_by(|a, b| high(a).total_cmp(&high(b))).unwrap();
            assert_eq!(best.0, format!("{head} {top}"), "the highest of the five");
        }
        let rock: &str = "Spirit Temple Adult Boulder Silver Rupee";
        assert!(near(&format!("{rock} Back Left"), "Obj_SongOfTimeBlock") < 1.0);
        for other in ["Ledge", "Front Left", "Front Right", "Back Right"] {
            assert!(near(&format!("{rock} {other}"), "Obj_SongOfTimeBlock") > 5.0, "{other}");
        }
    }

    #[test]
    fn the_spirit_trial_ceiling_spot_hangs_above_the_center_spot() {
        let Some(root) = root() else { return };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let r: &Room = room("Spirit").unwrap();
        let y: Byml = Byml::parse(&rf.read_zs(r.files[0]).unwrap()).unwrap();
        let height = |name: &str| -> f32 {
            let h: u64 = spot(name).unwrap().1[0];
            let a: &Node = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap().iter().find(|a| hash_of(a) == Some(h)).unwrap();
            match a.get("Translate").and_then(|t| t.as_arr()).map(|t| &t[1]) {
                Some(Node::F32(v)) => *v,
                x => panic!("{name}: {x:?}"),
            }
        };
        assert!(height("Ganons Castle Spirit Trial Silver Rupee Ceiling") > height("Ganons Castle Spirit Trial Silver Rupee Center") + 2.0);
    }

    #[test]
    fn the_spare_flags_are_persistent_bools_no_other_edit_uses() {
        let fl: Vec<&str> = spare_flags();
        assert_eq!(fl.len(), 20);
        assert_eq!(fl.iter().collect::<BS<_>>().len(), 20);
        for f in &fl {
            let row: &str = FLAGS.lines().find(|l| l.contains(&format!("\"name\":\"{f}\""))).unwrap_or_else(|| panic!("{f} is not in flags.json"));
            assert!(row.contains("\"type\":\"Bool\"") && row.contains("\"default\":false") && row.contains("\"reset\":8") && row.contains("\"save\":0"), "{f}");
            assert!(f.starts_with("HavePlayedEvent."), "{f}");
            assert!(!EXTRA.contains(&format!("\"{f}\"")), "{f} is used by data/flow_extra.json");
        }
        for n in ["0022", "0023", "0024", "0025", "0026", "0027", "0028", "0029", "0030"] {
            assert!(!fl.contains(&format!("HavePlayedEvent.Dm_StaffCredit_{n}").as_str()), "{n} is reserved for the cows");
        }
        for c in crate::flow_extra::cows::LOCS {
            let cow: String = crate::flow_extra::cows::flag_of(c).unwrap();
            assert!(!fl.contains(&cow.as_str()), "{cow}");
        }
    }

    #[test]
    fn the_spare_flags_have_no_event_row_and_nothing_in_the_game_names_them() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let names: Vec<String> = spare_flags().iter().map(|f| f.trim_start_matches("HavePlayedEvent.").to_string()).collect();
        let got: BM<String, BS<String>> = refs(&mut rf, &names).unwrap();
        assert!(got.is_empty(), "{got:?}");
        let probe: Vec<String> = vec!["Dm_StaffCredit_0022".to_string()];
        assert!(refs(&mut rf, &probe).unwrap().get("Dm_StaffCredit_0022").is_some_and(|s| s.contains("Pack/EnvPalette.pack.zs")));
    }

    #[test]
    fn no_other_source_or_data_file_names_a_spare_flag() {
        let top: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let names: Vec<&str> = spare_flags().iter().map(|f| f.trim_start_matches("HavePlayedEvent.")).collect();
        let own: [&str; 3] = ["gates.json", "flags.json", "flag_names.tsv"];
        let mut todo: Vec<PB> = ["randomizer", "data", "web"].iter().map(|d| top.join(d)).filter(|d| d.is_dir()).collect();
        let mut read: usize = 0;
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p: PB = e.unwrap().path();
                let n: String = p.file_name().unwrap().to_string_lossy().to_string();
                if p.is_dir() {
                    if n != "target" && !n.starts_with('.') {
                        todo.push(p);
                    }
                    continue;
                }
                let ext: bool = ["rs", "json", "js", "tsv", "toml", "md", "html"].iter().any(|x| n.ends_with(&format!(".{x}")));
                if !ext || own.contains(&n.as_str()) {
                    continue;
                }
                let Ok(t) = std::fs::read_to_string(&p) else { continue };
                read += 1;
                for f in &names {
                    assert!(!t.contains(f), "{} names the spare flag {f}", p.display());
                }
            }
        }
        assert!(read > 100, "{read}");
    }

    #[test]
    fn every_token_hash_is_a_silver_token_in_its_scene_file_and_nowhere_else() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let want: BS<u64> = rooms().unwrap().iter().flat_map(|r| r.spots.iter().flat_map(|s| s.1.iter().copied())).collect();
        let mut seen: BM<u64, Vec<String>> = BM::new();
        for f in crate::placement::banc_files(&rf).unwrap() {
            let y: Byml = Byml::parse(&rf.read_zs(&f).unwrap()).unwrap();
            let none: Vec<Node> = Vec::new();
            for a in y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&none) {
                if let Some(h) = hash_of(a).filter(|h| want.contains(h)) {
                    assert_eq!(text(a, "Gyaml"), TOKEN, "{h} in {f}");
                    seen.entry(h).or_default().push(f.clone());
                }
            }
        }
        for r in rooms().unwrap() {
            for (name, hs) in &r.spots {
                for h in *hs {
                    let files: Vec<String> = r.files.iter().map(|f| f.to_string()).collect();
                    assert_eq!(seen.get(h), Some(&files), "{name} {h}");
                }
            }
        }
    }

    #[test]
    fn the_setting_is_off_by_default_keeps_the_string_and_leaves_the_logic_setting_off() {
        assert!(!plan(&Settings::default()).unwrap().silver);
        assert!(plan(&with(true)).unwrap().silver);
        assert_eq!(Settings::default().encode().unwrap(), with(false).encode().unwrap());
        assert_ne!(Settings::default().encode().unwrap(), with(true).encode().unwrap());
        let on: Plan = plan(&with(true)).unwrap();
        assert!(!on.logic().iter().any(|(k, _)| *k == SETTING));
        assert!(on.notes.iter().any(|n| n == NOTE));
        assert!(!plan(&Settings::default()).unwrap().notes.iter().any(|n| n == NOTE));
        let mut s: Settings = with(true);
        s.set("shuffle_chests", Value::s("off")).unwrap();
        assert!(plan(&s).unwrap_err().to_string().contains(NEEDS_CHESTS));
        let mut s: Settings = with(true);
        s.set(crate::qol::NAVI, Value::s("off")).unwrap();
        assert!(plan(&s).unwrap_err().to_string().contains(NEEDS_NAVI));
        assert!(!s.is_enabled(SETTING));
        for v in ["dungeons", "everywhere"] {
            let mut s: Settings = with(true);
            s.set(crate::qol::NAVI, Value::s(v)).unwrap();
            assert!(plan(&s).unwrap().silver, "{v}");
            assert!(s.is_enabled(SETTING), "{v}");
        }
        // Chests are shuffled by default, which is all the Silver Rupee items need.
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(true)).unwrap();
        assert!(plan(&s).unwrap().silver);
        let logic: &str = include_str!("../../../../data/logic/settings.json");
        assert!(logic.contains("\"shuffle_silver_rupees\": false"));
    }

    #[test]
    fn off_keeps_the_default_seeds_and_places_no_spot() {
        let d: Data = Data::load().unwrap();
        for n in 0..3 {
            let a: Generated = generate_data(&d, &Settings::default(), &format!("silver off {n}"), &GenOpts::default()).unwrap();
            let b: Generated = generate_data(&d, &with(false), &format!("silver off {n}"), &GenOpts::default()).unwrap();
            assert_eq!(a.seed_file.placements, b.seed_file.placements);
            assert_eq!(a.report, b.report);
            assert!(a.seed_file.placements.iter().all(|(l, i)| !is_spot(l) && !is_item(i)));
        }
    }

    fn check(d: &Data, s: &Settings, g: &Generated) {
        let p: Plan = plan(s).unwrap();
        let w: World = world_with(d, &p.logic()).unwrap();
        let mut count: BM<&str, usize> = BM::new();
        for r in rooms().unwrap() {
            for (name, _) in &r.spots {
                let it: &str = &g.seed_file.placements[*name];
                assert!(junk(it).is_some(), "{name} holds {it}");
            }
        }
        for (loc, item) in &g.seed_file.placements {
            assert!(allowed(d, &w, &p, w.item(item).unwrap(), w.loc(loc).unwrap()), "{item} at {loc}");
            if let Some(r) = room_of_item(item) {
                *count.entry(r.tag).or_insert(0) += 1;
                assert!(home(d, loc), "{item} at {loc}");
                assert!(!is_spot(loc));
            }
        }
        assert_eq!(count, rooms().unwrap().iter().map(|r| (r.tag, 5)).collect::<BM<&str, usize>>());
        let mut pl: Placement = crate::slice::fill::vanilla_place(&w, d).unwrap();
        for (loc, item) in &g.seed_file.placements {
            pl.put(w.loc(loc).unwrap(), w.item(item).unwrap());
        }
        assert!(crate::search::explore(&w, &pl, &[]).won());
    }

    #[test]
    fn on_moves_the_silver_rupees_to_shuffled_checks_and_rupees_onto_their_spots() {
        let d: Data = Data::load().unwrap();
        for n in 0..4 {
            let g: Generated = generate_data(&d, &roomy(), &format!("silver on {n}"), &GenOpts::default()).unwrap();
            check(&d, &roomy(), &g);
            assert!(g.report.contains(NOTE));
        }
        let mut s: Settings = roomy();
        s.set("shuffle_chests", Value::s("dungeons")).unwrap();
        for n in 0..2 {
            let g: Generated = generate_data(&d, &s, &format!("silver dungeons {n}"), &GenOpts::default()).unwrap();
            check(&d, &s, &g);
        }
    }

    #[test]
    fn spots_and_chests_refuse_what_the_writer_cannot_route() {
        let d: Data = Data::load().unwrap();
        let p: Plan = plan(&with(true)).unwrap();
        let w: World = world_with(&d, &p.logic()).unwrap();
        let spot_l: LocId = w.loc("Ganons Castle Light Trial Silver Rupee Center Top").unwrap();
        for it in ["Rupees (20)", "Rupee (1)", "Rupees (200)"] {
            if let Some(i) = w.item(it) {
                assert_eq!(allowed(&d, &w, &p, i, spot_l), junk(it).is_some(), "{it}");
            }
        }
        for it in ["Recovery Heart", "Progressive Hookshot", "Piece of Heart", "Silver Rupee (Ganons Castle Light Trial)", "Small Key (Ganons Castle)", "Deku Nuts (5)"] {
            assert!(!allowed(&d, &w, &p, w.item(it).unwrap(), spot_l), "{it}");
        }
        let item: ItemId = w.item("Silver Rupee (Ice Cavern Push Block)").unwrap();
        let mut chests: usize = 0;
        for l in 0..w.locs.len() {
            let name: &str = &w.locs[l].name;
            let ok: bool = allowed(&d, &w, &p, item, l);
            assert!(!ok || home(&d, name), "{name}");
            assert!(ok || !chest_ok(&d, name), "{name}");
            chests += usize::from(ok && chest_ok(&d, name));
        }
        assert!(chests > 100, "{chests}");
        for n in ["Song from Impa", "KF Shop Right Side Bottom Left", "HC Malon Egg", "Ganons Castle Light Trial Silver Rupee Center Top"] {
            if let Some(l) = w.loc(n) {
                assert!(!allowed(&d, &w, &p, item, l), "{n}");
            }
        }
        let off: Plan = plan(&Settings::default()).unwrap();
        assert!(at(&d, &w, &off, item, spot_l).is_none());
    }

    const ANYWHERE: [(&str, &str, &str); 8] = [
        ("KF Midos Top Left Chest", "Forest", "chest"),
        ("Kak Man on Roof", "Light", "gift"),
        ("Kak Impas House Freestanding PoH", "IceBlock", "ground"),
        ("KF Shop Right Side Top Right", "Well", "shop"),
        ("Market GS Guard House", "GtgSlopes", "skull"),
        ("KF Outside Know it All House Pot 1", "IceBlock", "pot"),
        ("Hyrule Field Enemy 4", "Forest", "enemy"),
        ("Kak Impas House Cow", "Light", "cow"),
    ];

    fn wide() -> Settings {
        let mut s: Settings = with(true);
        for (k, v) in [(crate::slice::skulls::SETTING, crate::slice::skulls::ALL), ("shuffle_shops", "deals_4"), ("shuffle_pots", "all"), ("shuffle_freestanding_items", "all"), ("shuffle_rewards", "supported"), (crate::enemy_insanity::plan::SETTING, "all")] {
            s.set(k, Value::s(v)).unwrap();
        }
        s.set("shuffle_cows", Value::Bool(true)).unwrap();
        s
    }

    #[test]
    fn a_silver_rupee_fits_every_kind_of_check_and_seeds_use_them() {
        let d: Data = Data::load().unwrap();
        let mut s: Settings = wide();
        s.set(crate::enemy_insanity::plan::SETTING, Value::s("off")).unwrap();
        let p: Plan = plan(&s).unwrap();
        let w: World = world_with(&d, &p.logic()).unwrap();
        for (loc, tag, kind) in ANYWHERE {
            if kind == "enemy" {
                assert_eq!(crate::enemy_insanity::credit::at(&d, loc, room(tag).unwrap().item), Some(true), "{loc}");
                continue;
            }
            let l: LocId = w.loc(loc).unwrap_or_else(|| panic!("{loc}"));
            assert!(allowed(&d, &w, &p, w.item(room(tag).unwrap().item).unwrap(), l), "{kind} {loc}");
        }
        let mut out: usize = 0;
        for n in 0..3 {
            let g: Generated = generate_data(&d, &s, &format!("silver wide {n}"), &GenOpts::default()).unwrap();
            let pr: crate::slice::generate::Prep = crate::slice::generate::prepare(&d, &s, &format!("silver wide {n}"), &[]).unwrap();
            let mut pl: Placement = pr.base.clone();
            for (loc, item) in &g.seed_file.placements {
                pl.put(pr.w.loc(loc).unwrap(), pr.w.item(item).unwrap());
            }
            assert!(crate::search::explore(&pr.w, &pl, &[]).won(), "silver wide {n}");
            assert_eq!(g.seed_file.placements.values().filter(|i| is_item(i)).count(), COPIES * rooms().unwrap().len());
            out += g.seed_file.placements.iter().filter(|(l, i)| is_item(i) && !chest_ok(&d, l)).count();
        }
        assert!(out > 25, "{out} silver rupees outside chests");
    }

    fn param(c: &Option<Cont>, k: &str) -> Option<String> {
        match c.as_ref().and_then(|c| c.get(k)) {
            Some(Val::Str(s)) => Some(s.clone()),
            _ => None,
        }
    }

    fn counts(f: &Flow, from: u16, named: &str) -> Vec<(String, bool)> {
        let mut out: BS<(String, bool)> = BS::new();
        let mut seen: BS<u16> = BS::new();
        let mut todo: Vec<u16> = vec![from];
        while let Some(at) = todo.pop() {
            if usize::from(at) >= f.events.len() || !seen.insert(at) {
                continue;
            }
            match &f.events[usize::from(at)].kind {
                Ev::Action { next, actor, act, params } => {
                    let does: &str = &f.actors[usize::from(*actor)].actions[usize::from(*act)];
                    let name: String = param(params, "GameDataName").unwrap_or_default();
                    if does == ADD && rooms().unwrap().iter().any(|r| count_flag(r.tag).unwrap() == name) {
                        out.insert((name, true));
                    } else if does == SET && rooms().unwrap().iter().any(|r| r.spare.contains(&name.as_str()) || r.solved.contains(&name.as_str())) {
                        out.insert((name, false));
                    }
                    todo.push(*next);
                }
                Ev::Sub { next, .. } | Ev::Join { next } => todo.push(*next),
                Ev::Fork { join, forks } => todo.extend(std::iter::once(*join).chain(forks.iter().copied())),
                Ev::Switch { cases, params, .. } => {
                    let asks: bool = param(params, "GameDataName").is_some_and(|n| n == crate::dungeon_packs::PICKED || n == crate::dungeon_packs::ON_SALE);
                    let hit: Option<u32> = asks.then(|| u32::from(param(params, "Value").as_deref() != Some(named)));
                    todo.extend(cases.iter().filter(|c| hit.is_none_or(|h| c.val == h)).map(|c| c.ev));
                }
                Ev::SubSwitch { cases, .. } => todo.extend(cases.iter().map(|c| c.ev)),
                Ev::Label { .. } => {}
            }
        }
        out.into_iter().collect()
    }

    fn whole(tag: &str) -> Vec<(String, bool)> {
        let r: &Room = room(tag).unwrap();
        let all: BS<(String, bool)> = r.spare.iter().chain(r.solved.iter()).map(|f| (f.to_string(), false)).chain([(count_flag(tag).unwrap(), true)]).collect();
        all.into_iter().collect()
    }

    #[test]
    fn a_built_mod_counts_a_silver_rupee_from_every_kind_of_check_for_its_own_room_only() {
        let Some(r) = root() else { return };
        let d: Data = Data::load().unwrap();
        let entries: Vec<crate::slice::plando::Entry> = ANYWHERE.iter().map(|(l, t, _)| crate::slice::plando::parse(&format!("{l}={}", room(t).unwrap().item)).unwrap()).collect();
        let g: Generated = generate_data(&d, &wide(), "silver anywhere", &GenOpts { plando: entries, ..GenOpts::default() }).unwrap();
        let load: PB = std::env::temp_dir().join(format!("ootrr_silver_anywhere_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&load);
        let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &r, &load, "ootrr-silver-anywhere", crate::modpack::Host::Longshot).unwrap();
        let romfs: PB = b.root.join("romfs");
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let read = |rf: &mut Romfs, path: &str| -> Vec<u8> { rf.zs.decompress(&std::fs::read(romfs.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap() };
        let flow = |rf: &mut Romfs, stem: &str| -> Flow {
            let bf: Bf = Bf::parse(&read(rf, &format!("Event/EventFlow/{stem}.bfevfl.zs"))).unwrap();
            bf.flows.iter().find(|f| f.name == stem).cloned().unwrap_or_else(|| bf.flows[0].clone())
        };
        let pouch: Byml = Byml::parse(&read(&mut rf, crate::pickup_pack::rows::POUCH_INFO)).unwrap();
        for (loc, tag, kind) in ANYWHERE {
            let item: &str = room(tag).unwrap().item;
            assert_eq!(g.seed_file.placements[loc], item);
            let pack: String = crate::dungeon_packs::of(&d, item).unwrap().name();
            let kit: String = crate::slice::key_spots::dungeon_pick(&d, item).unwrap().hang();
            match kind {
                "ground" | "pot" | "enemy" | "skull" => {
                    let name: &str = if kind == "skull" { &kit } else { &pack };
                    assert!(romfs.join(crate::pickup_pack::pack_of(name)).is_file(), "{kind} {name}");
                    let row: &Node = crate::pickup_pack::rows::find(&pouch, name).unwrap();
                    assert_eq!(text(row, crate::pickup_pack::rows::DEAL), crate::pickup_pack::rows::QUIET_DEAL, "{kind} {name} never fills the pouch, so all five can be taken");
                    for (stem, i, _) in crate::dungeon_packs::GETS {
                        let f: Flow = flow(&mut rf, stem);
                        assert!(sound(&f).is_empty(), "{stem}");
                        let Ev::Action { next, .. } = f.events[i].kind else { panic!("{stem}") };
                        assert_eq!(counts(&f, next, name), whole(tag), "{kind} {loc} {stem}");
                        assert!(counts(&f, next, "Obj_Rupee_Green").is_empty(), "{stem}");
                    }
                }
                "shop" => {
                    let f: Flow = flow(&mut rf, "DisplayShop");
                    let asks: Vec<usize> = (0..f.events.len()).filter(|i| matches!(&f.events[*i].kind, Ev::Switch { params, .. } if param(params, "Value").as_deref() == Some(pack.as_str()))).collect();
                    assert_eq!(asks.len(), crate::dungeon_packs::SHOP_GRANTS);
                    for a in asks {
                        assert_eq!(counts(&f, a as u16, &pack), whole(tag), "{loc}");
                    }
                }
                "gift" | "cow" => {
                    let stem: String = d.flow.by_name(loc).unwrap().edits.iter().find(|e| e.role == "grant" || e.role == "offer").unwrap().file.trim_end_matches(".bfevfl").to_string();
                    let f: Flow = flow(&mut rf, &stem);
                    let content: String = crate::slice::silver_box::name(tag);
                    let adds: usize = f.events.iter().filter(|e| matches!(&e.kind, Ev::Action { params, .. } if param(params, "GameDataName").as_deref() == Some(count_flag(tag).unwrap().as_str()))).count();
                    assert!(adds > 0, "{kind} {loc} counts nothing in {stem}");
                    assert!(romfs.join(crate::pickup_pack::pack_of(&content)).is_file(), "{content}");
                    assert!(f.events.iter().any(|e| e.kind.params().is_some_and(|c| c.items.iter().any(|x| matches!(&x.1, Val::Str(s) if *s == content)))), "{kind} {loc} shows {content} in {stem}");
                }
                _ => assert!(grants(&d, &g.seed_file).unwrap().values().any(|c| c.tag == tag), "{loc}"),
            }
        }
        for l in languages(&rf).unwrap() {
            let es: Vec<sarc::Entry> = sarc::parse(&read(&mut rf, &l)).unwrap();
            let m: Msbt = msbt::parse(&sarc::get(&es, NAMES).unwrap().data).unwrap();
            for (_, tag, kind) in ANYWHERE.iter().filter(|x| x.2 != "chest") {
                let item: &str = room(tag).unwrap().item;
                let n: String = match *kind {
                    "gift" | "cow" => crate::slice::silver_box::name(tag),
                    "skull" => crate::slice::key_spots::dungeon_pick(&d, item).unwrap().hang(),
                    _ => crate::dungeon_packs::of(&d, item).unwrap().name(),
                };
                assert_eq!(msbt::to_markup(&m.text(&format!("{n}_GetMessage")).unwrap()), room(tag).unwrap().text, "{l} {n}");
            }
        }
        assert!(crate::flow_extra::analyzed::worked(&mut rf, &romfs).unwrap().is_none(), "an edited event calls a flow its row does not load");
        let _ = std::fs::remove_dir_all(&load);
    }

    #[test]
    fn what_stands_behind_the_sun_block_door_and_the_scythe_shortcut_gate_needs_all_five() {
        let d: Data = Data::load().unwrap();
        let p: Plan = plan(&with(true)).unwrap();
        let w: World = world_with(&d, &p.logic()).unwrap();
        let without = |tag: &str, gone: &[&str]| -> Placement {
            let mut v: Placement = crate::slice::fill::vanilla_place(&w, &d).unwrap();
            for name in room(tag).unwrap().spots.iter().map(|s| s.0).chain(gone.iter().copied()) {
                v.item[w.loc(name).unwrap()] = None;
            }
            v
        };
        let hall: [&str; 3] = ["Spirit Temple Hall After Sun Block Room Pot 1", "Spirit Temple Hall After Sun Block Room Pot 2", "Spirit Temple GS After Sun Block Room"];
        let alcove: [&str; 3] = ["Shadow Temple Early Silver Rupee Chest", "Shadow Temple Early Silver Rupee Pot 1", "Shadow Temple Early Silver Rupee Pot 2"];
        for (tag, names) in [("SunBlock", hall), ("Shortcut", alcove)] {
            let pl: Placement = without(tag, &[]);
            let it: ItemId = w.item(room(tag).unwrap().item).unwrap();
            for name in names {
                let l: LocId = w.loc(name).unwrap();
                assert!(!crate::search::explore(&w, &pl, &[it; 4]).loc_access(l), "{name} with 4");
                assert!(crate::search::explore(&w, &pl, &[it; 5]).loc_access(l), "{name} with 5");
            }
        }
        let it: ItemId = w.item(room("SunBlock").unwrap().item).unwrap();
        let key: ItemId = w.item("Small Key (Spirit Temple)").unwrap();
        let hover: ItemId = w.item("Hover Boots").unwrap();
        let held = |n: usize| -> Vec<ItemId> { std::iter::repeat_n(it, n).chain([key; 5]).chain([hover]).collect() };
        let l: LocId = w.loc("Spirit Temple Silver Gauntlets Chest").unwrap();
        assert!(crate::search::explore(&w, &without("SunBlock", &[]), &held(0)).loc_access(l), "the Longshot route needs no Silver Rupee");
        let walk: Placement = without("SunBlock", &["Water Temple Longshot Chest"]);
        assert!(!crate::search::explore(&w, &walk, &held(4)).loc_access(l), "on foot with 4");
        assert!(crate::search::explore(&w, &walk, &held(5)).loc_access(l), "on foot with 5");
    }

    #[test]
    fn the_logic_counts_the_room_items_the_spots_held() {
        let d: Data = Data::load().unwrap();
        let p: Plan = plan(&with(true)).unwrap();
        let w: World = world_with(&d, &p.logic()).unwrap();
        let v: Placement = crate::slice::fill::vanilla_place(&w, &d).unwrap();
        let world: String = ["Ganons Castle", "Ice Cavern", "Bottom of the Well", "Gerudo Training Ground", "Shadow Temple", "Spirit Temple"]
            .iter()
            .map(|f| std::fs::read_to_string(PB::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../data/logic/World/{f}.json"))).unwrap())
            .collect();
        for r in rooms().unwrap() {
            let i: ItemId = w.item(r.item).unwrap();
            for (name, _) in &r.spots {
                assert_eq!(v.get(w.loc(name).unwrap()), Some(i), "{name}");
            }
            let logic: String = r.item.replace("Silver Rupee (", "Silver_Rupee_").replace(')', "").replace(' ', "_");
            assert!(world.contains(&format!("({logic}, 5)")), "{logic}");
        }
    }

    fn custom(label: &str) -> SilverRoom {
        let k: SilverRoom = sr::load_rooms().unwrap().remove(0);
        SilverRoom { label: label.to_string(), shuffle: true, ..k }
    }

    fn patched(d: &Data, p: &Plan, rooms: &[SilverRoom]) -> World {
        let mut s: Spec = crate::slice::logic::world_spec(d, &p.logic(), None, &[]).unwrap();
        patch_logic(d, &mut s, rooms).unwrap();
        crate::slice::logic::world_from(s).unwrap()
    }

    fn both(silver: bool, timed: bool) -> Settings {
        let mut s: Settings = with(silver);
        s.set(crate::difficulty::gems::SETTING, Value::Bool(timed)).unwrap();
        s
    }

    #[test]
    fn the_shipped_rooms_add_no_custom_item_and_leave_the_world_as_it_was() {
        let d: Data = Data::load().unwrap();
        for s in [Settings::default(), with(true), both(true, true), both(false, true)] {
            let p: Plan = plan(&s).unwrap();
            assert!(p.silver_custom.is_empty());
            assert!(!p.notes.iter().any(|n| n.starts_with("Silver rupees are also shuffled")));
        }
        let p: Plan = plan(&with(true)).unwrap();
        let w0: World = world_with(&d, &p.logic()).unwrap();
        let w1: World = patched(&d, &p, &[]);
        assert_eq!((w0.items.names.clone(), w0.locs.len()), (w1.items.names.clone(), w1.locs.len()));
        let mut base: Placement = crate::slice::fill::vanilla_place(&w1, &d).unwrap();
        let before: Vec<Option<ItemId>> = base.item.clone();
        let free: Vec<LocId> = crate::slice::pick::pick(&d, &w1, &p).free;
        assert!(pool(&d, &w1, &p, &free, &mut base).unwrap().is_empty());
        assert_eq!(base.item, before);
        assert_eq!(custom_note(&[]), None);
    }

    #[test]
    fn a_shuffled_custom_room_beats_the_timer_and_a_door_room_or_a_taken_name_is_refused() {
        let with_sword = |mut s: Settings| -> Settings {
            s.set(crate::slice::pick::SWORD, Value::Bool(true)).unwrap();
            s
        };
        let timed_only: SilverRoom = SilverRoom { id: 9, label: "Timed Only".to_string(), shuffle: false, ..custom("x") };
        let rooms: Vec<SilverRoom> = vec![custom("Test Room"), timed_only];
        let labels = |s: &Settings| -> Vec<String> { customs(s, &rooms).unwrap().iter().map(|r| r.label.clone()).collect() };
        assert!(customs(&both(true, true), &rooms).is_err());
        assert_eq!(labels(&with_sword(both(true, true))), vec!["Test Room".to_string()]);
        assert_eq!(labels(&with_sword(both(true, false))), vec!["Test Room".to_string()]);
        assert!(labels(&both(false, true)).is_empty());
        assert!(labels(&Settings::default()).is_empty());
        assert_eq!(sr::active_rooms(&both(true, true), &rooms).unwrap()[0].mode, RoomMode::Shuffled);
        let empty_gate: SilverRoom = SilverRoom { key: "HyruleField_Child/empty_gate".to_string(), id: 21, map: "HyruleField_Child".to_string(), target: sr::Target::Gate { gate_id: "extra/gate_21".to_string(), shutter_hash: None, lock: None }, ..custom("Empty Gate") };
        let mut ed: crate::enemy_rando::data::Data = crate::enemy_rando::data::data().unwrap().clone();
        assert!(gate_opens(&ed, &empty_gate, "extra/gate_21", None, None).is_ok());
        ed.gates.get_mut("extra/gate_21").unwrap().opens = Some(crate::enemy_rando::data::Opens { locations: Vec::new(), exits: Vec::new(), entries: Vec::new() });
        let empty_err: String = gate_opens(&ed, &empty_gate, "extra/gate_21", None, None).unwrap_err().to_string();
        assert!(empty_err.contains("21") && empty_err.contains("extra/gate_21 has empty opens logic"), "{empty_err}");
        let bad_map: SilverRoom = SilverRoom { key: "KokiriForest_Adult/wrong_age".to_string(), map: "KokiriForest_Adult".to_string(), target: sr::Target::Gate { gate_id: "extra/gate_06".to_string(), shutter_hash: None, lock: None }, ..custom("Bad Age") };
        assert!(customs(&both(true, true), std::slice::from_ref(&bad_map)).is_err());
        let mut shutter_room: SilverRoom = sr::load_rooms().unwrap().remove(1);
        shutter_room.shuffle = true;
        let sh_err: String = customs(&both(true, true), std::slice::from_ref(&shutter_room)).unwrap_err().to_string();
        assert!(sh_err.contains("only chests or barriers are shuffled"), "{sh_err}");
        if let Some(r) = root() {
            let mut sh_rf: Romfs = Romfs::open(&r).unwrap();
            let sh_stage_err: String = crate::difficulty::gems::stage_shuffled(&mut sh_rf, &|_| None, std::slice::from_ref(&shutter_room)).unwrap_err().to_string();
            assert_eq!(sh_err, sh_stage_err);
        }
        let prefix_gate: SilverRoom = SilverRoom { key: "KokiriForest_Adult/prefix_age".to_string(), map: "KokiriForest_Adult".to_string(), target: sr::Target::Gate { gate_id: "KokiriForest_Child/HidingHole_Level_Hole_01_Prefab_8f2e".to_string(), shutter_hash: None, lock: None }, ..custom("Prefix Age") };
        assert!(customs(&both(true, true), std::slice::from_ref(&prefix_gate)).is_err());
        let d: Data = Data::load().unwrap();
        let p: Plan = plan(&with(true)).unwrap();
        let mut s: Spec = crate::slice::logic::world_spec(&d, &p.logic(), None, &[]).unwrap();
        assert!(patch_logic(&d, &mut s, std::slice::from_ref(&bad_map)).is_err());
        assert!(customs(&with(true), &[custom("Ice Cavern Push Block")]).unwrap_err().to_string().contains("already a vanilla"));
        let mut s: Spec = crate::slice::logic::world_spec(&d, &p.logic(), None, &[]).unwrap();
        assert!(patch_logic(&d, &mut s, &[custom("Dodongos Cavern Staircase")]).unwrap_err().to_string().contains("already an item"));
        assert_eq!(custom_item("  Test Room "), "Silver Rupee (Test Room)");
        assert!(is_custom(&rooms, "Silver Rupee (Test Room)") && !is_custom(&rooms, super::rooms().unwrap()[0].item) && !is_custom(&rooms, "Test Room"));
    }

    #[test]
    fn an_unshuffled_target_chest_is_refused_in_customs_and_plan() {
        let room: SilverRoom = custom("Test Room");
        let check_err = |s: &Settings, why: &str| {
            let err: String = customs(s, std::slice::from_ref(&room)).unwrap_err().to_string();
            assert!(err.contains(&room.key), "{err}");
            assert!(err.contains(crate::slice::pick::SWORD_CHEST), "{err}");
            assert!(err.contains(why), "{err}");
            sr::with_fixture(&shuffled_kokiri_fixture(), || {
                let plan_err: String = plan(s).unwrap_err().to_string();
                assert!(plan_err.contains(&room.key), "{plan_err}");
                assert!(plan_err.contains(crate::slice::pick::SWORD_CHEST), "{plan_err}");
                assert!(plan_err.contains(why), "{plan_err}");
            });
        };
        let s_sword_off: Settings = with(true);
        check_err(&s_sword_off, "Kokiri Sword shuffle is off");
        let mut s_dungeons: Settings = with(true);
        s_dungeons.set(crate::slice::pick::SWORD, Value::Bool(true)).unwrap();
        s_dungeons.set("shuffle_chests", Value::s("dungeons")).unwrap();
        check_err(&s_dungeons, "chest shuffle is dungeons only");
        let mut s_off: Settings = with(true);
        s_off.set(crate::slice::pick::SWORD, Value::Bool(true)).unwrap();
        s_off.set("shuffle_chests", Value::s("off")).unwrap();
        check_err(&s_off, "chest shuffle is off");
        let mut s_ok: Settings = with(true);
        s_ok.set(crate::slice::pick::SWORD, Value::Bool(true)).unwrap();
        assert_eq!(customs(&s_ok, std::slice::from_ref(&room)).unwrap().len(), 1);
        sr::with_fixture(&shuffled_kokiri_fixture(), || {
            let p: Plan = plan(&s_ok).unwrap();
            assert_eq!(p.silver_custom.len(), 1);
            assert_eq!(p.silver_custom[0].key, "KokiriForest_Child/sword_chest");
        });
    }

    #[test]
    fn the_target_chest_needs_all_five_custom_silver_rupees() {
        let d: Data = Data::load().unwrap();
        let p: Plan = plan(&with(true)).unwrap();
        let r: SilverRoom = custom("Test Room");
        let w: World = patched(&d, &p, std::slice::from_ref(&r));
        let pl: Placement = crate::slice::fill::vanilla_place(&w, &d).unwrap();
        let name: &str = chest_loc(&d, crate::difficulty::gems::KOKIRI_SWORD_CHEST).unwrap();
        let l: LocId = w.loc(name).unwrap();
        let it: ItemId = w.item(&custom_item(&r.label)).unwrap();
        for n in 0..=4 {
            assert!(!crate::search::explore(&w, &pl, &vec![it; n]).loc_access(l), "{name} with {n}");
        }
        assert!(crate::search::explore(&w, &pl, &vec![it; 5]).loc_access(l), "{name} with 5");
        let plain: World = world_with(&d, &p.logic()).unwrap();
        let vp: Placement = crate::slice::fill::vanilla_place(&plain, &d).unwrap();
        assert!(crate::search::explore(&plain, &vp, &[]).loc_access(plain.loc(name).unwrap()), "{name} needs nothing without the room");
    }

    #[test]
    fn a_custom_room_puts_five_items_in_the_pool_that_only_chests_hold() {
        let d: Data = Data::load().unwrap();
        let mut p: Plan = plan(&with(true)).unwrap();
        p.silver_custom = vec![custom("Test Room"), SilverRoom { id: 9, label: "Other Room".to_string(), ..custom("x") }];
        let w: World = patched(&d, &p, &p.silver_custom);
        let vanilla: Placement = crate::slice::fill::vanilla_place(&w, &d).unwrap();
        let free: Vec<LocId> = crate::slice::pick::pick(&d, &w, &p).free;
        let mut base: Placement = vanilla.clone();
        let notes: Vec<String> = pool(&d, &w, &p, &free, &mut base).unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        for r in &p.silver_custom {
            let it: ItemId = w.item(&custom_item(&r.label)).unwrap();
            let at: Vec<LocId> = free.iter().copied().filter(|l| base.get(*l) == Some(it)).collect();
            assert_eq!(at.len(), COPIES, "{}", r.label);
            for l in &at {
                assert!(!is_spot(&w.locs[*l].name));
                assert!(crate::slice::place_rules::junk(&d, &w.items.names[vanilla.get(*l).unwrap()]) || crate::boss_souls::pool::SPARE.contains(&w.items.names[vanilla.get(*l).unwrap()].as_str()));
            }
            for l in 0..w.locs.len() {
                assert_eq!(allowed(&d, &w, &p, it, l), chest_ok(&d, &w.locs[l].name), "{}", w.locs[l].name);
            }
        }
        assert_eq!(free.iter().filter(|l| base.get(**l) != vanilla.get(**l)).count(), 2 * COPIES);
        let note: String = custom_note(&p.silver_custom).unwrap();
        assert!(note.contains("Silver Rupee (Test Room)") && note.contains("Silver Rupee (Other Room)"), "{note}");
    }

    #[test]
    fn too_few_chests_for_the_silver_rupee_items_is_an_error() {
        assert!(fits(25, 0, 25, 0).is_ok());
        assert!(fits(30, 5, 25, 1).is_ok());
        assert!(fits(30, 4, 25, 1).unwrap_err().to_string().contains(TOO_FEW_CHESTS));
        assert!(fits(29, 29, 25, 1).unwrap_err().to_string().contains(TOO_FEW_SPOTS));
        assert!(fits(34, 34, 25, 2).unwrap_err().to_string().contains("35 Silver Rupee items"));
        let d: Data = Data::load().unwrap();
        let mut p: Plan = plan(&with(true)).unwrap();
        p.silver_custom = vec![custom("Test Room")];
        let w: World = patched(&d, &p, &p.silver_custom);
        let all: Vec<LocId> = crate::slice::pick::pick(&d, &w, &p).free;
        let chests: Vec<LocId> = all.iter().copied().filter(|l| chest_ok(&d, &w.locs[*l].name)).collect();
        let few: Vec<LocId> = all.iter().copied().filter(|l| !chest_ok(&d, &w.locs[*l].name)).chain(chests.iter().copied().take(COPIES - 1)).collect();
        let mut base: Placement = crate::slice::fill::vanilla_place(&w, &d).unwrap();
        let before: Vec<Option<ItemId>> = base.item.clone();
        assert!(pool(&d, &w, &p, &few, &mut base).unwrap_err().to_string().contains(TOO_FEW_CHESTS));
        assert_eq!(base.item, before, "nothing is placed when the chests are too few");
    }

    #[test]
    fn a_silver_rupee_in_a_trap_chest_opens_the_trap_chest_and_routes_it() {
        let Some(r) = root() else { return };
        let d: Data = Data::load().unwrap();
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        for name in crate::slice::trap_chests::NAMES {
            let c = d.cat.by_name(name).unwrap();
            assert_eq!(c.item, crate::slice::trap_chests::ACTOR, "{name}");
            for x in &c.refs {
                let g: BM<u64, Credit> = BM::from([(x.hash, Credit::of_room(room("Light").unwrap()).unwrap())]);
                for f in &x.files {
                    let mut y: Byml = Byml::parse(&rf.read_zs(f).unwrap()).unwrap();
                    let (mut used, mut hit): (Used, BS<u64>) = (BM::new(), BS::new());
                    assert_eq!(mark(&mut y, &g, &mut used, &mut hit).unwrap(), 1, "{name} in {f}");
                    all_found(&g, &hit).unwrap();
                    let y: Byml = Byml::parse(&y.write().unwrap()).unwrap();
                    let a: &Node = y.root.get("Actors").unwrap().as_arr().unwrap().iter().find(|a| hash_of(a) == Some(x.hash)).unwrap();
                    assert_eq!(text(a, "Gyaml"), crate::slice::trap_chests::CHEST, "{name}");
                    let dy: &Node = a.get("Dynamic").unwrap();
                    assert_eq!(text(dy, DROP), crate::slice::silver_box::name("Light"), "{name}");
                    assert_eq!(text(dy, "GetEventName"), event_name("Light", Size::of_gyaml(crate::slice::trap_chests::CHEST)), "{name}");
                }
            }
        }
        // The build gives such a chest a saved flag (trap_chests::stage) through trap_hashes.
        let mut s: crate::settings::seed::SeedFile = generate_data(&d, &roomy(), "silver trap", &GenOpts::default()).unwrap().seed_file;
        let light: &str = crate::slice::trap_chests::NAMES[3];
        s.placements.insert(light.to_string(), rooms().unwrap()[1].item.to_string());
        assert!(trap_hashes(&d, &s).contains(&d.cat.by_name(light).unwrap().refs[0].hash));
    }

    fn shuffled_kokiri_fixture() -> String {
        let at: usize = sr::ROOMS.find("\"id\": 1,").unwrap();
        let off: &str = "\"shuffle\": false";
        let k: usize = at + sr::ROOMS[at..].find(off).unwrap();
        format!("{}\"shuffle\": true{}", &sr::ROOMS[..k], &sr::ROOMS[k + off.len()..])
    }

    #[test]
    fn a_shuffled_custom_room_builds_with_its_hidden_chest_saved_flags_pouch_and_text() {
        let Some(r) = root() else { return };
        sr::with_fixture(&shuffled_kokiri_fixture(), || {
            let room: SilverRoom = sr::load_rooms().unwrap().into_iter().find(|x| x.id == 1).unwrap();
            assert!(room.shuffle && room.key == "KokiriForest_Child/sword_chest");
            let sr::Target::Chest { chest_hash } = room.target else { panic!("row 1 is not a chest room") };
            let d: Data = Data::load().unwrap();
            let mut s: Settings = roomy();
            s.set(crate::slice::pick::SWORD, Value::Bool(true)).unwrap();
            let mut failed: Vec<String> = Vec::new();
            let mut made: Option<Generated> = None;
            for n in 0..10 {
                match generate_data(&d, &s, &format!("silver custom build {n}"), &GenOpts::default()) {
                    Ok(x) => {
                        made = Some(x);
                        break;
                    }
                    Err(e) => failed.push(e.to_string()),
                }
            }
            eprintln!("seed texts that failed before one generated: {} {failed:?}", failed.len());
            let g: Generated = made.unwrap_or_else(|| panic!("no seed in 10 texts: {failed:?}"));
            let item: String = custom_item(&room.label);
            assert_eq!(g.seed_file.placements.values().filter(|v| **v == item).count(), COPIES, "the seed places five {item}");
            let chest_name: String = chest_loc(&d, chest_hash).unwrap().to_string();
            let load: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target/silver_custom_mods");
            let _ = std::fs::remove_dir_all(&load);
            let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &r, &load, "ootrr-silver-custom", crate::modpack::Host::Longshot).unwrap();
            let romfs: PB = b.root.join("romfs");
            let mut rf: Romfs = Romfs::open(&r).unwrap();
            let stat: String = crate::difficulty::gems::file_of(&room.map, "Static");
            let y: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(romfs.join(&stat)).unwrap()).unwrap()).unwrap();
            let acts: &[Node] = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
            let chest: &Node = acts.iter().find(|a| hash_of(a) == Some(chest_hash)).unwrap();
            assert!(text(chest, "Gyaml").ends_with("_NoBake"), "{}", text(chest, "Gyaml"));
            let dy: &Node = chest.get("Dynamic").unwrap();
            let got: &str = g.seed_file.placements[&chest_name].as_str();
            if let Some(line) = b.chests.iter().find(|c| c.name == chest_name) {
                assert_eq!(text(dy, DROP), line.new_actor, "{chest_name} holds {got}");
            } else if let Some(sr) = room_of_item(got) {
                assert_eq!(text(dy, DROP), crate::slice::silver_box::name(sr.tag), "{chest_name} holds {got}");
            } else {
                assert_eq!(d.vanilla_of(&chest_name), Some(got), "{chest_name} missing from built chests");
            }
            let list: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(romfs.join(crate::chest_slot::LIST)).unwrap()).unwrap()).unwrap();
            let mut five: Vec<String> = sr::got_flags(&room).to_vec();
            five.push(sr::won_flag(&room));
            for n in &five {
                assert!(crate::difficulty::saved_flags::has(&list, n), "{n} is not in the built game data list");
            }
            let tag: String = Credit::of_custom(&room).tag;
            crate::slice::silver_box::check(&mut rf, &romfs, &[crate::slice::silver_box::name(&tag)]).unwrap();
            for l in languages(&rf).unwrap() {
                let es: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(&std::fs::read(romfs.join(&l)).unwrap()).unwrap()).unwrap();
                let m: Msbt = msbt::parse(&sarc::get(&es, NAMES).unwrap().data).unwrap();
                let n: String = crate::slice::silver_box::name(&tag);
                assert!(m.raw(&n).is_some() || ["_Name", "_GetMessage", "_GetCaption"].iter().any(|s| m.raw(&format!("{n}{s}")).is_some()), "{l} {n}");
            }
            for path in [BIG_FLOW, SMALL_FLOW] {
                let bf: Bf = Bf::parse(&rf.zs.decompress(&std::fs::read(romfs.join(path)).unwrap()).unwrap()).unwrap();
                assert!(bf.flows[0].entries.iter().any(|e| e.name == entry_name(&tag)), "{path}");
            }
            assert!(crate::flow_extra::analyzed::worked(&mut rf, &romfs).unwrap().is_none(), "an edited event calls a flow its row does not load");
        });
    }

    #[test]
    fn a_shuffled_barrier_room_enforces_logic_places_barrier_and_builds() {
        let Some(r) = root() else { return };
        let fixture: &str = r#"{
  "KokiriForest_Child/kf_exit_gate": {
    "id": 11, "map": "KokiriForest_Child", "room": null, "label": "KF Exit Gate",
    "target": {"kind": "gate", "gate_id": "extra/gate_06"},
    "spots": [[30.0, 113.0, -15.0], [32.0, 113.0, -15.0], [34.0, 113.0, -15.0], [36.0, 113.0, -15.0], [38.0, 113.0, -15.0]],
    "timed": true, "seconds": 30.0, "switch": null, "counter": null,
    "needs_unshuffled_entrances": false, "shuffle": true, "enabled": true, "notes": {}
  },
  "SacredForestMeadow_Child/sfm_scrub_gate": {
    "id": 12, "map": "SacredForestMeadow_Child", "room": null, "label": "SFM Scrub Gate",
    "target": {"kind": "gate", "gate_id": "extra/gate_01"},
    "spots": [[-6.0, 104.0, -55.0], [-7.0, 104.0, -56.0], [-5.0, 104.0, -57.0], [-8.0, 104.0, -58.0], [-6.5, 104.0, -59.0]],
    "timed": false, "seconds": 30.0, "switch": null, "counter": null,
    "needs_unshuffled_entrances": false, "shuffle": true, "enabled": true, "notes": {}
  }
}"#;
        sr::with_fixture(fixture, || {
            let d: Data = Data::load().unwrap();
            let mut s: Settings = with(true);
            s.set(crate::difficulty::GATES, Value::Bool(true)).unwrap();
            s.set("shuffle_freestanding_items", Value::s("all")).unwrap();
            let p_closed: Plan = plan(&s).unwrap();
            assert!(!p_closed.difficulty.gate_list().iter().any(|g| g.id == 6), "closed-forest claimed gate 6 is excluded from enemy_gates");
            assert!(!p_closed.difficulty.gate_list().iter().any(|g| g.id == 1), "claimed gate 1 is excluded from enemy_gates");
            let w: World = patched(&d, &p_closed, &p_closed.silver_custom);
            let pl: Placement = crate::slice::fill::vanilla_place(&w, &d).unwrap();
            let real_items: Vec<ItemId> = (0..w.items.names.len()).filter(|&id| !w.items.event[id]).collect();
            let kf_item: ItemId = w.item(&custom_item("KF Exit Gate")).unwrap();
            let sfm_item: ItemId = w.item(&custom_item("SFM Scrub Gate")).unwrap();
            for (loc_name, guard_item) in [("Deku Tree Map Chest", kf_item), ("Song from Saria", sfm_item)] {
                let loc: LocId = w.loc(loc_name).unwrap();
                let mut bag: Vec<ItemId> = real_items.iter().copied().filter(|&id| id != kf_item && id != sfm_item).collect();
                bag.extend(vec![kf_item; if guard_item == kf_item { 4 } else { 5 }]);
                bag.extend(vec![sfm_item; if guard_item == sfm_item { 4 } else { 5 }]);
                assert!(!crate::search::explore(&w, &pl, &bag).loc_access(loc), "{loc_name} blocked at 4");
                bag.push(guard_item);
                assert!(crate::search::explore(&w, &pl, &bag).loc_access(loc), "{loc_name} open at 5");
            }
            s.set(crate::difficulty::FOREST, Value::s("open")).unwrap();
            let p: Plan = plan(&s).unwrap();
            assert_eq!(p.silver_custom.len(), 2);
            assert!(!p.difficulty.gate_list().iter().any(|g| g.id == 1));
            let g: Generated = generate_data(&d, &s, "silver barrier build", &GenOpts::default()).unwrap();
            for room in &p.silver_custom {
                let item: String = custom_item(&room.label);
                assert_eq!(g.seed_file.placements.values().filter(|v| **v == item).count(), COPIES, "{item}");
            }
            let load: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target/silver_barrier_mods");
            let _ = std::fs::remove_dir_all(&load);
            let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &r, &load, "ootrr-silver-barrier", crate::modpack::Host::Longshot).unwrap();
            let romfs: PB = b.root.join("romfs");
            let mut rf: Romfs = Romfs::open(&r).unwrap();
            let pack_path: PB = romfs.join(crate::difficulty::gems::pack_of(crate::difficulty::gems::BARRIER));
            assert!(pack_path.is_file(), "cloned barrier pack exists");
            let es: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(&std::fs::read(&pack_path).unwrap()).unwrap()).unwrap();
            let root_ai: &[u8] = &sarc::get(&es, crate::difficulty::gems::BARRIER_ROOT_OWN).unwrap().data;
            let ainb: crate::ainb::Ainb = crate::ainb::Ainb::parse(root_ai).unwrap();
            assert!(crate::ainb::audit(&ainb).is_empty());
            for room in &p.silver_custom {
                let stat: String = crate::difficulty::gems::file_of(&room.map, "Static");
                let van: Byml = Byml::parse(&rf.read_zs(&stat).unwrap()).unwrap();
                let van_barriers: usize = van.root.get("Actors").and_then(|a| a.as_arr()).unwrap().iter().filter(|a| text(a, "Gyaml") == crate::difficulty::gates::BARRIER).count();
                let y: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(romfs.join(&stat)).unwrap()).unwrap()).unwrap();
                let acts: &[Node] = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
                assert!(acts.iter().any(|a| text(a, "Gyaml") == crate::difficulty::gems::BARRIER), "{}", room.map);
                let now_barriers: usize = acts.iter().filter(|a| text(a, "Gyaml") == crate::difficulty::gates::BARRIER).count();
                assert_eq!(now_barriers, van_barriers, "enemy_gates did not double-place in {}", room.map);
            }
            for id in ["01", "06"] {
                let prefix: String = format!("{}{id}_", crate::difficulty::gates::PREFIX);
                assert!(!std::fs::read_dir(romfs.join("Logic")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(&prefix)), "unexpected {prefix}");
            }
            let zora_stat: String = crate::difficulty::gems::file_of("ZoraRiver_Child", "Static");
            let zy: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(romfs.join(&zora_stat)).unwrap()).unwrap()).unwrap();
            let zacts: &[Node] = zy.root.get("Actors").and_then(|a| a.as_arr()).unwrap();
            assert!(zacts.iter().any(|a| text(a, "Gyaml") == crate::difficulty::gates::BARRIER), "other enemy_gates still place normally");
            assert!(crate::flow_extra::analyzed::worked(&mut rf, &romfs).unwrap().is_none());
            let _ = std::fs::remove_dir_all(&load);
        });
    }

    #[test]
    fn a_built_mod_swaps_only_the_token_hashes_and_routes_every_silver_chest() {
        let Some(r) = root() else { return };
        let d: Data = Data::load().unwrap();
        let spots: [&str; 16] = [
            "GC Maze Center Chest",
            "DMT Chest",
            "Colossus Grotto Beamos Chest",
            "HF South Poe Chest",
            "KF Midos Top Left Chest",
            "KF Midos Top Right Chest",
            "KF Midos Bottom Left Chest",
            "KF Midos Bottom Right Chest",
            "KF Storms Grotto Chest",
            "Kak Open Grotto Chest",
            "SFM Wolfos Grotto Chest",
            "GC Maze Left Chest",
            "GC Maze Right Chest",
            "GV Chest",
            "LH Poe Chest",
            "HF East Poe Chest",
        ];
        assert_eq!(spots.len(), rooms().unwrap().len(), "one chest per room");
        let entries: Vec<crate::slice::plando::Entry> = spots.iter().zip(rooms().unwrap()).map(|(l, r)| crate::slice::plando::parse(&format!("{l}={}", r.item)).unwrap()).collect();
        let g: Generated = generate_data(&d, &roomy(), "silver build", &GenOpts { plando: entries, ..GenOpts::default() }).unwrap();
        let load: PB = PB::from(env!("CARGO_MANIFEST_DIR")).join("../../target/silver_mods");
        let _ = std::fs::remove_dir_all(&load);
        let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &r, &load, "ootrr-silver", crate::modpack::Host::Longshot).unwrap();
        let romfs: PB = b.root.join("romfs");
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let ours: BS<u64> = rooms().unwrap().iter().flat_map(|r| r.spots.iter().flat_map(|s| s.1.iter().copied())).collect();
        let chests: BM<u64, Credit> = grants(&d, &g.seed_file).unwrap();
        assert_eq!(chests.values().map(|c| c.tag.as_str()).collect::<BS<&str>>().len(), rooms().unwrap().len());
        let mut swapped: BS<u64> = BS::new();
        let mut routed: BS<u64> = BS::new();
        for f in crate::placement::banc_files(&rf).unwrap() {
            let p: PB = romfs.join(&f);
            if !p.is_file() {
                continue;
            }
            let old: Byml = Byml::parse(&rf.read_zs(&f).unwrap()).unwrap();
            let new: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(&p).unwrap()).unwrap()).unwrap();
            let olds: &[Node] = old.root.get("Actors").unwrap().as_arr().unwrap();
            let news: &[Node] = new.root.get("Actors").unwrap().as_arr().unwrap();
            let gates: usize = rooms().unwrap().iter().filter(|r| matches!(r.hold, Hold::Gate(..)) && r.files.contains(&f.as_str())).count();
            let added: usize = if f == crate::qol::dampe_race::GRAVE { 2 } else { gates * crate::slice::silver_rooms::STAND_INS };
            assert_eq!(olds.len() + added, news.len(), "{f}");
            for (a, b) in olds.iter().zip(news) {
                let h: u64 = hash_of(a).unwrap_or(0);
                if text(a, "Gyaml") == TOKEN {
                    if ours.contains(&h) {
                        assert!(text(b, "Gyaml").starts_with("Obj_Rupee_"), "{h} in {f} is {}", text(b, "Gyaml"));
                        let loc: &str = rooms().unwrap().iter().flat_map(|r| r.spots.iter()).find(|s| s.1.contains(&h)).unwrap().0;
                        assert_eq!(junk(&g.seed_file.placements[loc]), Some(text(b, "Gyaml")), "{loc}");
                        swapped.insert(h);
                    } else {
                        assert_eq!(text(b, "Gyaml"), TOKEN, "a token outside the slice moved, {h} in {f}");
                    }
                }
                if let Some(tag) = chests.get(&h) {
                    let dy: &Node = b.get("Dynamic").unwrap();
                    assert_eq!(text(dy, DROP), crate::slice::silver_box::name(&tag.tag), "{h}");
                    assert_eq!(text(dy, "GetEventName"), event_name(&tag.tag, Size::of_gyaml(text(b, "Gyaml"))), "{h}");
                    routed.insert(h);
                }
            }
        }
        assert_eq!(swapped, ours);
        assert_eq!(routed, chests.keys().copied().collect::<BS<u64>>());
        let table: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(romfs.join(SETTING_TABLE)).unwrap()).unwrap()).unwrap();
        let mut flows: HM<String, Flow> = HM::new();
        for (path, stem) in [(BIG_FLOW, "Dm_SY_Treasurebox"), (SMALL_FLOW, "Dm_SY_TreasureboxSmall")] {
            let bf: Bf = Bf::parse(&rf.zs.decompress(&std::fs::read(romfs.join(path)).unwrap()).unwrap()).unwrap();
            let f: Flow = bf.flows[0].clone();
            assert!(sound(&f).is_empty(), "{path}");
            for room in rooms().unwrap() {
                assert!(f.entries.iter().any(|e| e.name == entry_name(room.tag)), "{path} {}", room.tag);
            }
            flows.insert(stem.to_string(), f);
        }
        for room in rooms().unwrap() {
            for size in [Size::Small, Size::Big] {
                let row: &Node = table.root.as_arr().unwrap().iter().find(|x| text(x, "__RowId") == event_name(room.tag, size)).unwrap();
                assert_eq!(text(row, "EntryPointName"), entry_name(room.tag));
            }
        }
        let made: Vec<String> = rooms().unwrap().iter().map(|r| crate::slice::silver_box::name(r.tag)).collect();
        crate::slice::silver_box::check(&mut rf, &romfs, &made).unwrap();
        for (stem, f) in &flows {
            for room in rooms().unwrap() {
                let e: &Entry = f.entries.iter().find(|e| e.name == entry_name(room.tag)).unwrap();
                let Ev::Sub { next, params, .. } = &f.events[usize::from(e.subs[0])].kind else { panic!("{stem} {}", room.tag) };
                assert_eq!(*next, NONE, "{stem} {}: nothing is said after the get window", room.tag);
                assert_eq!(params.as_ref().and_then(|c| c.get("ContentName")), Some(&Val::Str(crate::slice::silver_box::name(room.tag))), "{stem} {}", room.tag);
                let talks: usize = f.events.iter().filter(|x| matches!(&x.kind, Ev::Action { params: Some(c), .. } if matches!(c.get("MessageId"), Some(Val::Str(m)) if m.contains("Silver_")))).count();
                assert_eq!(talks, 0, "{stem}: no Silver Rupee line of its own");
            }
        }
        for l in languages(&rf).unwrap() {
            let es: Vec<sarc::Entry> = sarc::parse(&rf.zs.decompress(&std::fs::read(romfs.join(&l)).unwrap()).unwrap()).unwrap();
            let m: Msbt = msbt::parse(&sarc::get(&es, NAMES).unwrap().data).unwrap();
            for room in rooms().unwrap() {
                let n: String = crate::slice::silver_box::name(room.tag);
                for sfx in ["_Name", "_GetMessage", "_GetCaption"] {
                    assert!(m.raw(&format!("{n}{sfx}")).is_some(), "{l} {n}{sfx}");
                }
                let said: String = msbt::to_markup(&m.text(&format!("{n}_GetMessage")).unwrap());
                assert_eq!(said, room.text, "{l} {n}");
                assert!(!said.to_lowercase().contains("green"), "{l} {n}");
            }
        }
        assert!(crate::flow_extra::analyzed::worked(&mut rf, &romfs).unwrap().is_none(), "an edited event calls a flow its row does not load");
        let mut s: crate::flow_sim::run::Sim = crate::flow_extra::sim::sim(&r, flows).unwrap();
        let list: Byml = Byml::parse(&rf.zs.decompress(&std::fs::read(romfs.join(crate::chest_slot::LIST)).unwrap()).unwrap()).unwrap();
        s.db.defs.extend(crate::flow_sim::db::Db::from_list(&list).unwrap().defs);
        for room in rooms().unwrap() {
            for flow in ["Dm_SY_Treasurebox", "Dm_SY_TreasureboxSmall"] {
                for k in 0..=4 {
                    let set: Vec<(String, String)> = room.spare.iter().enumerate().map(|(i, f)| (f.to_string(), (i < k).to_string())).collect();
                    let sc = crate::flow_extra::sim::Scene { flow: flow.to_string(), entry: entry_name(room.tag), set, own: Vec::new() };
                    let fins = crate::flow_extra::sim::run(&mut s, &sc).unwrap();
                    assert!(!fins.is_empty(), "{} {flow} {k}", room.tag);
                    assert_eq!(crate::flow_extra::sim::broken(&fins), 0, "{} {flow} {k}", room.tag);
                    for fin in &fins {
                        let wrote: BS<String> = fin.m.writes.iter().filter(|(_, v)| v.as_str() == "true").map(|(n, _)| n.clone()).filter(|n| room.spare.contains(&n.as_str()) || room.solved.contains(&n.as_str())).collect();
                        let want: BS<String> = if k < 4 { BS::from([room.spare[k].to_string()]) } else { room.solved.iter().map(|x| x.to_string()).collect() };
                        assert_eq!(wrote, want, "{} {flow} {k}", room.tag);
                    }
                }
            }
        }
        for room in rooms().unwrap() {
            let p: PB = room.logic.split('/').fold(romfs.clone(), |a, s| a.join(s));
            let a: crate::ainb::Ainb = crate::ainb::Ainb::parse(&std::fs::read(&p).unwrap()).unwrap();
            for f in room.solved.iter().copied() {
                assert_eq!(crate::slice::silver_rooms::setters(&a, f).is_empty(), room.cut.is_empty() || room.cut.contains(&f),"{} {f}", room.tag);
            }
        }
        let _ = std::fs::remove_dir_all(&load);
    }
}
