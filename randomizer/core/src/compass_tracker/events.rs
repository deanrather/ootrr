use crate::compass_tracker::atoms::Atom;
const KING_MOVED: &str = "HavePlayedEvent.Dm_Zora_0010";

const TRIALS: [&str; 6] = ["Forest", "Fire", "Water", "Shadow", "Spirit", "Light"];
const ANY_TRIAL: &str = "Ganon Trial Clear";

const FLAGS: [(&str, &[&str]); 12] = [
    ("Bonooru", &["HavePlayedGetEvent.Item_Melody_ScarecrowSong"]),
    ("Deliver Letter", &[KING_MOVED]),
    ("Drain Well", &["HavePlayedEvent.PlayStormSong_InWindmill"]),
    ("Forest Temple Amy and Meg", &["ForestTemple_DefeatAmy", "ForestTemple_DefeatMeg"]),
    ("Forest Temple Jo and Beth", &["ForestTemple_DefeatJoe", "ForestTemple_DefeatBeth"]),
    ("Hideout 1 Torch Jail Carpenter", &["GerudoFortress_IsAfterHelpCarpenter_Npc_Hylia_013_Adult"]),
    ("Hideout 2 Torches Jail Carpenter", &["GerudoFortress_IsAfterHelpCarpenter_Npc_Hylia_014_Adult"]),
    ("Hideout 3 Torches Jail Carpenter", &["GerudoFortress_IsAfterHelpCarpenter_Npc_Hylia_015_Adult"]),
    ("Hideout 4 Torches Jail Carpenter", &["GerudoFortress_IsAfterHelpCarpenter_Npc_Hylia_016_Adult"]),
    ("Kakariko Village Gate Open", &["HavePlayedEvent.KakarikoVillage_ClosedGateOpen"]),
    ("King Zora Thawed", &["HavePlayedEvent.SageOfWater_KingZora_IsMelted_Ice"]),
    ("Zelda Met", &["HavePlayedEvent.Dm_HrlCastle_0050"]),
];

fn trial(event: &str, region: &str) -> Option<&'static str> {
    TRIALS.into_iter().find(|t| event == format!("{t} Trial Clear") || (event == ANY_TRIAL && region == format!("Ganons Castle {t} Trial Ending")))
}

pub fn shown_by(event: &str, region: &str) -> Option<Atom> {
    if let Some(t) = trial(event, region) {
        return Some(Atom::BoolFlag(format!("InsideGanonCastle_Dungeon_BarrierRemove_{t}")));
    }
    let flags: &[&str] = FLAGS.iter().find(|x| x.0 == event)?.1;
    let mut v: Vec<Atom> = flags.iter().map(|f| Atom::BoolFlag(f.to_string())).collect();
    if v.len() == 1 {
        return v.pop();
    }
    Some(Atom::AtLeast(v.len(), v))
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet as BS, HashMap as HM};

    use super::*;
    use crate::logic_json::{parse, Json};
    use crate::murmur::murmur3_32;
    use crate::slice::data::Data;
    use crate::world::World;

    const JSON: &str = include_str!("../../../../data/flags.json");
    const NO_FLAG: [&str; 4] = ["GC Woods Warp Open", "Stop GC Rolling Goron as Adult", "Raise Water Level", "GF Gate Open"];

    fn typed(a: &Atom, out: &mut Vec<(String, &'static str)>) {
        match a {
            Atom::BoolFlag(n) => out.push((n.clone(), "Bool")),
            Atom::IntAtLeast(n, _) => out.push((n.clone(), "Int")),
            Atom::Not(x) => typed(x, out),
            Atom::AtLeast(_, v) => v.iter().for_each(|x| typed(x, out)),
            Atom::FixedSource(..) | Atom::LogicEvent(..) => panic!("{a:?} is no flag"),
        }
    }

    #[test]
    fn feat_every_event_flag_is_a_flag_of_the_game_and_every_event_is_one_of_the_logic() {
        let j: Json = parse(JSON).unwrap();
        let types: HM<&str, &str> = j.get("flags").and_then(Json::as_arr).unwrap().iter().filter_map(|r| Some((r.get("hash")?.as_str()?, r.get("type")?.as_str()?))).collect();
        let d: Data = Data::load().unwrap();
        let w: World = crate::slice::logic::world(&d).unwrap();
        let mut met: BS<&str> = BS::new();
        let mut flags: BS<String> = BS::new();
        for l in &w.locs {
            let Some(name) = l.event.map(|i| w.items.names[i].as_str()).or_else(|| d.vanilla_of(&l.name)) else { continue };
            let Some(a) = shown_by(name, &w.regions[l.region].name) else { continue };
            met.insert(name);
            let mut v: Vec<(String, &str)> = Vec::new();
            typed(&a, &mut v);
            for (f, want) in v {
                let h: String = format!("0x{:08x}", murmur3_32(f.as_bytes(), 0));
                assert_eq!(types.get(h.as_str()), Some(&want), "{name}: {f}");
                flags.insert(f);
            }
        }
        println!("EVENTS {} shown by {} flags", met.len(), flags.len());
        for (e, _) in FLAGS {
            assert!(met.contains(e), "{e} is no event of the logic");
        }
        for t in TRIALS {
            assert!(met.contains(format!("{t} Trial Clear").as_str()), "{t}");
            assert!(flags.contains(&format!("InsideGanonCastle_Dungeon_BarrierRemove_{t}")), "{t}");
        }
        assert!(met.contains(ANY_TRIAL));
    }

    #[test]
    fn feat_an_event_without_a_lasting_flag_of_its_own_has_none() {
        for e in NO_FLAG {
            assert_eq!(shown_by(e, "Goron City"), None, "{e}");
        }
        assert_eq!(shown_by(ANY_TRIAL, "Ganons Castle Tower"), None);
    }
}
