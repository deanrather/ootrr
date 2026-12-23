use std::collections::BTreeMap as BM;

use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use super::enemy_presence::{presence as pr, KEY as PK};
use super::spawner_presence::soul_of as so;
use crate::difficulty::ambush::{actor, euler, floats, link, list, text, vec3};
use crate::difficulty::banc_rails::{edit_static, pick_hash, reference};
use crate::difficulty::extras::ROOM;
use crate::enemy_rando::data as ed;
use crate::enemy_souls::Mode as SM;
use crate::difficulty::gates::{id_for, AND_NODE, AREA, AREA_NODE, BOOL, CREATE, DELETE, GRAPH as SOURCE, HIT_NODE, INT, NAME, POINTER, RESPAWN, SHARED, STR};
use crate::difficulty::hazard_data::{Hazard, HazardKind, Selection};
use crate::error::{Error as E, Res};
use crate::murmur::murmur3_32;
use crate::placement::hash_of;
use crate::qol::Have;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const MANAGER: &str = "Obj_FallingRockManager_A_04";
pub const NODE: &str = "ActorLogicFallingRockManager";
pub const ANCHOR: &str = "DestinationAnchor";
pub const PREFIX: &str = "Hazard_FireballStorm_";
pub const SEED: &str = "ootrr fireball storms";
pub const LIFT: f32 = 0.5;
pub const SLUG: &str = "Enemy_TorchSlug";
const CLOUD: &str = "EftLoc_DeathMountain_Cloud_Far_00";
const RED_CLOUD: &str = "EftLoc_DeathMountain_CloudRed_Far_00";
const ERUPT: &[&str] = &["HyruleField_Child", "HyruleCastle"];
const WEATHER_NODE: &str = "HoldWmSetWeather";
const ASH_WEATHER: &str = "Work/WorldMgr/ResWeatherInfluenceParam/Cloudy_Ash.game__wm__ResWeatherInfluenceParam.gyml";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub module: String,
    pub graph: String,
    pub manager: String,
    pub area: String,
}

pub fn sources() -> Vec<String> {
    vec![SOURCE.to_string(), format!("Pack/Actor/{SLUG}.pack.zs"), format!("Pack/Actor/{RED_CLOUD}.pack.zs")]
}

pub fn plan(id: &str) -> Plan {
    let manager: String = id_for(MANAGER, &format!("{SEED} {id} manager"), &[]);
    let area: String = id_for(AREA, &format!("{SEED} {id} area"), &[manager.clone()]);
    let tag: u32 = murmur3_32(format!("{SEED} {id} module").as_bytes(), 0) & 0xffff;
    let name: String = format!("{PREFIX}{id}_{tag:04x}");
    Plan { module: format!("Logic/Module/{PREFIX}{id}/{name}.logic.module.ain"), graph: format!("Logic/{name}.logic.module.ainb"), manager, area }
}

pub fn graph(raw: &[u8], id: &str) -> Res<Out> {
    let p: Plan = plan(id);
    let mut a: Ainb = Ainb::parse(raw)?;
    for node_id in [&p.manager, &p.area] {
        if (0..a.els.len()).any(|i| a.prop_str(i, NAME) == Some(node_id.as_str())) {
            return Err(E::Msg(format!("fireball storms: the graph already has a node named {node_id}")));
        }
    }
    let zero: Vec<u8> = 0u32.to_le_bytes().to_vec();
    let one: Vec<u8> = 1u32.to_le_bytes().to_vec();
    let area_name: Vec<u8> = a.pool.add(&p.area).to_le_bytes().to_vec();
    let manager_name: Vec<u8> = a.pool.add(&p.manager).to_le_bytes().to_vec();
    let empty: Vec<u8> = a.pool.add("").to_le_bytes().to_vec();
    let player: Vec<u8> = a.pool.add("Player").to_le_bytes().to_vec();
    let weather_res: Vec<u8> = a.pool.add(ASH_WEATHER).to_le_bytes().to_vec();
    let seed_a: String = format!("{SEED} {id} area node");
    let seed_h: String = format!("{SEED} {id} hit");
    let seed_i: String = format!("{SEED} {id} inside");
    let seed_m: String = format!("{SEED} {id} manager node");
    let seed_w: String = format!("{SEED} {id} weather");
    let mut area: Spec = Spec::node(AREA_NODE, &seed_a)
        .prop(STR, "AddLayer", empty)
        .prop(STR, NAME, area_name)
        .prop(STR, "Layer", player.clone())
        .idle(BOOL, CREATE, one.clone())
        .idle(BOOL, DELETE, zero.clone())
        .idle(BOOL, RESPAWN, zero.clone())
        .spare(BOOL, "Dead")
        .spare(BOOL, "Logic_Alive")
        .out_ptr("SensorHitInfo", POINTER);
    area.role = QUERY;
    let area_at: usize = a.add_node(&area)?;
    let mut hit: Spec = Spec::node(HIT_NODE, &seed_h)
        .prop(BOOL, "NoEventPause", zero.clone())
        .idle(INT, "ActorNum", one.clone())
        .idle(BOOL, "IsRecordContactActorLink", zero.clone())
        .idle(BOOL, "SendMessage", zero.clone())
        .constant(STR, "ActorName", player)
        .linked_ptr("SensorHitInfoMulti", POINTER, area_at)
        .out(BOOL, "IsHit")
        .spare(BOOL, "IsNotHit")
        .spare_ptr("ContactActorLinkPtr", POINTER);
    hit.role = QUERY;
    let hit_at: usize = a.add_node(&hit)?;
    let mut inside: Spec = Spec::node(AND_NODE, &seed_i).linked(BOOL, "BoolMulti", hit_at, 0).idle(BOOL, "UpdateOnce", zero.clone()).spare(BOOL, "False").out(BOOL, "True");
    inside.role = QUERY;
    let inside_at: usize = a.add_node(&inside)?;
    let mut man: Spec = Spec::node(NODE, &seed_m)
        .prop(STR, NAME, manager_name)
        .linked(BOOL, "IsActive", inside_at, 1)
        .idle(BOOL, "IsDisableRare", zero.clone())
        .idle(BOOL, CREATE, one.clone())
        .idle(BOOL, DELETE, zero.clone())
        .idle(BOOL, RESPAWN, zero)
        .spare(BOOL, "Dead")
        .spare(BOOL, "isFalling")
        .spare(BOOL, "Logic_Alive");
    man.role = QUERY;
    a.add_node(&man)?;
    let mut weather: Spec = Spec::node(WEATHER_NODE, &seed_w)
        .constant(INT, "ChangeSpeed", one)
        .linked(BOOL, "BootUp", inside_at, 1)
        .constant(STR, "WeatherResName", weather_res);
    weather.role = QUERY;
    a.add_node(&weather)?;
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("the fireball storm graph no longer checks out: {}", bad.join(", "))));
    }
    let g: Vec<u8> = a.write()?;
    Ok(Out { path: p.graph, old: 0, new: g.len(), z: g })
}

pub fn place(y: &mut Byml, raws: &[&[u8]], h: &Hazard, map: &str, souls: SM) -> Res<usize> {
    let HazardKind::FireballStorm { area, size, manager: mgr_pos, anchors: anchor_pts, slug: slug_pos, interval, fall, .. } = &h.kind else {
        return Err(E::Format("fireball storms: expected fireball_storm hazard"));
    };
    let p: Plan = plan(&h.id);
    let kind: Option<&str> = ed::data()?.kind(SLUG).and_then(|k| k.soul.as_deref());
    let soul: Option<String> = so(souls, kind, &h.banc_file(map, "Static")).filter(|_| souls.on());
    let slug_at: Option<[f32; 3]> = (*slug_pos).filter(|_| !souls.on() || soul.is_some());
    let seed: String = format!("{SEED} {map} {}", h.id);
    let mut taken: Vec<u64> = Vec::new();
    for a in y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[]) {
        taken.extend(hash_of(a));
    }
    let manager: u64 = pick_hash(raws, &mut taken, &format!("{seed} manager"));
    let area_h: u64 = pick_hash(raws, &mut taken, &format!("{seed} area"));
    let group: u64 = pick_hash(raws, &mut taken, &format!("{seed} group"));
    let mut anchors: Vec<u64> = Vec::new();
    for i in 0..anchor_pts.len() {
        anchors.push(pick_hash(raws, &mut taken, &format!("{seed} anchor {i}")));
    }
    let mut m: Node = actor(MANAGER, manager, *mgr_pos, euler(0.0, 0.0));
    let mut mdyn: Node = Node::Map(Vec::new());
    if let Some(r) = h.room {
        mdyn.set(ROOM, Node::I32(r));
    }
    mdyn.set("FallTime", Node::F32(*fall));
    mdyn.set("IntervalFrame", Node::F32(*interval));
    m.set("Dynamic", mdyn);
    m.set("Links", Node::Arr(anchors.iter().map(|a| reference(manager, *a)).collect()));
    let mut b: Node = actor(AREA, area_h, *area, euler(0.0, 0.0));
    b.set("Scale", floats(*size));
    if let Some(r) = h.room {
        let mut bdyn: Node = Node::Map(Vec::new());
        bdyn.set(ROOM, Node::I32(r));
        b.set("Dynamic", bdyn);
    }
    let acts: &mut Vec<Node> = list(y, "Actors")?;
    acts.push(m);
    for (i, at) in anchor_pts.iter().enumerate() {
        let mut n: Node = actor(ANCHOR, anchors[i], *at, [0.0; 3]);
        n.set("Name", Node::Str(i.to_string()));
        if let Some(r) = h.room {
            let mut ndyn: Node = Node::Map(Vec::new());
            ndyn.set(ROOM, Node::I32(r));
            n.set("Dynamic", ndyn);
        }
        acts.push(n);
    }
    acts.push(b);
    if let Some(at) = slug_at {
        let slug: u64 = pick_hash(raws, &mut taken, &format!("{seed} slug"));
        let mut snode: Node = actor(SLUG, slug, at, [0.0; 3]);
        if let Some(r) = h.room {
            let mut sdyn: Node = Node::Map(Vec::new());
            sdyn.set(ROOM, Node::I32(r));
            snode.set("Dynamic", sdyn);
        }
        if let Some(f) = &soul {
            snode.set(PK, pr(f));
        }
        acts.push(snode);
    }
    let mut all: Vec<u64> = anchors.clone();
    all.push(manager);
    all.push(area_h);
    all.sort();
    for name in SHARED {
        if y.root.get(name).is_some() {
            list(y, name)?.push(Node::Arr(all.iter().map(|x| Node::U64(*x)).collect()));
        }
    }
    let mut g: Node = Node::Map(Vec::new());
    g.set("Hash", Node::U64(group));
    g.set("Logic", Node::Str(p.module.clone()));
    g.set("References", Node::Arr(vec![link(&p.manager, manager), link(&p.area, area_h)]));
    let gs: &mut Vec<Node> = list(y, "AiGroups")?;
    let i: usize = gs.iter().position(|x| hash_of(x).is_some_and(|v| v > group)).unwrap_or(gs.len());
    gs.insert(i, g);
    Ok(anchor_pts.len() + 2 + usize::from(slug_at.is_some()))
}

fn erupt(y: &mut Byml) -> Res<usize> {
    let mut n: usize = 0;
    for a in list(y, "Actors")?.iter_mut() {
        if text(a, "Gyaml") == CLOUD && a.get("Presence").is_none() {
            a.set("Gyaml", Node::Str(RED_CLOUD.to_string()));
            n += 1;
        }
    }
    if n == 0 {
        return Err(E::Msg("fireball storms: the map has no calm Death Mountain backdrop cloud to turn red".to_string()));
    }
    Ok(n)
}

fn source(rf: &Romfs, have: Have, p: &str) -> Res<Vec<u8>> {
    match have(p) {
        Some(b) => Ok(b),
        None => rf.read(p),
    }
}

fn one(rf: &mut Romfs, have: Have, path: &str, spots: &[(&Hazard, &str)], souls: SM) -> Res<Out> {
    edit_static(rf, have, path, |y, raws| {
        for (s, map) in spots {
            place(y, raws, s, map, souls)?;
        }
        if ERUPT.iter().any(|m| path.ends_with(&format!("/{m}_Static.bcett.byml.zs"))) {
            erupt(y)?;
        }
        Ok(())
    })
}

pub fn stage(rf: &mut Romfs, have: Have, sel: &Selection, souls: SM) -> Res<Vec<Out>> {
    let storms: Vec<&Hazard> = sel.hazards.iter().filter(|h| matches!(h.kind, HazardKind::FireballStorm { .. })).collect();
    if storms.is_empty() {
        return Ok(Vec::new());
    }
    let was: Vec<u8> = source(rf, have, SOURCE)?;
    let mut outs: Vec<Out> = Vec::new();
    let mut by_file: BM<String, Vec<(&Hazard, &str)>> = BM::new();
    for s in &storms {
        outs.push(graph(&was, &s.id)?);
        for m in &s.maps {
            by_file.entry(s.banc_file(m, "Static")).or_default().push((s, m.as_str()));
        }
    }
    for (f, here) in by_file {
        outs.push(one(rf, have, &f, &here, souls)?);
    }
    Ok(outs)
}

pub fn describe(y: &Byml) -> Vec<(String, [f32; 3])> {
    let list: &[Node] = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[]);
    list.iter().filter(|a| text(a, "Gyaml") == MANAGER).filter_map(|a| vec3(a, "Translate").map(|t| (text(a, "Gyaml").to_string(), t))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::hazard_data::{data, select};

    fn dump() -> Option<std::path::PathBuf> {
        ootrr_game::test_romfs::env_var().ok().map(std::path::PathBuf::from).filter(|p| p.join("Banc").is_dir())
    }

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    fn storms_sel() -> Selection {
        select(data().unwrap(), 100, "seed")
    }

    fn storms(sel: &Selection) -> Vec<&Hazard> {
        sel.hazards.iter().filter(|h| matches!(h.kind, HazardKind::FireballStorm { .. })).collect()
    }

    fn added_count(h: &Hazard) -> usize {
        match &h.kind {
            HazardKind::FireballStorm { anchors, slug, .. } => anchors.len() + 2 + usize::from(slug.is_some()),
            _ => 0,
        }
    }

    #[test]
    fn spots_are_laid_out_to_be_dodged() {
        let sel: Selection = storms_sel();
        let xs: Vec<&Hazard> = storms(&sel);
        assert_eq!(xs.len(), 10);
        for h in &xs {
            let HazardKind::FireballStorm { area, manager, anchors, interval, fall, .. } = &h.kind else { panic!() };
            assert!(anchors.len() >= 3 && anchors.len() <= 8, "{}", h.id);
            assert!(*interval >= 30.0 && *fall >= 3.0, "{}", h.id);
            let far: f32 = near(*area, *manager);
            assert!((60.0..=110.0).contains(&far), "{} manager {far} away", h.id);
            assert!((55.0..=80.0).contains(&(manager[1] - area[1])), "{} manager height", h.id);
            for a in anchors {
                assert!(near(*a, *area) <= 60.0, "{} anchor too far from the box", h.id);
                assert!((area[1] - a[1]).abs() < 9.0, "{} anchor height", h.id);
            }
        }
        let mut seen: Vec<String> = xs.iter().map(|s| plan(&s.id).graph).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), xs.len());
    }

    fn bearing(from: [f32; 3], to: [f32; 2], toward: bool) -> f32 {
        let d: [f32; 2] = if toward { [to[0] - from[0], to[1] - from[2]] } else { to };
        d[1].atan2(d[0]).to_degrees()
    }

    #[test]
    fn the_rocks_come_in_from_the_volcano() {
        let sel: Selection = storms_sel();
        for h in storms(&sel) {
            let HazardKind::FireballStorm { area, manager, volcano, .. } = &h.kind else { panic!() };
            let dir: &str = h.dir_of(&h.maps[0]);
            let far: bool = dir == "HyruleField" || dir == "HyruleCastle";
            let want: f32 = bearing(*area, *volcano, far);
            let got: f32 = bearing(*area, [manager[0] - area[0], manager[2] - area[2]], false);
            let off: f32 = ((got - want + 540.0) % 360.0 - 180.0).abs();
            assert!(off <= 30.0, "{} thrower is {off} degrees off the volcano bearing", h.id);
        }
    }

    #[test]
    fn the_slug_marks_the_centre_and_stands_clear_of_the_anchors() {
        let sel: Selection = storms_sel();
        for h in storms(&sel) {
            let HazardKind::FireballStorm { area, anchors, slug, .. } = &h.kind else { panic!() };
            if let Some(at) = *slug {
                assert!(near(at, *area) < 1.0, "{}", h.id);
                for a in anchors {
                    assert!(near(*a, at) >= 8.0, "{} anchor {a:?} is too close to the slug", h.id);
                }
            }
        }
    }

    #[test]
    fn each_spot_is_linked_only_to_its_own_pieces() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let sel: Selection = storms_sel();
        let xs: Vec<&Hazard> = storms(&sel);
        let all: Vec<Out> = stage(&mut rf, &none, &sel, SM::Off).unwrap();
        let mut ids: Vec<String> = Vec::new();
        for s in &xs {
            let p: Plan = plan(&s.id);
            ids.push(p.module.clone());
            ids.push(p.manager.clone());
            ids.push(p.area.clone());
            ids.push(p.graph.clone());
        }
        let n: usize = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n, "two spots share a module, graph, manager or area id");
        for o in all.iter().filter(|o| o.path.starts_with("Banc/")) {
            let now: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let acts: &[Node] = now.root.get("Actors").unwrap().as_arr().unwrap();
            let gs: &[Node] = now.root.get("AiGroups").unwrap().as_arr().unwrap();
            let mine: Vec<&Hazard> = xs.iter().copied().filter(|s| s.maps.iter().any(|m| s.banc_file(m, "Static") == o.path)).collect();
            let mut claimed: Vec<u64> = Vec::new();
            for s in mine {
                let HazardKind::FireballStorm { area, size, manager, anchors, .. } = &s.kind else { panic!() };
                let p: Plan = plan(&s.id);
                let g: &Node = gs.iter().find(|g| text(g, "Logic") == p.module).unwrap();
                let refs: &[Node] = g.get("References").unwrap().as_arr().unwrap();
                assert_eq!(text(&refs[0], "Id"), p.manager);
                assert_eq!(text(&refs[1], "Id"), p.area);
                let m: &Node = acts.iter().find(|a| a.get("Hash") == refs[0].get("Reference")).unwrap();
                let b: &Node = acts.iter().find(|a| a.get("Hash") == refs[1].get("Reference")).unwrap();
                assert_eq!(text(m, "Gyaml"), MANAGER);
                assert_eq!(vec3(m, "Translate"), Some(*manager));
                assert_eq!(text(b, "Gyaml"), AREA);
                assert_eq!(vec3(b, "Translate"), Some(*area));
                assert_eq!(vec3(b, "Scale"), Some(*size));
                let links: &[Node] = m.get("Links").unwrap().as_arr().unwrap();
                assert_eq!(links.len(), anchors.len());
                let mut got: Vec<[f32; 3]> = Vec::new();
                for l in links {
                    assert_eq!(l.get("Src"), m.get("Hash"));
                    let t: &Node = acts.iter().find(|a| a.get("Hash") == l.get("Dst")).unwrap();
                    assert_eq!(text(t, "Gyaml"), ANCHOR);
                    let h: u64 = hash_of(t).unwrap();
                    assert!(!claimed.contains(&h), "{} shares an anchor with another spot", s.id);
                    claimed.push(h);
                    got.push(vec3(t, "Translate").unwrap());
                }
                for a in anchors {
                    assert!(got.contains(a), "{} lost anchor {a:?}", s.id);
                }
                let g_out: &Out = all.iter().find(|x| x.path == p.graph).unwrap();
                let a: Ainb = Ainb::parse(&g_out.z).unwrap();
                assert!((0..a.els.len()).any(|i| a.prop_str(i, NAME) == Some(p.manager.as_str())));
                assert!((0..a.els.len()).any(|i| a.prop_str(i, NAME) == Some(p.area.as_str())));
                for other in xs.iter().filter(|x| x.id != s.id) {
                    let q: Plan = plan(&other.id);
                    assert!(!(0..a.els.len()).any(|i| a.prop_str(i, NAME) == Some(q.manager.as_str()) || a.prop_str(i, NAME) == Some(q.area.as_str())), "{} graph mentions {}", s.id, other.id);
                }
            }
        }
    }

    #[test]
    fn the_storm_graph_wires_the_area_to_the_manager() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let rf: Romfs = Romfs::open(&root).unwrap();
        let raw: Vec<u8> = rf.read(SOURCE).unwrap();
        let was: Ainb = Ainb::parse(&raw).unwrap();
        let sel: Selection = storms_sel();
        for s in storms(&sel) {
            let o: Out = graph(&raw, &s.id).unwrap();
            let a: Ainb = Ainb::parse(&o.z).unwrap();
            assert_eq!(a.els.len(), was.els.len() + 5);
            assert!(audit(&a).is_empty());
            let p: Plan = plan(&s.id);
            let m: usize = (0..a.els.len()).find(|&i| a.prop_str(i, NAME) == Some(p.manager.as_str())).unwrap();
            assert_eq!(a.el_name(m), NODE);
            let areas: Vec<usize> = (0..a.els.len()).filter(|&i| a.prop_str(i, NAME) == Some(p.area.as_str())).collect();
            assert_eq!(areas.len(), 1);
            assert_eq!(a.el_name(areas[0]), AREA_NODE);
            let ws: Vec<usize> = a.find_els(WEATHER_NODE);
            assert_eq!(ws.len(), 1);
            let w: usize = ws[0];
            assert_eq!(a.in_str(w, "WeatherResName"), Some(ASH_WEATHER));
            let boot_idx: usize = a.find_in(w, BOOL, "BootUp").unwrap();
            let inside_idx: usize = a.find_els(AND_NODE).into_iter().last().unwrap();
            assert_eq!(a.input(BOOL, boot_idx).unwrap().src, inside_idx as i16);
            assert_eq!(a.input(BOOL, boot_idx).unwrap().plug, 1);
            assert_eq!(a.write().unwrap(), o.z);
            assert_eq!(graph(&raw, &s.id).unwrap().z, o.z);
        }
    }

    #[test]
    fn the_game_maps_take_the_storms_and_the_eruption_is_untouched() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let sel: Selection = storms_sel();
        let xs: Vec<&Hazard> = storms(&sel);
        let all: Vec<Out> = stage(&mut rf, &none, &sel, SM::Off).unwrap();
        let (graphs, maps): (Vec<Out>, Vec<Out>) = all.into_iter().partition(|o| o.path.ends_with(".ainb"));
        assert_eq!(graphs.len(), xs.len());
        assert!(maps.iter().all(|o| !o.path.contains("DeathMountain")));
        for o in &maps {
            let was: Byml = rf.read_byml(&o.path).unwrap();
            let now: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            let here: Vec<&Hazard> = xs.iter().copied().filter(|s| s.maps.iter().any(|m| s.banc_file(m, "Static") == o.path)).collect();
            let old: &[Node] = was.root.get("Actors").unwrap().as_arr().unwrap();
            let new: &[Node] = now.root.get("Actors").unwrap().as_arr().unwrap();
            let added: usize = here.iter().map(|s| added_count(s)).sum();
            assert_eq!(new.len(), old.len() + added, "{}", o.path);
            let calm = |n: &Node| text(n, "Gyaml") == CLOUD;
            let red: usize = old.iter().filter(|n| calm(n) && n.get("Presence").is_none()).count();
            assert_eq!(red, ERUPT.iter().filter(|m| o.path.ends_with(&format!("/{m}_Static.bcett.byml.zs"))).count(), "{}", o.path);
            let mut hs: Vec<u64> = new.iter().filter_map(hash_of).collect();
            let n: usize = hs.len();
            hs.sort();
            hs.dedup();
            assert_eq!(hs.len(), n, "no hash is used twice in {}", o.path);
            let gs: &[Node] = now.root.get("AiGroups").unwrap().as_arr().unwrap();
            assert!(gs.windows(2).all(|w| hash_of(&w[0]) < hash_of(&w[1])));
            assert_eq!(gs.len(), was.root.get("AiGroups").unwrap().as_arr().unwrap().len() + here.len());
        }
        let trail: Byml = rf.read_byml("Banc/DeathMountainTrail/DeathMountainTrail_Child_Static.bcett.byml.zs").unwrap();
        assert_eq!(describe(&trail).len(), 5);
    }

    #[test]
    fn the_setting_off_writes_nothing_and_dmt_logic_stays_vanilla() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let off: Vec<Out> = crate::difficulty::stage(&mut rf, &crate::difficulty::Opts::default(), &none, "seed").unwrap();
        assert!(off.is_empty());
        let empty_sel: Selection = select(data().unwrap(), 0, "seed");
        assert!(stage(&mut rf, &none, &empty_sel, SM::Off).unwrap().is_empty());
        let full: Vec<Out> = crate::difficulty::stage(&mut rf, &crate::difficulty::Opts { extra_hazards: 100, ..crate::difficulty::Opts::default() }, &none, "seed").unwrap();
        assert!(full.iter().all(|o| !o.path.ends_with(".logic.module.ainb") || !o.path.contains("DeathMountainTrail")));
    }

    fn slugs(rf: &mut Romfs, sel: &Selection, souls: SM) -> Vec<(String, Option<Node>)> {
        let mut out: Vec<(String, Option<Node>)> = Vec::new();
        for o in stage(rf, &none, sel, souls).unwrap().into_iter().filter(|o| !o.path.ends_with(".ainb")) {
            let was: Vec<u64> = rf.read_byml(&o.path).unwrap().root.get("Actors").unwrap().as_arr().unwrap().iter().filter_map(hash_of).collect();
            let now: Byml = Byml::parse(&rf.zs.decompress(&o.z).unwrap()).unwrap();
            for a in now.root.get("Actors").unwrap().as_arr().unwrap().iter().filter(|a| text(a, "Gyaml") == SLUG && hash_of(a).is_some_and(|h| !was.contains(&h))) {
                out.push((o.path.clone(), a.get(PK).cloned()));
            }
        }
        out
    }

    #[test]
    fn feat_with_enemy_souls_every_storm_slug_waits_for_its_soul() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let sel: Selection = storms_sel();
        let want: usize = storms(&sel).iter().filter(|h| matches!(h.kind, HazardKind::FireballStorm { slug: Some(_), .. })).map(|h| h.maps.len()).sum();
        let off: Vec<(String, Option<Node>)> = slugs(&mut rf, &sel, SM::Off);
        assert_eq!(off.len(), want);
        assert!(off.iter().all(|(_, p)| p.is_none()), "souls off: {off:?}");
        let en: Vec<(String, Option<Node>)> = slugs(&mut rf, &sel, SM::Enemies);
        assert_eq!(en.len(), want);
        for (f, p) in &en {
            assert_eq!(p.as_ref(), Some(&pr("Ootrr_EnemySoul_Torch_Slug")), "{f}");
        }
        let rg: Vec<(String, Option<Node>)> = slugs(&mut rf, &sel, SM::Regional);
        assert_eq!(rg.len(), want);
        for (f, p) in &rg {
            let b: &crate::boss_souls::Boss = crate::enemy_souls::souls::region_for_map(f.strip_prefix("Banc/").unwrap()).unwrap();
            assert_eq!(p.as_ref(), Some(&pr(b.flag)), "{f}");
        }
    }

    #[test]
    fn feat_by_region_a_storm_in_a_map_with_no_region_soul_brings_no_slug() {
        let Some(root) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let sel: Selection = storms_sel();
        let base: &Hazard = storms(&sel).into_iter().find(|h| matches!(h.kind, HazardKind::FireballStorm { slug: Some(_), .. })).unwrap();
        let mut h: Hazard = base.clone();
        h.dir = Some("Nowhere".to_string());
        let raw: Vec<u8> = rf.read_zs(&base.banc_file(&base.maps[0], "Static")).unwrap();
        let want: usize = added_count(&h);
        let count = |souls: SM| -> (usize, usize) {
            let mut y: Byml = Byml::parse(&raw).unwrap();
            let before: usize = y.root.get("Actors").unwrap().as_arr().unwrap().len();
            let n: usize = place(&mut y, &[&raw], &h, "Nowhere", souls).unwrap();
            (y.root.get("Actors").unwrap().as_arr().unwrap().len() - before, n)
        };
        assert_eq!(count(SM::Enemies), (want, want));
        assert_eq!(count(SM::Regional), (want - 1, want - 1));
    }
}
