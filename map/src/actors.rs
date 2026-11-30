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

#[derive(Clone, Default)]
pub struct Actors {
    shared: Option<Vec<Entry>>,
    moves: Map<String, bool>,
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
