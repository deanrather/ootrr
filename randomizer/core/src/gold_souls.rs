use crate::logic_items::ItemId as II;
use crate::progression_places::need::sphere_of;
use crate::rng::Rng as Rn;
use crate::settings::Settings as St;
use crate::world::{LocId as LI, Placement as Pm, World as Wo};

const EARLY_SPHERE: usize = 1;
const EARLY_FALLBACK: usize = 2;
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

pub(crate) fn pull_early(w: &Wo, got: &Pm, free: &[LI], held: &[LI], ok: &dyn Fn(II, LI) -> bool, good: &dyn Fn(&Pm) -> bool, rng: &mut Rn) -> Pm {
    let mut g: Pm = got.clone();
    let Some(soul) = w.item(ITEM) else {
        return g;
    };
    let Some(src) = free.iter().copied().find(|l| got.get(*l) == Some(soul) && !held.contains(l)) else {
        return g;
    };
    let sph: Vec<usize> = sphere_of(w, got, free);
    for cap in [EARLY_SPHERE, EARLY_FALLBACK] {
        if sph[src] <= cap {
            break;
        }
        let mut to: Vec<LI> = free
            .iter()
            .copied()
            .filter(|l| sph[*l] <= cap && !held.contains(l) && ok(soul, *l) && got.get(*l).is_some_and(|j| !w.items.adv[j] && ok(j, src)))
            .collect();
        rng.shuffle(&mut to);
        for dst in to {
            g.item.swap(src, dst);
            if good(&g) {
                return g;
            }
            g.item.swap(src, dst);
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Value as Val;
    use crate::slice::data::Data as Da;
    use crate::slice::generate::{generate_data as gd, prepare, GenOpts as GO, Generated as Gn, Prep as Pr};
    use crate::slice::plando::Entry as En;

    const LATE: &str = "Shadow Temple Boss Key Chest";

    fn late_soul() -> (St, En) {
        let mut s: St = one();
        s.set("shuffle_chests", Val::s("all")).unwrap();
        (s, En { location: LATE.to_string(), item: ITEM.to_string() })
    }

    fn placed(d: &Da, s: &St, seed: &str, plando: &[En]) -> (Pr, Pm) {
        let g: Gn = gd(d, s, seed, &GO { plando: plando.to_vec(), ..GO::default() }).unwrap();
        let p: Pr = prepare(d, s, seed, plando).unwrap();
        let mut pl: Pm = p.base.clone();
        for (loc, item) in &g.seed_file.placements {
            pl.put(p.w.loc(loc).unwrap(), p.w.item(item).unwrap());
        }
        (p, pl)
    }

    fn home_of(p: &Pr, pl: &Pm) -> (String, usize) {
        let soul: II = p.w.item(ITEM).unwrap();
        let homes: Vec<LI> = p.pk.free.iter().copied().filter(|l| pl.get(*l) == Some(soul)).collect();
        assert_eq!(homes.len(), 1, "{homes:?}");
        (p.w.locs[homes[0]].name.clone(), sphere_of(&p.w, pl, &p.pk.free)[homes[0]])
    }

    fn soul_sphere(d: &Da, s: &St, seed: &str, plando: &[En]) -> (String, usize) {
        let (p, pl): (Pr, Pm) = placed(d, s, seed, plando);
        assert!(crate::search::explore(&p.w, &pl, &[]).won(), "{seed} is not beatable");
        assert!(crate::slice::tier_order::fits(d, &p.w, &pl, &p.pk.free).unwrap(), "{seed} breaks a fixed upgrade tier");
        home_of(&p, &pl)
    }

    #[test]
    fn feat_early_gold_soul_falls_back_one_sphere_and_stays_put_when_nothing_fits() {
        let d: Da = Da::load().unwrap();
        let (s, e): (St, En) = late_soul();
        let (p, pl): (Pr, Pm) = placed(&d, &s, "early gold fallback", std::slice::from_ref(&e));
        let sph: Vec<usize> = sphere_of(&p.w, &pl, &p.pk.free);
        let any = |_: II, _: LI| true;
        let not_early = |_: II, l: LI| sph[l] > EARLY_SPHERE;
        let won = |g: &Pm| crate::search::explore(&p.w, g, &[]).won();
        let never = |_: &Pm| false;
        let pull = |held: &[LI], ok: &dyn Fn(II, LI) -> bool, good: &dyn Fn(&Pm) -> bool| home_of(&p, &pull_early(&p.w, &pl, &p.pk.free, held, ok, good, &mut Rn::from_text("fallback")));
        assert!(pull(&[], &any, &won).1 <= EARLY_SPHERE);
        assert_eq!(pull(&[], &not_early, &won).1, EARLY_FALLBACK);
        assert_eq!(pull(&[], &any, &never).0, LATE);
        assert_eq!(pull(&[p.w.loc(LATE).unwrap()], &any, &won).0, LATE);
    }

    #[test]
    fn feat_gold_skulltula_soul_lands_in_an_early_sphere() {
        let d: Da = Da::load().unwrap();
        let mut late: Vec<String> = Vec::new();
        for skulls in ["off", "all"] {
            let mut s: St = one();
            s.set("shuffle_skulltulas", Val::s(skulls)).unwrap();
            let mut at: Vec<usize> = Vec::new();
            for n in 0..20 {
                let seed: String = format!("early gold soul {skulls} {n}");
                let (home, sph): (String, usize) = soul_sphere(&d, &s, &seed, &[]);
                if sph > EARLY_SPHERE {
                    late.push(format!("{seed}: sphere {sph} at {home}"));
                }
                at.push(sph);
            }
            println!("EARLY GOLD SOUL skulltulas={skulls}: sphere per seed {at:?}, {} in 0, {} in 1, {} later", at.iter().filter(|x| **x == 0).count(), at.iter().filter(|x| **x == 1).count(), at.iter().filter(|x| **x > 1).count());
        }
        assert!(late.is_empty(), "{} of 40 seeds hold the soul late: {late:#?}", late.len());
    }

    #[test]
    fn feat_gold_skulltula_soul_plando_is_not_moved_by_early_sphere_pass() {
        let d: Da = Da::load().unwrap();
        let (s, e): (St, En) = late_soul();
        for n in 0..3 {
            let (home, sph): (String, usize) = soul_sphere(&d, &s, &format!("early gold plando {n}"), std::slice::from_ref(&e));
            println!("EARLY GOLD SOUL plando {n}: sphere {sph} at {home}");
            assert_eq!(home, LATE);
            assert!(sph > EARLY_FALLBACK, "sphere {sph} is not late");
        }
    }

    #[test]
    fn feat_early_gold_soul_leaves_default_seeds_unchanged() {
        let d: Da = Da::load().unwrap();
        let mut got: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
        for (skulls, souls) in [("off", false), ("all", false), ("all", true)] {
            let mut s: St = St::default();
            s.set("shuffle_skulltulas", Val::s(skulls)).unwrap();
            s.set(crate::enemy_souls::SETTING, Val::Bool(souls)).unwrap();
            if souls {
                s.set(crate::qol::NAVI, Val::s("dungeons")).unwrap();
            }
            for n in 0..2 {
                let mut f: crate::settings::seed::SeedFile = gd(&d, &s, &format!("no gold soul {n}"), &GO::default()).unwrap().seed_file;
                f.settings_string = "pinned".to_string();
                got.insert(format!("skulltulas {skulls} enemy souls {souls} {n}"), f.checksum());
            }
        }
        crate::slice::pins::verify("gold_souls_off", &got);
    }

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
        // The soul's flag, and the one of Biggoron's gift that every seed adds.
        assert_eq!(new.len(), old.len() + 2);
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
