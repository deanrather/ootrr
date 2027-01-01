use crate::enemy_rando::budgets::Circles;
use crate::enemy_rando::data::Data;
use crate::enemy_rando::plan::Pick;
use crate::error::Res;

pub const JOINT_BUDGET: u32 = 2_500;

pub type Joints<'a> = Circles<'a, JOINT_BUDGET>;

impl<'a> Joints<'a> {
    pub fn of(d: &'a Data) -> Res<Joints<'a>> {
        Joints::after(d, &[])
    }

    pub(crate) fn after(d: &'a Data, picks: &[Pick]) -> Res<Joints<'a>> {
        Circles::filled(d, picks, |k| k.joint_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemy_rando::data::{self as ed, Age, Placement};

    const M: &str = "M";
    const O: [f64; 3] = [0.0, 0.0, 0.0];

    fn dead_hand() -> u32 {
        ed::data().unwrap().kind("Enemy_DeadHand").unwrap().joint_count
    }

    fn empty() -> Joints<'static> {
        Joints::default()
    }

    fn at(x: f64) -> [f64; 3] {
        [x, 0.0, 0.0]
    }

    #[test]
    fn feat_two_dead_hands_ten_metres_apart_fit() {
        let mut j: Joints = empty();
        let c: u32 = dead_hand();
        assert_eq!(c, 117);
        assert!(j.fits(M, Age::Adult, O, c));
        j.put(M, Age::Adult, O, c);
        assert!(j.fits(M, Age::Adult, at(10.0), c));
        j.put(M, Age::Adult, at(10.0), c);
        assert!(j.over().is_empty());
    }

    #[test]
    fn feat_twenty_two_dead_hands_at_one_point_do_not_fit() {
        let mut j: Joints = empty();
        let c: u32 = dead_hand();
        for n in 0..21 {
            assert!(j.fits(M, Age::Adult, O, c), "{n}");
            j.put(M, Age::Adult, O, c);
        }
        assert!(!j.fits(M, Age::Adult, O, c));
        assert!(!j.fits(M, Age::Adult, at(129.9), c));
        j.put(M, Age::Adult, O, c);
        let o: Vec<(&str, u8, [f64; 3], u32)> = j.over();
        assert_eq!(o.len(), 22);
        assert!(o.iter().all(|&(m, g, q, t)| m == M && g == 1 && q == O && t == 22 * c));
    }

    #[test]
    fn feat_a_spot_131_metres_away_is_unaffected() {
        let mut j: Joints = empty();
        j.put(M, Age::Adult, O, JOINT_BUDGET);
        assert!(!j.fits(M, Age::Adult, at(130.0), 1));
        assert!(j.fits(M, Age::Adult, at(131.0), JOINT_BUDGET));
        assert!(j.fits("N", Age::Adult, O, JOINT_BUDGET));
    }

    #[test]
    fn feat_a_spot_in_a_full_neighbours_circle_is_refused() {
        let mut j: Joints = empty();
        let c: u32 = dead_hand();
        j.put(M, Age::Adult, O, c);
        j.put(M, Age::Adult, at(-100.0), JOINT_BUDGET - c - 50);
        assert!(j.fits(M, Age::Adult, at(120.0), 50));
        assert!(!j.fits(M, Age::Adult, at(120.0), c));
        assert!(j.fits(M, Age::Adult, at(131.0), c));
    }

    #[test]
    fn feat_a_spot_between_two_neighbours_counts_both() {
        let mut j: Joints = empty();
        j.put(M, Age::Adult, at(-100.0), 1_300);
        j.put(M, Age::Adult, at(100.0), 1_200);
        assert!(j.fits(M, Age::Adult, O, 0));
        assert!(!j.fits(M, Age::Adult, O, 1));
        assert!(j.fits(M, Age::Adult, at(-100.0), 1_200));
    }

    #[test]
    fn feat_a_swap_gives_back_the_old_cost() {
        let mut j: Joints = empty();
        let c: u32 = dead_hand();
        j.put(M, Age::Adult, O, JOINT_BUDGET - 10);
        j.put(M, Age::Adult, at(50.0), 5);
        assert!(!j.fits(M, Age::Adult, at(100.0), c));
        j.swap(M, Age::Adult, O, JOINT_BUDGET - 10, 5).unwrap();
        assert!(j.fits(M, Age::Adult, at(100.0), c));
        j.swap(M, Age::Adult, at(50.0), 5, JOINT_BUDGET + 1).unwrap();
        let o: Vec<(&str, u8, [f64; 3], u32)> = j.over();
        assert_eq!(o, vec![(M, 1, O, JOINT_BUDGET + 6), (M, 1, at(50.0), JOINT_BUDGET + 6)]);
        assert!(j.swap(M, Age::Adult, at(1.0), 5, 0).is_err());
        assert!(j.swap(M, Age::Child, O, 5, 0).is_err());
    }

    #[test]
    fn feat_a_kind_with_no_joints_always_fits() {
        let mut j: Joints = empty();
        j.put(M, Age::Both, O, JOINT_BUDGET + 500);
        assert!(j.fits(M, Age::Both, O, 0));
        assert!(!j.fits(M, Age::Both, O, 1));
    }

    #[test]
    fn feat_an_enemy_of_both_ages_counts_in_both() {
        let mut j: Joints = empty();
        let c: u32 = dead_hand();
        j.put(M, Age::Both, O, JOINT_BUDGET - 100);
        assert!(!j.fits(M, Age::Child, O, c));
        assert!(!j.fits(M, Age::Adult, O, c));
        j.put(M, Age::Child, at(200.0), JOINT_BUDGET);
        assert!(j.fits(M, Age::Adult, at(200.0), c));
        assert!(!j.fits(M, Age::Both, at(200.0), c));
    }

    #[test]
    fn feat_every_vanilla_enemy_is_reserved_at_its_kind_cost() {
        let real: &Data = ed::data().unwrap();
        let p: &Placement = real.placements.iter().find(|p| p.kind == "Enemy_DeadHand" && p.age == Age::Both).unwrap();
        let c: u32 = dead_hand();
        let mut d: Data = Data::default();
        d.kinds = real.kinds.clone();
        d.placements.push(p.clone());
        let mut q: Placement = p.clone();
        q.pos[0] += 10.0;
        d.placements.push(q);
        let j: Joints = Joints::of(&d).unwrap();
        for a in [Age::Child, Age::Adult] {
            assert!(j.fits(&p.map, a, p.pos, JOINT_BUDGET - 2 * c));
            assert!(!j.fits(&p.map, a, p.pos, JOINT_BUDGET - 2 * c + 1));
        }
        d.placements[1].kind = "Enemy_NotAKind".to_string();
        let e: String = Joints::of(&d).err().unwrap().to_string();
        assert!(e.contains("Enemy_NotAKind"), "{e}");
    }
}
