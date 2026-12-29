use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::ambush::{actor as mk, fresh as fr};
use crate::difficulty::extras::{raw as rw, ROOM as RM};
use crate::difficulty::surprises::DROP_TABLE_KEY as DT;
use crate::enemy_rando::write::pack as pk;
use crate::error::{Error as E, Res};
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;
use crate::staging::{Out as Ot, BANC_DICT as BD};
use crate::zs as zp;

pub(crate) const TABLE: &str = "DropTable_Obj_DekuStick";
pub(crate) const LOGIC: &str = "stick_farm_pots";
pub(crate) const NOTE: &str = "An unshuffled respawning Deku Stick pot stands in the Deku Tree lobby, beside King Zora in Zora's Domain and in the Bottom of the Well coffin room.";

pub(crate) struct Spot {
    pub(crate) file: &'static str,
    pub(crate) dyn_file: &'static str,
    pub(crate) gyaml: &'static str,
    pub(crate) name: &'static str,
    pub(crate) at: [f32; 3],
    pub(crate) room: Option<i32>,
}

pub(crate) const SPOTS: [Spot; 3] = [
    Spot {
        file: "Banc/InsideTheDekuTree/InsideTheDekuTree_Static.bcett.byml.zs",
        dyn_file: "Banc/InsideTheDekuTree/InsideTheDekuTree_Dynamic.bcett.byml.zs",
        gyaml: "Obj_Pot_A_02_Respawn",
        name: "OOTRR_StickFarmPot_DoNotShuffle_DekuTree",
        at: [5.69, 100.01, -10.47],
        room: Some(0),
    },
    Spot {
        file: "Banc/ZoraDomain/ZoraDomain_Child_Static.bcett.byml.zs",
        dyn_file: "Banc/ZoraDomain/ZoraDomain_Child_Dynamic.bcett.byml.zs",
        gyaml: "Obj_Pot_A_05_Respawn",
        name: "OOTRR_StickFarmPot_DoNotShuffle_ZoraDomain",
        at: [37.57, 114.42, 21.13],
        room: None,
    },
    Spot {
        file: "Banc/BottomOfTheWell/BottomOfTheWell_Static.bcett.byml.zs",
        dyn_file: "Banc/BottomOfTheWell/BottomOfTheWell_Dynamic.bcett.byml.zs",
        gyaml: "Obj_Pot_A_08_Respawn",
        name: "OOTRR_StickFarmPot_DoNotShuffle_BottomOfTheWell",
        at: [-42.48, 100.0, -28.16],
        room: Some(3),
    },
];

fn place(y: &mut By, raws: &[&[u8]], s: &Spot) -> Res<u64> {
    let acts: &mut Vec<Nd> = y
        .root
        .get_mut("Actors")
        .and_then(Nd::as_arr_mut)
        .ok_or_else(|| E::Msg(format!("stick pots: {} has no Actors list", s.file)))?;
    if acts.iter().any(|a| a.get("Name").and_then(Nd::as_str) == Some(s.name)) {
        return Err(E::Msg(format!("stick pots: {} already has {}", s.file, s.name)));
    }
    let h: u64 = fr(raws, s.name);
    let mut a: Nd = mk(s.gyaml, h, s.at, [0.0; 3]);
    let mut d: Nd = Nd::Map(Vec::new());
    if let Some(r) = s.room {
        d.set(RM, Nd::I32(r));
    }
    d.set(DT, Nd::Str(TABLE.to_string()));
    a.set("Dynamic", d);
    a.set("Name", Nd::Str(s.name.to_string()));
    acts.push(a);
    Ok(h)
}

pub(crate) fn sources() -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(SPOTS.len() * 3);
    for s in &SPOTS {
        out.push(s.file.to_string());
        out.push(s.dyn_file.to_string());
        out.push(pk(s.gyaml));
    }
    out
}

pub(crate) fn stage(rf: &mut Rf, have: Hv) -> Res<Vec<Ot>> {
    let mut out: Vec<Ot> = Vec::with_capacity(SPOTS.len());
    for s in &SPOTS {
        let p: String = pk(s.gyaml);
        if !rf.has(&p)? {
            return Err(E::Msg(format!("stick pots: the game files have no {p}")));
        }
        let (b, id): (Vec<u8>, Option<u32>) = rw(rf, have, s.file)?;
        let (db, _): (Vec<u8>, Option<u32>) = rw(rf, have, s.dyn_file)?;
        let mut y: By = By::parse(&b)?;
        place(&mut y, &[&b, &db], s)?;
        let new: Vec<u8> = y.write()?;
        out.push(Ot { path: s.file.to_string(), old: b.len(), new: new.len(), z: zp::compress_raw(&new, Some(id.unwrap_or(BD)))? });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::ambush::vec3 as v3;
    use crate::difficulty::extras::room as rm;
    use crate::modpack::Host as Hs;
    use crate::placement::hash_of as hof;
    use crate::enemy_rando::plan::Pick as Pk;
    use crate::pot_slice::twin::{pick_hash as ph, place as pl, twin_hash as th};
    use crate::rsizetable::{self as rt, Rst as Rt};
    use crate::sarc::{self as sc, Entry as En};
    use crate::search::{explore as ex, Search as Sr};
    use crate::settings::{Settings as St, Value as Vl};
    use crate::slice::data::Data as Dt;
    use crate::slice::edit::{build_for as bf, Built as Bt};
    use crate::slice::fill::vanilla_place as vp;
    use crate::slice::generate::{generate_data as gd, world_for as wf, GenOpts as Go, Generated as Gn};
    use crate::slice::support::{plan as pn, Plan as Pn};
    use crate::staging::MARGIN as MG;
    use crate::world::{Placement as Pt, World as Wd};
    use std::collections::HashMap as Map;
    use std::fs;
    use std::path::PathBuf as PB;

    fn dump() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::env_os().map(PB::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn scratch(tag: &str) -> PB {
        let p: PB = std::env::temp_dir().join(format!("ootrr-sfp-{}-{tag}", std::process::id()));
        drop(fs::remove_dir_all(&p));
        p
    }

    #[test]
    fn feat_stick_farm_pots_place_respawn_stick_actors_and_refuse_duplicates() {
        let d: Dt = Dt::load().unwrap();
        for s in &SPOTS {
            let mut y: By = By { root: Nd::Map(vec![("Actors".to_string(), Nd::Arr(Vec::new()))]), version: 7, big: false };
            let h: u64 = place(&mut y, &[], s).unwrap();
            assert!(h > u32::MAX as u64);
            assert!(
                !d.pots.locs.iter().any(|l| l.refs.iter().any(|r| r.hash == h)),
                "stick farm pot hash {h:016x} collided with pot_slice catalog"
            );
            let acts: &[Nd] = y.root.get("Actors").and_then(Nd::as_arr).unwrap();
            assert_eq!(acts.len(), 1);
            let a: &Nd = &acts[0];
            assert_eq!(a.get("Gyaml").and_then(Nd::as_str), Some(s.gyaml));
            assert_eq!(a.get("Name").and_then(Nd::as_str), Some(s.name));
            assert_eq!(v3(a, "Translate"), Some(s.at));
            assert_eq!(v3(a, "Rotate"), Some([0.0, 0.0, 0.0]));
            assert_eq!(rm(a), s.room);
            assert_eq!(a.get("Dynamic").and_then(|m| m.get(DT)).and_then(Nd::as_str), Some(TABLE));
            let err: String = place(&mut y, &[], s).unwrap_err().to_string();
            assert!(err.contains(s.name), "{err}");
        }
        let mut bad: By = By { root: Nd::Map(Vec::new()), version: 7, big: false };
        assert!(place(&mut bad, &[], &SPOTS[0]).is_err());
    }

    fn check_built(tag: &str, sets: &[(&str, Vl)], gold: [bool; 3]) {
        let Some(root): Option<PB> = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let d: Dt = Dt::load().unwrap();
        let mut s: St = St::default();
        for (k, v) in sets {
            s.set(k, v.clone()).unwrap();
        }
        let g: Gn = gd(&d, &s, &format!("stick-farm-pots-{tag}"), &Go::default()).unwrap();
        let load: PB = scratch(tag);
        let b: Bt = bf(&g.seed_file, &root, &load, "sfp", Hs::Eden).unwrap();
        assert_eq!(b.report.matches(NOTE).count(), 1, "{tag}");
        let mut rf: Rf = Rf::open(&root).unwrap();
        let r0: Rt = rt::load(&mut rf).unwrap();
        let mr: PB = b.root.join("romfs");
        let rst: Rt = Rt::parse(&rf.zs.decompress(&fs::read(mr.join(rt::TABLE_PATH)).unwrap()).unwrap()).unwrap();
        let lp: PB = crate::chest_slot::LIST.split('/').fold(mr.clone(), |acc, x| acc.join(x));
        let ly: By = By::parse(&rf.zs.decompress(&fs::read(&lp).unwrap()).unwrap()).unwrap();
        let rows: Map<u64, i64> = crate::pot_slice::scan::resets(&ly);
        let bools: &[Nd] = ly.root.get("Data").and_then(|m| m.get("Bool")).and_then(Nd::as_arr).unwrap();
        for (sp, twins) in SPOTS.iter().zip(gold) {
            let fp: PB = sp.file.split('/').fold(mr.clone(), |acc, x| acc.join(x));
            assert!(fp.is_file(), "missing built {}", sp.file);
            let rb: Vec<u8> = rf.zs.decompress(&fs::read(&fp).unwrap()).unwrap();
            let y: By = By::parse(&rb).unwrap();
            let acts: &[Nd] = y.root.get("Actors").and_then(Nd::as_arr).unwrap();
            let hits: Vec<&Nd> = acts.iter().filter(|a| a.get("Name").and_then(Nd::as_str) == Some(sp.name)).collect();
            assert_eq!(hits.len(), 1, "{}", sp.file);
            let a: &Nd = hits[0];
            let h: u64 = hof(a).unwrap();
            println!("STICK_FARM_POT {} {} hash={h:016x}", sp.file, sp.name);
            assert_eq!(a.get("Gyaml").and_then(Nd::as_str), Some(sp.gyaml));
            assert_eq!(v3(a, "Translate"), Some(sp.at));
            assert_eq!(v3(a, "Rotate"), Some([0.0, 0.0, 0.0]));
            assert_eq!(rm(a), sp.room);
            assert_eq!(a.get("Dynamic").and_then(|m| m.get(DT)).and_then(Nd::as_str), Some(TABLE));
            assert!(a.get("Presence").is_none());
            assert!(!acts.iter().any(|x| hof(x) == Some(th(h)) || hof(x) == Some(ph(h))), "stick farm pot {h:016x} got a gold twin");
            let (mut paired, mut held): (usize, usize) = (0, 0);
            for f in [sp.file, sp.dyn_file] {
                let vy: By = By::parse(&rf.read_zs(f).unwrap()).unwrap();
                let want: Vec<(u64, String)> = d
                    .pots
                    .locs
                    .iter()
                    .filter(|l| g.seed_file.placements.contains_key(&l.name))
                    .flat_map(|l| l.refs.iter().filter(|r| r.files.iter().any(|x| x == f)))
                    .filter(|r| pl::claim(&vy, r.hash).is_none())
                    .filter_map(|r| pl::twinable(&vy, r.hash).ok().map(|k| (r.hash, k.name())))
                    .collect();
                if want.is_empty() {
                    continue;
                }
                let np: PB = f.split('/').fold(mr.clone(), |acc, x| acc.join(x));
                let ny: By = By::parse(&rf.zs.decompress(&fs::read(&np).unwrap()).unwrap()).unwrap();
                let now: &[Nd] = ny.root.get("Actors").and_then(Nd::as_arr).unwrap();
                for (o, kind) in &want {
                    match now.iter().find(|x| hof(x) == Some(th(*o))) {
                        Some(t) => {
                            assert_eq!(t.get("Gyaml").and_then(Nd::as_str), Some(kind.as_str()));
                            assert!(now.iter().any(|x| hof(x) == Some(ph(*o))), "{tag} {f}: {o} lost its pickup");
                            paired += 1;
                        }
                        None => {
                            let own: &Nd = now.iter().find(|x| hof(x) == Some(*o)).unwrap();
                            assert!(own.get("Dynamic").and_then(|m| m.get("Drop__DropActor")).is_some(), "{tag} {f}: {o} lost its item");
                            held += 1;
                        }
                    }
                }
            }
            println!("STICK_FARM_TWINS {tag} {} {paired} gold twins and {held} that hold their item", sp.file);
            assert_eq!(paired > 0, twins, "{tag} {}", sp.file);
            for cand in [h, th(h), ph(h)] {
                assert!(!rows.contains_key(&cand), "stick farm pot hash {cand:016x} got a permanent GameDataList row");
                assert!(!d.pots.locs.iter().any(|l| l.refs.iter().any(|r| r.hash == cand)), "hash {cand:016x} in pot_slice catalog");
            }
            let bfg: u64 = u64::from(crate::flags::hash_name(&format!("RandoBrk.{h:016x}")));
            assert!(!bools.iter().any(|r| crate::bool_exp::row_hash(r) == Some(bfg)));
            let s0: u32 = r0.get(sp.file).unwrap();
            let s1: u32 = rst.get(sp.file).unwrap();
            assert!(s1 > s0 && s1 >= rb.len() as u32 + MG, "{}: {s0} -> {s1} for {} bytes", sp.file, rb.len());
            let pp: PB = pk(sp.gyaml).split('/').fold(mr.clone(), |acc, x| acc.join(x));
            let ve: Vec<En> = sc::parse(&rf.read_zs(&pk(sp.gyaml)).unwrap()).unwrap();
            let sn: String = format!("Drop/DropSubTable/{TABLE}.game__drop__DropSubTable.bgyml");
            let vs: &[u8] = &sc::get(&ve, &sn).unwrap().data;
            if pp.is_file() {
                let me: Vec<En> = sc::parse(&rf.zs.decompress(&fs::read(&pp).unwrap()).unwrap()).unwrap();
                let ms: &[u8] = &sc::get(&me, &sn).unwrap().data;
                assert_eq!(ms, vs, "{} altered {sn}", sp.gyaml);
            }
        }
        drop(fs::remove_dir_all(&load));
    }

    #[test]
    fn feat_random_enemies_alone_builds_the_three_stick_farm_pots() {
        check_built("foes", &[(crate::difficulty::RANDOMIZER, Vl::s("random"))], [false; 3]);
    }

    #[test]
    fn feat_pot_shuffle_alone_builds_the_three_stick_farm_pots_beside_the_gold_twins() {
        check_built("overworld", &[("shuffle_pots", Vl::s("overworld"))], [false, true, false]);
        check_built("pots", &[("shuffle_pots", Vl::s("all"))], [false, true, true]);
    }

    #[test]
    fn feat_every_shuffle_with_random_enemies_keeps_the_stick_farm_pots_and_the_gold_twins() {
        let sets: [(&str, Vl); 8] = [
            (crate::difficulty::RANDOMIZER, Vl::s("random")),
            ("shuffle_pots", Vl::s("all")),
            ("shuffle_crates", Vl::s("all")),
            (crate::pot_slice::plan::GRASS, Vl::s("all")),
            (crate::pot_slice::plan::ROCKS, Vl::s("all")),
            (crate::slice::skulls::SETTING, Vl::s("all")),
            (crate::difficulty::NO_AMMO, Vl::Bool(true)),
            (crate::difficulty::MORE, Vl::Int(200)),
        ];
        check_built("everything", &sets, [true; 3]);
    }

    #[test]
    fn feat_the_well_gives_sticks_only_with_the_stick_farm_pots_and_a_way_past_the_water() {
        let d: Dt = Dt::load().unwrap();
        let drain: [&str; 2] = ["Ocarina", "Zeldas Lullaby"];
        let dive: [&str; 2] = ["Progressive Scale", "Progressive Scale"];
        for (foes, pots, on) in [("off", "off", false), ("random", "off", true), ("off", "all", true)] {
            let mut s: St = St::default();
            s.set("open_forest", Vl::s("closed")).unwrap();
            s.set(crate::difficulty::ENTRANCES, Vl::s("dungeons")).unwrap();
            s.set(crate::difficulty::RANDOMIZER, Vl::s(foes)).unwrap();
            s.set("shuffle_pots", Vl::s(pots)).unwrap();
            let p: Pn = pn(&s).unwrap();
            let (mut w, _): (Wd, Vec<Pk>) = wf(&d, &p, None, "stick-farm-well", &[]).unwrap();
            let at = |w: &Wd, n: &str| -> usize { w.regions.iter().position(|r| r.name == n).unwrap() };
            let door: usize = at(&w, "Bottom of the Well");
            w.regions[door].exits.clear();
            w.root = at(&w, "Bottom of the Well Main Area");
            let stick: usize = w.item("Deku Stick Drop").unwrap();
            for (bag, way) in [(&[][..], false), (&dive[..1], false), (&drain[..], true), (&dive[..], true)] {
                let ids: Vec<usize> = bag.iter().map(|n| w.item(n).unwrap()).collect();
                let mut home: Pt = vp(&w, &d).unwrap();
                home.item.iter_mut().filter(|i| **i != Some(stick)).for_each(|i| *i = None);
                let got: Sr = ex(&w, &home, &ids);
                assert_eq!(got.cnt[stick] > 0, on && way, "{foes} {pots} {bag:?}");
            }
        }
    }

    #[test]
    fn feat_default_build_places_no_stick_farm_pots_and_reports_none() {
        let Some(root): Option<PB> = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS and OOTRR_TESTS=difficulty");
            return;
        };
        let d: Dt = Dt::load().unwrap();
        let g: Gn = gd(&d, &St::default(), "stick-farm-pots-off", &Go::default()).unwrap();
        let load: PB = scratch("off");
        let b: Bt = bf(&g.seed_file, &root, &load, "sfp", Hs::Eden).unwrap();
        assert!(!b.report.contains(NOTE));
        let mut rf: Rf = Rf::open(&root).unwrap();
        let mr: PB = b.root.join("romfs");
        for sp in &SPOTS {
            let fp: PB = sp.file.split('/').fold(mr.clone(), |acc, x| acc.join(x));
            if fp.is_file() {
                let y: By = By::parse(&rf.zs.decompress(&fs::read(&fp).unwrap()).unwrap()).unwrap();
                let acts: &[Nd] = y.root.get("Actors").and_then(Nd::as_arr).unwrap();
                assert!(!acts.iter().any(|a| a.get("Name").and_then(Nd::as_str) == Some(sp.name)), "{} present in a default build", sp.name);
            }
        }
        drop(fs::remove_dir_all(&load));
    }
}
