use super::paths::Set;
use crate::area_intros as ai;
use crate::bfevfl::{Bf, Kind, Val};
use crate::bombchu_bag::Bag;
use crate::dungeon_scenes as ds;
use crate::error::{Error as E, Res};
use crate::open_world::zelda;
use crate::romfs::Romfs;
use crate::scene_bypass as by;
use crate::start_defaults::Edit;
use crate::start_state::{self as ss, Ops};
use crate::story_skip::{self as sk, SceneGive, SheikCut, SongTrigger};

pub type Patch = fn(&Case, &mut Romfs, &mut Bf) -> Res<()>;

pub struct Case {
    pub name: &'static str,
    pub flow: &'static str,
    pub patch: Patch,
    pub sets: &'static [&'static Set],
    pub ops: fn() -> Ops,
}

pub const STARTS: [(&str, &str, &Set); 2] = [(ds::SPIRIT, ds::MEETING, SPIRIT_MET), (ds::SPIRIT, ds::CRAWL, SPIRIT_TAKEN)];

const SHADOW_DONE: &Set = &[("Step_SageOfShadow", "Complete")];
const ICE_READY: &Set = &[("Step_SubEvent_GetIceArrow", "Step00")];
const FIRE_READY: &Set = &[("Step_Get_StoneOfFire", "KakarikoVillageLetter")];
const WATER_READY: &Set = &[("Step_Get_StoneOfWater", "Step01")];
const SPIRIT_MET: &Set = &[("Step_SageOfSpirit", "Step05")];
const SPIRIT_TAKEN: &Set = &[("Step_SageOfSpirit", "Step07")];
const ESCAPE_READY: &Set = &[("Step_DoorOfTime", "Step03")];
const DRAW_READY: &Set = &[("Step_DoorOfTime", "Step06")];
const DOOR_READY: &Set = &[("Step_DoorOfTime", "Step05")];
const BRIDGE_READY: &Set = &[("Step_Defeat_Ganon", "Step01")];
const SWALLOW_READY: &Set = &[("Step_Get_StoneOfWater", "Step08"), ("Get_StoneOfWater_Animal_Fish_Blue", "true")];
const COLOSSUS_READY: &Set = &[("Step_SageOfSpirit", "Step03")];
const DEKU_READY: &Set = &[("Step_Get_StoneOfForest", "GoInside")];
const FOREST_READY: &Set = &[("Step_SageOfForest", "Step04")];
const WATERFALL_READY: &Set = &[("Zorariver_TheWaterfallsplits", "true")];
const GATE_READY: &Set = &[("Step_SageOfWater", "Step04")];
const KING_READY: &Set = &[("Step_Get_StoneOfWater", "Step06")];

pub const ARRIVALS: [&Set; 3] = [ICE_READY, FIRE_READY, WATER_READY];

fn give() -> SceneGive {
    SceneGive { actor: "Item_Bottle".to_string(), family: None, key: None, line: None, mark: None, bag: Bag::One }
}

fn none() -> Ops {
    Ops::default()
}

pub fn dungeons() -> Ops {
    let flags: Vec<(String, bool)> = ds::edits()
        .into_iter()
        .filter_map(|e| match e {
            Edit::Bool(n, v) => Some((n, v)),
            _ => None,
        })
        .collect();
    Ops { flags, ..Ops::default() }
}

pub fn arrivals() -> Ops {
    let mut o: Ops = ss::first_visit();
    o.flags.extend(ai::start_flags());
    let seen: Ops = ss::visits(&o);
    o.extend(seen);
    o
}

fn letter() -> Ops {
    let mut o: Ops = ss::kakariko(&[]);
    o.extend(zelda::new_game(false));
    o
}

fn meeting(_c: &Case, _rf: &mut Romfs, b: &mut Bf) -> Res<()> {
    zelda::order(b, zelda::CASTLE_FLOW)?;
    zelda::malon_gift(b)?;
    zelda::meeting(b, &give(), &give())
}

fn sheik(c: &Case, _rf: &mut Romfs, b: &mut Bf) -> Res<()> {
    let cut: &SheikCut = sk::SHEIK_CUTS.iter().find(|s| s.scene == c.flow).ok_or(E::Format("skip parity: no such Sheik scene"))?;
    sk::patch_sheik(b, cut)
}

fn song(c: &Case, rf: &mut Romfs, b: &mut Bf) -> Res<()> {
    let t: &SongTrigger = sk::SONG_TRIGGERS.iter().find(|t| t.loc == c.name).ok_or(E::Format("skip parity: no such song"))?;
    let writes: Vec<sk::Write> = sk::scene_writes(rf, t.give)?;
    let gives: Vec<SceneGive> = (0..=t.also.len()).map(|_| give()).collect();
    sk::patch_song_trigger(b, t, &writes, &gives)
}

fn fairy(c: &Case, _rf: &mut Romfs, b: &mut Bf) -> Res<()> {
    sk::patch_fairy_give(b, c.flow, &give())
}

fn endings(_c: &Case, _rf: &mut Romfs, b: &mut Bf) -> Res<()> {
    sk::patch_endings(b)?;
    sk::patch_fire_ending(b)?;
    let gives: Vec<(&str, &[&str], SceneGive)> = sk::REWARD_SCENES.iter().map(|(_, scene, extra)| (*scene, *extra, give())).collect();
    sk::patch_reward_gives(b, &gives)
}

fn area(c: &Case, _rf: &mut Romfs, b: &mut Bf) -> Res<()> {
    cut_arrivals(c.flow, b)
}

pub const RIVER_FLAG: &str = "HavePlayedEvent.Dm_ZoraRiver_0000";

pub const fn river_owl() -> Case {
    story("River owl", "Get_StoneOfWater", |_, _, b| sk::patch_river_owl(b))
}

pub fn broken_river_owl(_c: &Case, _rf: &mut Romfs, b: &mut Bf) -> Res<()> {
    sk::patch_river_owl(b)?;
    for e in b.flows.iter_mut().flat_map(|f| f.events.iter_mut()) {
        let Kind::Action { params: Some(p), .. } = &mut e.kind else {
            continue;
        };
        for (_, v) in p.items.iter_mut().filter(|(_, v)| *v == Val::Str(RIVER_FLAG.to_string())) {
            *v = Val::Str("HavePlayedEvent.Dm_Kokiri_0150".to_string());
        }
    }
    Ok(())
}

const fn story(name: &'static str, flow: &'static str, patch: Patch) -> Case {
    Case { name, flow, patch, sets: &[], ops: none }
}

const fn dungeon(name: &'static str, flow: &'static str, patch: Patch, sets: &'static [&'static Set]) -> Case {
    Case { name, flow, patch, sets, ops: dungeons }
}

pub const CASES: [Case; 61] = [
    story("Saria's bridge", sk::BRIDGE_FLOW, |_, _, b| sk::patch_bridge(b)),
    story("Saria's gift", "Dm_Kokiri_0155", |_, _, b| sk::patch_gift(b)),
    story("Field owl", sk::BRIDGE_FLOW, |_, _, b| sk::patch_field_owl(b)),
    river_owl(),
    story("Woods owls", "Dm_SY_BancChangeArrive", |_, _, b| sk::patch_woods_owls(b)),
    story("Royal tomb", "GimmickFlow_RoyalFamilyTomb", |_, _, b| sk::patch_royal_tomb(b)),
    Case { name: "First sword draw", flow: sk::DOOR_FLOW, patch: |_, _, b| sk::patch_draw(b, "Item_Bottle", None), sets: &[DRAW_READY], ops: none },
    Case { name: "Zelda's escape", flow: sk::DOOR_FLOW, patch: |_, _, b| sk::patch_escape(b), sets: &[ESCAPE_READY], ops: none },
    story("Light Arrows", sk::ARROWS_FLOW, |_, _, b| sk::patch_light_arrows(b)),
    story("Last sage", sk::ARROWS_FLOW, |_, _, b| sk::patch_last_sage(b)),
    story("Dungeon endings", sk::ENDING_FLOW, endings),
    story("Darunia's talk", "Dm_DeathMtTrail_0025", |_, _, b| sk::cut_darunia_talk(b)),
    story("Darunia's song", "Get_StoneOfFire", |_, _, b| sk::patch_darunia_song(b)),
    story("Darunia's bracelet", "Dm_Goron_0030", |_, _, b| sk::cut_bracelet_scene(b)),
    story("Mido", sk::MIDO_FLOW, |_, _, b| sk::cut_mido_scene(b)),
    story("Burning Kakariko", "Dm_SY_BancChangeArrive", |_, _, b| sk::patch_burning(b)),
    story("Burning Kakariko, every", "Dm_SY_BancChangeArrive", |_, _, b| sk::patch_village(b)),
    story("Nocturne scene, every", "Dm_MelodyGet_Shadow", |_, _, b| sk::patch_nocturne(b)),
    story("Minuet scene", "Dm_MelodyGet_Forest", sheik),
    story("Bolero scene", "Dm_MelodyGet_Fire", sheik),
    story("Serenade scene", "Dm_MelodyGet_Water", sheik),
    story("Nocturne scene", "Dm_MelodyGet_Shadow", sheik),
    Case { name: "Prelude scene", flow: "Dm_MelodyGet_Shine", patch: sheik, sets: &[SHADOW_DONE], ops: none },
    Case {
        name: "Requiem scene",
        flow: sk::REQUIEM,
        patch: |c, rf, b| {
            sheik(c, rf, b)?;
            sk::patch_requiem(b)
        },
        sets: &[SHADOW_DONE],
        ops: none,
    },
    story("Song from Impa", "DoorOfTime", song),
    story("Song from Malon", "SubEvent_GetEponaSong", song),
    story("Song from Saria", "SacredForestMeadow", song),
    story("Song from Royal Familys Tomb", "GimmickFlow_RoyalFamilyTomb", song),
    story("Song from Ocarina of Time", "DoorOfTime", song),
    story("Song from Windmill", "Npc_Hylia_009_Adult", song),
    story("Sheik in Forest", "SageOfForest", song),
    story("Sheik in Crater", "SageOfFire", song),
    story("Sheik in Ice Cavern", "SageOfWater", song),
    story("Sheik in Kakariko", "Dm_SY_BancChangeArrive", song),
    Case { name: "Sheik at Temple", flow: "AllSage", patch: song, sets: &[SHADOW_DONE], ops: none },
    story("Great Fairy, Din", "Dm_FairyFountain_Din", fairy),
    story("Great Fairy, Power", "Dm_FairyFountain_Power", fairy),
    story("Great Fairy, Wisdom", "Dm_FairyFountain_Wisdom", fairy),
    story("Great Fairy, Frore", "Dm_FairyFountain_Frore", fairy),
    story("Great Fairy, Nayru", "Dm_FairyFountain_Nayru", fairy),
    story("Great Fairy, Courage", "Dm_FairyFountain_Courage", fairy),
    dungeon("Forest Temple", ds::FOREST, |_, _, b| ds::forest(b), &[]),
    dungeon("Fire Temple", ds::FIRE, |_, _, b| ds::fire(b), &[]),
    dungeon("Water Temple", ds::WATER, |_, _, b| ds::water(b), &[]),
    dungeon("Spirit Temple", ds::SPIRIT, |_, _, b| ds::spirit(b), &[SPIRIT_MET]),
    dungeon("Ganon's Castle", ds::CASTLE, |_, _, b| ds::castle(b), &[]),
    story("Zelda meeting", zelda::CASTLE_FLOW, meeting),
    story("Impa's send off", zelda::STONES, |_, _, b| zelda::send_off_cut(b)),
    story("Ranch arrival", ARRIVAL_FLOWS[1], area),
    story("Market and Zora's Domain arrivals", ARRIVAL_FLOWS[0], area),
    Case { name: "Rainbow Bridge", flow: by::BRIDGE.flow, patch: |_, _, b| by::patch(b, &by::BRIDGE), sets: &[BRIDGE_READY], ops: none },
    Case { name: "Door of Time", flow: by::TIME_DOOR.flow, patch: |_, _, b| by::patch(b, &by::TIME_DOOR), sets: &[DOOR_READY], ops: none },
    Case { name: "Jabu swallow", flow: by::SWALLOW.flow, patch: |_, _, b| by::patch(b, &by::SWALLOW), sets: &[SWALLOW_READY], ops: none },
    Case { name: "Jabu intro", flow: ARRIVAL_FLOWS[2], patch: |_, _, b| intro(b, "Dm_InsideJabu_Jabu_0000"), sets: &[SWALLOW_READY], ops: none },
    Case { name: "Desert Colossus intro", flow: ARRIVAL_FLOWS[0], patch: |_, _, b| intro(b, "Dm_DesertColossus_0000"), sets: &[COLOSSUS_READY], ops: none },
    Case { name: "Deku Tree intro", flow: ARRIVAL_FLOWS[0], patch: |_, _, b| intro(b, "Dm_Deku_0000"), sets: &[DEKU_READY], ops: none },
    Case { name: "Forest Temple intro", flow: ai::FOREST, patch: |_, _, b| ai::patch_forest(b), sets: &[FOREST_READY], ops: none },
    Case { name: "Waterfall", flow: by::WATERFALL.scene, patch: |_, _, b| by::patch_land(b, &by::WATERFALL), sets: &[WATERFALL_READY], ops: none },
    Case { name: "Water Temple gate", flow: by::WATER_GATE.scene, patch: |_, _, b| by::patch_land(b, &by::WATER_GATE), sets: &[GATE_READY], ops: none },
    Case { name: "Shadow Temple entrance", flow: by::SHADOW_GATE.scene, patch: |_, _, b| by::patch_land(b, &by::SHADOW_GATE), sets: &[], ops: none },
    Case { name: "King Zora", flow: by::KING.flow, patch: |_, _, b| by::patch_king(b), sets: &[KING_READY], ops: none },
];

fn intro(b: &mut Bf, scene: &str) -> Res<()> {
    let c: &ai::Cut = ai::CUTS.iter().find(|c| c.scene == scene).ok_or(E::Format("skip parity: no such area intro"))?;
    ai::patch(b, c).map(|_| ())
}

pub const PRESETS: [(&str, fn() -> Ops); 5] =
    [("Deku Tree at new game", sk::deku), ("Story at new game", sk::start), ("Zelda skip at new game", letter), ("Open fountain", ss::fountain), ("Dungeon scenes at new game", dungeons)];

pub const ARRIVAL_FLOWS: [&str; 4] = ai::FLOWS;

pub fn cut_arrivals(flow: &str, b: &mut Bf) -> Res<()> {
    ai::patch_flow(b, flow, true)
}
