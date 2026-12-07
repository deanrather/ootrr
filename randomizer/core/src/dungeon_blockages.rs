use crate::settings::Settings;

pub const SETTING: &str = "remove_dungeon_blockages";
pub const NUM: u16 = 231;
pub const LABEL: &str = "Remove Blockages from Dungeons";
pub const LOGIC_KEY: &str = "remove_dungeon_blockages";

pub const TIP: &str = "Takes away what keeps one age out of a dungeon entrance. The logic may send you through the entrances this opens.\n\nDeku Tree - The wall and the debris in the adult tree's mouth are gone, so you can walk in as an adult.\n\nBottom of the Well - You can enter as an adult. The well stays full until you play the Song of Storms in the windmill as a child.\n\nFire Temple - The boulders and invisible walls between the Bolero warp pad and the door are gone, so you can walk in as a child.\n\nForest Temple - The child's invisible walls at the gate are gone. The gate still takes the Hookshot to reach, so the logic never sends you there as a child.\n\nUntested in game.";

pub fn read(s: &Settings, bad: &mut Vec<String>) -> bool {
    s.flag(SETTING).unwrap_or_else(|e| {
        bad.push(e.to_string());
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic_items::ItemId;
    use crate::rules::{eval, Age, Ctx};
    use crate::search::{explore, Search};
    use crate::settings::presets::Preset;
    use crate::settings::Value;
    use crate::slice::data::Data;
    use crate::slice::fill::vanilla_place;
    use crate::slice::logic::world_with;
    use crate::slice::support::{plan, Plan};
    use crate::world::{Exit, Placement, World};

    const DEKU: &str = "KF Outside Deku Tree -> Deku Tree Lobby";
    const WELL: &str = "Kakariko Village -> Bottom of the Well";
    const FIRE: &str = "DMC Central Local -> DMC Fire Temple Entrance";

    fn on() -> Settings {
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(true)).unwrap();
        s.finish().unwrap()
    }

    fn open(s: &Search, w: &World, name: &str, a: Age) -> bool {
        let x: &Exit = w.exits.iter().find(|x| x.name == name).unwrap();
        let c: Ctx = Ctx { cnt: &s.cnt, age: Some(a), tod: 0, region: x.from, q: Some(s) };
        x.rule.always || (!x.rule.never && eval(&x.rule.node, &c))
    }

    fn without(w: &World, d: &Data, gone: &str) -> Placement {
        let mut p: Placement = vanilla_place(w, d).unwrap();
        let g: ItemId = w.item(gone).unwrap();
        let f: ItemId = w.item("Rupees (5)").unwrap();
        for l in &w.real {
            if p.get(*l) == Some(g) {
                p.put(*l, f);
            }
        }
        p
    }

    #[test]
    fn the_setting_is_off_by_default_and_the_plan_carries_it() {
        let st: &crate::settings::model::Setting = crate::settings::schema().get(SETTING).unwrap();
        assert_eq!(st.num, NUM);
        assert_eq!(st.label, LABEL);
        for dungeon in ["Deku Tree", "Bottom of the Well", "Fire Temple", "Forest Temple"] {
            assert!(st.tip.contains(dungeon), "the tip does not name {dungeon}");
        }
        let off: Plan = plan(&Settings::default()).unwrap();
        assert!(!off.blockages && !off.logic().iter().any(|(k, _)| *k == LOGIC_KEY));
        let p: Plan = plan(&on()).unwrap();
        assert!(p.blockages && !p.no_logic);
        assert!(p.logic().contains(&(LOGIC_KEY, "true")));
        for (note, stage) in [
            (crate::adult_deku_tree::NOTE, "adult deku tree mouth"),
            (crate::adult_well::NOTE, "adult bottom of the well"),
            (crate::child_temple_walls::NOTE, "child temple walls"),
        ] {
            assert!(crate::slice::stages::STAGES.iter().any(|(n, _)| *n == stage));
            assert!(p.notes.iter().any(|n| n == note) && !off.notes.iter().any(|n| n == note), "{stage}");
        }
    }

    #[test]
    fn no_logic_and_shuffled_entrances_open_nothing_by_themselves() {
        let mut s: Settings = Settings::default();
        s.set(crate::slice::no_logic::SETTING, Value::s(crate::slice::no_logic::ON)).unwrap();
        s.set(crate::entr::mode::SETTING, Value::s("dungeons")).unwrap();
        let p: Plan = plan(&s.clone().finish().unwrap()).unwrap();
        assert!(p.no_logic && !p.blockages);
        s.set(SETTING, Value::Bool(true)).unwrap();
        assert!(plan(&s.finish().unwrap()).unwrap().blockages);
        let preset: Preset = crate::settings::presets::builtin().unwrap().into_iter().find(|p| p.id == "no_logic").unwrap();
        assert!(preset.apply(&Settings::default()).unwrap().flag(SETTING).unwrap(), "the No Logic preset keeps the blockages off");
    }

    #[test]
    fn the_three_entrances_take_the_other_age_only_with_the_setting() {
        let d: Data = Data::load().unwrap();
        let shut: World = world_with(&d, &plan(&Settings::default()).unwrap().logic()).unwrap();
        let free: World = world_with(&d, &plan(&on()).unwrap().logic()).unwrap();
        let a: Search = explore(&shut, &vanilla_place(&shut, &d).unwrap(), &[]);
        let b: Search = explore(&free, &vanilla_place(&free, &d).unwrap(), &[]);
        for (exit, other, own) in [(DEKU, Age::Adult, Age::Child), (WELL, Age::Adult, Age::Child), (FIRE, Age::Child, Age::Adult)] {
            assert!(open(&a, &shut, exit, own) && open(&b, &free, exit, own), "{exit}");
            assert!(!open(&a, &shut, exit, other), "{exit} is open without the setting");
            assert!(open(&b, &free, exit, other), "{exit} stays shut with the setting");
        }
    }

    #[test]
    fn the_well_still_waits_for_the_song_of_storms() {
        let d: Data = Data::load().unwrap();
        let w: World = world_with(&d, &plan(&on()).unwrap().logic()).unwrap();
        let s: Search = explore(&w, &without(&w, &d, "Song of Storms"), &[]);
        for a in [Age::Adult, Age::Child] {
            assert!(!open(&s, &w, WELL, a));
        }
        assert!(open(&s, &w, DEKU, Age::Adult));
    }

    #[test]
    fn a_closed_forest_keeps_the_adult_out_of_the_deku_tree_until_mido_moves() {
        let d: Data = Data::load().unwrap();
        let w: World = world_with(&d, &[(LOGIC_KEY, "true")]).unwrap();
        let s: Search = explore(&w, &without(&w, &d, "Kokiri Sword"), &[]);
        assert!(!open(&s, &w, DEKU, Age::Adult));
        let w: World = world_with(&d, &[(LOGIC_KEY, "true"), ("open_forest", "open")]).unwrap();
        let s: Search = explore(&w, &without(&w, &d, "Kokiri Sword"), &[]);
        assert!(open(&s, &w, DEKU, Age::Adult));
    }
}
