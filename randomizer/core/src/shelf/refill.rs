use std::collections::BTreeSet as BS;

use crate::bfevfl::{Bf, Cont, Flow, Kind, Val};
use crate::error::{Error as E, Res};
use crate::item_pool::cures::{self, Cure, Gives, ENTRY_SHOP, FLOW as GET, PREFIX};
use crate::shelf::hook::{case_of, front, grant_ok, is_name, reach, sort_switch_kind, AVAILABLE, GRANTS, NAME, REFUSED};
use crate::shelf::{Job, What};

const BOTTLES: u32 = 5;
const HEART: (usize, &str) = (462, "Event512");

fn bad(m: String) -> E {
    E::Msg(format!("cure and refill sales: {m}, the game files differ"))
}

fn id(i: usize) -> Res<u16> {
    u16::try_from(i).map_err(|_| bad(format!("event {i} is out of range")))
}

pub fn sold(jobs: &[Job]) -> Vec<&'static Cure> {
    let names: BS<&str> = jobs
        .iter()
        .filter_map(|j| match &j.what {
            What::Deal { item, .. } => Some(item.as_str()),
            _ => None,
        })
        .collect();
    cures::CURES.iter().filter(|c| names.contains(c.actor)).collect()
}

fn after_heart(f: &Flow) -> Res<u16> {
    match f.events.get(HEART.0) {
        Some(e) if e.name == HEART.1 => match &e.kind {
            Kind::Sub { next, flow, entry, .. } if flow == GET && entry == ENTRY_SHOP => Ok(*next),
            _ => Err(bad(format!("{} does not call {ENTRY_SHOP}", HEART.1))),
        },
        _ => Err(bad(format!("event {} is not {}", HEART.0, HEART.1))),
    }
}

fn heal(f: &mut Flow, next: u16) -> Res<u16> {
    let c: Cont = Cont { items: vec![("GameDataName".to_string(), Val::Str(NAME.to_string()))] };
    f.push_as(PREFIX, Kind::Sub { next, params: Some(c), flow: GET.to_string(), entry: ENTRY_SHOP.to_string() })
}

fn bottled(f: &mut Flow, refills: &[&'static Cure]) -> Res<()> {
    if refills.is_empty() {
        return Ok(());
    }
    for (i, name) in [AVAILABLE, REFUSED] {
        let to: u16 = sort_switch_kind(f, i, name).and_then(|k| case_of(k, BOTTLES)).ok_or_else(|| bad(format!("event {i} is not the item category question {name}")))?;
        let n: usize = f.events.len();
        let at: u16 = id(i)?;
        let mut head: u16 = at;
        for c in refills.iter().rev() {
            head = is_name(f, c.actor, to, head)?;
        }
        front(f, n, at, head)?;
    }
    Ok(())
}

pub fn patch(f: &mut Flow, cs: &[&'static Cure]) -> Res<bool> {
    if cs.is_empty() || f.events.iter().any(|e| e.name.starts_with(PREFIX)) {
        return Ok(false);
    }
    let refills: Vec<&'static Cure> = cs.iter().copied().filter(|c| matches!(c.gives, Gives::Pour(_))).collect();
    bottled(f, &refills)?;
    let past: u16 = after_heart(f)?;
    let heart: u16 = id(HEART.0)?;
    let mut calls: Vec<u16> = Vec::new();
    for (g, name, own) in GRANTS {
        let then: u16 = grant_ok(f, g, name)?;
        let mut at: u16 = then;
        for c in cs.iter().rev() {
            let hit: u16 = match c.gives {
                Gives::Pour(content) => cures::pour(f, content, if then == heart { past } else { then })?,
                Gives::Recover { .. } if own == heart => continue,
                Gives::Recover { .. } => {
                    let call: u16 = heal(f, then)?;
                    calls.push(call);
                    call
                }
            };
            at = is_name(f, c.actor, hit, at)?;
        }
        if let Kind::Action { next, .. } = &mut f.events[g].kind {
            *next = at;
        }
    }
    for k in 0..f.entries.len() {
        let r: BS<u16> = reach(f, f.entries[k].main);
        for c in &calls {
            if r.contains(c) && !f.entries[k].subs.contains(c) {
                f.entries[k].subs.push(*c);
            }
        }
    }
    Ok(true)
}

pub fn shop_file(raw: Vec<u8>, cs: &[&'static Cure]) -> Res<Vec<u8>> {
    if cs.is_empty() {
        return Ok(raw);
    }
    let mut b: Bf = Bf::parse(&raw)?;
    patch(b.flows.first_mut().ok_or(E::Format("cure and refill sales: the shop flow file holds no flow"))?, cs)?;
    b.write_checked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow_extra::sim::{granted, run_args, sim, Scene};
    use crate::flow_sim::run::{lines, Fin, Sim};
    use crate::romfs::Romfs;
    use std::collections::HashMap as HM;
    use std::path::PathBuf as PB;

    const SHOP: &str = "DisplayShop";
    const EMPTY: &str = "EventQueryIsAnyBottleEmpty";
    const HEALED: &str = "EventTriggerRecoverByCureItemForShop";
    const POURED: [(&str, &str); 5] = [
        ("Red Potion Refill", "push Item_Bottle_RedPotion"),
        ("Green Potion Refill", "push Item_Bottle_GreenPotion"),
        ("Blue Potion Refill", "push Item_Bottle_BluePotion"),
        ("Milk Refill", "push Item_Bottle_Milk"),
        ("Fairy Refill", "push Item_Bottle_Fairy"),
    ];

    fn root() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            return Some(p);
        }
        eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
        None
    }

    fn all() -> Vec<&'static Cure> {
        cures::CURES.iter().collect()
    }

    fn shop(r: &PB) -> Flow {
        let raw: Vec<u8> = Romfs::open(r).unwrap().read_zs(crate::shelf::hook::FLOW).unwrap();
        Bf::parse(&raw).unwrap().flows.remove(0)
    }

    fn from(r: &PB, base: &Flow, at: u16, item: &str, empty: bool) -> Vec<Fin> {
        let mut f: Flow = base.clone();
        let k: usize = f.entries.iter().position(|e| e.name == "Buy_End").unwrap();
        f.entries[k].main = at;
        let mut s: Sim = sim(r, HM::from([(SHOP.to_string(), f)])).unwrap();
        s.opts.bottles = true;
        s.opts.verbose = true;
        s.opts.answers.insert(EMPTY.to_string(), u32::from(!empty));
        let sc: Scene = Scene { flow: SHOP.to_string(), entry: "Buy_End".to_string(), set: vec![(NAME.to_string(), item.to_string())], own: Vec::new() };
        run_args(&mut s, &sc, &[]).unwrap()
    }

    fn heals(f: &Fin) -> usize {
        lines(&f.m.log).iter().filter(|(_, t)| t.contains(HEALED)).count()
    }

    fn poured(f: &Fin) -> i64 {
        POURED.iter().map(|p| granted(f, p.1)).sum()
    }

    fn walk(f: &Flow, from: u16, item: &str) -> u16 {
        let mut at: u16 = from;
        while let Some(Kind::Switch { cases, params: Some(c), .. }) = f.events.get(usize::from(at)).map(|e| &e.kind) {
            if c.get("GameDataName") != Some(&Val::Str(NAME.to_string())) {
                break;
            }
            let hit: bool = c.get("Value") == Some(&Val::Str(item.to_string()));
            at = cases.iter().find(|x| x.val == u32::from(!hit)).unwrap().ev;
        }
        at
    }

    #[test]
    fn feat_a_bought_refill_pours_once_and_a_bought_cure_heals_once_after_every_grant() {
        let Some(r) = root() else { return };
        let mut f: Flow = shop(&r);
        assert!(patch(&mut f, &all()).unwrap());
        assert!(!patch(&mut f, &all()).unwrap());
        for (g, name, _) in GRANTS {
            for c in all() {
                let fins: Vec<Fin> = from(&r, &f, u16::try_from(g).unwrap(), c.actor, true);
                assert!(!fins.is_empty(), "{name} {}", c.item);
                for x in &fins {
                    match POURED.iter().find(|p| p.0 == c.item) {
                        Some(p) => assert_eq!((granted(x, p.1), poured(x), heals(x)), (1, 1, 0), "{name} {}", c.item),
                        None => assert_eq!((poured(x), heals(x)), (0, 1), "{name} {}", c.item),
                    }
                }
            }
        }
    }

    #[test]
    fn feat_a_refill_is_refused_without_an_empty_bottle_by_the_shops_own_bottle_question() {
        let Some(r) = root() else { return };
        let mut f: Flow = shop(&r);
        let old: Flow = f.clone();
        patch(&mut f, &all()).unwrap();
        let k: usize = f.entries.iter().position(|e| e.name == crate::shelf::hook::AVAILABLE_ENTRY).unwrap();
        let ask: u16 = case_of(&old.events[AVAILABLE.0].kind, BOTTLES).unwrap();
        let say: u16 = case_of(&old.events[REFUSED.0].kind, BOTTLES).unwrap();
        let refused: u16 = f.events[..old.events.len()]
            .iter()
            .zip(&old.events)
            .find_map(|(a, b)| match (&a.kind, &b.kind) {
                (Kind::SubSwitch { cases, .. }, Kind::SubSwitch { cases: was, .. }) => cases.iter().zip(was).find(|(_, w)| usize::from(w.ev) == REFUSED.0).map(|(c, _)| c.ev),
                _ => None,
            })
            .unwrap();
        for c in all() {
            let pours: bool = matches!(c.gives, Gives::Pour(_));
            let want: (u16, u16) = if pours { (ask, say) } else { (id(AVAILABLE.0).unwrap(), id(REFUSED.0).unwrap()) };
            assert_eq!((walk(&f, f.entries[k].main, c.actor), walk(&f, refused, c.actor)), want, "{}", c.item);
            if pours {
                for (g, name, _) in GRANTS {
                    let fins: Vec<Fin> = from(&r, &f, u16::try_from(g).unwrap(), c.actor, false);
                    assert!(!fins.is_empty() && fins.iter().all(|x| poured(x) == 0), "{name} {}", c.item);
                }
            }
        }
    }

    #[test]
    fn feat_an_ordinary_sale_pours_and_heals_as_before() {
        let Some(r) = root() else { return };
        let old: Flow = shop(&r);
        let mut new: Flow = old.clone();
        patch(&mut new, &all()).unwrap();
        for (g, name, _) in GRANTS {
            for item in ["Obj_Heart", "Item_DekuStick"] {
                let at: u16 = u16::try_from(g).unwrap();
                let count = |v: Vec<Fin>| -> Vec<(i64, usize)> { v.iter().map(|x| (poured(x), heals(x))).collect() };
                assert_eq!(count(from(&r, &new, at, item, true)), count(from(&r, &old, at, item, true)), "{name} {item}");
            }
        }
    }

    #[test]
    fn feat_a_shop_without_these_items_keeps_its_flow() {
        let Some(r) = root() else { return };
        let raw: Vec<u8> = Romfs::open(&r).unwrap().read_zs(crate::shelf::hook::FLOW).unwrap();
        assert_eq!(shop_file(raw.clone(), &[]).unwrap(), raw);
        assert_ne!(shop_file(raw.clone(), &all()).unwrap(), raw);
    }
}
