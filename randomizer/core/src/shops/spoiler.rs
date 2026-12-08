use std::fmt::Write as W;

use crate::shops::data::{table, Slot, Table};
use crate::shops::layout::Layout;
use crate::shops::price::{need, wallets};

fn wallet_word(price: i32) -> &'static str {
    match wallets(price) {
        0 => "",
        1 => ", needs the Adult's Wallet",
        _ => ", needs the Giant's Wallet",
    }
}

fn child_word(price: i32) -> &'static str {
    match need(price, true) {
        0 => "",
        1 => ", needs the child wallet",
        2 => ", needs the Adult's Wallet",
        _ => ", needs the Giant's Wallet",
    }
}

pub fn text(l: &Layout, child: bool) -> String {
    let mut out: String = String::new();
    let Ok(t) = table() else {
        return out;
    };
    let t: &Table = t;
    let _ = writeln!(out, "Shops, {} special deals", l.deal_count());
    for sh in &t.shops {
        let _ = writeln!(out, "  {}", sh.shop);
        let mut ss: Vec<&Slot> = t.slots.iter().filter(|s| s.shop == sh.shop).collect();
        ss.sort_by_key(|s| s.slot);
        for s in ss {
            let Some(p) = l.get(&s.name) else {
                continue;
            };
            let kind: &str = if p.deal { "special deal, sold once" } else { "shop goods" };
            let _ = writeln!(out, "    shelf {} ({}): {}, {} rupees, {kind}{} (vanilla {})", s.slot, s.name, crate::spoiler::shown(&p.item), p.price, if child { child_word(p.price) } else { wallet_word(p.price) }, crate::spoiler::shown(&s.item));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shops::layout::make;
    use crate::shops::plan::{Level, Opts, Prices};

    #[test]
    fn every_slot_is_listed_with_its_price() {
        let l: Layout = make(&Opts { level: Level::Shuffle, prices: Prices::Weighted, min: 10, max: 200, kinds: crate::shops::plan::Kinds::default() }, "sp", crate::shops::layout::Room::any(64)).unwrap();
        let s: String = text(&l, false);
        assert!(s.starts_with("Shops, 0 special deals"));
        assert_eq!(s.lines().filter(|x| x.contains("rupees")).count(), 64);
        assert!(wallet_word(600).contains("Giant's Wallet"));
    }

    fn priced() -> (Layout, [String; 3]) {
        let mut l: Layout = crate::shops::layout::home().unwrap();
        l.places[0].price = 150;
        l.places[1].price = 300;
        l.places[2].price = 600;
        let n: [String; 3] = [l.places[0].loc.clone(), l.places[1].loc.clone(), l.places[2].loc.clone()];
        (l, n)
    }

    fn line(t: &str, loc: &str) -> String {
        t.lines().find(|x| x.contains(&format!("({loc}):"))).unwrap_or_else(|| panic!("no line for {loc}")).to_string()
    }

    #[test]
    fn with_the_child_wallet_the_spoiler_names_the_wallet_each_price_needs() {
        let (l, n): (Layout, [String; 3]) = priced();
        let t: String = text(&l, true);
        let a: String = line(&t, &n[0]);
        let b: String = line(&t, &n[1]);
        let c: String = line(&t, &n[2]);
        assert!(a.contains("150 rupees") && a.contains(", needs the child wallet (vanilla"), "{a}");
        assert!(b.contains("300 rupees") && b.contains(", needs the Adult's Wallet (vanilla"), "{b}");
        assert!(c.contains("600 rupees") && c.contains(", needs the Giant's Wallet (vanilla"), "{c}");
    }

    #[test]
    fn without_the_child_wallet_the_spoiler_keeps_todays_wallet_words() {
        let (l, n): (Layout, [String; 3]) = priced();
        let t: String = text(&l, false);
        let a: String = line(&t, &n[0]);
        let b: String = line(&t, &n[1]);
        let c: String = line(&t, &n[2]);
        assert!(a.contains("150 rupees") && !a.contains("needs the"), "{a}");
        assert!(b.contains("300 rupees") && b.contains(", needs the Adult's Wallet (vanilla"), "{b}");
        assert!(c.contains("600 rupees") && c.contains(", needs the Giant's Wallet (vanilla"), "{c}");
        assert!(!t.contains("child wallet"), "{t}");
    }
}
