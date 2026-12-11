use crate::ap::saved;
use crate::byml::Byml;
use crate::error::Res;
use crate::heat::calc::{HeatPlan, RUNTIME_MODS};
use crate::heat::HudMode;
use crate::start_defaults as sd;

pub const SEED_INT: &str = "Ootrr_Heat_Seed";
pub const RUNTIME_INT: &str = "Ootrr_Heat_Runtime";
pub const TOTAL_INT: &str = "Ootrr_Heat_Total";
pub const START_INT: &str = "Ootrr_Heat_Start";
pub const PURE_BOOL: &str = "Ootrr_Heat_Pure";
pub const LOCKED_BOOL: &str = "Ootrr_Heat_Locked";
pub const HUD_OFF_BOOL: &str = "Ootrr_Heat_HudOff";
pub const HUD_TRANS_BOOL: &str = "Ootrr_Heat_HudTrans";

pub const INTS: [&str; 4] = [SEED_INT, RUNTIME_INT, TOTAL_INT, START_INT];
pub const BOOLS: [&str; 4] = [PURE_BOOL, LOCKED_BOOL, HUD_OFF_BOOL, HUD_TRANS_BOOL];

pub fn all_ints() -> Vec<String> {
    INTS.iter().map(|n| n.to_string()).collect()
}

pub fn all_bools() -> Vec<String> {
    BOOLS.iter().copied().chain(RUNTIME_MODS.iter().map(|m| m.flag)).map(|n| n.to_string()).collect()
}

pub fn patch(y: &mut Byml, plan: &HeatPlan, hud: HudMode) -> Res<()> {
    saved::add_ints(y, &all_ints())?;
    saved::add_bools(y, &all_bools())?;
    sd::set_int(y, SEED_INT, plan.seed_heat)?;
    sd::set_int(y, RUNTIME_INT, plan.init_runtime_heat)?;
    sd::set_int(y, TOTAL_INT, plan.total_heat)?;
    sd::set_int(y, START_INT, plan.total_heat)?;
    sd::set_bool(y, PURE_BOOL, true)?;
    sd::set_bool(y, LOCKED_BOOL, plan.starts_outside_house)?;
    sd::set_bool(y, HUD_OFF_BOOL, hud == HudMode::Off)?;
    sd::set_bool(y, HUD_TRANS_BOOL, hud == HudMode::On)?;
    for (m, on) in RUNTIME_MODS.iter().zip(plan.runtime_active) {
        sd::set_bool(y, m.flag, on)?;
    }
    Ok(())
}

pub fn patch_game_data(raw: &[u8], plan: &HeatPlan, hud: HudMode) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    patch(&mut y, plan, hud)?;
    y.write()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byml::Node;
    use crate::chest_slot::LIST;
    use crate::romfs::Romfs;

    fn meta(size: i32, pos: i32, all: i32, off: i32) -> Node {
        Node::Map(vec![
            ("AllDataSaveOffset".to_string(), Node::I32(off)),
            ("AllDataSaveSize".to_string(), Node::I32(all)),
            ("SaveDataOffsetPos".to_string(), Node::Arr(vec![Node::I32(pos), Node::I32(672)])),
            ("SaveDataSize".to_string(), Node::Arr(vec![Node::I32(size), Node::I32(44660)])),
        ])
    }

    fn sample() -> Byml {
        let bools: Vec<Node> = vec![saved::row("Old.A")];
        let ints: Vec<Node> = vec![saved::int_row("Old.Int")];
        let data: Node = Node::Map(vec![("Bool".to_string(), Node::Arr(bools)), ("Int".to_string(), Node::Arr(ints))]);
        Byml { root: Node::Map(vec![("Data".to_string(), data), ("MetaData".to_string(), meta(1000, 100, 2000, 200))]), version: 2, big: false }
    }

    fn plan() -> HeatPlan {
        HeatPlan {
            seed_heat: 7,
            init_runtime_heat: 5,
            total_heat: 12,
            seed_hash: "0A1B2C3D4E5F".to_string(),
            starts_outside_house: true,
            runtime_active: [true, true, false, false, false, false, false, false],
            static_lines: Vec::new(),
        }
    }

    fn row<'a>(y: &'a Byml, ty: &str, name: &str) -> &'a Node {
        let h: u32 = saved::hash(name);
        y.root.get("Data").unwrap().get(ty).unwrap().as_arr().unwrap().iter().find(|r| r.get("Hash") == Some(&Node::U32(h))).unwrap()
    }

    fn def(y: &Byml, ty: &str, name: &str) -> Node {
        row(y, ty, name).get("DefaultValue").unwrap().clone()
    }

    fn num(y: &Byml, k: &str) -> i32 {
        match y.root.get("MetaData").unwrap().get(k).unwrap() {
            Node::I32(v) => *v,
            Node::Arr(a) => match a[0] {
                Node::I32(v) => v,
                _ => panic!(),
            },
            _ => panic!(),
        }
    }

    fn check_defaults(y: &Byml, p: &HeatPlan, hud: HudMode) {
        assert_eq!(def(y, "Int", SEED_INT), Node::I32(p.seed_heat));
        assert_eq!(def(y, "Int", RUNTIME_INT), Node::I32(p.init_runtime_heat));
        assert_eq!(def(y, "Int", TOTAL_INT), Node::I32(p.total_heat));
        assert_eq!(def(y, "Int", START_INT), Node::I32(p.total_heat));
        assert_eq!(def(y, "Bool", PURE_BOOL), Node::Bool(true));
        assert_eq!(def(y, "Bool", LOCKED_BOOL), Node::Bool(p.starts_outside_house));
        assert_eq!(def(y, "Bool", HUD_OFF_BOOL), Node::Bool(hud == HudMode::Off));
        assert_eq!(def(y, "Bool", HUD_TRANS_BOOL), Node::Bool(hud == HudMode::On));
        for (m, on) in RUNTIME_MODS.iter().zip(p.runtime_active) {
            assert_eq!(def(y, "Bool", m.flag), Node::Bool(on), "{}", m.flag);
        }
        for (ty, names) in [("Int", all_ints()), ("Bool", all_bools())] {
            for n in &names {
                let r: &Node = row(y, ty, n);
                assert_eq!(r.get("SaveFileIndex"), Some(&Node::I32(saved::SAVED)), "{n}");
                assert_eq!(r.get("ResetTypeValue"), Some(&Node::I32(saved::RESET_NEW_GAME)), "{n}");
            }
        }
    }

    #[test]
    fn flag_names_are_distinct_and_cover_every_runtime_mod() {
        let mut all: Vec<String> = all_ints();
        all.extend(all_bools());
        assert_eq!(all.len(), 16);
        let uniq: std::collections::HashSet<u32> = all.iter().map(|n| saved::hash(n)).collect();
        assert_eq!(uniq.len(), 16);
        assert_eq!(all_bools().len(), BOOLS.len() + RUNTIME_MODS.len());
    }

    #[test]
    fn patching_adds_sixteen_saved_rows_with_the_plan_as_new_game_defaults() {
        let y: Byml = sample();
        let raw: Vec<u8> = y.write().unwrap();
        for hud in [HudMode::On, HudMode::ChangesOnly, HudMode::Off] {
            let out: Vec<u8> = patch_game_data(&raw, &plan(), hud).unwrap();
            let back: Byml = Byml::parse(&out).unwrap();
            assert_eq!(num(&back, "SaveDataSize"), 1000 + 128);
            assert_eq!(num(&back, "SaveDataOffsetPos"), 100 + 128);
            assert_eq!(num(&back, "AllDataSaveSize"), 2000 + 128);
            assert_eq!(num(&back, "AllDataSaveOffset"), 200 + 128);
            assert_eq!(back.root.get("Data").unwrap().get("Int").unwrap().as_arr().unwrap().len(), 5);
            assert_eq!(back.root.get("Data").unwrap().get("Bool").unwrap().as_arr().unwrap().len(), 13);
            check_defaults(&back, &plan(), hud);
        }
    }

    #[test]
    fn a_cold_plan_inside_the_house_starts_unlocked_with_every_challenge_off() {
        let mut p: HeatPlan = plan();
        p.seed_heat = 0;
        p.init_runtime_heat = 0;
        p.total_heat = 0;
        p.starts_outside_house = false;
        p.runtime_active = [false; 8];
        let mut y: Byml = sample();
        patch(&mut y, &p, HudMode::ChangesOnly).unwrap();
        check_defaults(&y, &p, HudMode::ChangesOnly);
        assert_eq!(def(&y, "Bool", LOCKED_BOOL), Node::Bool(false));
    }

    #[test]
    fn patching_twice_is_refused() {
        let raw: Vec<u8> = sample().write().unwrap();
        let once: Vec<u8> = patch_game_data(&raw, &plan(), HudMode::On).unwrap();
        assert!(patch_game_data(&once, &plan(), HudMode::On).is_err());
    }

    #[test]
    fn a_list_without_tables_is_refused() {
        let y: Byml = Byml { root: Node::Map(vec![("MetaData".to_string(), meta(1000, 100, 2000, 200))]), version: 2, big: false };
        assert!(patch_game_data(&y.write().unwrap(), &plan(), HudMode::On).is_err());
    }

    #[test]
    fn the_real_flag_list_takes_the_heat_flags_and_reads_back() {
        let p: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !p.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            return;
        }
        let mut rf: Romfs = Romfs::open(&p).unwrap();
        let raw: Vec<u8> = rf.read_zs(LIST).unwrap();
        let orig: Byml = Byml::parse(&raw).unwrap();
        let size: i32 = num(&orig, "SaveDataSize");
        let pos: i32 = num(&orig, "SaveDataOffsetPos");
        let out: Vec<u8> = patch_game_data(&raw, &plan(), HudMode::Off).unwrap();
        let back: Byml = Byml::parse(&out).unwrap();
        assert_eq!(num(&back, "SaveDataSize"), size + 128);
        assert_eq!(num(&back, "SaveDataOffsetPos"), pos + 128);
        check_defaults(&back, &plan(), HudMode::Off);
        let l: crate::flags::FlagList = crate::flags::FlagList::from_byml(&back).unwrap();
        for n in all_ints().iter().chain(all_bools().iter()) {
            assert!(l.by_hash(saved::hash(n) as u64).is_some(), "{n}");
        }
        assert!(patch_game_data(&out, &plan(), HudMode::Off).is_err());
    }
}
