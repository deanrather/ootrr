use crate::settings::Settings as St;

pub const SETTING: &str = "shuffle_gold_skulltula_souls";
pub const NUM: u16 = 771;
pub const OFF: &str = "off";
pub const ONE: &str = "one";
pub const LOGIC: &str = "ootrr_gold_souls";
pub const ITEM: &str = "Gold Skulltula Soul";
pub const TOKEN: &str = "Gold_Skulltula_Soul";
pub const COUNT: usize = 100;
pub const TIP: &str = "Gold Skulltulas do not appear until you find the Gold Skulltula Soul. The logic counts on it for every Gold Skulltula token.";
pub const NOTE: &str = "Gold Skulltula Soul: no Gold Skulltula appears until its soul is found, and the soul is shuffled into the pool.";

pub fn read(s: &St, bad: &mut Vec<String>) -> bool {
    match s.text(SETTING) {
        Ok(OFF) => false,
        Ok(ONE) => true,
        Ok(v) => {
            bad.push(format!("{SETTING} is {v}, which is not a known choice"));
            false
        }
        Err(e) => {
            bad.push(e.to_string());
            false
        }
    }
}

pub fn wanted(over: &[(&str, &str)]) -> bool {
    over.iter().any(|(k, v)| *k == LOGIC && *v == "true")
}

pub fn notes(on: bool) -> Vec<String> {
    if on { vec![NOTE.to_string()] } else { Vec::new() }
}

pub fn active(enemy: bool, gold: bool, item: &str) -> bool {
    if item == ITEM { gold } else { enemy && crate::enemy_souls::is_item(item) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Value as Val;

    fn one() -> St {
        let mut s: St = St::default();
        s.set(SETTING, Val::s(ONE)).unwrap();
        s
    }

    #[test]
    fn gold_souls_is_off_by_default_and_the_default_string_is_unchanged() {
        let s: St = St::default();
        assert_eq!(s.text(SETTING).unwrap(), OFF);
        assert_eq!(s.encode().unwrap(), "OOTRR1-EYAQCJYBAEZQCAKOAEBGSAIAQ4AQCAH2AEAQB35B");
        let mut bad: Vec<String> = Vec::new();
        assert!(!read(&s, &mut bad) && bad.is_empty());
        assert!(notes(false).is_empty());
    }

    #[test]
    fn gold_souls_string_round_trips_with_one_soul() {
        let s: St = one();
        let t: String = s.encode().unwrap();
        assert_ne!(t, St::default().encode().unwrap());
        let back: St = St::decode(&t).unwrap().settings;
        assert_eq!(back.text(SETTING).unwrap(), ONE);
        assert_eq!(back.encode().unwrap(), t);
        let mut bad: Vec<String> = Vec::new();
        assert!(read(&back, &mut bad) && bad.is_empty());
        assert!(crate::slice::support::plan(&back).unwrap().gold_souls);
        assert!(!crate::slice::support::plan(&St::default()).unwrap().gold_souls);
    }

    #[test]
    fn gold_souls_needs_no_navi_and_works_with_enemy_and_boss_souls() {
        let mut s: St = one();
        s.set(crate::qol::NAVI, Val::s("off")).unwrap();
        let p: crate::slice::support::Plan = crate::slice::support::plan(&s).unwrap();
        assert!(p.gold_souls && !p.enemy_souls && !p.souls.on());
        let mut all: St = one();
        all.set(crate::qol::NAVI, Val::s("dungeons")).unwrap();
        all.set(crate::enemy_souls::SETTING, Val::Bool(true)).unwrap();
        crate::boss_souls::set(&mut all, crate::boss_souls::Mode::All).unwrap();
        let q: crate::slice::support::Plan = crate::slice::support::plan(&all).unwrap();
        assert!(q.gold_souls && q.enemy_souls && q.souls.on());
        assert!(q.logic().iter().any(|(k, v)| *k == LOGIC && *v == "true"));
        assert!(wanted(&[(LOGIC, "true")]) && !wanted(&[(LOGIC, "false")]) && !wanted(&[]));
    }

    #[test]
    fn gold_souls_number_is_unique_and_not_retired_and_the_tooltip_is_short() {
        let x: &crate::settings::Setting = crate::settings::schema().get(SETTING).unwrap();
        assert_eq!(x.num, NUM);
        assert_eq!(crate::settings::schema().settings.iter().filter(|y| y.num == NUM).count(), 1);
        assert!(crate::settings::list::retired_num(NUM).is_none());
        assert!(!crate::settings::list::retired_id(SETTING));
        assert_eq!(x.tip, TIP);
        assert!(TIP.split_whitespace().count() < 50 && !TIP.contains(';'));
        assert_eq!(crate::settings::menu::control(SETTING).map(|c| c.page.id), Some("dungeon"));
    }

    #[test]
    fn a_mod_with_only_the_gold_soul_setting_builds_loads_cleanly_and_locks_every_gold_skulltula() {
        let r: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !r.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", r.display());
            return;
        }
        let d: crate::slice::data::Data = crate::slice::data::Data::load().unwrap();
        let g: crate::slice::generate::Generated = crate::slice::generate::generate_data(&d, &one(), "gold soul only build", &crate::slice::generate::GenOpts::default()).unwrap();
        assert!(g.seed_file.placements.values().any(|i| i.as_str() == ITEM));
        let load: std::path::PathBuf = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/gold_souls_only");
        let _ = std::fs::remove_dir_all(&load);
        let b: crate::slice::edit::Built = crate::slice::edit::build_for(&g.seed_file, &r, &load, "ootrr-gold-souls", crate::modpack::Host::Longshot).unwrap();
        let romfs: std::path::PathBuf = b.root.join("romfs");
        let mut rf: crate::romfs::Romfs = crate::romfs::Romfs::open(&r).unwrap();
        assert!(crate::flow_extra::analyzed::worked(&mut rf, &romfs).unwrap().is_none(), "flow-loads: an edited event calls a flow its row does not load");
        let raw: Vec<u8> = rf.zs.decompress(&std::fs::read(romfs.join(crate::chest_slot::LIST)).unwrap()).unwrap();
        let list: crate::byml::Byml = crate::byml::Byml::parse(&raw).unwrap();
        let vanilla: crate::byml::Byml = rf.read_byml(crate::chest_slot::LIST).unwrap();
        let bools = |y: &crate::byml::Byml| -> Vec<crate::byml::Node> { y.root.get("Data").and_then(|x| x.get("Bool")).and_then(crate::byml::Node::as_arr).unwrap().to_vec() };
        let (new, old): (Vec<crate::byml::Node>, Vec<crate::byml::Node>) = (bools(&list), bools(&vanilla));
        let beans: Vec<String> = crate::bean_gold::flags();
        assert_eq!(new.len(), old.len() + 2 + beans.len());
        assert!(beans.iter().all(|f| new.contains(&crate::ap::saved::row(f))));
        for (patch, map, h) in crate::bean_gold::PATCHES {
            let m: crate::byml::Byml = crate::byml::Byml::parse(&rf.zs.decompress(&std::fs::read(romfs.join(crate::bean_gold::map_file(map))).unwrap()).unwrap()).unwrap();
            let c: crate::pot_slice::twin::place::Claim = crate::pot_slice::twin::place::claim(&m, h).unwrap();
            let graph: String = crate::pot_slice::twin::steer::file_of(&c.module).unwrap();
            let bytes: Vec<u8> = std::fs::read(romfs.join(graph)).unwrap();
            let name: String = crate::bean_gold::flag(patch);
            assert!(bytes.windows(name.len()).any(|w| w == name.as_bytes()), "{patch}");
        }
        for name in [crate::enemy_souls::souls::GOLD[0].flag, crate::open_world::trade::GIVEN] {
            let row: crate::byml::Node = crate::ap::saved::row(name);
            assert_eq!(new.iter().filter(|n| **n == row).count(), 1, "{name}");
        }
        assert!(!new.iter().any(|n| crate::enemy_souls::souls::flags(true).iter().any(|f| *n == crate::ap::saved::row(f))), "enemy soul flags stay out with Enemy Souls off");
        assert!(b.report.contains(ITEM), "{}", b.report);
        let spots: std::collections::BTreeMap<u64, Vec<String>> = crate::difficulty::gold_presence::spots(&d).unwrap();
        let mut seen: usize = 0;
        for (h, files) in &spots {
            for f in files {
                let m: crate::byml::Byml = crate::byml::Byml::parse(&rf.zs.decompress(&std::fs::read(romfs.join(f)).unwrap()).unwrap()).unwrap();
                let was: crate::byml::Byml = rf.read_byml(f).unwrap();
                let find = |y: &crate::byml::Byml| -> crate::byml::Node { y.root.get("Actors").and_then(crate::byml::Node::as_arr).and_then(|v| v.iter().find(|x| crate::placement::hash_of(x) == Some(*h))).unwrap().clone() };
                assert_ne!(find(&m), find(&was), "{f} {h:016x} is not locked by the soul");
                seen += 1;
            }
        }
        println!("GOLD BUILD: {} Gold Skulltulas, {} actors locked, flow-loads clean", spots.len(), seen);
        let _ = std::fs::remove_dir_all(&load);
    }

    #[test]
    fn gold_souls_item_is_active_only_with_its_own_setting() {
        assert!(active(false, true, ITEM) && !active(true, false, ITEM));
        assert!(active(true, false, "Keese Soul") && !active(false, true, "Keese Soul"));
        assert!(!active(true, true, "Rupees (5)"));
        assert_eq!(crate::enemy_souls::souls::GOLD[0].item, ITEM);
        assert_eq!(crate::slice::soul_rules::token("Gold_Skulltula"), TOKEN);
        assert_eq!(crate::enemy_souls::souls::region_token(&crate::enemy_souls::souls::GOLD[0]), TOKEN);
    }
}
