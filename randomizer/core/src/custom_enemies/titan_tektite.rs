use crate::custom_enemies::kit::{self, Graph};
use crate::custom_enemies::pack as pk;
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::Entry;
use crate::staging::Out;

pub const BASE: &str = "Enemy_Tektite_Red";
pub const CLASS: &str = "Enemy_C_TitanTektite";
pub const UTILITY_SRC: &str = "AI/Enemy_Tektite_Red.utility.root.ainb";
pub const UTILITY_DST: &str = "AI/Enemy_C_TitanTektite.utility.root.ainb";

const RAGE_DIST: f32 = 8.0;
const CALM_SCALE: f32 = 0.65;
const RAGE_SCALE: f32 = 2.2;
const MAX_HP: i32 = 4;

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

fn build_utility(raw: &[u8]) -> Res<Vec<u8>> {
    kit::attach_parallel(raw, "Enemy_C_TitanTektite.utility.root", "tt root", |g: &mut Graph| {
        let calc: usize = g.player_dir_dist("tt dist")?;
        let calm_sc: usize = g.change_scale("tt calm", CALM_SCALE)?;
        let calm_gl: usize = g.glow("tt unlit", false, false)?;
        let calm: usize = g.parallel("tt calm par", 0, 0, &[calm_sc, calm_gl])?;
        let big: usize = g.change_scale("tt big", RAGE_SCALE)?;
        let red: usize = g.glow("tt red", true, false)?;
        let rage: usize = g.parallel("tt rage", 0, 0, &[big, red])?;
        g.when_within("tt range", calc, RAGE_DIST, rage, calm)
    })
}

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    let mut out: Vec<Entry> = base.to_vec();
    let usrc: &Entry = base.iter().find(|e| e.name == UTILITY_SRC).ok_or_else(|| E::Msg(format!("titan tektite: pack has no {UTILITY_SRC}")))?;
    let bsa_ref: (&str, String) = kit::attach_utility(&mut out, base, class, BASE, UTILITY_DST, build_utility(&usrc.data)?)?;
    let life_ref: (&str, String) = kit::override_life(&mut out, base, class, BASE, MAX_HP, false)?;
    out.push(Entry { name: pk::actor_file(class), data: pk::actor_param_with(from, &[bsa_ref, life_ref])? });
    Ok(out)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    pk::write_with(rf, pk, rst, classes, base_of, build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::show::show;
    use crate::ainb::{audit, Ainb};
    use std::path::PathBuf as PB;

    #[test]
    fn titan_tektite_is_hand_only_and_excluded_from_random_pool() {
        let d: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data().unwrap();
        assert!(!d.can_be_randomly_placed(CLASS));
        assert!(d.can_be_hand_placed(CLASS));
        assert!(!d.placeable().iter().any(|k| k.id == CLASS));
        assert!(!crate::enemy_rando::plan::eligible_kinds(d, None).iter().any(|k| k.id == CLASS));
    }

    #[test]
    fn titan_tektite_stages_and_audits_cleanly() {
        let Some(dir) = ootrr_game::test_romfs::env_os().map(PB::from) else { return };
        if !dir.is_dir() {
            return;
        }
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let m: pk::Made = pk::stage_with(&mut rf, &|_| None, &rst, &[CLASS], base_of, build).unwrap();
        let out: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
        let es: Vec<Entry> = crate::sarc::parse(&raw).unwrap();
        let u: &Entry = es.iter().find(|e| e.name == UTILITY_DST).unwrap();
        let a: Ainb = Ainb::parse(&u.data).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));
        assert!(!a.find_els("QueryDungeonGetPlayerPos").is_empty());
        assert_eq!(a.find_els("ExecuteActorChangeScale").len(), 2);
        let glows: Vec<usize> = a.find_els("ExecuteSetModelExtraColor");
        assert_eq!(glows.len(), 2);
        let s: String = show(&a);
        assert!(s.contains("in bool DefaultRed = false"));
        assert!(s.contains("in bool DefaultRed = true"));
    }
}
