//! The sign cutting puzzle in the Goron City grotto (HidingHole_Level_Hole_17, placed in both Goron
//! City scene files). Cutting the right three of its six signs makes one chest appear ("GC Sign
//! Correct Cut Chest", Rupees (50)); a wrong cut makes the other appear instead ("GC Sign Incorrect
//! Cut Chest", Rupees (5)) and the signs come back for another try. Each chest is created by its
//! Gimmick_TreasureBoxAppear_Magic module, whose Clear input is a saved flag; that flag also deletes
//! the module's appear event.
//!
//! The wrong chest is there from the start: its flag is written at new game, so both chests can
//! hold items and the correct one still needs the puzzle. The correct chest's request never reads
//! the wrong chest's saved flag (only this visit's wrong-cut flag, which a scene change clears).

pub const MODULE: &str = "Logic/HidingHole_Level_Hole_17_Prefab_e58a.logic.module.ainb";
/// Saved: the wrong chest has appeared.
pub const WRONG: &str = "GoronCity_secretHole_AppearTreasureBox_faild";
/// Saved: the correct chest has appeared.
pub const RIGHT: &str = "GoronCity_secretHole_AppearTreasureBox_clear";
pub const WRONG_CHEST: &str = "Gimmick_TreasureBoxAppear_Magic_bce2_509b";
pub const RIGHT_CHEST: &str = "Gimmick_TreasureBoxAppear_Magic_bce2_4730";

pub fn new_game() -> crate::start_state::Ops {
    crate::start_state::Ops { flags: vec![(WRONG.to_string(), true)], ..Default::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::Ainb;
    use crate::romfs::Romfs;
    use std::collections::BTreeSet;
    use std::path::PathBuf as PB;

    const BOOL: usize = 1;

    fn real() -> Option<PB> {
        let p: PB = ootrr_game::test_romfs::path();
        if p.join("Pack").join("ZsDic.pack.zs").is_file() {
            Some(p)
        } else {
            eprintln!("skipped, no RomFS dump at {} (set OOTRR_ROMFS)", p.display());
            None
        }
    }

    fn named(a: &Ainb, instance: &str) -> usize {
        (0..a.els.len()).find(|&i| a.prop_str(i, "InstanceName") == Some(instance)).unwrap()
    }

    /// Every element an input of `i` reads, followed back through the graph.
    fn sources(a: &Ainb, i: usize, input: Option<&str>, seen: &mut BTreeSet<usize>) {
        let ids: Vec<usize> = match input {
            Some(n) => a.find_in(i, BOOL, n).into_iter().collect(),
            None => a.input_ids(i, BOOL),
        };
        for g in ids {
            let Some(x) = a.input(BOOL, g) else { continue };
            let mut from: Vec<usize> = Vec::new();
            if x.src <= -100 {
                let b: usize = (-100 - x.src as i32) as usize;
                for j in b..b + x.plug.max(0) as usize {
                    if let Some((e, _)) = crate::door_open::multi_entry(a, j) {
                        from.push(e as usize);
                    }
                }
            } else if x.src >= 0 {
                from.push(x.src as usize);
            }
            for e in from {
                if seen.insert(e) {
                    sources(a, e, None, seen);
                }
            }
        }
    }

    fn reads(a: &Ainb, set: &BTreeSet<usize>, flag: &str) -> bool {
        set.iter().any(|&e| a.in_str(e, "GameDataNameBool") == Some(flag))
    }

    #[test]
    fn the_wrong_chest_stands_on_its_flag_and_the_right_one_never_reads_it() {
        let Some(root) = real() else {
            return;
        };
        let rf: Romfs = Romfs::open(&root).unwrap();
        let a: Ainb = Ainb::parse(&rf.read(MODULE).unwrap()).unwrap();
        let (wrong, right): (usize, usize) = (named(&a, WRONG_CHEST), named(&a, RIGHT_CHEST));
        let clear = |chest: usize| -> BTreeSet<usize> {
            let mut s: BTreeSet<usize> = BTreeSet::new();
            sources(&a, chest, Some("Clear"), &mut s);
            s
        };
        assert!(reads(&a, &clear(wrong), WRONG) && !reads(&a, &clear(wrong), RIGHT));
        assert!(reads(&a, &clear(right), RIGHT) && !reads(&a, &clear(right), WRONG));
        let mut ask: BTreeSet<usize> = BTreeSet::new();
        sources(&a, right, Some("EventRequestTrigger"), &mut ask);
        assert!(!reads(&a, &ask, WRONG), "the correct chest's request reads the saved wrong-cut flag");
        assert!(reads(&a, &ask, &format!("{WRONG}_InLocalScene")));
        let names: String = std::fs::read_to_string(PB::from(env!("CARGO_MANIFEST_DIR")).join("../../data/flags.json")).unwrap();
        let line: &str = names.lines().find(|l| l.contains(&format!("\"name\":\"{WRONG}\""))).unwrap();
        assert!(line.contains("\"save\":0"));
    }

    #[test]
    fn both_scene_files_place_the_puzzle_and_its_chests() {
        let Some(root) = real() else {
            return;
        };
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for f in ["Banc/GoronCity/GoronCity_Child_Static.bcett.byml.zs", "Banc/GoronCity/GoronCity_Adult_Static.bcett.byml.zs"] {
            let raw: Vec<u8> = rf.read_zs(f).unwrap();
            for needle in ["HidingHole_Level_Hole_17_Prefab_e58a", "10944569637726152230", "9159710900681116662"] {
                let s: String = String::from_utf8_lossy(&raw).into_owned();
                let hit: bool = s.contains(needle) || {
                    let h: u64 = needle.parse().unwrap_or(0);
                    h != 0 && raw.windows(8).any(|w| w == h.to_le_bytes())
                };
                assert!(hit, "{f} has no {needle}");
            }
        }
    }
}
