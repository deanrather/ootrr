use crate::error::{Error as E, Res};
use crate::logic_items::ItemId;
use crate::search::explore;
use crate::settings::seed::{SeedFile, ShopEntry};
use crate::shops::price::need;
use crate::slice::data::Data;
use crate::slice::starts::rebuild;
use crate::spoiler::{playthrough, Spoiler};
use crate::world::{Placement, World};

pub const WALLET: &str = "Progressive Wallet";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Audit {
    pub won: bool,
    pub bought: usize,
    pub top: i64,
    pub bad: Vec<String>,
}

pub fn audit(d: &Data, seed: &SeedFile) -> Res<Audit> {
    let (w, place): (World, Placement) = rebuild(d, seed)?;
    let child: bool = crate::child_wallet::on(&seed.settings()?.settings)?;
    let won: bool = explore(&w, &place, &[]).won();
    let sp: Spoiler = playthrough(&w, &place)?;
    let wallet: ItemId = w.item(WALLET).ok_or(E::Format("the logic has no Progressive Wallet"))?;
    let mut held: u8 = w.start.iter().filter(|(i, _)| *i == wallet).map(|(_, n)| *n as u8).sum();
    let mut out: Audit = Audit { won, ..Audit::default() };
    for sphere in &sp.spheres {
        for (l, _) in sphere {
            let name: &str = &w.locs[*l].name;
            let Some(e) = seed.shops.get(name) else {
                continue;
            };
            let e: &ShopEntry = e;
            out.bought += 1;
            out.top = out.top.max(e.price);
            let want: u8 = need(e.price as i32, child);
            if want > held {
                out.bad.push(format!("{name} sells {} for {} rupees in the playthrough with only {held} wallet upgrades", e.item, e.price));
            }
        }
        held = held.saturating_add(sphere.iter().filter(|(_, i)| *i == wallet).count() as u8);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Settings, Value};
    use crate::slice::generate::{generate_data, GenOpts, Generated};

    fn with(pairs: &[(&str, &str)]) -> Settings {
        let mut s: Settings = Settings::default();
        for (k, v) in pairs {
            s.set(k, Value::s(v)).unwrap();
        }
        s
    }

    #[test]
    fn shop_seeds_generate_on_every_level_win_and_never_ask_more_rupees_than_the_wallets_hold() {
        let d: Data = Data::load().unwrap();
        for lv in ["shuffle", "deals_1", "deals_4", "random"] {
            let mut s: Settings = with(&[("shuffle_shops", lv), ("shuffle_chests", "all")]);
            if lv != "shuffle" {
                s.set("shopsanity_prices", Value::s("giant")).unwrap();
                s.set("shuffle_songs", Value::s("anywhere")).unwrap();
            }
            for n in 0..2 {
                let g: Generated = generate_data(&d, &s, &format!("audit {lv} {n}"), &GenOpts { spoiler: true, ..GenOpts::default() }).unwrap_or_else(|e| panic!("{lv} {n}: {e}"));
                assert_eq!(g.seed_file.shops.len(), 64);
                let back: SeedFile = SeedFile::parse(&g.seed_file.to_text()).unwrap();
                let a: Audit = audit(&d, &back).unwrap();
                assert!(a.won, "{lv} {n}");
                assert!(a.bad.is_empty(), "{lv} {n}: {:?}", a.bad);
                assert!(g.spoiler.unwrap().contains("Shops, "));
                for (loc, e) in &back.shops {
                    if e.deal {
                        assert!(crate::shops::rules::shelf_ok(&d, &e.item), "{loc} {}", e.item);
                        assert_eq!(back.placements.get(loc), Some(&e.item));
                    } else {
                        assert!(!back.placements.contains_key(loc));
                    }
                }
            }
        }
    }

    const BIG: [&str; 3] = ["deals_5", "deals_8", "random"];

    const REFILLS: [&str; 3] = ["Buy Bombchu (5)", "Buy Bombchu (10)", "Buy Bombchu (20)"];

    fn open_refills(sf: &SeedFile) -> Vec<String> {
        sf.shops.iter().filter(|(_, e)| !e.deal && REFILLS.contains(&e.item.as_str())).map(|(loc, _)| loc.clone()).collect()
    }

    fn big_shops(k: usize) {
        let d: Data = Data::load().unwrap();
        let lv: &str = BIG[k / 4];
        let s: Settings = with(&[("shuffle_shops", lv), ("shuffle_chests", "all")]);
        for n in (k % 4) * 5..(k % 4) * 5 + 5 {
            let g: Generated = generate_data(&d, &s, &format!("big {lv} {n}"), &GenOpts::default()).unwrap_or_else(|e| panic!("{lv} {n}: {e}"));
            assert_eq!(g.seed_file.shops.len(), 64, "{lv} {n}");
            let back: SeedFile = SeedFile::parse(&g.seed_file.to_text()).unwrap();
            let a: Audit = audit(&d, &back).unwrap();
            assert!(a.won, "{lv} {n}");
            assert!(a.bad.is_empty(), "{lv} {n}: {:?}", a.bad);
            let deals: usize = back.shops.values().filter(|e| e.deal).count();
            match lv {
                "deals_5" => assert_eq!(deals, 40, "{n}"),
                "deals_8" => assert_eq!(deals, 57, "{n}"),
                _ => assert!(deals >= 1, "{n}"),
            }
            for (loc, e) in back.shops.iter().filter(|(_, e)| e.deal) {
                assert_eq!(back.placements.get(loc), Some(&e.item), "{lv} {n}");
            }
        }
    }

    parts!(
        big_shops,
        deals_5_seeds_0_to_4_generate_win_and_buy_nothing_beyond_the_wallets = 0,
        deals_5_seeds_5_to_9_generate_win_and_buy_nothing_beyond_the_wallets = 1,
        deals_5_seeds_10_to_14_generate_win_and_buy_nothing_beyond_the_wallets = 2,
        deals_5_seeds_15_to_19_generate_win_and_buy_nothing_beyond_the_wallets = 3,
        deals_8_seeds_0_to_4_generate_win_and_buy_nothing_beyond_the_wallets = 4,
        deals_8_seeds_5_to_9_generate_win_and_buy_nothing_beyond_the_wallets = 5,
        deals_8_seeds_10_to_14_generate_win_and_buy_nothing_beyond_the_wallets = 6,
        deals_8_seeds_15_to_19_generate_win_and_buy_nothing_beyond_the_wallets = 7,
        random_seeds_0_to_4_generate_win_and_buy_nothing_beyond_the_wallets = 8,
        random_seeds_5_to_9_generate_win_and_buy_nothing_beyond_the_wallets = 9,
        random_seeds_10_to_14_generate_win_and_buy_nothing_beyond_the_wallets = 10,
        random_seeds_15_to_19_generate_win_and_buy_nothing_beyond_the_wallets = 11,
    );

    #[test]
    fn feat_eight_deals_with_five_trials_make_58_deals_and_a_seed_that_wins() {
        let d: Data = Data::load().unwrap();
        let mut s: Settings = with(&[("shuffle_shops", "deals_8"), ("shuffle_chests", "all")]);
        s.set(crate::ganon_trials::COUNT, Value::Int(5)).unwrap();
        for n in 0..3 {
            let g: Generated = generate_data(&d, &s, &format!("five trials {n}"), &GenOpts::default()).unwrap_or_else(|e| panic!("{n}: {e}"));
            let back: SeedFile = SeedFile::parse(&g.seed_file.to_text()).unwrap();
            assert_eq!(back.shops.values().filter(|e| e.deal).count(), 58, "{n}");
            let a: Audit = audit(&d, &back).unwrap();
            assert!(a.won && a.bad.is_empty(), "{n}: {:?}", a.bad);
        }
    }

    #[test]
    fn an_eight_deal_mod_with_bombchus_in_logic_builds_and_passes_flow_loads() {
        let Some(mut rf) = crate::scrub_prices::tests::game() else { return };
        let r: std::path::PathBuf = ootrr_game::test_romfs::path();
        let d: Data = Data::load().unwrap();
        let mut s: Settings = with(&[("shuffle_shops", "deals_8"), ("shuffle_chests", "all")]);
        s.set(crate::slice::bombchus::SETTING, Value::Bool(true)).unwrap();
        let sf: SeedFile = generate_data(&d, &s, "eight mod", &GenOpts::default()).unwrap().seed_file;
        assert_eq!(sf.shops.values().filter(|e| e.deal).count(), 57);
        assert_eq!(open_refills(&sf).len(), 1, "the eight deal seed keeps no Bombchu refill shelf");
        let load: std::path::PathBuf = std::env::temp_dir().join(format!("s8_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&load);
        let out: std::path::PathBuf = crate::slice::edit::build(&sf, &r, &load, "s8").unwrap().root.join("romfs");
        assert!(crate::flow_extra::analyzed::worked(&mut rf, &out).unwrap().is_none(), "flow-loads failed on the eight deal build");
        let _ = std::fs::remove_dir_all(&load);
    }

    #[test]
    fn upgrade_deals_generate_win_and_stand_with_the_reach_order_tier() {
        use crate::shelf::What;
        let d: Data = Data::load().unwrap();
        let mut s: Settings = with(&[("shuffle_shops", "deals_4"), ("shuffle_chests", "all")]);
        s.set("shopsanity_prices", Value::s("adult")).unwrap();
        let mut seen: usize = 0;
        let mut above: usize = 0;
        for n in 0..6 {
            let g: Generated = generate_data(&d, &s, &format!("upgrades {n}"), &GenOpts::default()).unwrap_or_else(|e| panic!("{n}: {e}"));
            let back: SeedFile = SeedFile::parse(&g.seed_file.to_text()).unwrap();
            let a: Audit = audit(&d, &back).unwrap();
            assert!(a.won && a.bad.is_empty(), "{n}: {:?}", a.bad);
            let l: crate::shops::layout::Layout = crate::shops::seed::layout(&back).unwrap().unwrap();
            let v: crate::slice::tier_order::Verdict = crate::slice::tier_order::fixed_actors(&d, &back).unwrap();
            assert!(v.bad.is_empty(), "{n}: {:?}", v.bad);
            let views: std::collections::BTreeMap<String, String> = crate::slice::tier_order::shelf_views(&d, &back).unwrap();
            for j in crate::shops::jobs::of(&d, &l, &views).unwrap() {
                let Some(f) = back.placements.get(&j.label).and_then(|i| d.family(i)) else {
                    continue;
                };
                let What::Deal { item, .. } = &j.what else {
                    panic!("{} holds a {f} copy but is no deal", j.label);
                };
                assert_eq!(j.tiered, Some(f), "{}", j.label);
                assert_eq!(Some(item), views.get(&j.label), "{n}: {}", j.label);
                assert!(!v.assign.contains_key(&j.label), "{} has a fixed tier", j.label);
                if Some(item.as_str()) != crate::progressive::tiers(f).unwrap().first().copied() {
                    above += 1;
                }
                seen += 1;
            }
        }
        assert!(seen > 0, "no shop deal held an upgrade, the test proves nothing");
        assert!(above > 0, "no shop deal stood above its first tier, the test proves nothing");
    }

    #[test]
    fn the_same_seed_text_gives_the_same_shops_and_the_main_fill_does_not_follow_the_shop_draw() {
        let d: Data = Data::load().unwrap();
        let a: Generated = generate_data(&d, &with(&[("shuffle_shops", "shuffle")]), "same", &GenOpts::default()).unwrap();
        let b: Generated = generate_data(&d, &with(&[("shuffle_shops", "shuffle")]), "same", &GenOpts::default()).unwrap();
        assert_eq!(a.seed_file.to_text(), b.seed_file.to_text());
        let off: Generated = generate_data(&d, &Settings::default(), "same", &GenOpts::default()).unwrap();
        assert!(off.seed_file.shops.is_empty());
        assert!(!off.seed_file.to_text().contains("\"shops\""));
        assert!(!off.report.contains("Shop shelves"));
    }

    #[test]
    fn wallet_priced_deals_generate_and_no_purchase_outruns_the_wallets() {
        let d: Data = Data::load().unwrap();
        let mut s: Settings = with(&[("shuffle_shops", "deals_4"), ("shopsanity_prices", "wallet")]);
        for k in ["shop_wallet_none", "shop_wallet_child", "shop_wallet_adult", "shop_wallet_giant"] {
            s.set(k, Value::Int(25)).unwrap();
        }
        let mut tiers: [usize; 4] = [0; 4];
        for n in 0..20 {
            let g: Generated = generate_data(&d, &s, &format!("wallet shops {n}"), &GenOpts::default()).unwrap_or_else(|e| panic!("{n}: {e}"));
            let back: SeedFile = SeedFile::parse(&g.seed_file.to_text()).unwrap();
            let a: Audit = audit(&d, &back).unwrap();
            assert!(a.bad.is_empty(), "{n}: {:?}", a.bad);
            assert!(a.bought > 0, "{n}");
            for (loc, e) in back.shops.iter().filter(|(_, e)| e.deal) {
                assert!((0..=995).contains(&e.price) && e.price % 5 == 0, "{n} {loc} {}", e.price);
                tiers[need(e.price as i32, false) as usize + usize::from(e.price > 0)] += 1;
            }
        }
        assert!(tiers.iter().all(|c| *c > 0), "{tiers:?}");
    }
}
