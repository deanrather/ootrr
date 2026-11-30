use std::collections::HashMap as Map;

use ootrr_core::byml::{Byml, Node};
use ootrr_core::error::{Error, Res};
use ootrr_core::sarc::{self, Entry};

use crate::files::Files;

const SHARED: &str = "Pack/ResidentCommon.pack.zs";
const PARENTS: usize = 12;
const PARTS: [&str; 18] = [
    "FallingFloor",
    "MoveFloor",
    "HangingFloor",
    "ElevatorLift",
    "ElevatorMirror",
    "_lift_",
    "DrawBridge",
    "SwitchShutter",
    "ShutterGate",
    "Broken",
    "SpikeWall",
    "GatePillar",
    "TwistRelief",
    "AirWall_HidingHoleCover",
    "ZeldaBarrier",
    "MeatRock",
    "GlassTruth",
    "RedIce",
];
const STARTS: [&str; 4] = ["Obj_Ice_", "Obj_LakeHrl_Ice_", "Obj_LonLon_Gate_", "Obj_Kokiri_Door_"];

const NO_STOP_LAYERS: [&str; 4] = ["NoHit", "Water", "CharacterSight", "CustomReceiver"];
const NO_STOP_HIT: [&str; 14] = [
    "NoHit",
    "FilterPlayer",
    "HitOnlyCameraBody",
    "HitOnlyCameraBodyAndSight",
    "HitOnlyCameraAlphaCtrlCheck",
    "HitOnlyCharacterSight",
    "HitOnlySmallObject",
    "HitOnlyObject",
    "ObjectAndSmallObject",
    "HitToWater",
    "HitOnlyGround",
    "HitOnlyGroundAndObject",
    "HitOnlyGroundAndObjectAndWater",
    "HitOnlyGroundAndObjectWithoutSmallObject",
];
const NO_STOP_SUB: [&str; 19] = [
    "NoHit",
    "HitOnlyAnimal",
    "HitOnlyBeam",
    "HitOnlyBomb",
    "HitOnlyCucco",
    "HitOnlyDodongo",
    "HitOnlyDungeonBossGohma",
    "HitOnlyElasticBody",
    "HitOnlyEnemy",
    "HitOnlyEnemyWithDedicatedAirWall",
    "HitOnlyHookshot",
    "HitOnlyHorse",
    "HitOnlyHorseAndPoe",
    "HitOnlyNavi",
    "HitOnlyNpc",
    "HitOnlyPlayerItem",
    "HitOnlyPlayerRagdollBody",
    "HitOnlyPoe",
    "HitOnlyRollingRock",
];

#[derive(Clone, Default)]
pub struct Actors {
    shared: Option<Vec<Entry>>,
    moves: Map<String, bool>,
    walls: Map<String, bool>,
}

fn text<'a>(n: &'a Node, k: &str) -> Option<&'a str> {
    n.get(k).and_then(Node::as_str).filter(|s| !s.is_empty())
}

fn named_mover(a: &str) -> bool {
    PARTS.iter().any(|p| a.contains(p)) || STARTS.iter().any(|p| a.starts_with(p))
}

fn door_logic(r: &str) -> bool {
    let n: &str = r.rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("");
    n.strip_prefix("ActorLogic").is_some_and(|x| x.contains("Door") || x.contains("Shutter") || x == "GanonCastleGate")
}

fn says_air_wall(s: &str) -> bool {
    s.to_lowercase().replace("air_wall", "airwall").contains("airwall")
}

fn stops_link(body: &Node) -> bool {
    let layer: bool = body.get("LayerEntity").and_then(Node::as_str).is_some_and(|l| !NO_STOP_LAYERS.contains(&l));
    let hit: bool = text(body, "EnableLayerHitMask").is_none_or(|m| !NO_STOP_HIT.contains(&m));
    layer && hit && text(body, "EnableSubLayerHitMask").is_none_or(|m| !NO_STOP_SUB.contains(&m))
}

fn preset_wall(shape: &Node) -> bool {
    let Node::Map(m) = shape else {
        return false;
    };
    m.iter()
        .filter_map(|(_, v)| v.as_arr())
        .flatten()
        .filter_map(|s| s.get("MaterialPresets").and_then(Node::as_arr))
        .flatten()
        .any(|p| p.as_str().is_some_and(|p| p.contains("AirWall")))
}

impl Actors {
    fn file(&mut self, fs: &mut Files, pack: &[Entry], path: &str, depth: usize) -> Res<Node> {
        if depth > PARENTS {
            return Err(Error::Msg(format!("{path}: more than {PARENTS} parents")));
        }
        let p: &str = path.strip_prefix('?').unwrap_or(path);
        let key: String = p.strip_prefix("Work/").unwrap_or(p).replace(".gyml", ".bgyml");
        let d: Node = match sarc::get(pack, &key) {
            Some(e) => Byml::view(&e.data)?,
            None => {
                if self.shared.is_none() {
                    let b: Vec<u8> = fs.read_zs(SHARED)?;
                    self.shared = Some(sarc::parse(&b)?);
                }
                let found: Option<&Entry> = self.shared.as_deref().and_then(|s| sarc::get(s, &key));
                Byml::view(&found.ok_or_else(|| Error::Msg(format!("no file {key} in the actor's pack or the shared one")))?.data)?
            }
        };
        let Some(parent) = d.get("$parent").and_then(Node::as_str).map(str::to_string) else {
            return Ok(d);
        };
        let mut out: Node = self.file(fs, pack, &parent, depth + 1)?;
        let Node::Map(own) = d else {
            return Err(Error::Format("an actor file is not a table"));
        };
        for (k, v) in own {
            match (out.get_mut(&k), v) {
                (Some(old @ Node::Map(_)), Node::Map(new)) if k == "Components" => {
                    for (j, w) in new {
                        old.set(&j, w);
                    }
                }
                (_, v) => {
                    out.set(&k, v);
                }
            }
        }
        Ok(out)
    }

    fn states_motion(&mut self, fs: &mut Files, pack: &[Entry], comp: Option<&Node>) -> Res<bool> {
        let Some(physics) = comp.and_then(|c| text(c, "PhysicsRef")) else {
            return Ok(false);
        };
        let physics: Node = self.file(fs, pack, physics, 0)?;
        let Some(set) = text(&physics, "ControllerSetPath") else {
            return Ok(false);
        };
        let set: Node = self.file(fs, pack, set, 0)?;
        for e in set.get("RigidBodyEntityNamePathAry").and_then(Node::as_arr).unwrap_or(&[]) {
            let p: &str = text(e, "FilePath").ok_or(Error::Format("a body has no file"))?;
            let body: Node = self.file(fs, pack, p, 0)?;
            if text(&body, "LayerEntity").is_some_and(|l| l.starts_with("Ground")) && body.get("MotionType").is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn door(&mut self, fs: &mut Files, pack: &[Entry], comp: Option<&Node>) -> Res<bool> {
        let Some(c) = comp else {
            return Ok(false);
        };
        if text(c, "ActorLogicNodeRef").is_some_and(door_logic) {
            return Ok(true);
        }
        match text(c, "GameParameterTableRef") {
            Some(t) => Ok(self.file(fs, pack, t, 0)?.get("Components").is_some_and(|c| c.get("DoorBaseParam").is_some())),
            None => Ok(false),
        }
    }

    fn judge(&mut self, fs: &mut Files, actor: &str) -> Res<bool> {
        let pack: Vec<Entry> = sarc::parse(&fs.read_zs(&format!("Pack/Actor/{actor}.pack.zs"))?)?;
        let top: Node = self.file(fs, &pack, &format!("Actor/{actor}.engine__actor__ActorParam.bgyml"), 0)?;
        let comp: Option<&Node> = top.get("Components");
        Ok(self.states_motion(fs, &pack, comp)? || self.door(fs, &pack, comp)?)
    }

    fn wall_of(&mut self, fs: &mut Files, actor: &str) -> Res<bool> {
        let pack: Vec<Entry> = sarc::parse(&fs.read_zs(&format!("Pack/Actor/{actor}.pack.zs"))?)?;
        let top: Node = self.file(fs, &pack, &format!("Actor/{actor}.engine__actor__ActorParam.bgyml"), 0)?;
        let Some(comp) = top.get("Components") else {
            return Ok(false);
        };
        let logic: &str = text(comp, "ActorLogicNodeRef").and_then(|l| l.rsplit('/').next()).unwrap_or("");
        let named: bool = says_air_wall(actor) || says_air_wall(logic);
        let Some(physics) = text(comp, "PhysicsRef") else {
            return Ok(false);
        };
        let physics: Node = self.file(fs, &pack, physics, 0)?;
        let Some(set) = text(&physics, "ControllerSetPath") else {
            return Ok(false);
        };
        let set: Node = self.file(fs, &pack, set, 0)?;
        let of = |k: &str| set.get(k).and_then(Node::as_arr).unwrap_or(&[]);
        let mut units: Vec<(String, String)> = Vec::new();
        for e in of("ControllerEntityNamePathAry") {
            let c: Node = self.file(fs, &pack, text(e, "FilePath").ok_or(Error::Format("a controller has no file"))?, 0)?;
            for u in c.get("RigidBodyControllerUnitAry").and_then(Node::as_arr).unwrap_or(&[]) {
                if let (Some(n), Some(s)) = (text(u, "Name"), text(u, "ShapeName")) {
                    units.push((n.to_string(), s.to_string()));
                }
            }
        }
        let mut any: bool = false;
        for e in of("RigidBodyEntityNamePathAry") {
            let body: Node = self.file(fs, &pack, text(e, "FilePath").ok_or(Error::Format("a body has no file"))?, 0)?;
            if !stops_link(&body) {
                continue;
            }
            let mut wall: bool = named || text(&body, "SubLayerEntity") == Some("AirWall");
            for s in of("ShapeNamePathAry") {
                let mine: bool = text(s, "Name").is_some_and(|n| text(&body, "ShapeName") == Some(n) || text(e, "Name") == Some(n) || units.iter().any(|u| u.1 == n && text(e, "Name") == Some(&u.0)));
                if let Some(p) = text(s, "FilePath").filter(|_| mine && !wall) {
                    wall = preset_wall(&self.file(fs, &pack, p, 0)?);
                }
            }
            if !wall {
                return Ok(false);
            }
            any = true;
        }
        Ok(any)
    }

    pub fn air_wall(&mut self, fs: &mut Files, actor: &str) -> bool {
        if let Some(w) = self.walls.get(actor) {
            return *w;
        }
        let w: bool = self.wall_of(fs, actor).unwrap_or_else(|_| says_air_wall(actor));
        self.walls.insert(actor.to_string(), w);
        w
    }

    pub fn may_move(&mut self, fs: &mut Files, actor: &str) -> bool {
        if let Some(m) = self.moves.get(actor) {
            return *m;
        }
        let m: bool = named_mover(actor) || self.judge(fs, actor).unwrap_or(true);
        self.moves.insert(actor.to_string(), m);
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_scenery_is_read_and_stays_fixed() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut fs: Files = Files::folder(std::path::Path::new(&root)).unwrap();
        let mut a: Actors = Actors::default();
        for n in ["Land_DeathMtTrail_Base_A_13", "Land_Deku_Ground_A_06", "Land_IvyClimbableAirWall_A_01"] {
            assert!(!a.judge(&mut fs, n).unwrap(), "{n}");
        }
    }

    #[test]
    fn an_invisible_wall_is_told_from_scenery() {
        assert!(says_air_wall("FldObj_AirWall_A") && says_air_wall("X_Air_Wall") && !says_air_wall("Obj_Wall_A"));
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut fs: Files = Files::folder(std::path::Path::new(&root)).unwrap();
        let mut a: Actors = Actors::default();
        assert!(a.wall_of(&mut fs, "Land_IvyClimbableAirWall_A_01").unwrap());
        assert!(!a.wall_of(&mut fs, "Land_Deku_Ground_A_06").unwrap());
    }

    #[test]
    fn movers_are_told_by_name_where_the_data_says_nothing() {
        for a in ["DgnObj_FallingFloor_A", "Obj_Ice_A_01", "Obj_LakeHrl_Ice_B", "DgnObj_RedIce", "Obj_Kokiri_Door_A"] {
            assert!(named_mover(a), "{a}");
        }
        for a in ["Obj_Wall_A", "Enemy_Obj_Ice_A", "Obj_Pot_A"] {
            assert!(!named_mover(a), "{a}");
        }
    }

    #[test]
    fn doors_are_told_by_their_logic() {
        for r in ["Work/Logic/ActorLogicDungeonDoor.x.gyml", "ActorLogicShutterA", "a/ActorLogicGanonCastleGate.b"] {
            assert!(door_logic(r), "{r}");
        }
        for r in ["ActorLogicSimpleActor", "Door/ActorLogicSimple.x", "ActorLogicGanonCastleGateB", "None"] {
            assert!(!door_logic(r), "{r}");
        }
    }
}
