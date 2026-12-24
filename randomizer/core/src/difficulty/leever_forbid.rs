use crate::byml::{Byml as By, Node as Nd};
use crate::difficulty::ambush::{actor, floats, fresh, text, vec3};
use crate::difficulty::enemy_presence::{KEY, KEYS};
use crate::difficulty::extras::raw;
use crate::enemy_souls::souls::{self, FLAG_PREFIX};
use crate::enemy_souls::Mode;
use crate::error::{Error as E, Res};
use crate::qol::Have as Hv;
use crate::romfs::Romfs as Rf;
use crate::staging::{Out as Ot, BANC_DICT};
use crate::zs;

const BOX: &str = "ForbidAutoPlacementAreaBox";
const SEED: &str = "ootrr leever soul zone";
const MAPS: [(&str, &str); 4] = [("DesertColossus", "DesertColossus_Adult"), ("DesertColossus", "DesertColossus_Child"), ("HountedWasteland", "HountedWasteland_Adult"), ("HountedWasteland", "HountedWasteland_Child")];
const MARGIN: f32 = 50.0;
const FORBID: [(&str, bool); 4] = [("ForbiddenAll", false), ("ForbiddenExclusionGuay", true), ("ForbiddenGeneratingEnemy", true), ("ForbiddenGeneratingEnemyLeeverBig", true)];
pub(crate) const NOTE: &str = "Enemy souls: no Leevers rise in the Desert Colossus or the Haunted Wasteland until you have their soul.";

fn file(dir: &str, map: &str, kind: &str) -> String {
    format!("Banc/{dir}/{map}_{kind}.bcett.byml.zs")
}

fn soul(mode: Mode, map: &str) -> Res<String> {
    let b: Option<&crate::boss_souls::Boss> = if mode.regional() { souls::region_for_map(map) } else { souls::of_suffix("Leever") };
    b.map(|b| b.flag.to_string()).ok_or_else(|| E::Msg(format!("enemy souls: no Leever soul for {map}")))
}

fn bounds(ys: &[&By]) -> Res<([f32; 3], [f32; 3])> {
    let mut lo: [f32; 3] = [f32::MAX; 3];
    let mut hi: [f32; 3] = [f32::MIN; 3];
    for y in ys {
        for a in y.root.get("Actors").and_then(Nd::as_arr).unwrap_or(&[]) {
            let Some(t) = vec3(a, "Translate") else {
                continue;
            };
            for i in 0..3 {
                lo[i] = lo[i].min(t[i]);
                hi[i] = hi[i].max(t[i]);
            }
        }
    }
    if lo[0] > hi[0] {
        return Err(E::Msg("enemy souls: a Leever map has no placed actors, the game files differ".to_string()));
    }
    let mid: [f32; 3] = [0, 1, 2].map(|i| (lo[i] + hi[i]) / 2.0);
    let size: [f32; 3] = [0, 1, 2].map(|i| hi[i] - lo[i] + 2.0 * MARGIN);
    Ok((mid, size))
}

fn zone(hash: u64, mid: [f32; 3], size: [f32; 3], flag: &str) -> Nd {
    let mut a: Nd = actor(BOX, hash, mid, [0.0; 3]);
    a.set("Scale", floats(size));
    a.set("Dynamic", Nd::Map(FORBID.iter().map(|(k, v)| (k.to_string(), Nd::Bool(*v))).collect()));
    a.set(KEY, Nd::Map(vec![(KEYS[0].to_string(), Nd::Str(flag.to_string())), (KEYS[1].to_string(), Nd::Bool(true)), (KEYS[2].to_string(), Nd::Bool(true))]));
    a
}

pub(crate) fn is_zone(a: &Nd) -> bool {
    text(a, "Gyaml") == BOX && a.get(KEY).and_then(|p| p.get(KEYS[0])).and_then(Nd::as_str).is_some_and(|f| f.starts_with(FLAG_PREFIX))
}

fn one(rf: &mut Rf, have: Hv, dir: &str, map: &str, mode: Mode) -> Res<Ot> {
    let p: String = file(dir, map, "Static");
    let (b, id): (Vec<u8>, Option<u32>) = raw(rf, have, &p)?;
    let (land, _): (Vec<u8>, Option<u32>) = raw(rf, have, &file(dir, map, "Dynamic"))?;
    let mut y: By = By::parse(&b)?;
    let (mid, size): ([f32; 3], [f32; 3]) = bounds(&[&y, &By::parse(&land)?])?;
    let h: u64 = fresh(&[&b, &land], &format!("{SEED} {map}"));
    let acts: &mut Vec<Nd> = y.root.get_mut("Actors").and_then(Nd::as_arr_mut).ok_or_else(|| E::Msg(format!("enemy souls: {map} has no actor list, the game files differ")))?;
    if acts.iter().any(is_zone) {
        return Err(E::Msg(format!("enemy souls: {map} already has a Leever soul zone, the map was patched twice")));
    }
    acts.push(zone(h, mid, size, &soul(mode, map)?));
    let new: Vec<u8> = y.write()?;
    Ok(Ot { path: p, old: b.len(), new: new.len(), z: zs::compress_raw(&new, Some(id.unwrap_or(BANC_DICT)))? })
}

pub(crate) fn stage(rf: &mut Rf, have: Hv, mode: Mode) -> Res<Vec<Ot>> {
    if !mode.on() {
        return Ok(Vec::new());
    }
    MAPS.iter().map(|(d, m)| one(rf, have, d, m, mode)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::{self as dm, Opts};

    fn game() -> Option<Rf> {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            eprintln!("OOTRR_ROMFS is not set: this game-file test is skipped");
            return None;
        };
        Some(Rf::open(std::path::Path::new(&root)).unwrap())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn acts(rf: &mut Rf, outs: &[Ot], f: &str) -> Vec<Nd> {
        let o: &Ot = outs.iter().find(|o| o.path == f).unwrap_or_else(|| panic!("{f} not written"));
        By::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap().root.get("Actors").and_then(Nd::as_arr).unwrap().to_vec()
    }

    #[test]
    fn feat_with_enemy_souls_off_no_leever_map_gains_a_zone() {
        let Some(mut rf) = game() else {
            return;
        };
        assert!(stage(&mut rf, &none, Mode::Off).unwrap().is_empty());
        let mut notes: Vec<String> = Vec::new();
        let outs: Vec<Ot> = dm::stage_planned_mode(&mut rf, &Opts::default(), &none, "s", &[], &mut notes, &mut false, Mode::Off).unwrap();
        for (d, m) in MAPS {
            assert!(outs.iter().all(|o| o.path != file(d, m, "Static")), "{m}");
        }
        assert!(!notes.iter().any(|n| n == NOTE), "{notes:?}");
    }

    #[test]
    fn feat_no_leever_rises_in_the_colossus_or_wasteland_before_its_soul_or_region_soul() {
        let Some(mut rf) = game() else {
            return;
        };
        for mode in [Mode::Enemies, Mode::Regional] {
            let mut notes: Vec<String> = Vec::new();
            let outs: Vec<Ot> = dm::stage_planned_mode(&mut rf, &Opts::default(), &none, "s", &[], &mut notes, &mut false, mode).unwrap();
            assert_eq!(notes.iter().filter(|n| *n == NOTE).count(), 1, "{notes:?}");
            for (d, m) in MAPS {
                let f: String = file(d, m, "Static");
                let was: Vec<Nd> = rf.read_byml(&f).unwrap().root.get("Actors").and_then(Nd::as_arr).unwrap().to_vec();
                let now: Vec<Nd> = acts(&mut rf, &outs, &f);
                let zs: Vec<&Nd> = now.iter().filter(|a| is_zone(a)).collect();
                assert_eq!(zs.len(), 1, "{mode:?} {m}");
                let z: &Nd = zs[0];
                let want: &str = if mode.regional() { souls::region_for_map(m).unwrap().flag } else { "Ootrr_EnemySoul_Leever" };
                assert_eq!(z.get(KEY).and_then(|p| p.get(KEYS[0])).and_then(Nd::as_str), Some(want), "{mode:?} {m}");
                assert_eq!(z.get(KEY).and_then(|p| p.get(KEYS[2])), Some(&Nd::Bool(true)), "{mode:?} {m}");
                assert_eq!(z.get(KEY).and_then(|p| p.get(KEYS[1])), Some(&Nd::Bool(true)), "{mode:?} {m}");
                for (k, v) in FORBID {
                    assert_eq!(z.get("Dynamic").and_then(|x| x.get(k)), Some(&Nd::Bool(v)), "{m} {k}");
                }
                let t: [f32; 3] = vec3(z, "Translate").unwrap();
                let s: [f32; 3] = vec3(z, "Scale").unwrap();
                let mut lv: Vec<Nd> = was.clone();
                lv.extend(rf.read_byml(&file(d, m, "Dynamic")).unwrap().root.get("Actors").and_then(Nd::as_arr).unwrap().to_vec());
                for a in &lv {
                    let p: [f32; 3] = vec3(a, "Translate").unwrap_or(t);
                    assert!((0..3).all(|i| (p[i] - t[i]).abs() + MARGIN <= s[i] / 2.0 + 0.01), "{m}: {} at {p:?} is outside the zone", text(a, "Gyaml"));
                }
                println!("ZONE {mode:?} {m}: at {t:?} scale {s:?} flag {want}");
            }
            let own: Vec<Ot> = stage(&mut rf, &none, mode).unwrap();
            assert_eq!(own.len(), MAPS.len());
            for (d, m) in MAPS {
                let f: String = file(d, m, "Static");
                let was: Vec<Nd> = rf.read_byml(&f).unwrap().root.get("Actors").and_then(Nd::as_arr).unwrap().to_vec();
                let now: Vec<Nd> = acts(&mut rf, &own, &f);
                assert_eq!(now.len(), was.len() + 1, "{m}");
                assert!(now[..was.len()] == was[..] && is_zone(&now[was.len()]), "{m}: more than the zone changed");
            }
            let have2 = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
            assert!(stage(&mut rf, &have2, mode).is_err(), "a second patch is refused");
        }
    }
}
