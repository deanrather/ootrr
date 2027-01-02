use std::collections::BTreeSet as BS;

use super::facts::query;
use crate::bfevfl::{Bf, Flow, Kind};
use crate::error::{Error, Res};
use crate::flow_ops::{act, action_of, chain, flag, item, next_of, set_next, NONE};
use crate::start_state::slot;

pub(super) const FLOW: &str = "Dm_SY_Ocarina";
const TAG: &str = "OOTRROcarinaSkip";
const GAME: &str = "GameSystemActor";
const MELODY: &str = "EventQueryMelodyTypeForNormal";
const WAIT: &str = "EventSystemActor.EventWait";
const SKIP: &str = "EventWaitFrameOrSkip";
const CLOSE: &str = "EventCloseMessageDialog";
const FADE: &str = "EventTriggerShortFadeOcarinaMelodyHandle";
const SONGS: [u32; 7] = [0, 1, 2, 3, 4, 5, 12];
const PLAYS: [(&str, usize); 3] = [("PlayOcarinaFree", 7), ("PlayOcarinaSequence", 7), ("PlayOcarinaSequence_NpcBeginningTalk", 6)];

pub(super) fn patch(b: &mut Bf) -> Res<()> {
    let f: &mut Flow = b.flows.iter_mut().find(|f| f.name == FLOW).ok_or(Error::Format("ocarina skip: Dm_SY_Ocarina has no flow"))?;
    for i in waits(f)? {
        convert(f, i)?;
    }
    Ok(())
}

fn waits(f: &Flow) -> Res<BS<u16>> {
    let mut all: BS<u16> = BS::new();
    for (entry, want) in PLAYS {
        let found: BS<u16> = waits_of(f, entry)?;
        if found.len() != want {
            return Err(Error::Msg(format!("ocarina skip: expected {want} song waits in {entry}, found {}", found.len())));
        }
        all.extend(found);
    }
    let want: usize = PLAYS.iter().map(|p| p.1).sum();
    if all.len() != want {
        return Err(Error::Msg(format!("ocarina skip: expected {want} song waits in {FLOW}, found {}", all.len())));
    }
    Ok(all)
}

fn waits_of(f: &Flow, entry: &str) -> Res<BS<u16>> {
    let main: u16 = f.entries.iter().find(|e| e.name == entry).map(|e| e.main).ok_or_else(|| Error::Msg(format!("ocarina skip: {FLOW} has no entry {entry}")))?;
    let mut found: BS<u16> = BS::new();
    for i in f.reach([main]) {
        let k: &Kind = &f.events[usize::from(i)].kind;
        if let Kind::Switch { cases, .. } = k
            && query(f, k) == MELODY
        {
            found.extend(cases.iter().filter(|c| SONGS.contains(&c.val) && is_wait(f, c.ev)).map(|c| c.ev));
        }
    }
    Ok(found)
}

fn is_wait(f: &Flow, i: u16) -> bool {
    f.events.get(usize::from(i)).and_then(|e| action_of(f, &e.kind)).is_some_and(|a| a == WAIT)
}

fn convert(f: &mut Flow, i: u16) -> Res<()> {
    let then: u16 = next_of(&f.events[usize::from(i)].kind).ok_or(Error::Format("ocarina skip: a song wait has no next event"))?;
    let close: Kind = act(f, GAME, CLOSE, vec![item("IsWaitEnd", flag(true))])?;
    let (player, fade): (u16, u16) = slot(f, GAME, FADE)?;
    let at: u16 = chain(f, TAG, vec![close, Kind::Action { next: NONE, actor: player, act: fade, params: None }], then)?;
    let (to, skip): (u16, u16) = slot(f, GAME, SKIP)?;
    let k: &mut Kind = &mut f.events[usize::from(i)].kind;
    if let Kind::Action { actor, act, .. } = k {
        (*actor, *act) = (to, skip);
    }
    set_next(k, at)
}

#[cfg(test)]
mod tests {
    use super::super::game_tests::{game, read};
    use super::*;
    use crate::bfevfl::{Event, Val};
    use crate::romfs::Romfs;
    use crate::staging::Out;
    use crate::teleport_dest::Dest;

    const SENSOR: &str = "RequestCreateConditionSensor";
    const LIGHTS: [&str; 2] = ["LightOff", "LightPaletteOff_NoCapture"];
    const WAITS: [(&str, i32, &str); 20] = [
        ("Event72", 180, "Event188"),
        ("Event103", 120, "Event188"),
        ("Event93", 250, "Event188"),
        ("Event51", 150, "Event188"),
        ("Event107", 120, "Event188"),
        ("Event106", 180, "Event188"),
        ("Event269", 80, "Event188"),
        ("Event436", 180, "Event193"),
        ("Event90", 210, "Event193"),
        ("Event437", 250, "Event193"),
        ("Event434", 150, "Event193"),
        ("Event439", 360, "Event320"),
        ("Event435", 180, "Event193"),
        ("Event267", 80, "Event193"),
        ("Event521", 180, "Event184"),
        ("Event523", 210, "Event184"),
        ("Event522", 250, "Event184"),
        ("Event520", 150, "Event184"),
        ("Event525", 270, "Event184"),
        ("Event524", 180, "Event184"),
    ];

    fn flow(b: &Bf) -> &Flow {
        b.flows.iter().find(|f| f.name == FLOW).unwrap()
    }

    fn named<'a>(f: &'a Flow, name: &str) -> &'a Event {
        f.events.iter().find(|e| e.name == name).unwrap()
    }

    fn next<'a>(f: &'a Flow, e: &Event) -> &'a Event {
        &f.events[usize::from(next_of(&e.kind).unwrap())]
    }

    fn aimed(k: &Kind, to: u16) -> Kind {
        let mut k: Kind = k.clone();
        set_next(&mut k, to).unwrap();
        k
    }

    fn assert_converted(was: &Flow, now: &Flow) {
        for (name, frames, then) in WAITS {
            let (old, wait): (&Event, &Event) = (named(was, name), named(now, name));
            assert_eq!(action_of(was, &old.kind).unwrap(), WAIT, "{name}");
            assert_eq!(action_of(now, &wait.kind).unwrap(), format!("{GAME}.{SKIP}"), "{name}");
            assert_eq!(wait.kind.params(), old.kind.params(), "{name}");
            assert_eq!(wait.kind.params().unwrap().get("Frames"), Some(&Val::Int(frames)), "{name}");
            let close: &Event = next(now, wait);
            let fade: &Event = next(now, close);
            assert_eq!(aimed(&close.kind, NONE), aimed(&named(was, "Event301").kind, NONE), "{name}");
            assert_eq!(aimed(&fade.kind, NONE), aimed(&named(was, "Event232").kind, NONE), "{name}");
            assert_eq!(next(now, fade).name, then, "{name}");
            assert_eq!(next(was, old).name, then, "{name}");
        }
        assert_eq!(now.events.len(), was.events.len() + 2 * WAITS.len());
        for (old, new) in was.events.iter().zip(&now.events).filter(|(e, _)| WAITS.iter().all(|w| w.0 != e.name)) {
            assert_eq!(old, new);
        }
        assert_eq!(was.entries, now.entries);
    }

    fn calls(f: &Flow, from: u16) -> BS<&str> {
        f.reach([from])
            .into_iter()
            .filter_map(|i| match &f.events[usize::from(i)].kind {
                Kind::Sub { entry, .. } => Some(entry.as_str()),
                _ => None,
            })
            .collect()
    }

    fn assert_effects(was: &Flow, now: &Flow) {
        let mut songs: usize = 0;
        for (i, e) in was.events.iter().enumerate().filter(|(_, e)| query(was, &e.kind) == MELODY) {
            let (Kind::Switch { cases: old, .. }, Kind::Switch { cases: new, .. }) = (&e.kind, &now.events[i].kind) else { panic!("{} is no switch", e.name) };
            for (a, b) in old.iter().zip(new) {
                let (before, after): (BS<&str>, BS<&str>) = (calls(was, a.ev), calls(now, b.ev));
                assert_eq!(before, after, "{} case {}", e.name, a.val);
                if WAITS.iter().any(|w| w.0 == was.events[usize::from(a.ev)].name) {
                    assert!(after.contains(SENSOR) && LIGHTS.iter().any(|l| after.contains(l)), "{} case {}: {after:?}", e.name, a.val);
                    songs += 1;
                }
            }
        }
        assert_eq!(songs, 24);
    }

    fn dests() -> Vec<Dest> {
        ["HyruleField_Child", "ZoraRiver_Child"]
            .iter()
            .enumerate()
            .map(|(i, b)| Dest { id: i.to_string(), banc: b.to_string(), pos: [1.0, 2.0, 3.0], yaw: 0.0, label: String::new(), kind: "chest".to_string() })
            .collect()
    }

    #[test]
    fn feat_the_twenty_song_waits_can_be_skipped_and_keep_their_frames_and_effects() {
        let Some(mut rf): Option<Romfs> = game() else {
            return;
        };
        let was: Bf = read(&mut rf, FLOW);
        let mut now: Bf = was.clone();
        patch(&mut now).unwrap();
        now.write_checked().unwrap();
        assert_converted(flow(&was), flow(&now));
        assert_effects(flow(&was), flow(&now));
    }

    #[test]
    fn feat_a_flow_without_its_twenty_song_waits_is_refused() {
        let Some(mut rf): Option<Romfs> = game() else {
            return;
        };
        let mut b: Bf = read(&mut rf, FLOW);
        let mut short: Bf = b.clone();
        let i: usize = flow(&short).events.iter().position(|e| e.name == "Event521").unwrap();
        short.flows[0].events[i].kind = Kind::Join { next: NONE };
        assert_eq!(patch(&mut short).unwrap_err().to_string(), "ocarina skip: expected 6 song waits in PlayOcarinaSequence_NpcBeginningTalk, found 5");
        patch(&mut b).unwrap();
        let once: Bf = b.clone();
        assert_eq!(patch(&mut b).unwrap_err().to_string(), "ocarina skip: expected 7 song waits in PlayOcarinaFree, found 0");
        assert_eq!(b, once);
    }

    #[test]
    fn feat_the_song_skips_keep_every_earlier_edit_of_the_flow() {
        let Some(mut rf): Option<Romfs> = game() else {
            return;
        };
        let door: crate::door_gate::Opts = crate::door_gate::Opts::default();
        let staged: Out = crate::staging::rewrite(&mut rf, crate::songs::FLOW, |raw| {
            let mut b: Bf = Bf::parse(&crate::songs::neutralize(raw)?.0)?;
            crate::teleport::patch(&mut b, &crate::teleport::Cfg::new(), &dests())?;
            crate::medal_gate::patch_warp(&mut b)?;
            crate::sot_swap::patch_flow(&mut b, &crate::sot_swap::gate(&door), crate::sot_swap::TRAVELED)?;
            crate::qol::scarecrow::patch_flow(&mut b)?;
            b.write_checked()
        })
        .unwrap();
        let was: Bf = Bf::parse(&rf.zs.decompress(&staged.z).unwrap()).unwrap();
        let vanilla: Bf = read(&mut rf, FLOW);
        assert!(flow(&was).events.len() > flow(&vanilla).events.len());
        let empty: std::path::PathBuf = std::env::temp_dir().join(format!("ootrr_ocarina_skip_{}", std::process::id()));
        let mut outs: Vec<Out> = vec![staged];
        crate::story_skip::stage_late(&mut rf, &mut outs, &empty, FLOW, patch).unwrap();
        assert_eq!(outs.iter().map(|o| o.path.as_str()).collect::<Vec<&str>>(), [crate::songs::FLOW]);
        let now: Bf = Bf::parse(&rf.zs.decompress(&outs[0].z).unwrap()).unwrap();
        assert_converted(flow(&was), flow(&now));
        assert_effects(flow(&was), flow(&now));
    }
}
