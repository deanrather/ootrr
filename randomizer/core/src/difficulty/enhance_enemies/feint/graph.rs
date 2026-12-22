use crate::ainb::build::Spec;
use crate::ainb::{audit, Ainb, Param};
use crate::difficulty::enhance_enemies::{self as ee, feint::{HOLD_BASE_FLAG, HOLD_EXTRA_FLAG, PCT_FLAG, REACT_PCT_FLAG}};
use crate::difficulty::hook::{self, flag, PARALLEL};
use crate::error::{Error, Res};

pub const STATE: u16 = 500;
pub const SEQUENCE: u16 = 2;
pub const DRAW: &str = "QueryGenericGetRandomBool";
pub const PLAY: &str = "ExecuteASPlay";
pub const PLAY_ONCE: &str = "OneShotASPlay";
pub const PLAY_MODULE: &str = "Common.ExecuteStopAndPlayAS.module";
pub const COUNTER: &str = "ExecuteGenericCounter";
pub const COUNTER_BY_PLUG: &str = "ExecuteGenericCounterByPlug";
pub const RATE: &str = "ExecuteSetASRate";
pub const BUSY: &str = "ExecuteGenericSetResultBusy";
pub const IDLE: &str = "ExecuteGenericDummyAction";
pub const TRIGGER: &str = "QueryTargetIsInAttackMotionLastFrame";
pub const AND: &str = "QueryLogicalConjunction";
pub const UNTIL: &str = "ExecuteGenericBoolForceResult";
pub const PLAYING: &str = "QueryASIsPlayingSame";
pub const NOT: &str = "QueryInvertBool";
pub const DONE: i32 = 2;
pub const COMMAND: &str = "ASCommand";
pub const PAUSE_FRAMES: f32 = 24.0;
pub const PAUSE_EXTRA: f32 = 30.0;
pub const HOLD_RATE: f32 = 0.0;
pub const SWAY_RATE: f32 = 0.5;
pub const SWAY_FRAMES: f32 = 8.0;
pub const MAIN_SLOT: i32 = 0;
pub const ON_FINISH: i32 = 2;
pub const FIRST_CHILD: i32 = 1;
pub const ENTRIES: [&str; 2] = ["Enter", "Update"];
pub const UPDATE: &str = "Update";
pub const STR: usize = 3;
pub const REC: usize = 12;
pub const HOLD_NODES: usize = 11;
pub const SWAY_NODES: usize = 6;
pub const PICK_NODES: usize = 2;
pub const GATE_NODES: usize = ee::CHANCE_GATE_NODES;
pub const REACT_NODES: usize = 10;
pub const LATCH_NODES: usize = 8;
pub const LEAD_SAVES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct React {
    pub command: &'static str,
    pub frames: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Sway,
    Freeze,
}

impl Hold {
    pub fn nodes(self) -> usize {
        match self {
            Hold::Freeze => HOLD_NODES,
            Hold::Sway => HOLD_NODES + SWAY_NODES,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub seq: usize,
    pub pos: usize,
    pub at: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub els: usize,
    pub state: Option<usize>,
    pub body: usize,
    pub holds: &'static [f32],
    pub gap: Option<Gap>,
    pub still: bool,
    pub gap_still: bool,
    pub react: Option<React>,
    pub lead: bool,
}

impl Shape {
    pub fn how(&self, how: Hold) -> Hold {
        if self.still { Hold::Freeze } else { how }
    }

    pub fn gap_how(&self, how: Hold) -> Hold {
        if self.gap_still { Hold::Freeze } else { how }
    }

    pub fn added(&self, how: Hold) -> usize {
        let split: usize = if self.holds.len() > 1 { PICK_NODES } else { 0 };
        let lead: usize = if self.lead { LEAD_SAVES } else { 0 };
        let each: usize = self.how(how).nodes() - lead + if self.react.is_some() { REACT_NODES } else { 0 };
        let latch: usize = if self.react.is_some() { LATCH_NODES } else { 0 };
        let front: usize = if self.holds.is_empty() { 0 } else { self.holds.len() * each + split + latch + GATE_NODES };
        front + if self.gap.is_some() { self.gap_how(how).nodes() + GATE_NODES } else { 0 }
    }
}

pub fn taken(a: &Ainb) -> bool {
    a.find_els(ee::GET_INT).into_iter().any(|i| a.in_str(i, "GameDataFullName") == Some(PCT_FLAG))
}

fn counter<'a>(seed: &'a str, frames: f32, extra: f32) -> Spec<'a> {
    Spec::node(COUNTER, seed)
        .prop(0, "ResultBeforeFinish", 0i32.to_le_bytes().to_vec())
        .prop(0, "ResultOnFinish", ON_FINISH.to_le_bytes().to_vec())
        .prop(2, "BaseFrameTime", frames.to_le_bytes().to_vec())
        .prop(2, "RandomTimeMax", extra.to_le_bytes().to_vec())
        .spare(2, "ElapsedFrameTime")
        .spare(2, "PercentComplete")
        .spare(2, "RemainingFrameTime")
}

fn rate(seed: &str, v: f32) -> Spec<'_> {
    Spec::node(RATE, seed).prop(1, "IsUndoOnLeave", flag(true)).idle(0, "ASSlot", MAIN_SLOT.to_le_bytes().to_vec()).constant(2, "ASRate", v.to_le_bytes().to_vec())
}

fn timed<'a>(seed: &'a str, kids: &[usize]) -> Spec<'a> {
    let mut s: Spec = Spec::composite(PARALLEL, seed).prop(0, "EndPolicy", vec![0; 4]).prop(0, "ResultPolicy", FIRST_CHILD.to_le_bytes().to_vec());
    for k in kids {
        s = s.kid(*k, "");
    }
    s
}

fn sequence<'a>(seed: &'a str, kids: &[usize]) -> Spec<'a> {
    run_of(seed, kids, false)
}

fn run_of<'a>(seed: &'a str, kids: &[usize], looped: bool) -> Spec<'a> {
    let mut s: Spec = Spec::composite(SEQUENCE, seed)
        .prop(0, "BusyPolicy", vec![0; 4])
        .prop(0, "NumLoop", vec![0; 4])
        .prop(0, "PlayPolicy", vec![0; 4])
        .prop(0, "ResultPolicy", vec![0; 4])
        .prop(1, "IsDelayJudge", flag(false))
        .prop(1, "IsLoop", flag(looped))
        .prop(1, "IsUpdateNextInFrame", flag(looped));
    for k in kids {
        s = s.kid(*k, "");
    }
    s
}

fn draw(seed: &str, p: f32) -> Spec<'_> {
    let mut s: Spec = Spec::query(DRAW, seed)
        .constant(2, "FalseProbability", (1.0 - p).to_le_bytes().to_vec())
        .constant(2, "TrueProbability", p.to_le_bytes().to_vec())
        .out(1, "Bool");
    for x in s.props.iter_mut().filter(|x| x.1 == "OutputOnlyOnEnter") {
        x.2 = flag(true);
    }
    s
}

fn gate(seed: &str, input: usize, yes: usize, no: usize) -> Spec<'_> {
    let mut s: Spec = hook::switch(seed, input, yes, no);
    for x in s.props.iter_mut().filter(|x| x.1 == "IsNoSelectWhenChildBusy") {
        x.2 = flag(true);
    }
    s
}

pub fn prop_at(a: &Ainb, el: usize, k: usize, name: &str) -> Option<usize> {
    let p: &Param = a.params.get(el)?;
    let (b, n): (usize, usize) = (p.pe[k][0] as usize, p.pe[k][1] as usize);
    (b..b + n).find(|g| a.prop_name(k, *g) == Some(name))
}

pub fn word(a: &Ainb, k: usize, g: usize, at: usize) -> Option<u32> {
    let r: &[u8] = a.props[k].get(g * REC + at..g * REC + at + 4)?;
    Some(u32::from_le_bytes([r[0], r[1], r[2], r[3]]))
}

pub fn command(a: &Ainb, el: usize) -> Option<(String, u32)> {
    let g: usize = prop_at(a, el, STR, COMMAND)?;
    Some((a.s(word(a, STR, g, 8)?).to_string(), word(a, STR, g, 4)?))
}

fn step(a: &mut Ainb, seed: &str, v: f32) -> Res<usize> {
    let t: usize = a.add_node(&counter(&format!("{seed} timer"), SWAY_FRAMES, 0.0))?;
    let r: usize = a.add_node(&rate(&format!("{seed} rate"), v))?;
    a.add_node(&timed(seed, &[t, r]))
}

fn pose(a: &mut Ainb, seed: &str, how: Hold) -> Res<usize> {
    match how {
        Hold::Freeze => a.add_node(&rate(&format!("{seed} hold pose"), HOLD_RATE)),
        Hold::Sway => {
            let back: usize = step(a, &format!("{seed} sway back"), -SWAY_RATE)?;
            let on: usize = step(a, &format!("{seed} sway on"), SWAY_RATE)?;
            a.add_node(&run_of(&format!("{seed} sway"), &[back, on], true))
        }
    }
}

fn play<'a>(seed: &'a str, cmd: u32, empty: u32, keep: bool) -> Spec<'a> {
    Spec::node(PLAY, seed)
        .prop(1, "BusyUntilFinished", flag(false))
        .prop(1, "IsIgnoreSameCommand", flag(keep))
        .prop(2, "PlayRate", 1.0f32.to_le_bytes().to_vec())
        .prop(3, "ASCommand", cmd.to_le_bytes().to_vec())
        .prop(3, "Partial", empty.to_le_bytes().to_vec())
}

#[derive(Clone, Copy)]
pub(crate) struct Tuning {
    pub chance: i32,
    pub reaction: i32,
    pub hold: i32,
    pub extra: i32,
}

fn hold_counter(a: &mut Ainb, seed: &str, tuning: Option<Tuning>) -> Res<usize> {
    if let Some(t) = tuning {
        return a.add_node(&counter(seed, t.hold as f32, t.extra as f32));
    }
    let base_i: usize = ee::get_int(a, &format!("{seed} base"), HOLD_BASE_FLAG)?;
    let base_f: usize = ee::cast_f32(a, &format!("{seed} base f32"), base_i)?;
    let extra_i: usize = ee::get_int(a, &format!("{seed} extra"), HOLD_EXTRA_FLAG)?;
    let extra_f: usize = ee::cast_f32(a, &format!("{seed} extra f32"), extra_i)?;
    a.add_node(
        &Spec::node(COUNTER_BY_PLUG, seed)
            .idle(0, "ResultBeforeFinish", 0i32.to_le_bytes().to_vec())
            .idle(0, "ResultOnFinish", ON_FINISH.to_le_bytes().to_vec())
            .linked(2, "BaseFrameTime", base_f, 0)
            .linked(2, "RandomTimeMax", extra_f, 0)
            .spare(2, "ElapsedFrameTime")
            .spare(2, "PercentComplete")
            .spare(2, "RemainingFrameTime"),
    )
}

fn watch(a: &mut Ainb, seed: &str, still: usize, r: &React, tuning: Option<Tuning>) -> Res<usize> {
    let swing: usize = a.add_node(&Spec::query(TRIGGER, &format!("{seed} player swings")).idle(0, "TargetSlot", MAIN_SLOT.to_le_bytes().to_vec()).out(1, "Bool"))?;
    let tag: String = format!("{seed} react roll");
    let roll: usize = match tuning {
        Some(t) => a.add_node(&draw(&tag, t.reaction as f32 / 100.0))?,
        None => ee::chance_draw(a, &tag, REACT_PCT_FLAG)?,
    };
    let both: usize = a.add_node(&Spec::query(AND, &format!("{seed} react now")).linked(1, "ValueA", swing, 0).linked(1, "ValueB", roll, 0).out(1, "Result"))?;
    let until: usize = a.add_node(&Spec::node(UNTIL, &format!("{seed} hold until the player swings")).prop(0, "FalseResult", 0i32.to_le_bytes().to_vec()).prop(0, "TrueResult", DONE.to_le_bytes().to_vec()).linked(1, "Bool", both, 0))?;
    let wait: usize = a.add_node(&timed(&format!("{seed} watch"), &[until, still]))?;
    let cmd: u32 = a.pool.add(r.command);
    let empty: u32 = a.pool.add("");
    let mv: usize = a.add_node(&play(&format!("{seed} react move"), cmd, empty, false))?;
    let after: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} reacted")))?;
    a.add_node(&sequence(&format!("{seed} hold or react"), &[wait, mv, after]))
}

fn playing<'a>(seed: &'a str, cmd: u32, on_enter: bool) -> Spec<'a> {
    let mut s: Spec = Spec::query(PLAYING, seed).constant(0, "Slot", MAIN_SLOT.to_le_bytes().to_vec()).constant(3, "ASCommand", cmd.to_le_bytes().to_vec()).out(1, "IsPlayingSame");
    for x in s.props.iter_mut().filter(|x| x.1 == "OutputOnlyOnEnter") {
        x.2 = flag(on_enter);
    }
    s
}

fn latch(a: &mut Ainb, seed: &str, r: &React, attack: usize) -> Res<usize> {
    let cmd: u32 = a.pool.add(r.command);
    let empty: u32 = a.pool.add("");
    let now: usize = a.add_node(&playing(&format!("{seed} reaction playing"), cmd, false))?;
    let was: usize = a.add_node(&playing(&format!("{seed} reaction playing on entry"), cmd, true))?;
    let fresh: usize = a.add_node(&Spec::query(NOT, &format!("{seed} not on entry")).linked(1, "Bool", was, 0).out(1, "Bool"))?;
    let on: usize = a.add_node(&Spec::query(AND, &format!("{seed} reacted this attack")).linked(1, "ValueA", now, 0).linked(1, "ValueB", fresh, 0).out(1, "Result"))?;
    let t: usize = a.add_node(&counter(&format!("{seed} react timer"), r.frames, 0.0))?;
    let mv: usize = a.add_node(&play(&format!("{seed} react keep"), cmd, empty, true))?;
    let tail: usize = a.add_node(&timed(&format!("{seed} react then end"), &[t, mv]))?;
    a.add_node(&hook::switch(&format!("{seed} react latch"), on, tail, attack))
}

fn held(a: &mut Ainb, seed: &str, run: usize, at: f32, how: Hold, react: Option<&React>, lead: bool, tuning: Option<Tuning>) -> Res<usize> {
    if lead {
        let timer: usize = hold_counter(a, &format!("{seed} hold timer"), tuning)?;
        let still: usize = pose(a, seed, how)?;
        let hold: usize = a.add_node(&timed(&format!("{seed} hold before"), &[timer, still]))?;
        return a.add_node(&sequence(&format!("{seed} hold then attack"), &[hold, run]));
    }
    let wind: usize = a.add_node(&counter(&format!("{seed} wind up"), at, 0.0))?;
    let timer: usize = hold_counter(a, &format!("{seed} hold timer"), tuning)?;
    let mut still: usize = pose(a, seed, how)?;
    if let Some(r) = react {
        still = watch(a, seed, still, r, tuning)?;
    }
    let hold: usize = a.add_node(&timed(&format!("{seed} hold"), &[timer, still]))?;
    let after: usize = a.add_node(&Spec::node(IDLE, &format!("{seed} then play on")))?;
    let side: usize = a.add_node(&sequence(&format!("{seed} timing"), &[wind, hold, after]))?;
    a.add_node(&timed(&format!("{seed} attack with hold"), &[run, side]))
}

fn split_half(a: &mut Ainb, seed: &str, yes: usize, no: usize) -> Res<usize> {
    let roll: usize = a.add_node(&draw(&format!("{seed} roll"), 0.5))?;
    a.add_node(&gate(&format!("{seed} gate"), roll, yes, no))
}

pub fn entry(a: &Ainb, sh: &Shape, label: &str) -> Res<Vec<usize>> {
    if a.els.len() != sh.els {
        return Err(Error::Msg(format!("{label}: the attack module no longer has its usual shape")));
    }
    let at: Vec<usize> = match sh.state {
        Some(st) => {
            if a.el_type(st) != STATE {
                return Err(Error::Msg(format!("{label}: the attack module no longer has its usual shape")));
            }
            let base: usize = a.params[st].pl[2][1] as usize;
            let xs: Vec<usize> = a.params[st].group(2).iter().enumerate().filter(|(_, g)| g.a as usize == sh.body && ENTRIES.contains(&a.s(g.b))).map(|(j, _)| base + j).collect();
            if !xs.iter().any(|j| a.s(a.params[st].plugs[*j].b) == UPDATE) {
                return Err(Error::Msg(format!("{label}: the attack module's state no longer runs its body on update")));
            }
            xs
        }
        None => {
            if !sh.holds.is_empty() || a.el_type(sh.body) != PARALLEL {
                return Err(Error::Msg(format!("{label}: the attack module no longer has its usual shape")));
            }
            Vec::new()
        }
    };
    if let Some(g) = sh.gap {
        if !matches!(a.el_type(g.seq), SEQUENCE | hook::SWITCH | PARALLEL) || a.params[g.seq].group(2).len() <= g.pos {
            return Err(Error::Msg(format!("{label}: the combo sequence is no longer there")));
        }
    }
    Ok(at)
}

pub(crate) fn build(a: &mut Ainb, sh: &Shape, how: Hold, label: &str, tuning: Option<Tuning>) -> Res<Option<usize>> {
    let choose = |a: &mut Ainb, seed: &str, yes: usize, no: usize| -> Res<usize> {
        let Some(t) = tuning else { return ee::chance_gate(a, seed, PCT_FLAG, yes, no) };
        let roll: usize = a.add_node(&draw(&format!("{seed} roll"), t.chance as f32 / 100.0))?;
        a.add_node(&gate(&format!("{seed} gate"), roll, yes, no))
    };
    let gap_how: Hold = sh.gap_how(how);
    let how: Hold = sh.how(how);
    let at: Vec<usize> = entry(a, sh, label)?;
    let tag: String = format!("ootrr enemy feints {label}");
    let mut hs: Vec<usize> = Vec::new();
    for (i, h) in sh.holds.iter().enumerate() {
        hs.push(held(a, &format!("{tag} {i}"), sh.body, *h, how, sh.react.as_ref(), sh.lead, tuning)?);
    }
    let branch: Option<usize> = match hs.as_slice() {
        [] if sh.gap.is_some() => None,
        [one] => Some(*one),
        [first, second] => Some(split_half(a, &format!("{tag} which"), *first, *second)?),
        _ => return Err(Error::Msg(format!("{label}: one or two hold points are supported"))),
    };
    let mut top: Option<usize> = None;
    let branch: Option<usize> = match (branch, sh.react.as_ref()) {
        (Some(b), Some(r)) => Some(latch(a, &tag, r, b)?),
        (b, _) => b,
    };
    if let Some(b) = branch {
        let Some(st) = sh.state else {
            return Err(Error::Msg(format!("{label}: a front hold needs a state element")));
        };
        let t: usize = choose(a, &tag, b, sh.body)?;
        for j in at {
            a.params[st].plugs[j].a = t as u32;
        }
        top = Some(t);
    }
    if let Some(g) = sh.gap {
        let seed: String = format!("{tag} gap");
        let j: usize = a.params[g.seq].pl[2][1] as usize + g.pos;
        let second: usize = a.params[g.seq].plugs[j].a as usize;
        let wrap: usize = held(a, &seed, second, g.at, gap_how, None, false, tuning)?;
        let gated: usize = choose(a, &seed, wrap, second)?;
        a.params[g.seq].plugs[j].a = gated as u32;
    }
    Ok(top)
}

pub fn patch(raw: &[u8], sh: &Shape, how: Hold, label: &str) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(raw)?;
    if taken(&a) {
        return Err(Error::Msg(format!("{label}: the attack module is already patched")));
    }
    build(&mut a, sh, how, label, None)?;
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(Error::Msg(format!("{label}: {}", bad.join(", "))));
    }
    let out: Vec<u8> = a.write()?;
    let back: Ainb = Ainb::parse(&out)?;
    if back.write()? != out || back.els.len() != a.els.len() || back.params != a.params || back.props != a.props || back.ins != a.ins || back.outs != a.outs || back.qids != a.qids || back.pool != a.pool {
        return Err(Error::Msg(format!("{label}: the written graph does not read back")));
    }
    Ok(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::ainb::show::show;
    use crate::difficulty::enhance_enemies::feint::{Target, TARGETS};
    use crate::difficulty::hook::SWITCH;
    use crate::romfs::Romfs;
    use crate::sarc::{self, Entry};

    fn dump() -> Option<std::path::PathBuf> {
        let p: std::path::PathBuf = ootrr_game::test_romfs::env_os().map(std::path::PathBuf::from)?;
        if p.is_dir() { Some(p) } else { None }
    }

    pub fn copies(rf: &mut Romfs) -> Vec<(String, String, Vec<u8>)> {
        let mut packs: Vec<String> = vec![hook::GLOBAL.to_string()];
        packs.extend(rf.list("Pack/Actor").unwrap());
        let mut out: Vec<(String, String, Vec<u8>)> = Vec::new();
        for f in packs {
            let Ok(raw) = rf.read_zs(&f) else { continue };
            let Ok(es) = sarc::parse(&raw) else { continue };
            for e in es.into_iter().filter(|e| TARGETS.iter().any(|t| t.graph == e.name)) {
                out.push((f.clone(), e.name, e.data));
            }
        }
        out
    }

    fn shape(a: &Ainb, i: usize) -> Vec<String> {
        let all: String = show(a);
        let from: usize = all.find(&format!("element {i} type")).unwrap();
        let body: &str = &all[from..];
        let end: usize = body[1..].find("\nelement ").map(|e| e + 1).unwrap_or(body.len());
        body[..end].lines().skip(1).filter(|l| !l.contains("plug ")).map(|l| l.split(" = ").next().unwrap_or(l).split(" from ").next().unwrap_or(l).to_string()).collect()
    }

    fn bare(e: &[u8; crate::ainb::EL]) -> Vec<u8> {
        e.iter().enumerate().map(|(i, b)| if (0x14..0x18).contains(&i) { 0 } else { *b }).collect()
    }

    fn kids(a: &Ainb, i: usize) -> Vec<usize> {
        a.params[i].group(2).iter().map(|g| g.a as usize).collect()
    }

    fn tail_idle(a: &Ainb) -> Option<usize> {
        (0..a.els.len()).filter(|i| a.el_type(*i) == SEQUENCE && el_text(a, *i).contains("IsLoop = false")).find_map(|i| {
            let ks: Vec<usize> = kids(a, i);
            let last: usize = *ks.last()?;
            (ks.len() == 2 && a.el_type(ks[0]) == PARALLEL && a.el_name(last) == IDLE).then_some(last)
        })
    }

    fn reach(a: &Ainb, from: usize, pick: &dyn Fn(usize) -> Option<&'static str>) -> std::collections::BTreeSet<usize> {
        let mut seen: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
        let mut todo: Vec<usize> = vec![from];
        while let Some(i) = todo.pop() {
            if !seen.insert(i) {
                continue;
            }
            match pick(i) {
                Some(b) => todo.push(branch(a, i, b)),
                None => todo.extend(kids(a, i)),
            }
        }
        seen
    }

    fn branch(a: &Ainb, sw: usize, name: &str) -> usize {
        a.params[sw].group(2).iter().find(|g| a.s(g.b) == name).unwrap().a as usize
    }

    fn el_text(a: &Ainb, i: usize) -> String {
        let s: String = show(a);
        let from: usize = s.find(&format!("element {i} type")).unwrap();
        let b: &str = &s[from..];
        b[..b[1..].find("\nelement ").map(|e| e + 1).unwrap_or(b.len())].to_string()
    }

    fn rate_of(a: &Ainb, i: usize, v: f32) {
        assert_eq!(a.el_name(i), RATE);
        assert!(el_text(a, i).contains(&format!("prop bool IsUndoOnLeave = true\n  in s32 ASSlot = 0 flags 0x1800000\n  in f32 ASRate = {v} flags 0x800000")), "{}", el_text(a, i));
    }

    fn hold_of(a: &Ainb, wrap: usize, run: usize, at: f32, how: Hold, react: Option<&React>) {
        assert_eq!(a.el_type(wrap), PARALLEL);
        assert!(el_text(a, wrap).contains("prop s32 EndPolicy = 0\n  prop s32 ResultPolicy = 1"), "the attack decides when the wrapper ends");
        let ks: Vec<usize> = kids(a, wrap);
        assert_eq!(ks.len(), 2);
        assert_eq!(ks[0], run, "the vanilla attack runs first and untouched");
        let side: Vec<usize> = kids(a, ks[1]);
        assert_eq!(a.el_type(ks[1]), SEQUENCE);
        assert!(el_text(a, ks[1]).contains("prop bool IsLoop = false"));
        assert_eq!(side.len(), 3);
        assert_eq!(a.el_name(side[0]), COUNTER);
        assert_eq!(a.el_type(side[1]), PARALLEL);
        assert!(el_text(a, side[1]).contains("prop s32 ResultPolicy = 1"), "the hold timer decides when the hold ends");
        assert_eq!(a.el_name(side[2]), IDLE, "after the hold the timing branch idles without a busy result, so the attack's own end decides");
        let hold: Vec<usize> = kids(a, side[1]);
        assert_eq!(a.el_name(hold[0]), COUNTER_BY_PLUG);
        assert!(el_text(a, side[0]).contains(&format!("prop f32 BaseFrameTime = {at}\n  prop f32 RandomTimeMax = 0\n")), "hold point {at}");
        assert!(el_text(a, hold[0]).contains("in f32 BaseFrameTime = 0 from "));
        assert!(el_text(a, hold[0]).contains("in f32 RandomTimeMax = 0 from "));
        let pose: usize = match react {
            None => hold[1],
            Some(r) => react_of(a, hold[1], r),
        };
        match how {
            Hold::Freeze => rate_of(a, pose, HOLD_RATE),
            Hold::Sway => {
                let lp: usize = pose;
                assert_eq!(a.el_type(lp), SEQUENCE);
                assert!(el_text(a, lp).contains("prop bool IsLoop = true\n  prop bool IsUpdateNextInFrame = true"), "the sway loops until the hold timer ends");
                let steps: Vec<usize> = kids(a, lp);
                assert_eq!(steps.len(), 2);
                for (st, v) in steps.iter().zip([-SWAY_RATE, SWAY_RATE]) {
                    assert_eq!(a.el_type(*st), PARALLEL);
                    let x: Vec<usize> = kids(a, *st);
                    assert_eq!(a.el_name(x[0]), COUNTER);
                    assert!(el_text(a, x[0]).contains(&format!("prop f32 BaseFrameTime = {SWAY_FRAMES}\n  prop f32 RandomTimeMax = 0\n")));
                    rate_of(a, x[1], v);
                }
            }
        }
    }

    fn react_of(a: &Ainb, i: usize, r: &React) -> usize {
        assert_eq!(a.el_type(i), SEQUENCE);
        assert!(el_text(a, i).contains("prop bool IsLoop = false"));
        let ks: Vec<usize> = kids(a, i);
        assert_eq!(ks.len(), 3, "hold until the player swings, start the reaction, then idle");
        let watch: Vec<usize> = kids(a, ks[0]);
        assert_eq!(a.el_type(ks[0]), PARALLEL);
        assert!(el_text(a, ks[0]).contains("prop s32 EndPolicy = 0\n  prop s32 ResultPolicy = 1"), "the wait for a swing decides when the pose leaves");
        assert_eq!(a.el_name(watch[0]), UNTIL);
        assert!(el_text(a, watch[0]).contains(&format!("prop s32 FalseResult = 0\n  prop s32 TrueResult = {DONE}")), "{}", el_text(a, watch[0]));
        assert_eq!(a.el_name(ks[1]), PLAY);
        assert!(el_text(a, ks[1]).contains(&format!("prop bool BusyUntilFinished = false\n  prop bool IsIgnoreSameCommand = false\n  prop f32 PlayRate = 1\n  prop str ASCommand = \"{}\"", r.command)), "{}", el_text(a, ks[1]));
        assert_eq!(a.el_name(ks[2]), IDLE, "the watch idles once the reaction has started");
        let shown: String = show(a);
        assert!(shown.contains(&format!("type 0 {TRIGGER}\n  prop bool OutputOnlyOnEnter = false\n  in s32 TargetSlot = 0")), "the game's own query for a target in its attack motion");
        watch[1]
    }

    fn latch_of(a: &Ainb, sw: usize, r: &React) -> usize {
        assert_eq!(a.el_type(sw), SWITCH);
        assert!(el_text(a, sw).contains("prop bool IsNoSelectWhenChildBusy = false"), "the latch is looked at every frame and leaves the attack at once");
        let tail: usize = branch(a, sw, "True");
        assert_eq!(a.el_type(tail), PARALLEL);
        assert!(el_text(a, tail).contains("prop s32 EndPolicy = 0\n  prop s32 ResultPolicy = 1"), "the reaction's own timer gives the module its result");
        let ks: Vec<usize> = kids(a, tail);
        assert_eq!(a.el_name(ks[0]), COUNTER);
        assert!(el_text(a, ks[0]).contains(&format!("prop s32 ResultOnFinish = {ON_FINISH}")));
        assert!(el_text(a, ks[0]).contains(&format!("prop f32 BaseFrameTime = {}\n  prop f32 RandomTimeMax = 0\n", r.frames)));
        assert_eq!(a.el_name(ks[1]), PLAY);
        assert!(el_text(a, ks[1]).contains(&format!("prop bool BusyUntilFinished = false\n  prop bool IsIgnoreSameCommand = true\n  prop f32 PlayRate = 1\n  prop str ASCommand = \"{}\"", r.command)));
        let shown: String = show(a);
        assert!(shown.contains(&format!("type 0 {PLAYING}\n  prop bool OutputOnlyOnEnter = true\n  in s32 Slot = 0 flags 0x800000\n  in str ASCommand = \"{}\"", r.command)), "the latch ignores a reaction clip already playing when the attack began");
        assert!(shown.contains(&format!("type 0 {PLAYING}\n  prop bool OutputOnlyOnEnter = false\n  in s32 Slot = 0 flags 0x800000\n  in str ASCommand = \"{}\"", r.command)));
        branch(a, sw, "False")
    }

    fn top_of(a: &Ainb, sh: &Shape) -> usize {
        match sh.state {
            Some(st) => {
                let base: usize = a.params[st].pl[2][1] as usize;
                let at: Vec<usize> = a.params[st].group(2).iter().enumerate().filter(|(_, g)| a.s(g.b) == UPDATE).map(|(j, _)| base + j).collect();
                a.params[st].plugs[at[0]].a as usize
            }
            None => sh.body,
        }
    }

    fn check(t: &Target, raw: &[u8], how: Hold) {
        let sh: &Shape = &t.shape;
        let gap_how: Hold = sh.gap_how(how);
        let how: Hold = sh.how(how);
        let old: Ainb = Ainb::parse(raw).unwrap();
        assert_eq!(old.write().unwrap(), raw, "{}: the untouched module rewrites byte for byte", t.kind);
        assert!(!taken(&old), "{}: the vanilla module has no random draw", t.kind);
        assert!(old.find_els(RATE).is_empty(), "{}: the vanilla module sets no play rate", t.kind);
        let at: Vec<usize> = entry(&old, sh, t.kind).unwrap();
        let out: Vec<u8> = patch(raw, sh, how, t.kind).unwrap();
        let a: Ainb = Ainb::parse(&out).unwrap();
        let n: usize = old.els.len();
        assert_eq!(a.els.len(), n + sh.added(how), "{}", t.kind);
        for i in 0..n {
            assert_eq!(bare(&a.els[i]), bare(&old.els[i]), "{}: element {i} keeps its record", t.kind);
            if sh.state != Some(i) && sh.gap.map(|g| g.seq) != Some(i) {
                assert_eq!(a.params[i], old.params[i], "{}: element {i} is unchanged", t.kind);
            }
        }
        for k in 0..6 {
            assert_eq!(&a.props[k][..old.props[k].len()], &old.props[k][..]);
            assert_eq!(&a.ins[k][..old.ins[k].len()], &old.ins[k][..]);
            assert_eq!(&a.outs[k][..old.outs[k].len()], &old.outs[k][..]);
        }
        assert_eq!(&a.qids[..old.qids.len()], &old.qids[..]);
        let new_plays: usize = a.find_els(PLAY).iter().filter(|i| **i >= n).count();
        assert_eq!(new_plays, if sh.react.is_some() { sh.holds.len() + 1 } else { 0 }, "{}: the only new animation is the reaction, the attack's own one is held", t.kind);
        let shown: String = show(&a);
        let draws: Vec<usize> = a.find_els(DRAW);
        assert_eq!(draws.len(), usize::from(sh.holds.len() > 1));
        for d in &draws {
            assert!(shown.contains(&format!("element {d} type 0 {DRAW}\n  prop bool OutputOnlyOnEnter = true")));
        }
        let gates_n: usize = usize::from(!sh.holds.is_empty()) + usize::from(sh.gap.is_some());
        let reacts_n: usize = if sh.react.is_some() { sh.holds.len() } else { 0 };
        let holds_n: usize = sh.holds.len() + usize::from(sh.gap.is_some());
        assert_eq!(a.find_els(ee::RAND_S32).iter().filter(|i| **i >= n).count(), gates_n + reacts_n, "{}", t.kind);
        assert_eq!(a.find_els(ee::LE_S32).iter().filter(|i| **i >= n).count(), gates_n + reacts_n, "{}", t.kind);
        assert_eq!(a.find_els(ee::CAST_F32).iter().filter(|i| **i >= n).count(), 2 * holds_n, "{}", t.kind);
        assert_eq!(a.find_els(COUNTER_BY_PLUG).iter().filter(|i| **i >= n).count(), holds_n, "{}", t.kind);
        assert!(shown.contains(&format!("GameDataFullName = \"{PCT_FLAG}\"")), "{}", t.kind);
        assert!(shown.contains(&format!("GameDataFullName = \"{HOLD_BASE_FLAG}\"")), "{}", t.kind);
        assert!(shown.contains(&format!("GameDataFullName = \"{HOLD_EXTRA_FLAG}\"")), "{}", t.kind);
        if sh.react.is_some() {
            assert!(shown.contains(&format!("GameDataFullName = \"{REACT_PCT_FLAG}\"")), "{}: the reaction has its own draw", t.kind);
        }
        let per = |h: Hold| -> usize { if h == Hold::Sway { 2 } else { 1 } };
        assert_eq!(a.find_els(RATE).len(), per(how) * sh.holds.len() + per(gap_how) * usize::from(sh.gap.is_some()));
        assert_eq!(shown.matches("Blackboard").count(), show(&old).matches("Blackboard").count(), "{}: the feint reads and writes no key", t.kind);
        assert!(patch(&out, sh, how, t.kind).is_err(), "{}: a patched module is not patched twice", t.kind);
        if let Some(Gap { seq, pos, at: h }) = sh.gap {
            let ks: Vec<usize> = kids(&a, seq);
            let was: Vec<usize> = kids(&old, seq);
            assert_eq!(ks.len(), was.len());
            for (j, (x, y)) in ks.iter().zip(was.iter()).enumerate() {
                if j != pos {
                    assert_eq!(x, y);
                }
            }
            assert_eq!(a.el_type(ks[pos]), SWITCH, "{}: the second hold is gated", t.kind);
            assert_eq!(branch(&a, ks[pos], "False"), was[pos]);
            hold_of(&a, branch(&a, ks[pos], "True"), was[pos], h, gap_how, None);
        }
        if sh.holds.is_empty() {
            if let Some(st) = sh.state {
                assert_eq!(a.params[st], old.params[st], "{}: with no hold at the start the state is untouched", t.kind);
            }
            return;
        }
        let st: usize = sh.state.unwrap();
        let top: usize = a.params[st].plugs[at[0]].a as usize;
        for j in &at {
            assert_eq!(a.params[st].plugs[*j].a as usize, top, "{}: the state enters the draw first", t.kind);
        }
        let others: Vec<(u32, u32)> = a.params[st].plugs.iter().enumerate().filter(|(j, _)| !at.contains(j)).map(|(_, g)| (g.a, g.b)).collect();
        let was: Vec<(u32, u32)> = old.params[st].plugs.iter().enumerate().filter(|(j, _)| !at.contains(j)).map(|(_, g)| (g.a, g.b)).collect();
        assert_eq!(others, was, "{}: the state's other plugs are kept", t.kind);
        assert_eq!(a.el_type(top), SWITCH);
        assert_eq!(branch(&a, top, "False"), sh.body, "{}: no feint runs the vanilla attack", t.kind);
        let mut yes: usize = branch(&a, top, "True");
        if let Some(r) = sh.react.as_ref() {
            yes = latch_of(&a, yes, r);
        }
        match sh.holds {
            [h] => hold_of(&a, yes, sh.body, *h, how, sh.react.as_ref()),
            [h0, h1] => {
                assert_eq!(a.el_type(yes), SWITCH);
                hold_of(&a, branch(&a, yes, "True"), sh.body, *h0, how, sh.react.as_ref());
                hold_of(&a, branch(&a, yes, "False"), sh.body, *h1, how, sh.react.as_ref());
            }
            _ => panic!("{}", t.kind),
        }
    }

    #[test]
    fn every_attack_module_holds_its_own_attack_pose() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let found: Vec<(String, String, Vec<u8>)> = copies(&mut rf);
        for t in &TARGETS {
            let mine: Vec<&(String, String, Vec<u8>)> = found.iter().filter(|c| c.1 == t.graph).collect();
            assert!(!mine.is_empty(), "{} is in some pack", t.graph);
            assert!(mine.iter().all(|c| c.2 == mine[0].2), "{}: every copy is the same file, so every copy gets the same edit", t.graph);
            check(t, &mine[0].2, Hold::Sway);
            check(t, &mine[0].2, Hold::Freeze);
        }
        let n: Vec<(&str, usize)> = TARGETS.iter().map(|t| (t.kind, found.iter().filter(|c| c.1 == t.graph).count())).collect();
        assert_eq!(n, vec![("Stalfos swing", 1), ("Stalfos combo", 4), ("Stalfos jump", 1), ("Lizalfos swing", 1), ("Dinolfos swing", 1), ("Iron Knuckle overhead", 1), ("Iron Knuckle double", 4), ("Deku Baba bite", 2), ("Deku Baba withered bite", 1), ("Wolfos lunge", 1), ("Club Moblin slam", 1), ("Stalchild swipe", 2)]);
    }

    #[test]
    fn the_held_attacks_are_the_ones_the_tester_measured() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let found: Vec<(String, String, Vec<u8>)> = copies(&mut rf);
        let first = |g: &str| -> (String, u32) {
            let a: Ainb = Ainb::parse(&found.iter().find(|c| c.1 == g).unwrap().2).unwrap();
            command(&a, a.find_els(PLAY)[0]).unwrap()
        };
        for g in [TARGETS[0].graph, TARGETS[1].graph] {
            assert_eq!(first(g).1, 0x8000_0000, "{g}: the swing plays the command its caller binds, so the hold always holds the right swing");
        }
        let ik: Ainb = Ainb::parse(&found.iter().find(|c| c.1 == TARGETS[6].graph).unwrap().2).unwrap();
        let gap: Gap = TARGETS[6].shape.gap.unwrap();
        let second: usize = kids(&ik, gap.seq)[gap.pos];
        assert_eq!(ik.el_type(second), SWITCH, "the Iron Knuckle's second part picks the second swing or the miss");
        let s: String = show(&ik);
        assert!(s.contains("ASCommand = \"WeaponDoubleAttackFirst\""));
        assert!(s.contains("ASCommand = \"WeaponDoubleAttackSecond\"") && s.contains("ASCommand = \"WeaponDoubleAttackMiss\""));
        use crate::difficulty::enhance_enemies::feint::{DINOLFOS_HIT, DINOLFOS_HOLD, KNUCKLE_GAP_HIT, KNUCKLE_GAP_HOLD, LIZALFOS_HIT, LIZALFOS_HOLD, MIN_TELL, SINGLE_HIT, SINGLE_HOLD, TRIPLE_HITS, TRIPLE_HOLDS};
        for (h, hit) in [(SINGLE_HOLD[0], SINGLE_HIT), (TRIPLE_HOLDS[0], TRIPLE_HITS[0]), (LIZALFOS_HOLD[0], LIZALFOS_HIT), (DINOLFOS_HOLD[0], DINOLFOS_HIT)] {
            assert!(h > 0.0 && hit - h >= MIN_TELL, "hold {h} leaves {} frames before the hit window opens at {hit}", hit - h);
        }
        let mid: f32 = TRIPLE_HOLDS[1];
        assert!(mid > TRIPLE_HITS[0] && TRIPLE_HITS[1] - mid >= MIN_TELL && TRIPLE_HITS[1] < TRIPLE_HITS[2], "the mid-combo hold at {mid} sits after the first hit window opens and a full tell before the second");
        assert_eq!(TARGETS[1].shape.holds, &TRIPLE_HOLDS[..], "the combo is built from the hold points checked here");
        assert_eq!(TARGETS[3].shape.gap.map(|g| g.at), Some(LIZALFOS_HOLD[0]));
        assert_eq!(gap.at, KNUCKLE_GAP_HOLD);
        assert!(KNUCKLE_GAP_HIT - gap.at >= MIN_TELL);
    }

    #[test]
    fn the_new_nodes_have_the_shapes_the_game_uses() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let found: Vec<(String, String, Vec<u8>)> = copies(&mut rf);
        let es: Vec<Entry> = sarc::parse(&rf.read_zs(hook::GLOBAL).unwrap()).unwrap();
        let moblin: Vec<Entry> = sarc::parse(&rf.read_zs("Pack/Actor/Enemy_Moblin_Club.pack.zs").unwrap()).unwrap();
        let m: Ainb = Ainb::parse(&sarc::get(&moblin, "AI/MoblinClub.action.basicattack.module.ainb").unwrap().data).unwrap();
        let dark: Ainb = Ainb::parse(&sarc::get(&es, "AI/ExecuteDarkLinkMirrorAction.module.ainb").unwrap().data).unwrap();
        let para_raw: Vec<u8> = ["Pack/Actor/Enemy_Stalfos.pack.zs", hook::GLOBAL].iter().find_map(|p| sarc::parse(&rf.read_zs(p).ok()?).ok().and_then(|x| sarc::get(&x, "AI/Stalfos.action.InterruptParalyze.module.ainb").map(|e| e.data.clone()))).unwrap();
        let para: Ainb = Ainb::parse(&para_raw).unwrap();
        let stalfos: Ainb = Ainb::parse(&found.iter().find(|c| c.1 == TARGETS[0].graph).unwrap().2).unwrap();
        let ms: String = show(&m);
        let seq: usize = (0..m.els.len()).find(|i| m.el_type(*i) == SEQUENCE && ms.contains(&format!("element {i} type 2 \n  prop s32 BusyPolicy = 0\n  prop s32 NumLoop = 0\n  prop s32 PlayPolicy = 0\n  prop s32 ResultPolicy = 0\n  prop bool IsDelayJudge = false\n  prop bool IsLoop = false"))).unwrap();
        let tm: usize = (0..m.els.len()).find(|i| m.el_type(*i) == PARALLEL && ms.contains(&format!("element {i} type 3 \n  prop s32 EndPolicy = 0\n  prop s32 ResultPolicy = 1"))).unwrap();
        let sw: usize = (0..stalfos.els.len()).find(|i| stalfos.el_type(*i) == SWITCH).unwrap();
        let red: Ainb = Ainb::parse(&sarc::get(&es, "AI/Redead.MinimumPerceptionSetTarget.module.ainb").unwrap().data).unwrap();
        let lp: usize = (0..red.els.len()).find(|i| red.el_type(*i) == SEQUENCE && el_text(&red, *i).contains("prop bool IsLoop = true\n  prop bool IsUpdateNextInFrame = true")).unwrap();
        let liz: Ainb = Ainb::parse(&found.iter().find(|c| c.1 == TARGETS[3].graph).unwrap().2).unwrap();
        let liz_idle: usize = tail_idle(&liz).expect("the Lizalfos swing idles at the end of a timed step beside its attack");
        let first_with = |name: &str| -> (Ainb, String) {
            es.iter().filter(|e| e.name.ends_with(".ainb")).find_map(|e| {
                let g: Ainb = Ainb::parse(&e.data).ok()?;
                (!g.find_els(name).is_empty()).then(|| (g, e.name.clone()))
            }).unwrap()
        };
        let swing: (Ainb, String) = first_with(TRIGGER);
        let and: (Ainb, String) = first_with(AND);
        let same: (Ainb, String) = first_with(PLAYING);
        let not: (Ainb, String) = first_with(NOT);
        let get_i: (Ainb, String) = first_with(ee::GET_INT);
        let rand_i: (Ainb, String) = first_with(ee::RAND_S32);
        let le_i: (Ainb, String) = first_with(ee::LE_S32);
        let cast_f: (Ainb, String) = first_with(ee::CAST_F32);
        let by_plug: (Ainb, String) = first_with(COUNTER_BY_PLUG);
        let freeze: Vec<usize> = para.find_els(RATE);
        assert_eq!(freeze.len(), 1, "the paralysed Stalfos freezes its pose with one play-rate node");
        assert!(show(&para).contains(&format!("element {} type 0 {RATE}\n  prop bool IsUndoOnLeave = true\n  in s32 ASSlot = 0 flags 0x1800000\n  in f32 ASRate = 0 flags 0x800000", freeze[0])));
        let pairs: Vec<usize> = (0..para.els.len()).filter(|i| para.el_type(*i) == PARALLEL && kids(&para, *i).contains(&freeze[0])).collect();
        assert_eq!(pairs.len(), 1);
        assert!(kids(&para, pairs[0]).iter().any(|k| para.el_name(*k) == BUSY), "the game holds the frozen pose beside a busy result");
        for t in &TARGETS {
            let raw: &[u8] = &found.iter().find(|c| c.1 == t.graph).unwrap().2;
            let old: Ainb = Ainb::parse(raw).unwrap();
            for how in [Hold::Sway, Hold::Freeze] {
                let a: Ainb = Ainb::parse(&patch(raw, &t.shape, how, t.kind).unwrap()).unwrap();
                for i in old.els.len()..a.els.len() {
                    let want: Vec<String> = match (a.el_type(i), a.el_name(i)) {
                        (0, COUNTER) => shape(&m, m.find_els(COUNTER)[0]),
                        (0, COUNTER_BY_PLUG) => shape(&by_plug.0, by_plug.0.find_els(COUNTER_BY_PLUG)[0]),
                        (0, ee::GET_INT) => shape(&get_i.0, get_i.0.find_els(ee::GET_INT)[0]),
                        (0, ee::RAND_S32) => shape(&rand_i.0, rand_i.0.find_els(ee::RAND_S32)[0]),
                        (0, ee::LE_S32) => shape(&le_i.0, le_i.0.find_els(ee::LE_S32)[0]),
                        (0, ee::CAST_F32) => shape(&cast_f.0, cast_f.0.find_els(ee::CAST_F32)[0]),
                        (0, DRAW) => shape(&dark, dark.find_els(DRAW)[0]),
                        (0, RATE) => shape(&para, freeze[0]),
                        (0, IDLE) => shape(&liz, liz_idle),
                        (0, UNTIL) => shape(&liz, liz.find_els(UNTIL)[0]),
                        (0, PLAY) => shape(&liz, liz.find_els(PLAY)[0]),
                        (0, TRIGGER) => shape(&swing.0, swing.0.find_els(TRIGGER)[0]),
                        (0, AND) => shape(&and.0, and.0.find_els(AND)[0]),
                        (0, PLAYING) => shape(&same.0, same.0.find_els(PLAYING)[0]),
                        (0, NOT) => shape(&not.0, not.0.find_els(NOT)[0]),
                        (SEQUENCE, _) if el_text(&a, i).contains("IsLoop = true") => shape(&red, lp),
                        (SEQUENCE, _) => shape(&m, seq),
                        (PARALLEL, _) => shape(&m, tm),
                        (SWITCH, _) => shape(&stalfos, sw),
                        other => panic!("{}: unexpected new node {other:?}", t.kind),
                    };
                    assert_eq!(shape(&a, i), want, "{}: element {i}", t.kind);
                }
            }
        }
    }

    #[test]
    fn every_edited_attack_keeps_its_own_end_path() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let found: Vec<(String, String, Vec<u8>)> = copies(&mut rf);
        for t in &TARGETS {
            let raw: &[u8] = &found.iter().find(|c| c.1 == t.graph).unwrap().2;
            let old: Ainb = Ainb::parse(raw).unwrap();
            let n: usize = old.els.len();
            let at: Vec<usize> = entry(&old, &t.shape, t.kind).unwrap();
            let vanilla: std::collections::BTreeSet<usize> = reach(&old, t.shape.body, &|_| None);
            assert!(vanilla.iter().any(|i| old.el_name(*i) == PLAY || old.el_name(*i) == PLAY_MODULE) || !old.find_els(PLAY_ONCE).is_empty(), "{}: the vanilla attack plays its animation", t.kind);
            for how in [Hold::Sway, Hold::Freeze] {
                let a: Ainb = Ainb::parse(&patch(raw, &t.shape, how, t.kind).unwrap()).unwrap();
                assert!(a.find_els(BUSY).iter().all(|i| *i < n), "{}: no new node holds a busy result", t.kind);
                for i in a.find_els(PLAY).into_iter().filter(|i| *i >= n) {
                    assert!(el_text(&a, i).contains("prop bool BusyUntilFinished = false"), "{}: a reaction never waits for its clip, its timer ends it", t.kind);
                }
                let latches: Vec<usize> = (n..a.els.len()).filter(|i| a.el_type(*i) == SWITCH && el_text(&a, *i).contains("prop bool IsNoSelectWhenChildBusy = false")).collect();
                assert_eq!(latches.len(), usize::from(t.shape.react.is_some()), "{}: one reaction latch per reacting attack", t.kind);
                for l in &latches {
                    let tail: usize = branch(&a, *l, "True");
                    let ks: Vec<usize> = kids(&a, tail);
                    assert!(a.el_type(tail) == PARALLEL && a.el_name(ks[0]) == COUNTER && el_text(&a, ks[0]).contains(&format!("prop s32 ResultOnFinish = {ON_FINISH}")), "{}: a reaction ends the attack on its own timer, whatever its clip does", t.kind);
                    assert!(reach(&a, tail, &|_| None).iter().all(|i| *i >= n), "{}: the reaction runs nothing of the attack", t.kind);
                }
                let gates: Vec<usize> = (n..a.els.len()).filter(|i| a.el_type(*i) == SWITCH && !latches.contains(i)).collect();
                let top: usize = top_of(&a, &t.shape);
                if let Some(st) = t.shape.state {
                    assert_eq!(top, a.params[st].plugs[at[0]].a as usize);
                }
                for bits in 0..(1u32 << gates.len()) {
                    let pick = |i: usize| -> Option<&'static str> { if latches.contains(&i) { return Some("False"); } gates.iter().position(|g| *g == i).map(|j| if bits & (1 << j) != 0 { "True" } else { "False" }) };
                    let got: std::collections::BTreeSet<usize> = reach(&a, top, &pick);
                    for v in &vanilla {
                        assert!(got.contains(v), "{} ({how:?}, draws {bits:b}): vanilla element {v} ({}) is still run", t.kind, old.el_name(*v));
                    }
                    for i in got.iter().filter(|i| **i >= n) {
                        let ks: Vec<usize> = kids(&a, *i);
                        match a.el_type(*i) {
                            PARALLEL => assert!(ks[0] < n || a.el_name(ks[0]) == COUNTER || a.el_name(ks[0]) == COUNTER_BY_PLUG || a.el_name(ks[0]) == UNTIL, "{}: new parallel {i} ends with the attack, a timer or the wait for a swing", t.kind),
                            SEQUENCE if el_text(&a, *i).contains("IsLoop = false") => assert_eq!(a.el_name(*ks.last().unwrap()), IDLE, "{}: every new sequence ends idle", t.kind),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_jump_can_hold_before_its_crouch() {
        let Some(dir) = dump() else {
            eprintln!("skipped: set OOTRR_ROMFS");
            return;
        };
        let mut rf: Romfs = Romfs::open(&dir).unwrap();
        let found: Vec<(String, String, Vec<u8>)> = copies(&mut rf);
        let t: &Target = &TARGETS[2];
        let sh: Shape = Shape { lead: true, ..t.shape };
        let raw: &[u8] = &found.iter().find(|c| c.1 == t.graph).unwrap().2;
        let old: Ainb = Ainb::parse(raw).unwrap();
        let n: usize = old.els.len();
        let a: Ainb = Ainb::parse(&patch(raw, &sh, Hold::Sway, t.kind).unwrap()).unwrap();
        assert_eq!(a.els.len(), n + sh.added(Hold::Sway));
        let top: usize = top_of(&a, &sh);
        assert_eq!(branch(&a, top, "False"), sh.body);
        let lead: usize = branch(&a, top, "True");
        assert_eq!(a.el_type(lead), SEQUENCE);
        let ks: Vec<usize> = kids(&a, lead);
        assert_eq!(ks.len(), 2);
        assert_eq!(ks[1], sh.body, "after the hold the vanilla jump attack runs from its first frame");
        let hold: Vec<usize> = kids(&a, ks[0]);
        assert!(el_text(&a, ks[0]).contains("prop s32 ResultPolicy = 1"), "the hold timer ends the hold");
        assert_eq!(a.el_name(hold[0]), COUNTER_BY_PLUG);
        rate_of(&a, hold[1], HOLD_RATE);
        assert!(a.find_els(BUSY).iter().all(|i| *i < n));
        let vanilla: std::collections::BTreeSet<usize> = reach(&old, sh.body, &|_| None);
        let got: std::collections::BTreeSet<usize> = reach(&a, lead, &|_| None);
        assert!(vanilla.iter().all(|v| got.contains(v)), "the whole vanilla attack still runs");
    }

    #[test]
    fn a_changed_module_is_refused() {
        assert!(patch(b"nope", &TARGETS[0].shape, Hold::Sway, "t").is_err());
        let mut a: Ainb = crate::ainb::tests::synth();
        assert!(entry(&a, &TARGETS[0].shape, "t").is_err());
        assert!(build(&mut a, &TARGETS[0].shape, Hold::Sway, "t", None).is_err());
    }
}
