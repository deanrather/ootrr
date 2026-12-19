use crate::custom_enemies::pack::{self as pk, Made};
use crate::error::{Error as E, Res};
use crate::modpack::Pack;
use crate::romfs::Romfs;
use crate::rsizetable::Rst;
use crate::sarc::Entry;
use crate::staging::Out;

pub const BASE: &str = "Enemy_DeadHand";
pub const CLASS: &str = "Enemy_C_DeadHandSolo";

pub fn base_of(g: &str) -> Option<&'static str> {
    (g == CLASS).then_some(BASE)
}

pub fn build(base: &[Entry], from: &str, class: &str) -> Res<Vec<Entry>> {
    if base.iter().any(|e| e.name.contains(class)) {
        return Err(E::Msg(format!("dead hand solo copy: the {from} pack already holds files named {class}")));
    }
    let mut out: Vec<Entry> = base.to_vec();
    out.push(Entry { name: pk::actor_file(class), data: pk::actor_param(from)? });
    Ok(out)
}

pub fn placed(rf: &mut Romfs, outs: &[Out]) -> Res<Vec<&'static str>> {
    pk::placed_of(rf, outs, &[CLASS])
}

pub fn stage(rf: &mut Romfs, have: &dyn Fn(&str) -> Option<Vec<u8>>, rst: &Rst, classes: &[&str]) -> Res<Made> {
    pk::stage_with(rf, have, rst, classes, base_of, build)
}

pub fn write(rf: &mut Romfs, pk: &Pack, rst: &mut Option<Rst>, classes: &[&str]) -> Res<usize> {
    pk::write_with(rf, pk, rst, classes, base_of, build)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf as PB;

    use crate::byml::{Byml, Node};
    use crate::enemy_rando::data as ed;
    use crate::rsizetable;
    use crate::sarc;

    fn game() -> Option<Romfs> {
        let p: PB = PB::from(std::env::var("OOTRR_ROMFS").ok()?);
        p.is_dir().then(|| Romfs::open(&p).unwrap())
    }

    #[test]
    fn feat_dead_hand_solo_clones_actor_param_and_maps_to_base() {
        assert_eq!(base_of(CLASS), Some(BASE));
        assert_eq!(base_of(BASE), None);
        assert_eq!(base_of("Enemy_C_DeadHand"), None);
        let base: Vec<Entry> = vec![Entry { name: pk::actor_file(BASE), data: vec![1, 2, 3] }];
        let built: Vec<Entry> = build(&base, BASE, CLASS).unwrap();
        assert_eq!(built.len(), 2);
        let own: &Entry = built.iter().find(|e| e.name == pk::actor_file(CLASS)).unwrap();
        let y: Byml = Byml::parse(&own.data).unwrap();
        assert_eq!(y.root.get("$parent").and_then(Node::as_str), Some("Work/Actor/Enemy_DeadHand.engine__actor__ActorParam.gyml"));
        assert!(build(&built, BASE, CLASS).is_err());
    }

    #[test]
    fn feat_dead_hand_solo_is_placeable_without_companions_and_replaces_vanilla() {
        let d: &ed::Data = ed::data().unwrap();
        let solo: &ed::Kind = d.kind(CLASS).expect("Enemy_C_DeadHandSolo in enemy_kinds.json");
        assert!(solo.can_be_randomly_placed && solo.can_be_hand_placed);
        assert_eq!(solo.base.as_deref(), Some(BASE));
        assert!(solo.companions.is_empty());
        assert_eq!(solo.spawns_alone, Some(true));
        let van: &ed::Kind = d.kind(BASE).expect("Enemy_DeadHand in enemy_kinds.json");
        assert!(!van.can_be_randomly_placed && !van.can_be_hand_placed);
        assert!(van.cannot_be_placed_reason.as_deref().is_some_and(|r| r.contains(CLASS)));
    }

    #[test]
    fn feat_dead_hand_solo_stages_clean_pack_from_romfs() {
        let Some(mut rf) = game() else {
            return;
        };
        let rst: Rst = rsizetable::load(&mut rf).unwrap();
        let none = |_: &str| -> Option<Vec<u8>> { None };
        let m: Made = stage(&mut rf, &none, &rst, &[CLASS]).unwrap();
        let pack_path: String = pk::pack_of(CLASS);
        let out: &Out = m.outs.iter().find(|o| o.path == pack_path).expect("Enemy_C_DeadHandSolo pack output");
        let raw: Vec<u8> = rf.zs.decompress(&out.z).unwrap();
        let es: Vec<Entry> = sarc::parse(&raw).unwrap();
        assert!(es.iter().any(|e| e.name == pk::actor_file(CLASS)));
        assert!(m.sizes.iter().any(|(p, _)| p == &pack_path));
        assert!(m.sizes.iter().any(|(p, _)| p == &pk::actor_file(CLASS)));
    }
}
