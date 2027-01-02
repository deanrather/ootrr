use crate::custom_enemies::anchors::{Link, Rig};
use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::fight::apply as fa;
use crate::fight::recipe::{parse, Layers, Recipe};
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::staging::Out;

pub const BASE: &str = "Enemy_MiddleBoss_FlareDancer";
pub const CLASS: &str = "Enemy_C_FlareDancer";
pub const KIND: &str = CLASS;
pub const AVOID_ANCHOR: &str = "AvoidTargetAnchor";
pub const FIRST_JUMP: &str = "FirstJumpTargetPos";

const RECIPE: &str = include_str!("../../../../data/behaviors/Enemy_C_FlareDancer.json");

pub const RIG: Rig = Rig {
    kind: KIND,
    salt: "flare-dancer-anchors",
    actor: None,
    anchors: &[(Some(AVOID_ANCHOR), [0.0, 0.0]), (Some(FIRST_JUMP), [0.0, 0.0])],
    links: &[Link { gyaml: "Reference", name: "Reference", to: 0 }, Link { gyaml: "Reference", name: "Reference", to: 1 }],
};

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

pub fn stage_with(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, layers: &Layers) -> Res<Made> {
    let r: Recipe = parse(RECIPE).map_err(|e| E::Msg(format!("flare dancer recipe: {e}")))?;
    let r: Recipe = layers.resolve(&r).map_err(|e| E::Msg(e.to_string()))?;
    let (m, _notes): (Made, Vec<fa::Note>) = fa::stage_layers(rf, have, rst, &r, layers).map_err(|f| E::Msg(f.to_string()))?;
    Ok(m)
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst) -> Res<Made> {
    stage_with(rf, have, rst, &Layers::default())
}

pub fn write(rf: &mut Romfs, pack: &Pack, rst: &mut Option<Rst>, classes: &[&str], layers: &Layers) -> Res<(usize, Vec<fa::StageRecord>)> {
    if !classes.contains(&CLASS) {
        return Ok((0, Vec::new()));
    }
    pk::write_staged_records(rf, pack, rst, "enemy fix flare dancer: no size table", |rf, have, t| stage_with(rf, have, t, layers))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::{audit, Ainb};
    use crate::byml::{Byml, Node as Nd};
    use crate::custom_enemies::anchors::ANCHOR;
    use crate::difficulty::extras::{gyaml as gy, EXT};
    use crate::enemy_rando::data::{self as ed, Placement, Scope, Source as Src};
    use crate::enemy_rando::plan::Pick;
    use crate::enemy_rando::write as ew;
    use crate::placement::hash_of as hof;
    use crate::sarc::Entry;

    fn none(_p: &str) -> Option<Vec<u8>> {
        None
    }

    fn dump() -> Option<PB> {
        let s: String = std::env::var("OOTRR_ROMFS").ok()?;
        let p: PB = PB::from(s);
        p.is_dir().then_some(p)
    }

    #[test]
    fn flare_dancer_pack_audits_stages_and_synthesizes_anchors() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let m: Made = stage(&mut rf, &none, &rst).unwrap();
        let po: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(CLASS)).unwrap();
        let es: Vec<Entry> = crate::sarc::parse(&rf.zs.decompress(&po.z).unwrap()).unwrap();
        let mut ainbs: usize = 0;
        for e in es.iter().filter(|e: &&Entry| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            let errs: Vec<String> = audit(&a);
            assert!(errs.is_empty(), "{}: {errs:?}", e.name);
            ainbs += 1;
        }
        assert!(ainbs >= 10);
        assert!(es.iter().any(|e| e.name == pk::actor_file(CLASS)));

        let d: &ed::Data = ed::data().unwrap();
        let from: &Placement = d.placements.iter().find(|p: &&Placement| p.scope == Scope::Enemy && p.source == Src::Vanilla && p.kind == "Enemy_Keese" && p.can_be_swapped).unwrap();
        let pki: Pick = Pick { id: from.id.clone(), map: from.map.clone(), hash: from.hash.unwrap(), from: from.kind.clone(), to: KIND.to_string() };
        let w: ew::Written = ew::write(&mut rf, &none, &[pki]).unwrap();
        let banc: &Out = w.outs.iter().find(|o: &&Out| o.path.ends_with(EXT)).unwrap();
        let by: Byml = Byml::parse(&rf.zs.decompress(&banc.z).unwrap()).unwrap();
        let actors: &[Nd] = by.root.get("Actors").unwrap().as_arr().unwrap();
        let placed_actor: &Nd = actors.iter().find(|a: &&Nd| hof(a) == from.hash && gy(a) == KIND).unwrap();
        let links: &[Nd] = placed_actor.get("Links").unwrap().as_arr().unwrap();
        assert_eq!(links.len(), 2);
        let dsts: Vec<u64> = links.iter().map(|l: &Nd| l.get("Dst").and_then(|v: &Nd| match v { Nd::U64(x) => Some(*x), _ => None }).unwrap()).collect();
        assert!(actors.iter().any(|a: &Nd| hof(a) == Some(dsts[0]) && gy(a) == ANCHOR && a.get("Name").and_then(|v: &Nd| v.as_str()) == Some(AVOID_ANCHOR)));
        assert!(actors.iter().any(|a: &Nd| hof(a) == Some(dsts[1]) && gy(a) == ANCHOR && a.get("Name").and_then(|v: &Nd| v.as_str()) == Some(FIRST_JUMP)));
        assert_eq!(placed(&mut rf, &w.outs).unwrap(), vec![CLASS]);
    }

    const BODY: &str = "Enemy_MiddleBoss_FlareDancer_FireBody";
    const OWN_BODY: &str = "Enemy_C_FlareDancer_FireBody";
    const OPENING: [&str; 2] = ["CenterWaitFireBallShootNum1st", "CenterWaitFireBallShootNum2nd"];

    fn unpack(rf: &mut Romfs, m: &Made, actor: &str) -> Vec<Entry> {
        let o: &Out = m.outs.iter().find(|o| o.path == pk::pack_of(actor)).unwrap();
        crate::sarc::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap()
    }

    fn held_body(es: &[Entry]) -> String {
        let holder: String = fa::refd_opt(es, &pk::actor_file(CLASS), "Components/ActorHolderRef").unwrap_or_else(|| fa::refd_opt(es, &pk::actor_file(BASE), "Components/ActorHolderRef").unwrap());
        let y: Byml = Byml::parse(&es.iter().find(|e| e.name == holder).unwrap().data).unwrap();
        y.root.get("ActorHoldSettings").and_then(|h| h.get("FireBody")).and_then(|b| b.get("Actor")).and_then(Nd::as_str).unwrap().to_string()
    }

    fn body_values(es: &[Entry], actor: &str) -> Nd {
        let table: String = fa::refd_opt(es, &pk::actor_file(actor), "Components/GameParameterTableRef").unwrap();
        let param: String = fa::refd_opt(es, &table, "Components/FlareDancerFireBodyParam").unwrap();
        assert!(param.contains(actor), "{param}");
        Byml::parse(&es.iter().find(|e| e.name == param).unwrap().data).unwrap().root
    }

    fn ints(y: &Nd, phase: usize, keys: [&str; 2]) -> Vec<i64> {
        let p: &Nd = &y.get("PhaseParams").and_then(Nd::as_arr).unwrap()[phase];
        keys.iter().map(|k| match p.get(k) { Some(Nd::I32(v)) => i64::from(*v), Some(Nd::U32(v)) => i64::from(*v), other => panic!("{k}: {other:?}") }).collect()
    }

    fn with(values: &[(&str, crate::json::Json)], enemy: &str) -> Recipe {
        let mut r: Recipe = parse(RECIPE).unwrap();
        r.enemy = enemy.to_string();
        r.enhanced.clear();
        r.changes = vec![crate::fight::recipe::Change::Behavior {
            id: "body".to_string(),
            card: "flare_dancer_fire_body".to_string(),
            values: values.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
        }];
        r
    }

    #[test]
    fn feat_enhanced_flare_dancer_rides_its_own_tuned_fire_body_and_the_vanilla_one_is_untouched() {
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let mut rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let vanilla: Vec<Entry> = crate::sarc::parse(&rf.read_zs(&pk::pack_of(BODY)).unwrap()).unwrap();

        let off: Made = stage_with(&mut rf, &none, &rst, &Layers::enhanced(false)).unwrap();
        assert!(!off.outs.iter().any(|o| o.path.contains("_FireBody")));
        let off_pack: Vec<Entry> = unpack(&mut rf, &off, CLASS);
        assert_eq!(held_body(&off_pack), pk::work(&pk::actor_file(BODY)));

        let on: Made = stage_with(&mut rf, &none, &rst, &Layers::enhanced(true)).unwrap();
        assert!(!on.outs.iter().any(|o| o.path == pk::pack_of(BODY) || o.path == pk::pack_of(BASE)));
        let dancer: Vec<Entry> = unpack(&mut rf, &on, CLASS);
        assert_eq!(held_body(&dancer), pk::work(&pk::actor_file(OWN_BODY)));
        let es: Vec<Entry> = unpack(&mut rf, &on, OWN_BODY);
        assert_eq!(es.len(), vanilla.len() + 3);
        for v in &vanilla {
            assert_eq!(es.iter().find(|e| e.name == v.name).unwrap().data, v.data, "{}", v.name);
        }
        let mut graphs: usize = 0;
        for e in es.iter().chain(&dancer).filter(|e| e.name.ends_with(".ainb")) {
            let a: Ainb = Ainb::parse(&e.data).unwrap();
            assert!(audit(&a).is_empty(), "{}: {:?}", e.name, audit(&a));
            graphs += 1;
        }
        assert!(graphs >= 14, "{graphs}");

        let was: Nd = body_values(&vanilla, BODY);
        let now: Nd = body_values(&es, OWN_BODY);
        assert_eq!(ints(&was, 0, OPENING), [0, 0]);
        assert_eq!(ints(&now, 0, OPENING), [2, 3]);
        let mut want: Nd = was.clone();
        want.set("RotateAttackAfterTurnTime", Nd::F32(90.0));
        want.set("FireBallShootInterval", Nd::F32(12.0));
        want.set("AppearFireballShootInterval", Nd::F32(12.0));
        let phases: &mut Vec<Nd> = want.get_mut("PhaseParams").and_then(Nd::as_arr_mut).unwrap();
        for (key, shots) in OPENING.iter().zip([2, 3]) {
            pk::set_int(&mut phases[0], key, shots);
        }
        assert_ne!(phases[2].get("MoveRadius2nd"), Some(&Nd::Arr(vec![Nd::F32(4.5)])));
        phases[2].set("MoveRadius2nd", Nd::Arr(vec![Nd::F32(4.5)]));
        assert_eq!(now, want);
        for phase in 0..3 {
            let all: Vec<i64> = [OPENING, ["FireBallRunShootNum1st", "FireBallRunShootNum2nd"]].into_iter().flat_map(|k| ints(&now, phase, k)).collect();
            assert!(all.iter().all(|&shots| shots <= 8), "{phase}: {all:?}");
        }

        let tables: pk::Tables = {
            let packs: std::collections::BTreeMap<String, Vec<u8>> = on.outs.iter().map(|o| (o.path.clone(), o.z.clone())).collect();
            pk::Tables::load(&mut rf, &|p: &str| packs.get(p).cloned()).unwrap()
        };
        assert!(crate::pickup_pack::rows::find(&tables.info, OWN_BODY).is_some());
        assert!(crate::pickup_pack::rows::find(&tables.game, OWN_BODY).is_some());
        assert_eq!(tables.tag.tags_of(OWN_BODY), tables.tag.tags_of(BODY));
        pk::sized(&mut rf, &mut rst, &on).unwrap();
        assert!(rst.get(pk::pack_of(OWN_BODY).strip_suffix(".zs").unwrap()).is_some());
        for e in es.iter().filter(|e| !vanilla.iter().any(|v| v.name == e.name)) {
            assert!(e.name.len() <= 159 && e.name.contains(OWN_BODY), "{}", e.name);
            assert!(rst.get(&e.name).is_some(), "{} has no size", e.name);
        }
    }

    #[test]
    fn feat_flare_dancer_fire_body_keeps_vanilla_values_by_default_and_refuses_bad_ones() {
        use crate::json::Json as J;
        let Some(root) = dump() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let rst: Rst = crate::rsizetable::load(&mut rf).unwrap();
        let vanilla: Vec<Entry> = crate::sarc::parse(&rf.read_zs(&pk::pack_of(BODY)).unwrap()).unwrap();
        let (plain, _): (Made, Vec<fa::Note>) = fa::stage(&mut rf, &none, &rst, &with(&[], CLASS)).unwrap();
        let es: Vec<Entry> = unpack(&mut rf, &plain, OWN_BODY);
        assert_eq!(body_values(&es, OWN_BODY), body_values(&vanilla, BODY));

        for (values, enemy, why) in [
            (vec![("opening_shots_later", J::Int(9))], CLASS, "0 to 8 fireballs"),
            (vec![("spin_exit_frames", J::Num(10.0))], CLASS, "15 to 180 frames"),
            (vec![("final_orbit_radius", J::Num(2.0))], CLASS, "3.5 to 9 metres"),
            (vec![("shot_gap_frames", J::Num(40.0))], CLASS, "0 to 20 frames"),
            (Vec::new(), BASE, "only a custom Flare Dancer"),
        ] {
            let said: String = fa::stage(&mut rf, &none, &rst, &with(&values, enemy)).err().unwrap().to_string();
            assert!(said.contains(why), "{said}");
        }
    }
}
