use std::fs;
use std::path::{Path as P, PathBuf as PB};

use ootrr_core::byml::{Byml as By, Node as Nd};
use ootrr_core::custom_enemies::readback;
use ootrr_core::enemy_rando::{data as ed, plan::Add, write::write_extras};
use ootrr_core::error::{Error as E, Res};
use ootrr_core::fight::standalone::{BuildEnemiesOpts as Opts, build_enemies};
use ootrr_core::json::{self as jn, Json};
use ootrr_core::modpack::Host;
use ootrr_core::romfs::Romfs as Rf;
use ootrr_core::rsizetable::{self, Rst, TABLE_PATH};
use ootrr_core::staging::MARGIN;
use ootrr_core::zs;

use crate::fight_mod::{romfs, swap, unzip};
use crate::move_catalog::{INFO, texts};

const LIST: &str = "StaticEsetb";
const RECORD: &str = "move_designer.json";
pub const TRY_NAME: &str = "move-try";
pub const TRY_MAP: &str = "HyruleField_Adult";
pub const TRY_LINK: [f64; 3] = [15.0, 149.92, 101.0];
const TRY_ENEMY: [f64; 3] = [15.0, 149.348, 95.0];

pub fn added(m: &P) -> Vec<String> {
    if !romfs(m, INFO).is_file() {
        return Vec::new();
    }
    fs::read_to_string(m.join(RECORD)).ok().and_then(|t| jn::parse(&t).ok()).map(|d| crate::names::texts(&d, "added")).unwrap_or_default()
}

pub fn build_try(load: &P, game: &P, kind: &str, picks: &[String]) -> Res<PB> {
    let own: bool = ed::data()?.kind(kind).is_some_and(|k| k.source == ed::Source::Custom);
    let only: Vec<String> = vec![kind.to_string()];
    let opts: Opts = Opts { enhanced: true, actors: if own { only.clone() } else { Vec::new() }, only, host: Host::Longshot, ..Opts::default() };
    let m: PB = build_enemies(game, load, TRY_NAME, &opts)?.root;
    let mut rf: Rf = Rf::open(game)?;
    let add: Add = Add { id: TRY_NAME.to_string(), map: "HyruleField".to_string(), age: ed::Age::Adult, room: None, kind: kind.to_string(), pos: TRY_ENEMY, rot_y: 0.0, scale: None, behavior: None };
    for o in write_extras(&mut rf, &|_: &str| None, &[add])? {
        make_room(&m, &mut rf, &o.path, o.new)?;
        swap(&m, &romfs(&m, &o.path), &o.z)?;
    }
    stage(&m, game, None, picks)?;
    Ok(m)
}

fn make_room(m: &P, rf: &mut Rf, path: &str, len: usize) -> Res<()> {
    let old: usize = rf.read_zs(path)?.len();
    let mut game: Rst = rsizetable::load(rf)?;
    let Some(want) = game.grow(path, old as u64, len as u64, MARGIN)? else {
        return Ok(());
    };
    let tp: PB = romfs(m, TABLE_PATH);
    let (raw, dict): (Vec<u8>, Option<u32>) = unzip(rf, &tp)?;
    let mut t: Rst = Rst::parse(&raw)?;
    if t.get(path).is_none_or(|c| c < want) {
        t.set_size(path, want)?;
        swap(m, &tp, &zs::compress_raw(&t.write()?, dict)?)?;
    }
    Ok(())
}

pub fn stage(m: &P, game: &P, layer: Option<Vec<u8>>, picks: &[String]) -> Res<bool> {
    let _g: std::sync::MutexGuard<'static, ()> = crate::data_lock::hold();
    let mut rf: Rf = Rf::open(game)?;
    let own: PB = romfs(m, INFO);
    let z: Vec<u8> = match (own.is_file(), layer) {
        (true, _) => fs::read(&own)?,
        (false, Some(b)) => b,
        (false, None) => rf.read(INFO)?,
    };
    let mut y: By = By::parse(&rf.zs.decompress(&z)?)?;
    let now: Vec<String> = texts(&y.root, LIST)?;
    let ours: Vec<String> = added(m);
    let kept: Vec<String> = now.iter().filter(|n| !ours.contains(n)).cloned().collect();
    let new: Vec<String> = picks.iter().filter(|n| !kept.contains(n)).cloned().collect();
    let next: Vec<String> = kept.into_iter().chain(new.iter().cloned()).collect();
    if next == now {
        return Ok(false);
    }
    y.root.set(LIST, Nd::Arr(next.into_iter().map(Nd::Str).collect()));
    let raw: Vec<u8> = readback::byml(&y, E::Msg(format!("the changed {INFO} does not read back")))?;
    make_room(m, &mut rf, INFO, raw.len())?;
    let record: Json = Json::obj().with("added", Json::strs(new.iter().map(String::as_str)));
    swap(m, &m.join(RECORD), record.pretty().as_bytes())?;
    swap(m, &own, &zs::compress_raw(&raw, zs::dict_of(&z))?)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn info(rf: &mut Rf, z: &[u8]) -> By {
        By::parse(&rf.zs.decompress(z).unwrap()).unwrap()
    }

    fn staged(rf: &mut Rf, m: &P) -> Vec<String> {
        let z: Vec<u8> = fs::read(romfs(m, INFO)).unwrap();
        texts(&info(rf, &z).root, LIST).unwrap()
    }

    #[test]
    fn feat_donor_bundles_join_the_test_mod_s_always_loaded_list_and_leave_with_the_choice() {
        let Some(g) = crate::fight::tests::game() else {
            return;
        };
        let m: PB = crate::fight_mod::tests::fixture("palette", &g);
        let mut rf: Rf = Rf::open(&g).unwrap();
        let vz: Vec<u8> = rf.read(INFO).unwrap();
        let vraw: Vec<u8> = rf.zs.decompress(&vz).unwrap();
        let vanilla: By = By::parse(&vraw).unwrap();
        println!("rewrites byte for byte: {}", vanilla.write().unwrap() == vraw);
        let first: Vec<String> = texts(&vanilla.root, LIST).unwrap();
        assert!(!stage(&m, &g, None, &[]).unwrap() && !romfs(&m, INFO).exists());
        assert!(stage(&m, &g, None, &some(&["Enemy_Biri", "Enemy_Spike"])).unwrap());
        let both: Vec<String> = first.iter().cloned().chain(some(&["Enemy_Biri", "Enemy_Spike"])).collect();
        assert_eq!(staged(&mut rf, &m), both);
        let mut back: By = info(&mut rf, &fs::read(romfs(&m, INFO)).unwrap());
        back.root.set(LIST, vanilla.root.get(LIST).unwrap().clone());
        assert_eq!(back, vanilla, "only {LIST} may differ from the game's file");
        let (traw, _): (Vec<u8>, Option<u32>) = unzip(&mut rf, &romfs(&m, TABLE_PATH)).unwrap();
        let (was, is): (Option<u32>, Option<u32>) = (rsizetable::load(&mut rf).unwrap().get(INFO), Rst::parse(&traw).unwrap().get(INFO));
        println!("{INFO}: size table {was:?} -> {is:?}, file {} bytes", vraw.len());
        assert!(was.is_none() || is > was, "the grown file kept its old size entry");
        let bytes: Vec<u8> = fs::read(romfs(&m, INFO)).unwrap();
        assert!(!stage(&m, &g, None, &some(&["Enemy_Biri", "Enemy_Spike"])).unwrap());
        assert_eq!(fs::read(romfs(&m, INFO)).unwrap(), bytes);
        assert!(stage(&m, &g, None, &some(&["Enemy_Spike"])).unwrap());
        assert_eq!(staged(&mut rf, &m), first.iter().cloned().chain(some(&["Enemy_Spike"])).collect::<Vec<String>>());
        assert_eq!(added(&m), ["Enemy_Spike"]);
        assert!(stage(&m, &g, None, &[]).unwrap());
        assert_eq!(staged(&mut rf, &m), first);
        let _ = fs::remove_dir_all(&m);
    }

    #[test]
    fn feat_the_move_designer_try_mod_puts_the_enemy_in_front_of_link_with_its_donors() {
        let Some(g) = crate::fight::tests::game() else {
            return;
        };
        let load: PB = std::env::temp_dir().join(format!("ootrr-move-try-{}", std::process::id()));
        let _ = fs::remove_dir_all(&load);
        let mut rf: Rf = Rf::open(&g).unwrap();
        let vz: Vec<u8> = rf.read(INFO).unwrap();
        let first: Vec<String> = texts(&info(&mut rf, &vz).root, LIST).unwrap();
        for (kind, picks) in [("Enemy_SkullKid", some(&["Enemy_Biri"])), ("Enemy_Amos", Vec::new()), ("Enemy_C_SkullKid", some(&["Enemy_Spike"]))] {
            let m: PB = build_try(&load, &g, kind, &picks).unwrap();
            assert!(m.join("mod.toml").is_file());
            let have: Vec<String> = if romfs(&m, INFO).is_file() { staged(&mut rf, &m) } else { first.clone() };
            assert!(first.iter().chain(&picks).all(|n| have.contains(n)), "{kind}: {have:?}");
            let banc: String = format!("Banc/HyruleField/{TRY_MAP}_Static.bcett.byml.zs");
            let y: By = info(&mut rf, &fs::read(romfs(&m, &banc)).unwrap());
            let spot: Nd = Nd::Arr([TRY_LINK[0], TRY_ENEMY[1], TRY_LINK[2] - 6.0].map(|v| Nd::F32(v as f32)).to_vec());
            let put: usize = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap().iter().filter(|a| a.get("Gyaml").and_then(|n| n.as_str()) == Some(kind) && a.get("Translate") == Some(&spot)).count();
            assert_eq!(put, 1, "{kind}");
            if kind.starts_with("Enemy_C_") {
                assert!(romfs(&m, &format!("Pack/Actor/{kind}.pack.zs")).is_file());
            }
        }
        let _ = fs::remove_dir_all(&load);
    }

    #[test]
    fn feat_a_bundle_the_remake_mod_already_loads_is_kept_and_never_taken_out() {
        let Some(g) = crate::fight::tests::game() else {
            return;
        };
        let m: PB = crate::fight_mod::tests::fixture("palette-layer", &g);
        let mut rf: Rf = Rf::open(&g).unwrap();
        let vz: Vec<u8> = rf.read(INFO).unwrap();
        let mut y: By = info(&mut rf, &vz);
        y.root.set(LIST, Nd::Arr(["static", "Enemy_Biri"].map(|s| Nd::Str(s.to_string())).to_vec()));
        let layer: Vec<u8> = zs::compress_raw(&y.write().unwrap(), zs::dict_of(&vz)).unwrap();
        assert!(!stage(&m, &g, Some(layer.clone()), &some(&["Enemy_Biri"])).unwrap() && !romfs(&m, INFO).exists());
        assert!(stage(&m, &g, Some(layer), &some(&["Enemy_Biri", "Enemy_Bari"])).unwrap());
        assert_eq!(staged(&mut rf, &m), ["static", "Enemy_Biri", "Enemy_Bari"]);
        assert!(stage(&m, &g, None, &[]).unwrap());
        assert_eq!(staged(&mut rf, &m), ["static", "Enemy_Biri"]);
        let _ = fs::remove_dir_all(&m);
    }
}
