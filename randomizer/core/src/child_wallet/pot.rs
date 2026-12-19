use crate::ainb::start::actor_path;
use crate::byml::{Byml, Node};
use crate::difficulty::drops::HEART_ACTOR;
use crate::error::{Error as E, Res};
use crate::sarc::{self, Entry};

pub(crate) const PACK: &str = "Pack/Actor/Obj_GoronCity_LargePot_A_01.pack.zs";
pub(crate) const PARAM: &str = "GameParameter/GoronLargePotParameter/Obj_GoronCity_LargePot_A_01.game__object__GoronLargePotParameter.bgyml";
pub(crate) const LISTS: [&str; 4] = ["FirstJoyFacePrizeData", "JoyFacePrizeData", "AngryFacePrizeData", "NormalFacePrizeData"];
const PRIZE: &str = "PrizeActor";
const SUB: &str = "SubstitutePrizeActor";

fn prizes(y: &mut Byml) -> Res<()> {
    let heart: String = actor_path(HEART_ACTOR);
    for l in LISTS {
        let es: &mut Vec<Node> = y.root.get_mut(l).and_then(Node::as_arr_mut).ok_or_else(|| E::Msg(format!("goron pot: {PARAM} has no {l} list")))?;
        for e in es.iter_mut().filter(|e| e.get(PRIZE).is_some()) {
            e.set(SUB, Node::Str(heart.clone()));
        }
    }
    Ok(())
}

pub(crate) fn patch(raw: &[u8]) -> Res<Vec<u8>> {
    let mut es: Vec<Entry> = sarc::parse(raw)?;
    let g: &Entry = sarc::get(&es, PARAM).ok_or_else(|| E::Msg(format!("goron pot: the pot pack has no {PARAM}")))?;
    let mut y: Byml = Byml::parse(&g.data)?;
    prizes(&mut y)?;
    sarc::set(&mut es, PARAM, y.write()?);
    sarc::write(&es)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::child_wallet::kit::{heavy, root, scratch};
    use crate::child_wallet::SETTING;
    use crate::flow_extra::goron_pot::LOC;
    use crate::modpack::Host;
    use crate::pickup_pack::pack_of;
    use crate::romfs::Romfs;
    use crate::rsizetable::{self, Rst};
    use crate::settings::{Settings, Value};
    use crate::slice::data::Data;
    use crate::slice::edit::{build_for, Built};
    use crate::slice::generate::{generate_data, GenOpts, Generated};
    use crate::staging::{grow_out, Out};
    use std::path::PathBuf as PB;

    const REFUSED: [&str; 2] = ["Obj_Rupee", "Obj_Bomb"];

    fn param(raw: &[u8]) -> Byml {
        let es: Vec<Entry> = sarc::parse(raw).unwrap();
        Byml::parse(&sarc::get(&es, PARAM).unwrap().data).unwrap()
    }

    fn actor(path: &str) -> &str {
        path.rsplit('/').next().unwrap().split('.').next().unwrap()
    }

    fn slots(y: &Byml) -> Vec<(String, Node)> {
        LISTS.iter().flat_map(|l| y.root.get(l).and_then(Node::as_arr).unwrap().iter().map(move |e| (l.to_string(), e.clone()))).collect()
    }

    #[test]
    fn bug_a_link_without_a_wallet_or_bomb_bag_gets_a_prize_from_every_filled_pot_slot() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let y: Byml = param(&patch(&rf.read_zs(PACK).unwrap()).unwrap());
        let mut filled: usize = 0;
        for (l, e) in slots(&y) {
            let Some(p) = e.get(PRIZE).and_then(Node::as_str) else { continue };
            filled += 1;
            let s: &str = e.get(SUB).and_then(Node::as_str).unwrap_or("");
            let a: &str = actor(s);
            println!("{l}: {} or else {a}", actor(p));
            assert!(!a.is_empty() && !REFUSED.iter().any(|k| a.starts_with(k)), "{l}: {p} falls back to {s:?}");
            assert!(rf.has(&pack_of(a)).unwrap(), "{l}: the game has no {a} pack");
        }
        assert_eq!(filled, 7);
    }

    #[test]
    fn feat_the_pot_keeps_its_prizes_and_empty_slots_and_changes_only_the_fallbacks() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let raw: Vec<u8> = rf.read_zs(PACK).unwrap();
        let out: Vec<u8> = patch(&raw).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        assert!(param(&raw).write().unwrap() == sarc::get(&es, PARAM).unwrap().data, "the game's {PARAM} does not rewrite byte for byte");
        assert_eq!(crate::deku_bridge::pack::changed(&sarc::parse(&raw).unwrap(), &sarc::parse(&out).unwrap()), vec![PARAM.to_string()]);
        let (mut was, now): (Byml, Byml) = (param(&raw), param(&out));
        for l in LISTS {
            for e in was.root.get_mut(l).and_then(Node::as_arr_mut).unwrap().iter_mut().filter(|e| e.get(PRIZE).is_some()) {
                e.set(SUB, Node::Str(actor_path(HEART_ACTOR)));
            }
        }
        assert_eq!(was, now);
        let empty: usize = slots(&now).iter().filter(|(_, e)| *e == Node::Map(Vec::new())).count();
        assert_eq!(empty, 4);
    }

    #[test]
    fn feat_a_pot_file_without_a_prize_list_is_refused_by_the_list_name() {
        let mut y: Byml = Byml { root: Node::Map(LISTS[..3].iter().map(|l| (l.to_string(), Node::Arr(Vec::new()))).collect()), version: 7, big: false };
        let e: String = prizes(&mut y).unwrap_err().to_string();
        assert!(e.contains(LISTS[3]) && e.contains("goron pot"), "{e}");
    }

    #[test]
    fn feat_a_build_from_a_game_package_reads_the_pot_pack() {
        let l: Vec<String> = crate::required::list(&Data::load().unwrap());
        assert!(l.iter().any(|x| x == PACK), "missing {PACK}");
    }

    #[test]
    fn feat_the_size_table_grows_with_the_pot_file() {
        let Some(r) = root() else { return };
        let mut rf: Romfs = Romfs::open(&r).unwrap();
        let mut late: Vec<Out> = Vec::new();
        crate::story_skip::stage_late_file(&mut rf, &mut late, &scratch("pot-size"), PACK, patch).unwrap();
        let mut t: Rst = rsizetable::load(&mut rf).unwrap();
        let (file, pack): (u32, u32) = (t.get(PARAM).unwrap(), t.get(PACK).unwrap());
        grow_out(&mut rf, &mut t, &late[0]).unwrap();
        println!("{PARAM}: {file} -> {}, {PACK}: {pack} -> {}", t.get(PARAM).unwrap(), t.get(PACK).unwrap());
        assert!(t.get(PARAM).unwrap() > file);
        assert!(t.get(PACK).unwrap() > pack);
    }

    fn built(r: &PB, on: bool, pot: bool, tag: &str) -> Option<Byml> {
        let d: Data = Data::load().unwrap();
        let mut s: Settings = Settings::default();
        s.set(SETTING, Value::Bool(on)).unwrap();
        let mut g: Generated = generate_data(&d, &s, "child wallet pot", &GenOpts::default()).unwrap();
        if !pot {
            assert!(g.seed_file.placements.remove(LOC).is_some());
        }
        let b: Built = build_for(&g.seed_file, r, &scratch(tag), "cwp", Host::Eden).unwrap();
        let f: PB = PACK.split('/').fold(b.root.join("romfs"), |a, x| a.join(x));
        let out: Option<Byml> = f.is_file().then(|| {
            let mut rf: Romfs = Romfs::open(r).unwrap();
            param(&rf.zs.decompress(&std::fs::read(&f).unwrap()).unwrap())
        });
        let _ = std::fs::remove_dir_all(b.root.parent().unwrap());
        out
    }

    #[test]
    fn feat_with_the_child_wallet_the_built_pot_falls_back_to_hearts_with_or_without_its_item_shuffled_and_without_it_is_left_alone() {
        if !heavy() {
            return;
        }
        let Some(r) = root() else { return };
        for (pot, tag) in [(false, "pot-on"), (true, "pot-in")] {
            let on: Option<Byml> = built(&r, true, pot, tag);
            let subs: Vec<String> = on.as_ref().map(|y| slots(y).iter().filter_map(|(_, e)| e.get(SUB).and_then(Node::as_str).map(str::to_string)).collect()).unwrap_or_default();
            assert_eq!(subs, vec![actor_path(HEART_ACTOR); 7], "on, the pot's item shuffled: {pot}");
        }
        assert!(built(&r, false, true, "pot-off").is_none(), "off wrote the pot pack");
    }
}
