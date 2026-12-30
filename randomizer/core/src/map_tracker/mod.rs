use std::collections::BTreeMap as BM;
use std::path::Path as P;

use crate::error::{Error as E, Res};
use crate::hints::{Said, STONES};
use crate::romfs::Romfs;
use crate::staging::Out;

pub mod flow;
pub mod layout;
pub mod menu;
pub mod state;

pub const TRIFORCE_RGBA: &[u8] = include_bytes!("assets/triforce.rgba");
pub const FOOLISH_RGBA: &[u8] = include_bytes!("assets/triforce_foolish.rgba");

pub const PINS: [(&str, &str); 30] = [
    ("the Deku Tree", "Pa_DekuTree_00"),
    ("Dodongo's Cavern", "Pa_Dodongo_00"),
    ("Jabu Jabu's Belly", "Pa_Jabujabu_00"),
    ("the Ice Cavern", "Pa_IceCavern_00"),
    ("the Bottom of the Well", "Pa_Well_00"),
    ("the Forest Temple", "Pa_Forest_00"),
    ("the Fire Temple", "Pa_Fire_00"),
    ("the Water Temple", "Pa_Water_00"),
    ("the Shadow Temple", "Pa_Shadow_00"),
    ("the Spirit Temple", "Pa_Spirit_00"),
    ("Kokiri Forest", "Pa_KokiriForest_00"),
    ("the Lost Woods", "Pa_LostWood_00"),
    ("the Sacred Forest Meadow", "Pa_Meadow_00"),
    ("Hyrule Field", "Pa_Field_00"),
    ("Lake Hylia", "Pa_Lake_00"),
    ("Gerudo Valley", "Pa_Valley_00"),
    ("the Gerudo Fortress", "Pa_Fortress_00"),
    ("the Haunted Wasteland", "Pa_Desert_00"),
    ("the Desert Colossus", "Pa_Colossus_00"),
    ("the Market", "Pa_Market_00"),
    ("Hyrule Castle", "Pa_Castle_00"),
    ("Kakariko Village", "Pa_Village_00"),
    ("the Graveyard", "Pa_Grave_00"),
    ("Death Mountain Trail", "Pa_Trail_00"),
    ("Death Mountain Crater", "Pa_Crater_00"),
    ("Goron City", "Pa_GoronCity_00"),
    ("Zora's River", "Pa_River_00"),
    ("Zora's Domain", "Pa_ZoraDomain_00"),
    ("Zora's Fountain", "Pa_Fountain_00"),
    ("Lon Lon Ranch", "Pa_LonLon_00"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    Hero,
    Fool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub stone: u32,
    pub pin: &'static str,
    pub badge: Badge,
}

pub fn pin_of(area: &str) -> Option<&'static str> {
    PINS.iter().find(|(a, _)| *a == area).map(|(_, p)| *p)
}

pub fn visits_of(pin: &str) -> Res<&'static [&'static str]> {
    Ok(match pin {
        "Pa_DekuTree_00" => &["InsideTheDekuTree"],
        "Pa_Dodongo_00" => &["DodongoCavern"],
        "Pa_Jabujabu_00" => &["InsideJabuJabuBelly"],
        "Pa_IceCavern_00" => &["IceCavern"],
        "Pa_Well_00" => &["BottomOfTheWell"],
        "Pa_Forest_00" => &["ForestTemple"],
        "Pa_Fire_00" => &["FireTemple"],
        "Pa_Water_00" => &["WaterTemple"],
        "Pa_Shadow_00" => &["ShadowTemple"],
        "Pa_Spirit_00" => &["SpiritTemple"],
        "Pa_KokiriForest_00" => &["KokiriForest"],
        "Pa_LostWood_00" => &["LostWood"],
        "Pa_Meadow_00" => &["SacredForestMeadow"],
        "Pa_Field_00" => &["HyruleField"],
        "Pa_Lake_00" => &["LakeHylia"],
        "Pa_Valley_00" => &["GerudoValley"],
        "Pa_Fortress_00" => &["GerudoFortress"],
        "Pa_Desert_00" => &["HountedWasteland"],
        "Pa_Colossus_00" => &["DesertColossus"],
        "Pa_Market_00" => &["Market"],
        "Pa_Castle_00" => &["HyruleCastle"],
        "Pa_Village_00" => &["KakarikoVillage"],
        "Pa_Grave_00" => &["Graveyard"],
        "Pa_Trail_00" => &["DeathMountainTrail"],
        "Pa_Crater_00" => &["DeathMountainCrater"],
        "Pa_GoronCity_00" => &["GoronCity"],
        "Pa_River_00" => &["ZoraRiver"],
        "Pa_ZoraDomain_00" => &["ZoraDomain"],
        "Pa_Fountain_00" => &["ZoraFountain"],
        "Pa_LonLon_00" => &["LonLonRanch", "IngoRanch"],
        _ => return Err(E::Msg(format!("map tracker: no visited flag for {pin}"))),
    })
}

pub fn flag_name(pin: &str) -> String {
    format!("Ootrr_MapHint_{pin}")
}

pub fn sources() -> Vec<String> {
    use crate::flair::hud::{BLARC_PATH, BNTX_PATH};
    [crate::chest_slot::LIST, BNTX_PATH, BLARC_PATH, crate::hints::FLOW, menu::MAP_AINB].map(str::to_string).to_vec()
}

pub fn marks(said: &[(String, Said)]) -> Res<Vec<Mark>> {
    let mut out: Vec<Mark> = Vec::new();
    for (i, (_, s)) in said.iter().enumerate() {
        let (area, badge): (&str, Badge) = match s {
            Said::Hero(a) => (a, Badge::Hero),
            Said::Fool(a) => (a, Badge::Fool),
            _ => continue,
        };
        let Some(pin): Option<&'static str> = pin_of(area) else { continue };
        let stone: u32 = u32::try_from(i).map_err(|_| E::Format("map tracker: too many gossip stones"))?;
        out.push(Mark { stone, pin, badge });
    }
    if !out.is_empty() && said.len() != STONES {
        return Err(E::Msg(format!("map tracker: expected {STONES} gossip stones, found {}", said.len())));
    }
    Ok(out)
}

pub fn badges(marks: &[Mark]) -> Res<BM<&'static str, Badge>> {
    let mut out: BM<&'static str, Badge> = BM::new();
    for m in marks {
        if out.insert(m.pin, m.badge).is_some_and(|b| b != m.badge) {
            return Err(E::Msg(format!("map tracker: the stones call {} both the way of the hero and foolish", m.pin)));
        }
    }
    Ok(out)
}

pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, said: &[(String, Said)]) -> Res<()> {
    use crate::flair::{edit_zs, hud};
    let ms: Vec<Mark> = marks(said)?;
    if ms.is_empty() {
        return Ok(());
    }
    let pins: BM<&'static str, Badge> = badges(&ms)?;
    edit_zs(rf, work, outs, crate::chest_slot::LIST, |raw: &[u8]| state::patch(raw, &pins))?;
    hud::stage_bntx(rf, work, outs)?;
    edit_zs(rf, work, outs, hud::BLARC_PATH, layout::patch_blarc)?;
    edit_zs(rf, work, outs, crate::hints::FLOW, |raw: &[u8]| flow::patch(raw, &ms))?;
    crate::staging::edit_staged(rf, outs, work, menu::MAP_AINB, false, |raw: &[u8]| menu::patch(raw, &pins))
}

#[cfg(test)]
mod tests;
