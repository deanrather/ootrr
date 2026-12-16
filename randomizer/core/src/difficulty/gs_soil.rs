use crate::ainb::Ainb;
use crate::custom_enemies::readback as rb;
use crate::difficulty::gs_move::SKULL;
use crate::error::{Error as E, Res};
use crate::qol::{edit_zs, Have};
use crate::romfs::Romfs;
use crate::sarc::{self, Entry};
use crate::staging::Out;

pub const PACKS: [&str; 2] = ["Pack/Actor/Obj_SmallFarm_A_01.pack.zs", "Pack/Actor/Obj_SmallFarm_A_02.pack.zs"];
pub const GRAPH: &str = "AI/SmallFarm.root.ainb";
const FIND: &str = "QueryActorGetReferenceLinkDstActor";
const ACTOR: &str = "ActorName";
const LINK: &str = "LinkName";
const ANY: [(&str, &str); 2] = [(ACTOR, ""), (LINK, "Reference")];
const STR: usize = 3;

fn patch(raw: &[u8]) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let hits: Vec<usize> = a.find_els(FIND).into_iter().filter(|&i| a.in_str(i, ACTOR) == Some(SKULL)).collect();
    let [i] = hits.as_slice() else {
        return Err(E::Msg(format!("gold skulltula positions: the soft soil looks for its Gold Skulltula {} times, not once", hits.len())));
    };
    for (k, v) in ANY {
        let g: usize = a.find_in(*i, STR, k).ok_or(E::Format("gold skulltula positions: the soft soil search has an input missing"))?;
        let o: u32 = a.pool.add(v);
        a.set_in_val(STR, g, &o.to_le_bytes())?;
    }
    rb::sound(&a, format_args!("gold skulltula positions: the soft soil graph failed audit: "), "; ")?;
    rb::graph(&a, rb::Keep::Ins, E::Format("gold skulltula positions: the soft soil graph does not read back"))
}

pub fn stage(rf: &mut Romfs, have: Have) -> Res<Vec<Out>> {
    let mut outs: Vec<Out> = Vec::new();
    for p in PACKS {
        outs.push(edit_zs(rf, have, p, |raw| {
            let mut es: Vec<Entry> = sarc::parse(raw)?;
            let e: &mut Entry = es.iter_mut().find(|e| e.name == GRAPH).ok_or_else(|| E::Msg(format!("gold skulltula positions: {p} has no {GRAPH}")))?;
            e.data = patch(&e.data)?;
            sarc::write(&es)
        })?);
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::byml::{Byml, Node};
    use crate::difficulty::ambush::text;
    use crate::difficulty::gs_move::{self, Plan, Vanilla, DECOY, SOIL};
    use crate::placement::hash_of;
    use std::collections::BTreeSet as BS;

    const ACCEPT: &str = "IsValidUseBeansHoleAttention";
    const RESPAWN: &str = "QueryActorGetIsRespawn";
    const BOOL: usize = 1;
    const PTR: usize = 5;
    const ALL: i32 = 1;

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn file(rf: &mut Romfs, outs: &[Out], p: &str) -> Vec<u8> {
        match outs.iter().find(|o| o.path == p) {
            Some(o) => rf.zs.decompress(&o.z).unwrap(),
            None => rf.read_zs(p).unwrap(),
        }
    }

    fn graph(rf: &mut Romfs, outs: &[Out], p: &str) -> Ainb {
        let es: Vec<Entry> = sarc::parse(&file(rf, outs, p)).unwrap();
        Ainb::parse(&sarc::get(&es, GRAPH).unwrap().data).unwrap()
    }

    fn input(a: &Ainb, i: usize, k: usize, name: &str) -> crate::ainb::Input {
        a.input(k, a.find_in(i, k, name).unwrap()).unwrap()
    }

    fn finds<'a>(a: &Ainb, i: usize, links: &'a [(String, String)]) -> Option<&'a str> {
        let (who, name): (&str, &str) = (a.in_str(i, ACTOR).unwrap(), a.in_str(i, LINK).unwrap());
        links.iter().find(|(n, g)| (n == name && who.is_empty()) || g == who).map(|(_, g)| g.as_str())
    }

    fn takes(a: &Ainb, links: &[(String, String)], dead: bool) -> bool {
        let set: usize = a.find_els("ExecuteBlackboardSetBool").into_iter().find(|&i| a.prop_str(i, "BlackboardKey") == Some(ACCEPT) && input(a, i, BOOL, "Bool").src >= 0).unwrap();
        let all: usize = input(a, set, BOOL, "Bool").src as usize;
        assert_eq!((a.el_name(all), a.prop_s32(all, "Mode")), ("QueryGenericMultiBool", Some(ALL)));
        let m: crate::ainb::Input = input(a, all, BOOL, "MultiBool");
        let from: usize = (-100 - m.src) as usize;
        let mut read: BS<(i16, bool)> = BS::new();
        let mut out: bool = true;
        for e in a.multi.chunks_exact(8).skip(from).take(m.plug as usize) {
            let (i, at): (usize, i16) = (i16::from_le_bytes([e[0], e[1]]) as usize, i16::from_le_bytes([e[2], e[3]]));
            let not: bool = u32::from_le_bytes([e[4], e[5], e[6], e[7]]) != 0;
            if a.el_name(i) != RESPAWN {
                assert_eq!(a.el_name(i), "QueryInvertBool", "true until the soil has taken a bug");
                continue;
            }
            let found: Option<&str> = finds(a, input(a, i, PTR, "ActorLink").src as usize, links);
            let v: bool = if at == 0 { found.is_some() && dead } else { found.is_some() };
            read.insert((at, not));
            out &= v != not;
        }
        assert_eq!(read, BS::from([(0, true), (1, false)]), "an actor that is there and is not dead");
        out
    }

    #[test]
    fn bug_an_emptied_soft_soil_takes_no_bug() {
        let Some(mut rf) = ootrr_game::test_romfs::env_os().and_then(|p| Romfs::open(std::path::Path::new(&p)).ok()) else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let emptied = |p: &Plan| -> usize { p.swaps.iter().filter(|s| s.vanilla.gimmick.as_deref() == Some(SOIL)).count() };
        let pick = |want: bool| -> (String, usize) {
            (0..500).map(|k| format!("soil-{k}")).find_map(|s| gs_move::plan_pool(&s).ok().filter(|p| !p.swaps.is_empty() && (emptied(p) > 0) == want).map(|p| (s, emptied(&p)))).unwrap()
        };
        let (full, _): (String, usize) = pick(false);
        let outs: Vec<Out> = gs_move::stage(&mut rf, &none, &full).unwrap();
        assert!(!outs.is_empty() && outs.iter().all(|o| !PACKS.contains(&o.path.as_str())), "{full}: no soil is emptied, so no soil file is written");

        let (seed, n): (String, usize) = pick(true);
        let outs: Vec<Out> = gs_move::stage(&mut rf, &none, &seed).unwrap();
        let rows: Vec<Vanilla> = gs_move::vanilla().unwrap();
        let soils: Vec<u64> = rows.iter().filter(|r| r.gimmick.as_deref() == Some(SOIL)).map(|r| r.hash).collect();
        let files: BS<String> = gs_move::homes_of(&mut rf, &none, &soils).unwrap().into_values().flatten().collect();
        let (mut gold, mut left, mut bare): (usize, usize, usize) = (0, 0, 0);
        for f in &files {
            let y: Byml = Byml::parse(&file(&mut rf, &outs, f)).unwrap();
            let acts: &[Node] = y.root.get(gs_move::ACTORS).and_then(Node::as_arr).unwrap();
            for soil in acts {
                let p: String = gs_move::pack_of(&text(soil, "Gyaml"));
                if !PACKS.contains(&p.as_str()) {
                    continue;
                }
                let links: Vec<(String, String)> = soil.get("Links").and_then(Node::as_arr).unwrap_or(&[]).iter().map(|l| (text(l, "Name").to_string(), acts.iter().find(|a| hash_of(a).map(Node::U64).as_ref() == l.get("Dst")).map(|a| text(a, "Gyaml").to_string()).unwrap())).collect();
                let a: Ainb = graph(&mut rf, &outs, &p);
                let game: Ainb = graph(&mut rf, &[], &p);
                match links.as_slice() {
                    [] => {
                        bare += 1;
                        assert!(!takes(&game, &links, false) && !takes(&a, &links, false), "{f}: a soil with nothing in it takes no bug");
                    }
                    [(_, g)] => {
                        let is_gold: bool = g == SKULL;
                        assert!(is_gold || g == DECOY, "{f}: {g}");
                        assert_eq!(takes(&game, &links, false), is_gold, "{f}: the game's own graph wants a Gold Skulltula");
                        assert!(takes(&a, &links, false), "{f}: the soil of the {g} takes a bug");
                        assert!(!takes(&a, &links, true), "{f}: the soil of a dead {g} refuses the bug");
                        gold += usize::from(is_gold);
                        left += usize::from(!is_gold);
                    }
                    _ => panic!("{f}: a soil with {} links", links.len()),
                }
            }
        }
        println!("SOFT SOIL {seed}: {gold} with a Gold Skulltula, {left} emptied, {bare} bare");
        assert_eq!((gold + left, left, bare), (soils.len(), n, 1));

        let mut t: crate::rsizetable::Rst = crate::rsizetable::load(&mut rf).unwrap();
        for p in PACKS {
            let o: &Out = outs.iter().find(|o| o.path == p).unwrap();
            let (was, now): (Vec<Entry>, Vec<Entry>) = (sarc::parse(&rf.read_zs(p).unwrap()).unwrap(), sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap());
            let changed: Vec<&str> = now.iter().zip(&was).filter(|(n, w)| n != w).map(|(n, _)| n.name.as_str()).collect();
            assert_eq!((now.len(), changed), (was.len(), vec![GRAPH]), "{p}");
            let size = |es: &[Entry]| -> usize { sarc::get(es, GRAPH).unwrap().data.len() };
            let before: (u32, u32) = (t.get(p).unwrap(), t.get(GRAPH).unwrap());
            crate::staging::grow_out(&mut rf, &mut t, o).unwrap();
            let after: (u32, u32) = (t.get(p).unwrap(), t.get(GRAPH).unwrap());
            println!("SOFT SOIL {p}: pack {} -> {}, graph {} -> {}, size table {before:?} -> {after:?}", o.old, o.new, size(&was), size(&now));
            assert!(o.new <= o.old || after.0 > before.0, "{p}: the pack grew and its size table entry did not");
        }
        let staged = |p: &str| -> Option<Vec<u8>> { outs.iter().find(|o| o.path == p).map(|o| o.z.clone()) };
        assert!(stage(&mut rf, &staged).is_err(), "a second patch is refused");
    }
}
