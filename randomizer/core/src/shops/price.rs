use crate::rng::Rng;
use crate::shops::plan::{Opts, Prices, HIGH, LOW};

pub const STEP: i32 = 5;
pub const CHILD: i32 = 200;
pub const ADULT: i32 = 500;
pub const GIANT: i32 = 1000;
pub const AFFORDABLE: i32 = 10;
/// The top of the Cheap price range, as in the N64 randomizers' cheap shop prices.
pub const CHEAP: i32 = 95;

pub fn need(price: i32, child: bool) -> u8 {
    let n: u8 = if price > ADULT {
        2
    } else if price > CHILD {
        1
    } else {
        0
    };
    n + u8::from(child && price > 0)
}

pub fn wallets(price: i32) -> u8 {
    need(price, false)
}

pub fn rule_for(price: i32, child: bool) -> Option<&'static str> {
    match need(price, child) {
        0 => None,
        1 => Some("Progressive_Wallet"),
        2 => Some("(Progressive_Wallet, 2)"),
        _ => Some("(Progressive_Wallet, 3)"),
    }
}

pub fn rule(price: i32) -> Option<&'static str> {
    rule_for(price, false)
}

fn bounds(o: &Opts) -> (i32, i32) {
    let lo: i32 = ((o.min.clamp(LOW, HIGH) + STEP - 1) / STEP) * STEP;
    let hi: i32 = (o.max.clamp(LOW, HIGH) / STEP) * STEP;
    (lo, hi.max(lo))
}

fn uniform(rng: &mut Rng, lo: i32, hi: i32) -> i32 {
    let n: u64 = ((hi - lo) / STEP + 1) as u64;
    lo + STEP * rng.below(n) as i32
}

pub fn draw(o: &Opts, rng: &mut Rng, cap: Option<i32>) -> i32 {
    let (lo, hi): (i32, i32) = bounds(o);
    let p: i32 = match o.prices {
        Prices::Affordable => AFFORDABLE,
        Prices::Weighted => {
            let a: i32 = uniform(rng, lo, hi);
            let b: i32 = uniform(rng, lo, hi);
            ((a + b) / 2 / STEP) * STEP
        }
        Prices::Wallet(w) => {
            let t: u64 = rng.next_u64();
            let v: u64 = rng.next_u64();
            return crate::wallet_prices::price(&w, cap, t, v);
        }
    };
    p.min(cap.unwrap_or(i32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shops::plan::Level;

    fn o(p: Prices, min: i32, max: i32) -> Opts {
        Opts { level: Level::Deals(1), prices: p, min, max, kinds: crate::shops::plan::Kinds::default() }
    }

    #[test]
    fn the_remake_wallets_set_the_rule() {
        assert_eq!(rule(5), None);
        assert_eq!(rule(200), None);
        assert_eq!(rule(205), Some("Progressive_Wallet"));
        assert_eq!(rule(500), Some("Progressive_Wallet"));
        assert_eq!(rule(600), Some("(Progressive_Wallet, 2)"));
        assert_eq!(rule(995), Some("(Progressive_Wallet, 2)"));
        assert!(995 < GIANT);
    }

    #[test]
    fn need_without_the_child_wallet_counts_upgrades_and_with_it_counts_the_child_wallet_too() {
        let ps: [i32; 6] = [0, 200, 205, 500, 505, 995];
        let off: Vec<u8> = ps.iter().map(|p| need(*p, false)).collect();
        let on: Vec<u8> = ps.iter().map(|p| need(*p, true)).collect();
        assert_eq!(off, vec![0, 0, 1, 1, 2, 2]);
        assert_eq!(on, vec![0, 1, 2, 2, 3, 3]);
        for p in (0..=995).step_by(5) {
            assert_eq!(need(p, false), wallets(p), "{p}");
            assert_eq!(rule_for(p, false), rule(p), "{p}");
        }
    }

    #[test]
    fn rule_for_with_the_child_wallet_asks_one_wallet_per_step() {
        assert_eq!(rule_for(0, true), None);
        assert_eq!(rule_for(5, true), Some("Progressive_Wallet"));
        assert_eq!(rule_for(150, true), Some("Progressive_Wallet"));
        assert_eq!(rule_for(200, true), Some("Progressive_Wallet"));
        assert_eq!(rule_for(300, true), Some("(Progressive_Wallet, 2)"));
        assert_eq!(rule_for(500, true), Some("(Progressive_Wallet, 2)"));
        assert_eq!(rule_for(600, true), Some("(Progressive_Wallet, 3)"));
        assert_eq!(rule_for(995, true), Some("(Progressive_Wallet, 3)"));
    }

    #[test]
    fn draws_stay_in_range_in_steps_of_five_and_repeat_for_a_seed() {
        for p in [Prices::Weighted] {
            let mut a: Rng = Rng::from_text("x/shops");
            let mut b: Rng = Rng::from_text("x/shops");
            let mut seen: Vec<i32> = Vec::new();
            for _ in 0..400 {
                let v: i32 = draw(&o(p, 12, 203), &mut a, None);
                assert_eq!(v, draw(&o(p, 12, 203), &mut b, None));
                assert!((15..=200).contains(&v) && v % 5 == 0, "{v}");
                seen.push(v);
            }
            seen.sort_unstable();
            seen.dedup();
            assert!(seen.len() > 10);
        }
        let mut r: Rng = Rng::from_text("y");
        assert_eq!(draw(&o(Prices::Affordable, 50, 90), &mut r, None), 10);
        assert_eq!(draw(&o(Prices::Weighted, 50, 50), &mut r, None), 50);
    }

    #[test]
    fn weighted_leans_to_the_middle() {
        let mut r: Rng = Rng::from_text("lean");
        let mut mid: usize = 0;
        for _ in 0..1000 {
            let v: i32 = draw(&o(Prices::Weighted, 10, 400), &mut r, None);
            if (110..=300).contains(&v) {
                mid += 1;
            }
        }
        assert!(mid > 600, "{mid}");
    }
}
