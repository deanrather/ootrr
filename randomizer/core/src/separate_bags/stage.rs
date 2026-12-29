use std::path::Path as P;

use crate::ainb::{Ainb, Param, Plug};
use crate::byml::{Byml, Node};
use crate::error::{Error as E, Res};
use crate::msbt::{self, Msbt};
use crate::pickup_pack::pack_of;
use crate::pickup_pack::rows::{self, POUCH_INFO};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const GLOBAL: &str = "Pack/AI.Global.Product.111.pack.zs";
pub const FULL: &str = "IsItemStockMaxIfGet";
pub const FILL: &str = "IsItemStockMax";
pub const OWNERS: [&str; 2] = ["Item", "Pouch"];
const MESSAGES: &str = "ActorMsg/PouchContent.msbt";
const PUT: &str = "OneShotAddOrRemovePouchContent";
const LINKS: usize = 2;
const TIERS: [&str; 3] = ["Small", "Medium", "Large"];
const BAGS: [&str; 2] = ["Quiver", "BulletBag"];
const SMALL: [&str; 2] = ["Item_Quiver_Small", "Item_BulletBag_Small"];
pub const TEXTS: [(&str, &str); 4] = [
    ("Item_Quiver_Small_GetMessage", "You found a quiver!"),
    ("Item_Quiver_Small_GetCaption", "You can now carry up to 30 arrows!"),
    ("Item_BulletBag_Small_GetMessage", "You found a {201.13}Deku-seed bag!"),
    ("Item_BulletBag_Small_GetCaption", "You can now carry up to 30 {201.15}{201.13}Deku seeds!"),
];

fn bad(m: String) -> E {
    E::Msg(format!("separate bags: {m}"))
}

pub fn bags() -> Vec<String> {
    BAGS.iter().flat_map(|b| TIERS.iter().map(move |t| format!("{b}_{t}"))).collect()
}

fn param(bag: &str) -> String {
    format!("GameParameter/ExpansionMaxNumActor/Item_{bag}.game__actor__ExpansionMaxNumActor.bgyml")
}

pub fn empty_rows(raw: &[u8]) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let list: &mut Vec<Node> = y.root.as_arr_mut().ok_or(E::Format("separate bags: the pouch table is not a row list"))?;
    for bag in bags() {
        for owner in OWNERS {
            let name: String = format!("{owner}_{bag}");
            let r: &mut Node = list.iter_mut().find(|r| rows::id(r) == Some(name.as_str())).ok_or_else(|| bad(format!("{name} has no row in {POUCH_INFO}")))?;
            if !r.remove(FULL) {
                return Err(bad(format!("{name} does not fill its ammo, the game files differ")));
            }
        }
        let ground: String = format!("Obj_{bag}");
        for r in list.iter_mut().filter(|r| rows::id(r).is_some_and(|i| i.starts_with(&ground))) {
            r.remove(FULL);
        }
    }
    y.write()
}

pub fn empty_pack(raw: &[u8], bag: &str) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let file: String = param(bag);
    let e: &Entry = sarc::get(&es, &file).ok_or_else(|| bad(format!("{bag} has no {file}")))?;
    let mut y: Byml = Byml::parse(&e.data)?;
    y.root.set(FILL, Node::Bool(false));
    let b: Vec<u8> = y.write()?;
    sarc::set(&mut es, &file, b);
    sarc::write(&es)
}

pub fn unlink(a: &mut Ainb) -> Res<()> {
    for bag in SMALL {
        let path: String = crate::bombchu_bag::actor_path(bag);
        let puts: Vec<usize> = a.find_els(PUT).into_iter().filter(|i| a.in_str(*i, "Actor") == Some(path.as_str())).collect();
        let [put] = puts[..] else {
            return Err(bad(format!("the chest graph adds {bag} {} times, not once", puts.len())));
        };
        let both: usize = parent(a, put)?;
        let ask: usize = parent(a, both)?;
        let links: &[Plug] = a.params[ask].group(LINKS);
        let [yes, no] = links else {
            return Err(bad(format!("the chest question for {bag} has {} answers, not 2", links.len())));
        };
        if no.a as usize != both {
            return Err(bad(format!("the chest graph adds {bag} to a player who owns the weapon")));
        }
        let to: u32 = yes.a;
        let p: &mut Param = &mut a.params[ask];
        let at: usize = p.pl[LINKS][1] as usize + 1;
        p.plugs[at].a = to;
    }
    Ok(())
}

fn parent(a: &Ainb, el: usize) -> Res<usize> {
    let up: Vec<usize> = (0..a.els.len()).filter(|i| a.params[*i].group(LINKS).iter().any(|g| g.a as usize == el)).collect();
    match up[..] {
        [i] => Ok(i),
        _ => Err(bad(format!("element {el} of the chest graph has {} parents, not one", up.len()))),
    }
}

pub fn no_pregrant(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let e: &Entry = sarc::get(&es, crate::pregrant::MODULE).ok_or_else(|| bad(format!("{GLOBAL} has no {}", crate::pregrant::MODULE)))?;
    let mut a: Ainb = Ainb::parse(&e.data)?;
    unlink(&mut a)?;
    let b: Vec<u8> = a.write()?;
    sarc::set(&mut es, crate::pregrant::MODULE, b);
    sarc::write(&es)
}

pub fn texts(raw: &[u8], english: bool) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let e: &Entry = sarc::get(&es, MESSAGES).ok_or_else(|| bad(format!("a message archive has no {MESSAGES}")))?;
    let mut m: Msbt = msbt::parse(&e.data)?;
    if english {
        for (k, t) in TEXTS {
            m.put_markup(k, t)?;
        }
    } else {
        for bag in SMALL {
            for (to, from) in crate::child_wallet::look::TEXTS {
                let v: Vec<u8> = m.raw(&format!("{bag}_{from}")).map(|b| b.to_vec()).ok_or_else(|| bad(format!("the text has no {bag}_{from}")))?;
                m.add_raw(&format!("{bag}_{to}"), v)?;
            }
        }
    }
    sarc::set(&mut es, MESSAGES, m.write()?);
    sarc::write(&es)
}

fn packs() -> Vec<(String, String)> {
    bags().into_iter().flat_map(|b| OWNERS.map(|o| (pack_of(&format!("{o}_{b}")), b.clone()))).collect()
}

pub fn files() -> Vec<String> {
    let mut out: Vec<String> = packs().into_iter().map(|(p, _)| p).collect();
    out.push(GLOBAL.to_string());
    out.push(POUCH_INFO.to_string());
    out
}

pub fn stage(rf: &mut Romfs, late: &mut Vec<Out>, work: &P) -> Res<()> {
    crate::story_skip::stage_late_file(rf, late, work, GLOBAL, no_pregrant)?;
    for (path, bag) in packs() {
        crate::story_skip::stage_late_file(rf, late, work, &path, |raw| empty_pack(raw, &bag))?;
    }
    crate::story_skip::stage_late_file(rf, late, work, POUCH_INFO, empty_rows)?;
    for l in crate::hints::languages(rf)? {
        let english: bool = l.contains("USen") || l.contains("EUen");
        crate::story_skip::stage_late_file(rf, late, work, &l, |raw| texts(raw, english))?;
    }
    Ok(())
}
