//! Gold twins of shuffled breakables.
//!
//! A breakable's content is a field of its placement, and the game saves one bit for it, "broken",
//! which it clears for the whole area so the pot comes back with the same content. A shuffled
//! breakable therefore becomes three actors on the same spot:
//! - a gold twin (its own actor class with a recoloured texture) that always respawns,
//! - the shuffled item as a pickup that the scene logic creates once the twin is broken,
//! - the game's own actor, untouched, with its own content and its own refill.
//!
//! A saved flag per location decides what is placed: the twin and the pickup while it is off, the
//! game's actor once it is on. The scene logic sets the flag from the pickup's `Dead` output,
//! which is how the game itself notices that placed pickups were taken. The child and the adult
//! copy of a location read the same flag, so the item is given once.
//!
//! An item left behind is not lost: the twin is set up like the `_Respawn` pots of the game, which
//! save nothing when they break, so it is whole again on the next load until the flag is on.

pub mod chest;
pub mod finish;
pub mod logic;
pub mod look;
pub mod pack;
pub mod place;
pub mod steer;
#[cfg(test)]
mod whole;

use std::collections::BTreeSet as BS;
use std::path::Path as P;

use crate::error::Res;
use crate::murmur::murmur3_32;
use crate::romfs::Romfs;
use crate::staging::Out;

pub const KEY: &str = "_Key";
pub const JUNK: &str = "_Junk";
pub const FLAG_HEAD: &str = "RandoBrk.";
pub const SEED: &str = "ootrr gold twin";
pub const SCENE_SALT: u64 = 0x4252_4b00_0000_0000;
pub const HIVE: &str = "Obj_Kokiri_Beehive_A_01";
/// How far above the breakable's base its revealed pickup stands, in metres.
pub const LIFT: f32 = 0.5;
/// The middle of the floor of the Kakariko hole that holds every shuffled beehive: the plants and
/// the anchors of the hole all stand at this height, in each version of the village.
pub const HOLE: [f32; 3] = [-6.13, 83.188, 66.73];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Skin {
    pub dye: [u8; 3],
    pub greys: &'static [(&'static str, u8)],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Debris {
    pub param: &'static str,
    pub fmdb: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub from: &'static str,
    pub project: &'static str,
    pub fmdb: &'static str,
    pub albs: &'static [&'static str],
    pub key: Skin,
    pub junk: Skin,
    pub debris: Option<Debris>,
}

const fn dyed(dye: [u8; 3]) -> Skin {
    Skin { dye, greys: &[] }
}

const fn pot(from: &'static str, albs: &'static [&'static str], fmdb: &'static str) -> Kind {
    Kind { from, project: "Obj_Pot_A", fmdb: from, albs, key: dyed([232, 158, 18]), junk: dyed([112, 74, 46]), debris: Some(Debris { param: from, fmdb }) }
}

const BUSH_DEBRIS: Debris = Debris { param: "Obj_Plant_Grass_A_01", fmdb: "Obj_Plant_Grass_A_02_fracture" };

const fn bush(from: &'static str) -> Kind {
    Kind { from, project: "Obj_Plant_A", fmdb: "Obj_Plant_Grass_A_02", albs: &["Plant_LiftGrass_A_02_Alb", "Obj_Plant_A_BillBoard_Alb"], key: dyed([236, 162, 22]), junk: dyed([134, 92, 52]), debris: Some(BUSH_DEBRIS) }
}

const CRATE_KEY: [u8; 3] = [255, 196, 38];
const CRATE_JUNK: [u8; 3] = [170, 176, 186];
const CRATE_DEBRIS: Debris = Debris { param: "Obj_BrokenBox_A_01", fmdb: "Obj_BrokenBox_A_04_fracture" };

pub const KINDS: [Kind; 14] = [
    pot("Obj_Pot_A_01", &["Rock_Pot_A_Alb"], "Obj_Pot_A_fracture"),
    pot("Obj_Pot_A_02", &["Rock_Pot_A_02_Alb"], "Obj_Pot_A_02_fracture"),
    pot("Obj_Pot_A_03", &["Rock_Pot_A_03_Alb"], "Obj_Pot_A_03_fracture"),
    pot("Obj_Pot_A_04", &["Rock_Pot_A_04_Alb"], "Obj_Pot_A_04_fracture"),
    pot("Obj_Pot_A_05", &["Rock_Pot_A_05_Alb"], "Obj_Pot_A_05_fracture"),
    pot("Obj_Pot_A_06", &["Rock_Pot_A_06_Alb"], "Obj_Pot_A_06_fracture"),
    pot("Obj_Pot_A_07", &["Rock_Pot_A_07_Alb"], "Obj_Pot_A_07_fracture"),
    pot("Obj_Pot_A_08", &["Rock_Pot_A_08_Alb"], "Obj_Pot_A_08_fracture"),
    Kind {
        from: "Obj_BrokenBox_A_01",
        project: "Obj_BrokenBox_A",
        fmdb: "Obj_BrokenBox_A_04",
        albs: &["Obj_BrokenBox_A_04_Alb"],
        key: Skin { dye: CRATE_KEY, greys: &[("Obj_BrokenBox_A_04_Mtl", 215), ("Obj_BrokenBox_A_04_Rgh", 58)] },
        junk: Skin { dye: CRATE_JUNK, greys: &[("Obj_BrokenBox_A_04_Mtl", 120), ("Obj_BrokenBox_A_04_Rgh", 120)] },
        debris: Some(CRATE_DEBRIS),
    },
    Kind {
        from: "Obj_BrokenBox_A_03",
        project: "Obj_BrokenBox_A",
        fmdb: "Obj_BrokenBox_A_03",
        albs: &["Stone_BrokenBox_A_Alb"],
        key: Skin { dye: CRATE_KEY, greys: &[("Stone_BrokenBox_A_Rgh", 58)] },
        junk: Skin { dye: CRATE_JUNK, greys: &[("Stone_BrokenBox_A_Rgh", 120)] },
        debris: Some(CRATE_DEBRIS),
    },
    Kind { from: HIVE, project: "Obj_Kokiri_Beehive_A", fmdb: HIVE, albs: &["Obj_HidingHole_Beehive_A_Alb"], key: dyed([232, 160, 20]), junk: dyed([204, 178, 124]), debris: Some(Debris { param: HIVE, fmdb: "Obj_Kokiri_Beehive_A_01_fracture" }) },
    Kind { from: "Obj_LiftRock_A_01", project: "Obj_Rock_A", fmdb: "Obj_LiftRock_A_01", albs: &["MT_Rock_LiftRock_A_01_Alb"], key: dyed([255, 196, 38]), junk: dyed([58, 96, 42]), debris: Some(Debris { param: "Obj_LiftRock_A_01", fmdb: "Obj_LiftRock_A_01_fracture" }) },
    bush("Obj_Plant_Grass_A_01"),
    bush(crate::pot_slice::rocks::TALL_GRASS),
];

const FLY: &str = "Animal_Butterfly";

pub static MOTH: Kind = Kind { from: FLY, project: FLY, fmdb: FLY, albs: &["Mt_Body_Animal_Butterfly_Alb"], key: dyed([166, 212, 158]), junk: dyed([98, 84, 118]), debris: None };

impl Kind {
    pub fn breaks(&self) -> bool {
        self.from != MOTH.from
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    pub kind: &'static Kind,
    pub key: bool,
}

impl Look {
    fn tail(&self) -> &'static str {
        if self.key { KEY } else { JUNK }
    }

    pub fn skin(&self) -> &'static Skin {
        if self.key { &self.kind.key } else { &self.kind.junk }
    }

    pub fn name(&self) -> String {
        format!("{}{}", self.kind.from, self.tail())
    }

    pub fn project(&self) -> String {
        format!("{}{}", self.kind.project, self.tail())
    }

    pub fn tex(&self, of: &str) -> String {
        let head: &str = if self.key { "Key" } else { "Jnk" };
        format!("{head}{}", of.get(head.len()..).unwrap_or(""))
    }

    pub fn textures(&self) -> impl Iterator<Item = &'static str> {
        self.kind.albs.iter().copied().chain(self.skin().greys.iter().map(|g| g.0))
    }

    pub fn debris(&self) -> Option<(Debris, Look)> {
        let debris: Debris = self.kind.debris?;
        let kind: &'static Kind = KINDS.iter().find(|k| k.project == self.kind.project && k.debris == Some(debris))?;
        Some((debris, Look { kind, key: self.key }))
    }
}

pub fn looks() -> impl Iterator<Item = Look> {
    KINDS.iter().chain([&MOTH]).flat_map(|kind| [true, false].map(|key| Look { kind, key }))
}

/// The twin class of an actor. A pot or grass that grows back on every visit gets the twin of its
/// plain class: the game's actor keeps growing back once the item is taken.
pub fn kind_of(gyaml: &str) -> Option<&'static Kind> {
    let g: &str = crate::pot_slice::data::plain(gyaml);
    KINDS.iter().find(|k| k.from == g)
}

/// The placement hash of the gold twin of the actor `h`. It depends on nothing but `h`, so the
/// tracker and the Archipelago client can watch the twin's saved row without the built files.
pub fn twin_hash(h: u64) -> u64 {
    let s: String = format!("{SEED} {h}");
    let b: &[u8] = s.as_bytes();
    let t: u64 = (u64::from(murmur3_32(b, 1)) << 32) | u64::from(murmur3_32(b, 2));
    if t == 0 { 1 } else { t }
}

/// The placement hash of the pickup the gold twin of `h` reveals. Like `twin_hash`, it depends on
/// nothing but `h`.
pub fn pick_hash(h: u64) -> u64 {
    let s: String = format!("{SEED} pickup {h}");
    let b: &[u8] = s.as_bytes();
    let t: u64 = (u64::from(murmur3_32(b, 1)) << 32) | u64::from(murmur3_32(b, 2));
    if t == 0 { 1 } else { t }
}

pub fn scene_key(h: u64) -> u64 {
    h ^ SCENE_SALT
}

/// Where the pickup of a twin stands, given the base of the breakable. A beehive hangs out of
/// reach, so its pickup stands on the floor of the hole below, half way to the middle of the
/// hole, which keeps it clear of the walls.
pub fn seat(k: &Kind, base: [f32; 3]) -> [f32; 3] {
    if k.from == HIVE {
        return [(base[0] + HOLE[0]) / 2.0, HOLE[1] + LIFT, (base[2] + HOLE[2]) / 2.0];
    }
    [base[0], base[1] + LIFT, base[2]]
}

/// The saved flag of a location, named after the smallest hash of its copies so that every copy
/// agrees on it.
pub fn flag_of(hashes: impl Iterator<Item = u64>) -> Option<String> {
    hashes.min().map(|h| format!("{FLAG_HEAD}{h:016x}"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    pub loc: String,
    pub hash: u64,
    pub twin: u64,
    /// The pickup the twin reveals.
    pub pick: u64,
    pub file: String,
    pub flag: String,
    pub look: Look,
    pub scene: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Plan {
    pub spots: Vec<Spot>,
    /// Hashes that keep the old behaviour: the game's actor holds the item and its row is made
    /// permanent, so it gives once and never returns.
    pub legacy: Vec<u64>,
    pub graphs: Vec<(String, Vec<u8>)>,
    /// Graphs of the scenes that get a copy with the twins of the breakables they steer. They are
    /// written late (`stage`), so that a copy keeps what the rest of the build changed.
    pub copies: Vec<steer::Copy>,
    pub paints: finish::Paints,
}

impl Plan {
    pub fn looks(&self) -> Vec<Look> {
        looks().filter(|l| self.spots.iter().any(|s| s.look == *l)).collect()
    }

    /// The revealed pickups, whose rows are permanent. The twins have no row, as they always respawn.
    pub fn picks(&self) -> Vec<u64> {
        let v: BS<u64> = self.spots.iter().map(|s| s.pick).collect();
        v.into_iter().collect()
    }

    pub fn flags(&self) -> Vec<String> {
        let v: BS<&str> = self.spots.iter().map(|s| s.flag.as_str()).collect();
        v.into_iter().map(|s| s.to_string()).collect()
    }

    /// The locations with at least one gold twin.
    pub fn locs(&self) -> BS<String> {
        self.spots.iter().map(|s| s.loc.clone()).collect()
    }

    pub fn legacy_rows(&self) -> Vec<u64> {
        let v: BS<u64> = self.legacy.iter().copied().collect();
        v.into_iter().collect()
    }

    pub fn note(&self) -> Option<String> {
        if self.spots.is_empty() {
            return None;
        }
        Some(format!(
            "{} breakables got a recoloured twin ({} in the key look, {} saved flags, {} logic groups): breaking it reveals the item, the twin returns until the item is taken, and after that the game's own actor is back with its own content. {} breakables keep the old behaviour and give once without returning.",
            self.spots.len(),
            self.spots.iter().filter(|s| s.look.key).count(),
            self.flags().len(),
            self.graphs.len() + self.copies.len(),
            self.legacy_rows().len()
        ))
    }
}

/// The new files of the twins: models and textures, actor packs, their table rows and the logic
/// graphs. The scene files and the saved rows are edited by the seed build itself.
pub fn stage(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, plan: &Plan) -> Res<()> {
    let looks: Vec<Look> = plan.looks();
    if looks.is_empty() {
        return Ok(());
    }
    look::stage_painted(rf, outs, &looks, &plan.paints)?;
    pack::stage(rf, work, outs, &looks)?;
    for (path, bytes) in &plan.graphs {
        outs.push(Out { path: path.clone(), old: 0, new: bytes.len(), z: bytes.clone() });
    }
    for c in &plan.copies {
        let local: std::path::PathBuf = c.from.split('/').fold(work.to_path_buf(), |a, s| a.join(s));
        let raw: Vec<u8> = if local.is_file() { std::fs::read(&local)? } else { rf.read(&c.from)? };
        let z: Vec<u8> = steer::build(&raw, &c.twins)?;
        outs.push(Out { path: c.path.clone(), old: 0, new: z.len(), z });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feat_each_look_has_its_own_names_and_its_textures_keep_their_length_and_their_end() {
        let mut names: BS<String> = BS::new();
        let mut from: std::collections::BTreeMap<String, &str> = std::collections::BTreeMap::new();
        for l in looks() {
            assert!(names.insert(l.name()), "{} is used twice", l.name());
            assert!(kind_of(&l.name()).is_none());
            assert_eq!(kind_of(l.kind.from), l.kind.breaks().then_some(l.kind));
            for t in l.textures() {
                let new: String = l.tex(t);
                assert_eq!((new.len(), &new[3..]), (t.len(), &t[3..]), "{t}");
                assert_eq!(*from.entry(new.clone()).or_insert(t), t, "{new} stands for two textures");
            }
        }
        assert_eq!(names.len(), 2 * (KINDS.len() + 1));
    }

    #[test]
    fn feat_every_breakable_look_has_debris_painted_by_one_look_of_its_own_model_project() {
        for l in looks() {
            let Some((d, owner)) = l.debris() else {
                assert!(!l.kind.breaks(), "{}", l.name());
                continue;
            };
            assert!(l.kind.breaks() && d.fmdb.ends_with("_fracture"), "{}", l.name());
            assert_eq!((owner.key, owner.kind.project, owner.kind.debris), (l.key, l.kind.project, Some(d)), "{}", l.name());
            assert_eq!(owner.debris(), Some((d, owner)), "{}", l.name());
            assert!(kind_of(d.param).is_some(), "{}", l.name());
        }
        let stone: Look = Look { kind: kind_of("Obj_BrokenBox_A_03").unwrap(), key: true };
        assert_eq!(stone.debris().unwrap().1.kind.from, "Obj_BrokenBox_A_01");
    }

    #[test]
    fn feat_the_looks_carry_the_approved_colours() {
        let of = |from: &str| -> [[u8; 3]; 2] { looks().filter(|l| l.kind.from == from).map(|l| l.skin().dye).collect::<Vec<[u8; 3]>>().try_into().unwrap() };
        for i in 1..=8 {
            assert_eq!(of(&format!("Obj_Pot_A_0{i}")), [[232, 158, 18], [112, 74, 46]]);
        }
        for (from, want) in [
            ("Obj_BrokenBox_A_01", [[255, 196, 38], [170, 176, 186]]),
            ("Obj_BrokenBox_A_03", [[255, 196, 38], [170, 176, 186]]),
            ("Obj_Plant_Grass_A_01", [[236, 162, 22], [134, 92, 52]]),
            ("Obj_Plant_Grass_A_03", [[236, 162, 22], [134, 92, 52]]),
            ("Obj_LiftRock_A_01", [[255, 196, 38], [58, 96, 42]]),
            (HIVE, [[232, 160, 20], [204, 178, 124]]),
            ("Animal_Butterfly", [[166, 212, 158], [98, 84, 118]]),
        ] {
            assert_eq!(of(from), want, "{from}");
        }
    }

    #[test]
    fn a_twin_hash_follows_only_the_actor_and_a_flag_only_the_smallest_copy() {
        assert_eq!(twin_hash(7), twin_hash(7));
        assert_ne!(twin_hash(7), twin_hash(8));
        assert_ne!(twin_hash(7), 7);
        assert!(pick_hash(7) != twin_hash(7) && pick_hash(7) != pick_hash(8));
        assert_eq!(seat(kind_of("Obj_Pot_A_01").unwrap(), [1.0, 2.0, 3.0]), [1.0, 2.0 + LIFT, 3.0]);
        let h: [f32; 3] = seat(kind_of(HIVE).unwrap(), [HOLE[0] + 2.0, HOLE[1] + 5.0, HOLE[2] - 4.0]);
        assert!((h[0] - HOLE[0] - 1.0).abs() < 1e-3 && h[1] == HOLE[1] + LIFT && (h[2] - HOLE[2] + 2.0).abs() < 1e-3, "{h:?}");
        assert_eq!(flag_of([9u64, 3, 5].into_iter()), flag_of([3u64, 9].into_iter()));
        assert_eq!(flag_of([255u64].into_iter()).as_deref(), Some("RandoBrk.00000000000000ff"));
        assert_eq!(flag_of(std::iter::empty()), None);
        let p: Plan = Plan::default();
        assert!(p.note().is_none() && p.looks().is_empty());
    }
}
