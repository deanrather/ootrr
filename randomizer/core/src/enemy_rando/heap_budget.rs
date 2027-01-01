use crate::enemy_rando::budgets::Circles;
use crate::enemy_rando::data::Data;
use crate::enemy_rando::plan::Pick;
use crate::error::Res;

pub const HEAP_BUDGET: u32 = 120 * 1024 * 1024;

pub type Heap<'a> = Circles<'a, HEAP_BUDGET>;

impl<'a> Heap<'a> {
    pub(crate) fn after(d: &'a Data, enhanced: bool, picks: &[Pick]) -> Res<Heap<'a>> {
        Circles::filled(d, picks, |k| k.heap(enhanced))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;

    use crate::byml::Byml;
    use crate::enemy_rando::data::{self as ed, Age, Kind, Placement};
    use crate::fight::standalone::{build_enemies, BuildEnemiesOpts, BuiltEnemies};
    use crate::pickup_pack::rows::{self, ACTOR_INFO};
    use crate::romfs::Romfs;

    const M: &str = "M";
    const O: [f64; 3] = [0.0, 0.0, 0.0];

    fn kind(id: &str) -> &'static Kind {
        ed::data().unwrap().kind(id).unwrap()
    }

    fn at(x: f64) -> [f64; 3] {
        [x, 0.0, 0.0]
    }

    fn full(cost: u32) -> Heap<'static> {
        let mut h: Heap = Heap::default();
        while h.fits(M, Age::Adult, O, cost) {
            h.put(M, Age::Adult, O, cost);
        }
        h
    }

    #[test]
    fn feat_a_full_circle_refuses_one_more_enemy_and_a_lighter_kind_still_fits() {
        let (heavy, light): (u32, u32) = (kind("Enemy_Keese_Fire").heap(true), kind("Enemy_Shabom").heap(true));
        let h: Heap = full(heavy);
        assert!(h.over().is_empty());
        assert!(!h.fits(M, Age::Adult, at(129.9), heavy));
        assert!(h.fits(M, Age::Adult, at(129.9), light));
        assert!(h.fits(M, Age::Adult, at(130.1), heavy));
        assert!(h.fits(M, Age::Child, O, heavy));
    }

    #[test]
    fn feat_a_swap_to_a_heavier_kind_is_seen_and_a_swap_to_a_lighter_one_makes_room() {
        let (heavy, light): (u32, u32) = (kind("Enemy_Keese_Fire").heap(true), kind("Enemy_Shabom").heap(true));
        let mut h: Heap = full(heavy);
        h.swap(M, Age::Adult, O, heavy, light).unwrap();
        assert!(h.fits(M, Age::Adult, O, heavy - light));
        let dark: u32 = kind("Enemy_C_DarkLink").heap(true);
        assert!(!h.fits(M, Age::Adult, O, dark - light));
        h.swap(M, Age::Adult, O, light, dark).unwrap();
        assert!(!h.over().is_empty());
    }

    #[test]
    fn feat_an_enhanced_enemy_is_counted_at_its_enhanced_size() {
        let real: &Data = ed::data().unwrap();
        let fire: &Kind = kind("Enemy_Keese_Fire");
        assert!(fire.heap(true) > fire.heap(false));
        assert_eq!(kind("Enemy_Shabom").heap(true), kind("Enemy_Shabom").heap(false));
        let p: &Placement = real.placements.iter().find(|p| p.kind == fire.id && p.source == ed::Source::Vanilla && p.scope == ed::Scope::Enemy).unwrap();
        let mut d: Data = Data::default();
        d.kinds = real.kinds.clone();
        d.placements.push(p.clone());
        for enhanced in [false, true] {
            let h: Heap = Heap::after(&d, enhanced, &[]).unwrap();
            assert_eq!(h.spare(&p.map, p.age, p.pos), HEAP_BUDGET - fire.heap(enhanced));
        }
    }

    const LOADS_WITH: [(&str, &str, i32); 5] = [
        ("Enemy_Scrub_Mad", "Enemy_Scrub_Mad_Leaf", 1),
        ("Enemy_DeadHand", "Enemy_DeadHand_Hand", 4),
        ("Enemy_C_DeadHandMob", "Enemy_C_DeadHandMobHand", 4),
        ("Enemy_Dekubaba", "Enemy_Dekubaba_DekuStickDrop", 1),
        ("Enemy_Dekubaba_Withered", "Enemy_Dekubaba_Withered_DekuStickDrop", 1),
    ];

    fn the_sizes_are_those_of_a_build(enhanced: bool) {
        let romfs: PB = ootrr_game::test_romfs::path();
        if !romfs.join("Pack").join("ZsDic.pack.zs").is_file() {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        }
        let d: &Data = ed::data().unwrap();
        let load: PB = std::env::temp_dir().join(format!("ootrr-heap-{enhanced}-{}", std::process::id()));
        let actors: Vec<String> = d.kinds.values().filter(|k| k.source == ed::Source::Custom).map(|k| k.id.clone()).collect();
        let built: BuiltEnemies = build_enemies(&romfs, &load, "heap", &BuildEnemiesOpts { enhanced, actors, ..BuildEnemiesOpts::default() }).unwrap();
        let mut rf: Romfs = Romfs::open(&romfs).unwrap();
        let z: Vec<u8> = std::fs::read(built.root.join("romfs").join(ACTOR_INFO)).unwrap();
        let info: Byml = Byml::parse(&rf.zs.decompress(&z).unwrap()).unwrap();
        std::fs::remove_dir_all(&load).unwrap();
        let mut off: Vec<String> = Vec::new();
        for k in d.kinds.values().filter(|k| k.can_be_hand_placed || k.can_be_randomly_placed) {
            let with: i32 = LOADS_WITH.iter().filter(|x| x.0 == k.id).map(|x| x.2 * rows::own_heap(&info, x.1).unwrap()).sum();
            let got: u32 = u32::try_from(rows::own_heap(&info, &k.id).unwrap() + with).unwrap();
            let said: u32 = k.heap(enhanced);
            if got > said + said / 20 || said > got + got / 4 {
                off.push(format!("{}: the build has {got}, {} says {said}", k.id, ed::KINDS_FILE));
            }
        }
        assert!(off.is_empty(), "enhanced {enhanced}: {off:#?}");
    }

    parts!(
        the_sizes_are_those_of_a_build,
        feat_the_sizes_in_the_data_are_those_of_a_build = false,
        feat_the_enhanced_sizes_in_the_data_are_those_of_an_enhanced_build = true,
    );

    #[test]
    fn feat_every_kind_has_a_size_and_no_enhanced_size_is_below_the_plain_one() {
        let d: &Data = ed::data().unwrap();
        for k in d.kinds.values() {
            assert!(k.heap(false) > 0 && k.heap(true) >= k.heap(false), "{}", k.id);
        }
    }
}
