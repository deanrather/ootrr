use crate::ainb::{retitle, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::floormaster_mini::stem as ai_stem;
use crate::custom_enemies::pack::{self as pk, Made};
use crate::custom_enemies::tektites;
use crate::difficulty::{stats, wake};
use crate::error::{Error, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Layers, Recipe};
use crate::modpack::Pack;
use crate::pickup_pack::rows::ACTOR_INFO;
use crate::pickup_pack::sizes::pack_size;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::{self, Entry};
use crate::staging::Out;
use crate::zs;

pub const PAIRS: [(&str, &str); 3] = [
    ("Enemy_IronKnuckle_Silver", "Enemy_C_KnuckleSilver"),
    ("Enemy_IronKnuckle_Black", "Enemy_C_KnuckleBlack"),
    ("Enemy_IronKnuckle_White", "Enemy_C_KnuckleWhite"),
];
const SILVER_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_KnuckleSilver.json");
const BLACK_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_KnuckleBlack.json");
const WHITE_RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_KnuckleWhite.json");

pub fn base_of(g: &str) -> Option<&'static str> {
    PAIRS.iter().find(|p| p.1 == g).map(|p| p.0)
}

pub fn origin(g: &str) -> &str {
    base_of(g).unwrap_or(g)
}

pub fn copies() -> Vec<&'static str> {
    PAIRS.iter().map(|p| p.1).collect()
}

pub fn shape() -> Vec<(String, Node)> {
    vec![(wake::KEY.to_string(), Node::Bool(true))]
}

fn recipe_for(class: &str) -> Res<Recipe> {
    let raw: &str = match class {
        "Enemy_C_KnuckleSilver" => SILVER_RECIPE,
        "Enemy_C_KnuckleBlack" => BLACK_RECIPE,
        "Enemy_C_KnuckleWhite" => WHITE_RECIPE,
        _ => return Err(Error::Msg(format!("iron knuckle copies: {class} is not a knuckle copy"))),
    };
    parse(raw).map_err(|e| Error::Msg(format!("iron knuckle copies recipe for {class}: {e}")))
}

pub fn stage_with(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str], layers: &Layers) -> Res<Made> {
    let parsed: Vec<Recipe> = classes.iter().map(|c| {
        let r: Recipe = recipe_for(c)?;
        layers.resolve(&r).map_err(|e| Error::Msg(e.to_string()))
    }).collect::<Res<_>>()?;
    let refs: Vec<&Recipe> = parsed.iter().collect();
    let (mut m, _notes): (Made, Vec<fa::Note>) = fa::stage_many_layers(rf, have, rst, &refs, layers).map_err(|f| Error::Msg(f.to_string()))?;
    shed_armor_by_percent(rf, have, rst, &mut m, classes)?;
    Ok(m)
}

fn own_name(p: &str, class: &str) -> String {
    let (dir, f): (&str, &str) = p.rsplit_once('/').unwrap_or(("", p));
    let ext: &str = f.split_once('.').map_or("", |x| x.1);
    if f.starts_with(class) { p.to_string() } else { format!("{dir}/{class}.{ext}") }
}

fn repoint(es: &mut Vec<Entry>, from: &str, class: &str, key: &str, to: String) -> Res<String> {
    let own: String = own_name(from, class);
    let e: &Entry = sarc::get(es, from).ok_or_else(|| Error::Msg(format!("iron knuckle copies: {class} has no {from}")))?;
    let mut y: Byml = Byml::parse(&e.data)?;
    y.root.set(key, Node::Str(to));
    let d: Vec<u8> = y.write()?;
    sarc::set(es, &own, d);
    Ok(own)
}

fn own_interrupt(es: &mut Vec<Entry>, class: &str) -> Res<Vec<String>> {
    let lost = |what: &str| -> Error { Error::Msg(format!("iron knuckle copies: {class} names no {what}")) };
    let bsa: String = fa::refd_opt(es, &pk::actor_file(class), "Components/BSARef").ok_or_else(|| lost("BSAParam"))?;
    if own_name(&bsa, class) != bsa {
        return Err(lost("BSAParam of its own"));
    }
    let sched: String = fa::refd_opt(es, &bsa, "SchedulerParamPath").ok_or_else(|| lost("SchedulerParam"))?;
    let seq: String = fa::refd_opt(es, &sched, "InterruptSeqParam").ok_or_else(|| lost("InterruptSeqParam"))?;
    let ain: String = fa::ref_str_opt(es, &seq, "InterruptSeqAinPath").ok_or_else(|| lost("interrupt graph"))?;
    let (dir, name): (&str, &str) = ain.rsplit_once('/').ok_or_else(|| lost("interrupt graph folder"))?;
    let old: String = format!("AI/{name}b");
    let raw: &[u8] = &sarc::get(es, &old).ok_or_else(|| lost("interrupt graph file"))?.data;
    let Some(patched) = stats::knuckle_armor_percent(raw, stats::KNUCKLE_ARMOR_SHED_PCT)? else {
        return Ok(Vec::new());
    };
    let new: String = own_name(&old, class);
    let mut a: Ainb = Ainb::parse(&patched)?;
    retitle(&mut a, ai_stem(&new));
    let to: String = format!("{dir}/{}.ain", ai_stem(&new));
    sarc::set(es, &new, a.write()?);
    let seq_own: String = repoint(es, &seq, class, "InterruptSeqAinPath", to)?;
    let sched_own: String = repoint(es, &sched, class, "InterruptSeqParam", pk::work(&seq_own))?;
    let bsa_own: String = repoint(es, &bsa, class, "SchedulerParamPath", pk::work(&sched_own))?;
    Ok(vec![new, seq_own, sched_own, bsa_own])
}

fn shed_armor_by_percent(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, m: &mut Made, classes: &[&str]) -> Res<()> {
    let mut longer: Vec<(&str, usize, usize)> = Vec::new();
    for class in classes {
        let path: String = pk::pack_of(class);
        let o: &mut Out = m.outs.iter_mut().find(|o| o.path == path).ok_or_else(|| Error::Msg(format!("iron knuckle copies: no staged pack for {class}")))?;
        let raw: Vec<u8> = rf.zs.decompress(&o.z)?;
        let mut es: Vec<Entry> = sarc::parse(&raw)?;
        let own: Vec<String> = own_interrupt(&mut es, class)?;
        if own.is_empty() {
            continue;
        }
        let out: Vec<u8> = sarc::write(&es)?;
        o.z = zs::compress_raw(&out, zs::dict_of(&o.z))?;
        o.new = out.len();
        longer.push((class, raw.len(), out.len()));
        if let Some(s) = m.sizes.iter_mut().find(|s| s.0 == path) {
            s.1 = pack_size(out.len())?;
        }
        let paths: Vec<&str> = own.iter().map(String::as_str).collect();
        pk::size_new(rf, have, rst, m, origin(class), class, &paths)?;
    }
    if longer.is_empty() {
        return Ok(());
    }
    let o: &mut Out = m.outs.iter_mut().find(|o| o.path == ACTOR_INFO).ok_or(Error::Format("iron knuckle copies: no staged actor table"))?;
    let mut info: Byml = Byml::parse(&rf.zs.decompress(&o.z)?)?;
    for (class, was, now) in longer {
        pk::grow_heap(&mut info, class, was, now, 0)?;
    }
    let out: Vec<u8> = info.write()?;
    o.z = zs::compress_raw(&out, zs::dict_of(&o.z))?;
    o.new = out.len();
    Ok(())
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str], enhanced: bool) -> Res<Made> {
    stage_with(rf, have, rst, classes, &Layers::enhanced(enhanced))
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    tektites::placed_of(rf, outs, &copies())
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, classes: &[&str], layers: &Layers) -> Res<(usize, Vec<fa::StageRecord>)> {
    if classes.is_empty() {
        return Ok((0, Vec::new()));
    }
    pk::write_staged_records(rf, pk, rst, "iron knuckle copies: no size table", |rf, have, t| stage_with(rf, have, t, classes, layers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::audit;
    use crate::difficulty::size_clone::{clone_pack_entries, GlobalScale};
    use crate::difficulty::size_data::{self, SizeSpec, Tier};
    use crate::rsizetable;

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = std::env::var_os("OOTRR_ROMFS").map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn each_copy_names_its_base_and_the_bases_pass_through() {
        for (b, c) in PAIRS {
            assert_eq!(base_of(c), Some(b));
            assert_eq!(origin(c), b);
            assert_eq!(origin(b), b);
            assert!(c.starts_with("Enemy_C_Knuckle") && crate::enemy_rando::data::data().unwrap().kind(c).is_some_and(|k| k.can_be_randomly_placed));
        }
        assert_eq!(base_of("Enemy_IronKnuckle_Silver"), None);
        assert_eq!(shape(), vec![(wake::KEY.to_string(), Node::Bool(true))]);
    }

    #[test]
    fn each_copy_kind_takes_its_kill_booleans_rank_body_needs_and_room_cap_from_its_base() {
        let d: &crate::enemy_rando::data::Data = crate::enemy_rando::data::data().unwrap();
        for (b, c) in PAIRS {
            let (k, v) = (d.kind(c).unwrap(), d.kind(b).unwrap());
            assert!(k.can_be_randomly_placed && !v.can_be_randomly_placed, "{c}");
            assert_eq!(k.base.as_deref(), Some(b));
            assert_eq!((k.dies_by.clone(), k.rank, k.can_kill.clone(), k.soul.clone(), k.body.clone(), k.needs.clone()), (v.dies_by.clone(), v.rank, v.can_kill.clone(), v.soul.clone(), v.body.clone(), v.needs.clone()), "{c}");
            assert!(k.outputs.as_ref().is_some_and(|o| o.iter().any(|x| x == "Dead") && o.iter().any(|x| x == "Logic_Alive")), "{c}");
        }
    }

    #[test]
    fn a_copy_pack_is_its_base_pack_with_the_wake_edit_and_its_own_actor_file_and_the_vanilla_packs_are_never_written() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut t: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &none, &t, &copies(), false).unwrap();
        assert!(m.grown.is_empty());
        for (b, c) in PAIRS {
            assert!(!m.outs.iter().any(|o| o.path == tektites::pack_of(b)), "{b}");
            let was: Vec<Entry> = sarc::parse(&rf.read_zs(&tektites::pack_of(b)).unwrap()).unwrap();
            let o: &Out = m.outs.iter().find(|o| o.path == tektites::pack_of(c)).unwrap();
            let now: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            for e in was.iter().filter(|e| !e.name.ends_with(".engine__actor__ActorParam.bgyml")) {
                assert_eq!(sarc::get(&now, &e.name).unwrap().data, e.data, "{c} mutated {}", e.name);
            }
            let sit_e: &Entry = now
                .iter()
                .find(|e| e.name.contains(".action.Sit.module.ainb") && e.name != wake::SIT)
                .unwrap_or_else(|| panic!("{c}: missing cloned Sit module"));
            let sit: Ainb = Ainb::parse(&sit_e.data).unwrap();
            assert!(audit(&sit).is_empty(), "{c}: {:?}", audit(&sit));
            assert!(sit.find_els("QueryBlackboardGetBoolNoError").iter().any(|q| sit.prop_str(*q, "BlackboardKey") == Some(wake::KEY)), "{c}");
            let tbl_e: &Entry = now
                .iter()
                .find(|e| e.name.contains("BlackboardParamTable") && e.name.contains(c))
                .unwrap_or_else(|| panic!("{c}: missing cloned BlackboardParamTable"));
            let tbl: Byml = Byml::parse(&tbl_e.data).unwrap();
            let rows: &[Node] = tbl.root.get(wake::BOOLS).and_then(Node::as_arr).unwrap();
            assert!(rows.iter().any(|r| r.get("BBKey").and_then(Node::as_str) == Some(wake::KEY)), "{c}");
            let a: Byml = Byml::parse(&sarc::get(&now, &tektites::actor_file(c)).unwrap().data).unwrap();
            assert_eq!(a.root.get("$parent"), None, "{c}");
            assert!(a.root.get("Components").and_then(|cp| cp.get("BSARef")).and_then(Node::as_str).is_some_and(|s| s.contains(c)), "{c}");
            assert!(a.root.get("Components").and_then(|cp| cp.get("BlackboardRef")).and_then(Node::as_str).is_some_and(|s| s.contains(c)), "{c}");
        }
        assert!(pk::sized(&mut rf, &mut t, &m).unwrap() >= m.sizes.len());
    }

    fn live_interrupt(es: &[Entry], actor: &str) -> String {
        let bsa: String = fa::refd_opt(es, &pk::actor_file(actor), "Components/BSARef").unwrap();
        let sched: String = fa::refd_opt(es, &bsa, "SchedulerParamPath").unwrap();
        let seq: String = fa::refd_opt(es, &sched, "InterruptSeqParam").unwrap();
        let ain: String = fa::ref_str_opt(es, &seq, "InterruptSeqAinPath").unwrap();
        format!("AI/{}b", ain.rsplit('/').next().unwrap())
    }

    #[test]
    fn bug_every_knuckle_copy_and_size_sheds_its_armor_at_half_health() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let t: Rst = rsizetable::load(&mut rf).unwrap();
        for enhanced in [false, true] {
            let m: Made = stage(&mut rf, &none, &t, &copies(), enhanced).unwrap();
            for (b, c) in PAIRS {
                let o: &Out = m.outs.iter().find(|o| o.path == tektites::pack_of(c)).unwrap();
                let raw: Vec<u8> = rf.zs.decompress(&o.z).unwrap();
                assert_eq!(o.new, raw.len(), "{c}");
                assert!(m.sizes.iter().any(|s| s.0 == o.path && s.1 == pack_size(raw.len()).unwrap()), "{c}");
                let es: Vec<Entry> = sarc::parse(&raw).unwrap();
                let live: String = live_interrupt(&es, c);
                assert_eq!(live, format!("AI/{c}.interruptseq.root.ainb"));
                stats::tests::assert_sheds_at_half(&sarc::get(&es, &live).unwrap().data, c);
                assert!(m.sizes.iter().any(|s| s.0 == live), "{c}");
                let was: Vec<Entry> = sarc::parse(&rf.read_zs(&tektites::pack_of(b)).unwrap()).unwrap();
                assert_eq!(sarc::get(&es, stats::KNUCKLE_INT).unwrap().data, sarc::get(&was, stats::KNUCKLE_INT).unwrap().data, "{c}: the shared path must keep the game's bytes");
                for tier in [Tier::Xs, Tier::S, Tier::L, Tier::Xl] {
                    let spec: &SizeSpec = size_data::table().unwrap().spec(c, tier).unwrap();
                    let sized: Vec<Entry> = clone_pack_entries(&es, c, spec, GlobalScale::default()).unwrap();
                    let at: String = live_interrupt(&sized, &spec.actor);
                    stats::tests::assert_sheds_at_half(&sarc::get(&sized, &at).unwrap().data, &spec.actor);
                }
            }
        }
    }

    #[test]
    fn bug_a_knuckle_copy_of_an_already_patched_pack_keeps_the_shared_graph_every_pack_holds() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let t: Rst = rsizetable::load(&mut rf).unwrap();
        let (b, c): (&str, &str) = PAIRS[0];
        let z: Vec<u8> = rf.read(&tektites::pack_of(b)).unwrap();
        let raw: Vec<u8> = rf.zs.decompress(&z).unwrap();
        let hard: crate::difficulty::Opts = crate::difficulty::Opts { health: 200, ..Default::default() };
        let edited: Vec<u8> = crate::difficulty::edit_pack(&raw, &hard).unwrap().unwrap();
        let want: Vec<u8> = sarc::get(&sarc::parse(&edited).unwrap(), stats::KNUCKLE_INT).unwrap().data.clone();
        stats::tests::assert_sheds_at_half(&want, b);
        let staged: Vec<u8> = zs::compress_raw(&edited, zs::dict_of(&z)).unwrap();
        let have = |p: &str| -> Option<Vec<u8>> { (p == tektites::pack_of(b)).then(|| staged.clone()) };
        let m: Made = stage(&mut rf, &have, &t, &[c], false).unwrap();
        let o: &Out = m.outs.iter().find(|o| o.path == tektites::pack_of(c)).unwrap();
        let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
        assert_eq!(live_interrupt(&es, c), stats::KNUCKLE_INT);
        assert_eq!(sarc::get(&es, stats::KNUCKLE_INT).unwrap().data, want);
    }

    #[test]
    fn a_copy_pack_is_refused_when_the_base_pack_is_not_a_knight_pack() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let other: Vec<Entry> = sarc::parse(&rf.read_zs("Pack/Actor/Enemy_Stalfos.pack.zs").unwrap()).unwrap();
        let mut r: Recipe = recipe_for("Enemy_C_KnuckleSilver").unwrap();
        r.base = "Enemy_Stalfos".to_string();
        assert!(fa::apply(&other, &r, &mut rf).is_err());
    }

    #[test]
    fn a_silver_pack_more_enemies_already_woke_gives_a_valid_woken_copy() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let t: Rst = rsizetable::load(&mut rf).unwrap();
        let orig_z: Vec<u8> = rf.read(wake::PACK).unwrap();
        let mut woke: Vec<Entry> = sarc::parse(&rf.zs.decompress(&orig_z).unwrap()).unwrap();
        wake::patch_entries(&mut woke).unwrap();
        let woke_z: Vec<u8> = zs::compress_raw(&sarc::write(&woke).unwrap(), zs::dict_of(&orig_z)).unwrap();
        let have = |p: &str| -> Option<Vec<u8>> { (p == wake::PACK).then(|| woke_z.clone()) };
        let m: Made = stage(&mut rf, &have, &t, &[PAIRS[0].1], false).unwrap();
        let o: &Out = m.outs.iter().find(|o| o.path == tektites::pack_of(PAIRS[0].1)).unwrap();
        let now: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
        let sit_e: &Entry = now.iter().find(|e| e.name.contains(".action.Sit.module.ainb") && e.name != wake::SIT).unwrap();
        let sit: Ainb = Ainb::parse(&sit_e.data).unwrap();
        assert!(audit(&sit).is_empty(), "{:?}", audit(&sit));
        assert_eq!(sit.find_els("QueryBlackboardGetBoolNoError").iter().filter(|&&q| sit.prop_str(q, "BlackboardKey") == Some(wake::KEY)).count(), 1);
    }

    #[test]
    fn bug_knuckles_never_stay_seated_and_use_their_own_miniboss_bgm() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let t: Rst = rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &none, &t, &copies(), false).unwrap();
        for (_, c) in PAIRS {
            let o: &Out = m.outs.iter().find(|o| o.path == tektites::pack_of(c)).unwrap();
            let now: Vec<Entry> = sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let sit_e: &Entry = now.iter().find(|e| e.name.contains(".action.Sit.module.ainb") && e.name != wake::SIT).unwrap();
            let sit: Ainb = Ainb::parse(&sit_e.data).unwrap();
            let stack: usize = sit.find_els(wake::STACK)[0];
            let gate: usize = sit.params[stack].plugs[0].a as usize;
            let on_node: usize = sit.params[gate].plugs.iter().find(|p| sit.pool.get(p.b) == Some("True")).unwrap().a as usize;
            assert_eq!(sit.el_name(on_node), wake::WIN, "{c}: a stray Sit must end at once");
            assert_eq!(sit.find_els(wake::SPHERE).len(), 1, "{c}: awake mode adds no sphere query");

            let a: Byml = Byml::parse(&sarc::get(&now, &tektites::actor_file(c)).unwrap().data).unwrap();
            let bp_ref: &str = a.root.get("Components").and_then(|cp| cp.get("BattlePresentationRef")).and_then(Node::as_str).unwrap();
            assert!(bp_ref.contains(c), "{c}: expected private BattlePresentationRef, got {bp_ref}");
            let bp_entry: &Entry = sarc::get(&now, bp_ref.trim_start_matches('?')).unwrap();
            let bp: Byml = Byml::parse(&bp_entry.data).unwrap();
            assert_eq!(bp.root.get("BgmName").and_then(Node::as_str), Some("BGM_MiddleBoss"), "{c}");
            let conds: &[Node] = bp.root.get("BattlePresentationConditionList").and_then(Node::as_arr).unwrap();
            assert!(!conds.is_empty(), "{c}");
            for cond in conds {
                assert_eq!(cond.get("IsUseStartConditionOnly"), Some(&Node::Bool(false)), "{c}");
                assert_eq!(cond.get("IsSkipActivceBattleGroup"), Some(&Node::Bool(false)), "{c}");
            }
        }
    }
}
