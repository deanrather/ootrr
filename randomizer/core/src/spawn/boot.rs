//! Boots a new save at its rolled start, with no stop in Link's house.
//!
//! A new game is started by the sequence graph Sequence/Opening.module.ainb. Its map change
//! (the ChangeBanc.module call) loads the map named by `FirstBancParam`, a value the root
//! graph hands down through the title graphs, and puts Link at that map's own start, his bed.
//! The same call can put him at a named arrival of the map instead, the way a map change from
//! an event does (Sequence/ChangeBancOnEvent.module.ainb): `IsOverrideTraverseBasePos` on and
//! `OverrideTraverseStartPosName` set. The loader looks the name up in the arrival table
//! (Sequence/OnLoadBancParam.module.ainb, SeqQueryStartPosByName).
//!
//! So a rolled start writes its map into the root graph's value, and into the stand-in value
//! each graph on the way down carries for it, and its arrival into the opening's map change.
//!
//! An input's flag 0x1000000 marks a value left at the module's default: every other value in
//! the game's graphs is written without it, so a changed value drops it.

use crate::ainb::{audit, Ainb, Input};
use crate::error::{Error as E, Res};
use crate::romfs::Romfs;
use crate::spawn::pool::Leg;
use crate::staging::Out;

pub const OPENING: &str = "Sequence/Opening.module.ainb";
pub const CHANGE: &str = "ChangeBanc.module";
/// Each graph the first map passes through: its file, the module call that takes the map and
/// the input that holds it.
pub const CHAIN: [(&str, &str, &str); 4] = [
    ("Sequence/FormalSequence.root.ainb", "Title.module", "FirstBancParam"),
    ("Sequence/Title.module.ainb", "NormalTitle.module", "FirstBancParam"),
    ("Sequence/NormalTitle.module.ainb", "Opening.module", "FirstBancParam"),
    (OPENING, CHANGE, "BancParam"),
];
pub const HOME: &str = "KokiriForest_Child";
pub const BY_NAME: &str = "IsOverrideTraverseBasePos";
pub const NAME: &str = "OverrideTraverseStartPosName";
pub const DEFAULT: u32 = 0x0100_0000;
const BOOL: usize = 1;
const STR: usize = 3;

/// The name a graph loads a map by.
pub fn param(map: &str) -> String {
    format!("Work/Banc/GameBancParam/{map}.game__banc__GameBancParam.gyml")
}

/// The game file behind [`param`].
pub fn file(map: &str) -> String {
    format!("Banc/GameBancParam/{map}.game__banc__GameBancParam.bgyml")
}

fn call(a: &Ainb, module: &str) -> Res<usize> {
    match a.find_els(module).as_slice() {
        [i] => Ok(*i),
        v => Err(E::Msg(format!("start location: expected one {module} call in the graph, found {}", v.len()))),
    }
}

fn input(a: &Ainb, el: usize, k: usize, name: &str) -> Res<(usize, Input)> {
    let g: usize = a.find_in(el, k, name).ok_or_else(|| E::Msg(format!("start location: the call has no input {name}")))?;
    let x: Input = a.input(k, g).ok_or(E::Format("start location: bad input record"))?;
    Ok((g, x))
}

/// Writes a value the graph holds itself. A value that comes from another node keeps its link
/// and only its stand-in changes.
fn set(a: &mut Ainb, k: usize, g: usize, x: &Input, v: [u8; 4]) -> Res<()> {
    a.set_in_val(k, g, &v)?;
    if x.src == -1 {
        a.set_in_flags(k, g, x.flags & !DEFAULT)?;
    }
    Ok(())
}

fn set_map(a: &mut Ainb, module: &str, name: &str, map: &str) -> Res<usize> {
    let el: usize = call(a, module)?;
    let (g, x): (usize, Input) = input(a, el, STR, name)?;
    let old: &str = a.s(u32::from_le_bytes([x.val[0], x.val[1], x.val[2], x.val[3]]));
    if old != param(HOME) {
        return Err(E::Msg(format!("start location: {module} starts a new game at {old}, not in Kokiri Forest as the game ships it")));
    }
    let o: u32 = a.pool.add(&param(map));
    set(a, STR, g, &x, o.to_le_bytes())?;
    Ok(el)
}

fn finish(a: &Ainb) -> Res<Vec<u8>> {
    let bad: Vec<String> = audit(a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("start location: an edited graph fails its audit: {}", bad.join("; "))));
    }
    a.write()
}

/// One graph of [`CHAIN`] with the new first map.
pub fn patch_map(raw: &[u8], module: &str, name: &str, map: &str) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    set_map(&mut a, module, name, map)?;
    finish(&a)
}

/// The opening graph: the new first map, and Link put at the named arrival instead of his bed.
pub fn patch_opening(raw: &[u8], to: Leg) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    let (_, module, name): (&str, &str, &str) = CHAIN[3];
    let el: usize = set_map(&mut a, module, name, to.0)?;
    let (g, x): (usize, Input) = input(&a, el, BOOL, BY_NAME)?;
    let (h, y): (usize, Input) = input(&a, el, STR, NAME)?;
    if x.src != -1 || y.src != -1 || x.val != [0; 4] || !a.s(u32::from_le_bytes([y.val[0], y.val[1], y.val[2], y.val[3]])).is_empty() {
        return Err(E::Format("start location: the opening already places Link somewhere"));
    }
    set(&mut a, BOOL, g, &x, 1u32.to_le_bytes())?;
    let o: u32 = a.pool.add(to.1);
    set(&mut a, STR, h, &y, o.to_le_bytes())?;
    finish(&a)
}

pub fn stage(rf: &mut Romfs, to: Leg) -> Res<Vec<Out>> {
    // A map the game has no file for would leave a new save on a black screen.
    if rf.read(&file(to.0)).is_err() {
        return Err(E::Msg(format!("start location: the game has no map file for {}", to.0)));
    }
    let mut outs: Vec<Out> = Vec::new();
    for (path, module, name) in CHAIN {
        let raw: Vec<u8> = rf.read(path)?;
        let out: Vec<u8> = if path == OPENING { patch_opening(&raw, to)? } else { patch_map(&raw, module, name, to.0)? };
        outs.push(Out { path: path.to_string(), old: raw.len(), new: out.len(), z: out });
    }
    Ok(outs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::show::show;
    use crate::spawn::pool::SPOTS;

    fn game() -> Option<Romfs> {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        if !root.is_dir() {
            eprintln!("skipped: no romfs at {}, set OOTRR_ROMFS", root.display());
            return None;
        }
        Some(Romfs::open(&root).unwrap())
    }

    /// The lines of the graph listing that differ, new side, without the size line on top.
    fn changed(before: &[u8], after: &[u8]) -> Vec<String> {
        let a: String = show(&Ainb::parse(before).unwrap());
        let b: String = show(&Ainb::parse(after).unwrap());
        assert_eq!(a.lines().count(), b.lines().count(), "no element, input or link is added or dropped");
        a.lines().zip(b.lines()).skip(1).filter(|(x, y)| x != y).map(|(_, y)| y.trim().to_string()).collect()
    }

    #[test]
    fn map_names_follow_the_games_own_form() {
        assert_eq!(param(HOME), "Work/Banc/GameBancParam/KokiriForest_Child.game__banc__GameBancParam.gyml");
        assert_eq!(file("ZoraDomain_Child"), "Banc/GameBancParam/ZoraDomain_Child.game__banc__GameBancParam.bgyml");
    }

    #[test]
    fn the_four_graphs_take_the_map_and_only_the_opening_takes_the_arrival() {
        let Some(mut rf) = game() else { return };
        let to: Leg = ("DeathMountainCrater_Child", "Crater_MountainTrailSide");
        let outs: Vec<Out> = stage(&mut rf, to).unwrap();
        assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), CHAIN.iter().map(|c| c.0).collect::<Vec<&str>>());
        let map: String = param(to.0);
        for (o, (path, _, name)) in outs.iter().zip(CHAIN) {
            let raw: Vec<u8> = rf.read(path).unwrap();
            assert_eq!((o.old, o.new), (raw.len(), o.z.len()));
            // The graph reads back whole and writes the same bytes again.
            assert_eq!(Ainb::parse(&o.z).unwrap().write().unwrap(), o.z);
            let diff: Vec<String> = changed(&raw, &o.z);
            let linked: bool = path != CHAIN[0].0;
            let first: &String = diff.iter().find(|l| l.starts_with(&format!("in str {name} = "))).unwrap_or_else(|| panic!("{path}: {diff:?}"));
            assert!(first.starts_with(&format!("in str {name} = {map:?}")), "{path}: {first}");
            // The root holds the value itself; the graphs below take it from their own input.
            assert_eq!(first.contains(" from "), linked, "{path}: {first}");
            assert!(first.ends_with(if linked { "flags 0x0" } else { "flags 0x800000" }), "{path}: {first}");
            if path == OPENING {
                assert_eq!(diff.len(), 3, "{path}: {diff:?}");
                for want in [format!("in bool {BY_NAME} = true flags 0x800000"), format!("in str {NAME} = {:?} flags 0x800000", to.1)] {
                    assert!(diff.contains(&want), "{path}: {want} not in {diff:?}");
                }
            } else {
                assert_eq!(diff.len(), 1, "{path}: {diff:?}");
            }
            assert!(patch_map(&o.z, CHAIN.iter().find(|c| c.0 == path).unwrap().1, name, to.0).is_err(), "{path}: a second run is refused");
        }
        assert!(stage(&mut rf, ("NoSuchMap_Child", "Entrance")).is_err());
    }

    #[test]
    fn the_opening_is_the_only_place_the_game_names_its_first_map() {
        let Some(rf) = game() else { return };
        // Every sequence graph that holds the Kokiri Forest map name is one of the four.
        let mut holders: Vec<String> = Vec::new();
        for f in rf.list("Sequence").unwrap() {
            let raw: Vec<u8> = rf.read(&f).unwrap();
            let p: String = param(HOME);
            if raw.windows(p.len()).any(|w| w == p.as_bytes()) {
                holders.push(f);
            }
        }
        holders.sort();
        let mut want: Vec<String> = CHAIN.iter().map(|c| c.0.to_string()).collect();
        want.sort();
        assert_eq!(holders, want);
    }

    #[test]
    fn every_child_start_has_a_map_file_and_reads_like_an_event_map_change() {
        let Some(rf) = game() else { return };
        for s in SPOTS.iter() {
            let Some((map, _)) = s.child else { continue };
            assert!(rf.read(&file(map)).is_ok(), "{}: no map file for {map}", s.id);
        }
        // A map change from an event sets the same two inputs the opening now sets.
        let a: Ainb = Ainb::parse(&rf.read("Sequence/ChangeBancOnEvent.module.ainb").unwrap()).unwrap();
        let el: usize = call(&a, CHANGE).unwrap();
        let (_, x): (usize, Input) = input(&a, el, BOOL, BY_NAME).unwrap();
        assert_eq!((x.val.as_slice(), x.flags, x.src), ([1u8, 0, 0, 0].as_slice(), 0x80_0000, -1));
        assert!(input(&a, el, STR, NAME).is_ok());
        // The loader looks a named arrival up only when the name is given.
        let l: String = show(&Ainb::parse(&rf.read("Sequence/OnLoadBancParam.module.ainb").unwrap()).unwrap());
        assert!(l.contains("SeqQueryStartPosByName"));
    }
}
