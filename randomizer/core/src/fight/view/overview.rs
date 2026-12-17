use super::enemy::{base_value, changed, FILE};
use super::{graph_in, module_name, MODULE_END};
use crate::ainb::Ainb;
use crate::byml::Byml as By;
use crate::custom_enemies::pack as pk;
use crate::difficulty::size_shapes::unwork;
use crate::fight::recipe::Recipe;
use crate::json::Json as J;
use crate::sarc::Entry;

const LATER: &str = "This version does not write this value yet.";
const LATER_CARD: (&str, &str) = ("Opening this card", "later version");

#[derive(Clone, Copy, PartialEq)]
enum Src {
    Sight,
    Counter,
    Seq,
    Life,
}

struct Val {
    name: &'static str,
    unit: &'static str,
    src: Src,
    paths: &'static [&'static str],
    flip: bool,
}

const fn v(name: &'static str, unit: &'static str, src: Src, paths: &'static [&'static str]) -> Val {
    Val { name, unit, src, paths, flip: false }
}

const fn down(name: &'static str, unit: &'static str, paths: &'static [&'static str]) -> Val {
    Val { name, unit, src: Src::Sight, paths, flip: true }
}

const NOTICES: [Val; 6] = [
    v("Sees Link from", "m", Src::Sight, &["SightParam/DiscoverHorizontalRange"]),
    v("Sees to each side", "\u{b0}", Src::Sight, &["SightParam/DiscoverAngle"]),
    v("Sees up to", "m above", Src::Sight, &["SightParam/DiscoverVerticalRangeMax", "SightParam/DiscoverVerticalCloseRangeMax"]),
    down("Sees down to", "m below", &["SightParam/DiscoverVerticalRangeMin", "SightParam/DiscoverVerticalCloseRangeMin"]),
    v("Walls block his view", "", Src::Sight, &["SightParam/IsCastRayForSightOcclusion"]),
    v("Senses Link without seeing him", "m", Src::Sight, &["IntuitionParam/Range"]),
];

const LOSES: [Val; 4] = [
    v("Loses sight of Link at", "m", Src::Sight, &["SightParam/TrackHorizontalRange"]),
    v("Or above him by", "m", Src::Sight, &["SightParam/TrackVerticalRangeMax", "SightParam/TrackVerticalCloseRangeMax"]),
    down("Or below him by", "m", &["SightParam/TrackVerticalRangeMin", "SightParam/TrackVerticalCloseRangeMin"]),
    v("Gives up after", "", Src::Counter, &["CounterDefine/Brain_LoseSightOfTarget/Setting/Default/Counter"]),
];

const STUNNED: [Val; 4] = [
    v("Hookshot stuns him", "", Src::Seq, &["InterruptSeqParam/IsInterruptHookshot"]),
    v("Light stuns him", "", Src::Seq, &["InterruptSeqParam/IsInterruptLightChemical"]),
    v("Fire stops him", "", Src::Seq, &["InterruptSeqParam/IsInterruptCombust"]),
    v("Ice stops him", "", Src::Seq, &["InterruptSeqParam/IsInterruptFrozen"]),
];

const DYING: [Val; 1] = [v("Life", "", Src::Life, &["MaxLife"])];

struct St {
    id: &'static str,
    title: &'static str,
    kind: &'static str,
    says: &'static str,
    open: Option<&'static str>,
    vals: &'static [Val],
    ro: &'static [(&'static str, &'static str)],
}

const STATES: [St; 6] = [
    St { id: "appears", title: "He appears", kind: "lock", says: "The map loads, or he is made.", open: None, vals: &[], ro: &[] },
    St { id: "waiting", title: "Waiting", kind: "wait", says: "Stands still and watches for Link. He never wanders: he has no way to walk.", open: None, vals: &[], ro: &[("Game's name", "Wait"), LATER_CARD] },
    St { id: "fight", title: "Fight", kind: "act", says: "What he does about Link. You edit this.", open: Some("fight"), vals: &[], ro: &[("Game's name", "LandBattle")] },
    St { id: "hit", title: "Hit", kind: "lock", says: "Flinches, when a hit does not kill him.", open: None, vals: &[], ro: &[LATER_CARD] },
    St { id: "stunned", title: "Stunned", kind: "lock", says: "Stands dazed, then goes on.", open: None, vals: &STUNNED, ro: &[LATER_CARD] },
    St { id: "dying", title: "Dying", kind: "lock", says: "His life is gone.", open: None, vals: &DYING, ro: &[LATER_CARD] },
];

struct Ar {
    id: &'static str,
    from: &'static str,
    to: &'static str,
    title: Option<&'static str>,
    says: Option<&'static str>,
    vals: &'static [Val],
    ro: &'static [(&'static str, &'static str)],
}

const ARROWS: [Ar; 3] = [
    Ar { id: "begins", from: "appears", to: "waiting", title: None, says: None, vals: &[], ro: &[] },
    Ar { id: "notices", from: "waiting", to: "fight", title: Some("Notices Link"), says: Some("Waiting goes to Fight when Link is inside all of these, or close enough to be sensed."), vals: &NOTICES, ro: &[] },
    Ar {
        id: "loses",
        from: "fight",
        to: "waiting",
        title: Some("Loses Link"),
        says: Some("Fight goes back to Waiting when any of these is true. He finishes the swing he is in first."),
        vals: &LOSES,
        ro: &[("Link leaves his territory", "set where he is placed"), ("Link leaves the room", "in dungeons")],
    },
];

struct Files<'a> {
    sight: Option<&'a [u8]>,
    counter: Option<&'a [u8]>,
    seq: Option<&'a [u8]>,
    life: Option<&'a [u8]>,
}

fn entry<'a>(es: &'a [Entry], name: &str) -> Option<&'a [u8]> {
    es.iter().find(|e| e.name == name).map(|e| e.data.as_slice())
}

fn refd<'a>(es: &'a [Entry], from: Option<&[u8]>, path: &str) -> Option<&'a [u8]> {
    let y: By = By::parse(from?).ok()?;
    let r: &str = path.split('/').try_fold(&y.root, |n, s| n.get(s))?.as_str()?;
    let p: String = r.strip_prefix('?').map_or_else(|| unwork(r), |s| Some(s.to_string()))?;
    entry(es, &p)
}

fn files<'a>(es: &'a [Entry], base: &str) -> Files<'a> {
    let actor: Option<&[u8]> = entry(es, &pk::actor_file(base));
    let bsa: Option<&[u8]> = refd(es, actor, "Components/BSARef");
    let sched: Option<&[u8]> = refd(es, bsa, "SchedulerParamPath");
    let life: Option<&[u8]> = refd(es, actor, "Components/LifeRef");
    Files {
        sight: entry(es, &pk::perception_file(base)),
        counter: refd(es, actor, "Components/GeneralCounterRef"),
        seq: refd(es, sched, "InterruptSeqParam"),
        life: refd(es, life, "LifeParameters"),
    }
}

fn times(j: &J, s: f64) -> J {
    match j {
        J::Num(f) => J::Num(f * s + 0.0),
        J::Int(i) if s < 0.0 => J::Int(-i),
        _ => j.clone(),
    }
}

fn value(w: &Val, fs: &Files, r: &Recipe) -> J {
    let raw: Option<&[u8]> = match w.src {
        Src::Sight => fs.sight,
        Src::Counter => fs.counter,
        Src::Seq => fs.seq,
        Src::Life => fs.life,
    };
    let stored: J = base_value(raw, w.paths[0]);
    let scale: f64 = if w.flip && stored.as_f64().is_some_and(|x| x < 0.0) { -1.0 } else { 1.0 };
    let set: bool = w.src == Src::Sight;
    let now: Option<&J> = if set { w.paths.iter().find_map(|p| changed(r, p)) } else { None };
    let base: J = times(&stored, scale);
    J::obj()
        .with("name", J::from(w.name))
        .with("unit", J::from(w.unit))
        .with("value", now.map_or_else(|| base.clone(), |n| times(n, scale)))
        .with("base", base)
        .with("changed", J::Bool(now.is_some()))
        .with("not_tried", J::Bool(true))
        .with("tried", J::from("no"))
        .with("scale", J::Num(scale))
        .with("set", if set { J::obj().with("file", J::from(FILE)).with("paths", J::strs(w.paths.iter().copied())) } else { J::Null })
        .with("read_only", if set { J::Null } else { J::from(LATER) })
}

fn rows(ro: &[(&str, &str)]) -> J {
    J::Arr(ro.iter().map(|(n, t)| J::obj().with("name", J::from(*n)).with("text", J::from(*t))).collect())
}

fn opt(s: Option<&str>) -> J {
    s.map_or(J::Null, J::from)
}

fn stands(es: &[Entry], base: &str) -> Result<(), String> {
    let m: String = module_name(es)?;
    let stem: &str = m.trim_start_matches("AI/").trim_end_matches(MODULE_END);
    let wait: String = format!("{stem}.brain.wait.module");
    let land: String = format!("{stem}.brain.landbattle.module");
    let root: String = format!("{base}.brain.root");
    for (name, node, what) in [(&wait, None, "Waiting and Notices Link"), (&land, None, "Fight and Loses Link"), (&root, Some(0), "where Loses Link leads")] {
        let a: Ainb = graph_in(es, &format!("AI/{name}.ainb")).map_err(|e| format!("The overview shows {what} from {name}, and {e}"))?;
        if let Some(n) = node {
            if a.els.len() <= n {
                return Err(format!("The overview shows {what} from {name} node {n}, and it has no node {n}"));
            }
        }
    }
    Ok(())
}

pub fn json(es: &[Entry], r: &Recipe, base: &str) -> J {
    let top: J = J::obj().with("id", J::from("overview")).with("title", J::from("Overview"));
    if let Err(e) = stands(es, base) {
        return top.with("error", J::from(e.as_str())).with("states", J::Arr(Vec::new())).with("arrows", J::Arr(Vec::new()));
    }
    let fs: Files = files(es, base);
    let states: Vec<J> = STATES
        .iter()
        .map(|s| {
            J::obj()
                .with("id", J::from(s.id))
                .with("title", J::from(s.title))
                .with("kind", J::from(s.kind))
                .with("says", J::from(s.says))
                .with("open", opt(s.open))
                .with("values", J::Arr(s.vals.iter().map(|w| value(w, &fs, r)).collect()))
                .with("read_only", rows(s.ro))
        })
        .collect();
    let arrows: Vec<J> = ARROWS
        .iter()
        .map(|a| {
            J::obj()
                .with("id", J::from(a.id))
                .with("from", J::from(a.from))
                .with("to", J::from(a.to))
                .with("title", opt(a.title))
                .with("says", opt(a.says))
                .with("values", J::Arr(a.vals.iter().map(|w| value(w, &fs, r)).collect()))
                .with("read_only", rows(a.ro))
        })
        .collect();
    top.with("error", J::Null).with("states", J::Arr(states)).with("arrows", J::Arr(arrows))
}
