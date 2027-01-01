mod check;
mod emit;
mod facts;
mod plan;
mod scenes;

#[cfg(test)]
mod game_tests;
#[cfg(test)]
mod tests;

use std::path::Path as P;

use crate::bfevfl::Flow;
use crate::error::{Error, Res};
use crate::flow_extra::analyzed::{flows_in, flows_of};
use crate::qol::{self, Skip};
use crate::romfs::Romfs;
use crate::staging::{with_staged, Out};
use scenes::{How, Row, ROWS, TWINS};

pub const FLAG: &str = "--every-cutscene-skip";

fn files(r: &Row) -> Vec<String> {
    let twin: bool = TWINS.contains(&r.scene);
    std::iter::once(r.scene.to_string()).chain(twin.then(|| format!("{}.110", r.scene))).collect()
}

fn live() -> impl Iterator<Item = &'static Row> {
    ROWS.iter().filter(|r| !matches!(r.how, How::Off(_)))
}

pub(crate) fn sources() -> Vec<String> {
    live().flat_map(files).map(|f| format!("Event/EventFlow/{f}.bfevfl.zs")).collect()
}

pub(crate) fn stage(rf: &mut Romfs, outs: &mut Vec<Out>, work: &P) -> Res<()> {
    for r in live() {
        for f in files(r) {
            let before: usize = outs.len();
            let mut skips: usize = 0;
            crate::story_skip::stage_late(rf, outs, work, &f, |b| {
                skips = emit::patch(b, r.how)?;
                Ok(())
            })?;
            if skips == 0 {
                outs.truncate(before);
            }
        }
    }
    let staged: Vec<(String, Vec<u8>)> = outs.iter().map(|o| (o.path.clone(), o.z.clone())).collect();
    let mut all: std::collections::HashMap<String, Flow> = flows_in(rf, work)?;
    all.extend(flows_of(rf, &staged)?);
    for r in live() {
        if let Some(f) = all.values().find(|f| check::asks_after(f, r.scene)) {
            return Err(Error::Msg(format!("cutscene skips: {} asks about a skip right after {}", f.name, r.scene)));
        }
    }
    Ok(())
}

pub fn stage_flag(rf: &mut Romfs, work: &P, outs: &mut Vec<Out>, setting: &str) -> Res<()> {
    if setting == "every" {
        return Ok(());
    }
    if setting != "all" {
        outs.extend(with_staged(work, |have| qol::skip::stage(rf, Skip::Every, have))?);
    }
    stage(rf, outs, work)
}
