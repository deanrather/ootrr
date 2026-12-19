use super::{graph_in, module_name, MODULE_END};
use crate::ainb::Ainb;
use crate::byml::{Byml as By, Node as Nd};
use crate::custom_enemies::pack as pk;
use crate::difficulty::size_shapes::unwork;
use crate::fight::apply::{COUNTER, LIFE, SEQ, SIGHT};
use crate::fight::recipe::{Change, Mode, Recipe};
use crate::json::Json as J;
use crate::sarc::Entry;

const LATER_CARD: (&str, &str) = ("Editing", "Not editable yet");

struct Val {
    name: &'static str,
    unit: &'static str,
    file: &'static str,
    paths: &'static [&'static str],
    flip: bool,
    tried: bool,
}

const fn v(name: &'static str, unit: &'static str, file: &'static str, paths: &'static [&'static str]) -> Val {
    Val { name, unit, file, paths, flip: false, tried: false }
}

const fn v_tried(name: &'static str, unit: &'static str, file: &'static str, paths: &'static [&'static str]) -> Val {
    Val { name, unit, file, paths, flip: false, tried: true }
}

const fn down(name: &'static str, unit: &'static str, paths: &'static [&'static str]) -> Val {
    Val { name, unit, file: SIGHT, paths, flip: true, tried: false }
}

const NOTICES: [Val; 6] = [
    v_tried("Sight distance", "m", SIGHT, &["SightParam/DiscoverHorizontalRange"]),
    v("Sight angle", "\u{b0}", SIGHT, &["SightParam/DiscoverAngle"]),
    v("Sight range (up)", "m", SIGHT, &["SightParam/DiscoverVerticalRangeMax", "SightParam/DiscoverVerticalCloseRangeMax"]),
    down("Sight range (down)", "m", &["SightParam/DiscoverVerticalRangeMin", "SightParam/DiscoverVerticalCloseRangeMin"]),
    v("Walls block sight", "", SIGHT, &["SightParam/IsCastRayForSightOcclusion"]),
    v("Proximity sense range", "m", SIGHT, &["IntuitionParam/Range"]),
];

const LOSES: [Val; 4] = [
    v("Lose-sight distance", "m", SIGHT, &["SightParam/TrackHorizontalRange"]),
    v("Lose-sight range (up)", "m", SIGHT, &["SightParam/TrackVerticalRangeMax", "SightParam/TrackVerticalCloseRangeMax"]),
    down("Lose-sight range (down)", "m", &["SightParam/TrackVerticalRangeMin", "SightParam/TrackVerticalCloseRangeMin"]),
    v("Give-up delay", "", COUNTER, &["CounterDefine/Brain_LoseSightOfTarget/Setting/Default/Counter"]),
];

const STUNNED: [Val; 4] = [
    v("Stunned by Hookshot", "", SEQ, &["InterruptSeqParam/IsInterruptHookshot"]),
    v("Stunned by Deku Nut / Light", "", SEQ, &["InterruptSeqParam/IsInterruptLightChemical"]),
    v("Stunned by Fire", "", SEQ, &["InterruptSeqParam/IsInterruptCombust"]),
    v("Stunned by Ice", "", SEQ, &["InterruptSeqParam/IsInterruptFrozen"]),
];

const DYING: [Val; 1] = [v_tried("Max HP", "", LIFE, &["MaxLife"])];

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
    St { id: "appears", title: "Spawn", kind: "lock", says: "Enemy loads or spawns into the room.", open: None, vals: &[], ro: &[] },
    St { id: "waiting", title: "Idle", kind: "wait", says: "Waits and watches for Link.", open: None, vals: &[], ro: &[("Engine state", "Wait"), LATER_CARD] },
    St { id: "fight", title: "Fight", kind: "act", says: "Active combat behavior. Click below to edit.", open: Some("fight"), vals: &[], ro: &[("Engine state", "LandBattle")] },
    St { id: "hit", title: "Hit", kind: "lock", says: "Flinches from a non-lethal hit.", open: None, vals: &[], ro: &[LATER_CARD] },
    St { id: "stunned", title: "Stunned", kind: "lock", says: "Temporarily stunned, then resumes.", open: None, vals: &STUNNED, ro: &[LATER_CARD] },
    St { id: "dying", title: "Defeated", kind: "lock", says: "Health reaches 0.", open: None, vals: &DYING, ro: &[LATER_CARD] },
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
    Ar { id: "notices", from: "waiting", to: "fight", title: Some("Notices Link"), says: Some("Enters Fight when Link is within sight range/angle or proximity sense range."), vals: &NOTICES, ro: &[] },
    Ar {
        id: "loses",
        from: "fight",
        to: "waiting",
        title: Some("Loses Link"),
        says: Some("Returns to Idle when any condition is met (finishes current attack first)."),
        vals: &LOSES,
        ro: &[("Leaves territory", "Set by map placement"), ("Leaves dungeon room", "In dungeons")],
    },
];

pub struct Files<'a>([(&'static str, Option<&'a [u8]>); 4]);

impl Files<'_> {
    fn stored(&self, w: &Val) -> (J, f64) {
        let j: J = base_value(self.0.iter().find(|x| x.0 == w.file).and_then(|x| x.1), w.paths[0]);
        let scale: f64 = if w.flip && j.as_f64().is_some_and(|x| x < 0.0) { -1.0 } else { 1.0 };
        (j, scale)
    }
}

fn walk<'a>(root: &'a Nd, path: &str) -> Option<&'a Nd> {
    path.split('/').try_fold(root, |n, s| n.get(s))
}

fn json_of(n: &Nd) -> J {
    match n {
        Nd::Bool(b) => J::Bool(*b),
        Nd::I32(v) => J::Int(i64::from(*v)),
        Nd::U32(v) => J::Int(i64::from(*v)),
        Nd::I64(v) => J::Int(*v),
        Nd::F32(v) => J::Num((f64::from(*v) * 10000.0).round() / 10000.0),
        Nd::F64(v) => J::Num(*v),
        Nd::Str(s) => J::from(s.as_str()),
        _ => J::Null,
    }
}

fn base_value(file: Option<&[u8]>, path: &str) -> J {
    let Some(raw) = file else {
        return J::Null;
    };
    match By::parse(raw) {
        Ok(y) => walk(&y.root, path).map_or(J::Null, json_of),
        Err(_) => J::Null,
    }
}

fn changed<'a>(r: &'a Recipe, file: &str, path: &str) -> Option<&'a J> {
    r.changes.iter().rev().find_map(|c| match c {
        Change::Data { file: f, path: p, mode: Mode::Set, to: Some(t) } if f == file && p == path => Some(t),
        _ => None,
    })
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

pub fn files<'a>(es: &'a [Entry], base: &str) -> Files<'a> {
    let actor: Option<&[u8]> = entry(es, &pk::actor_file(base));
    let bsa: Option<&[u8]> = refd(es, actor, "Components/BSARef");
    let sched: Option<&[u8]> = refd(es, bsa, "SchedulerParamPath");
    let life: Option<&[u8]> = refd(es, actor, "Components/LifeRef");
    Files([
        (SIGHT, entry(es, &pk::perception_file(base))),
        (COUNTER, refd(es, actor, "Components/GeneralCounterRef")),
        (SEQ, refd(es, sched, SEQ)),
        (LIFE, refd(es, life, LIFE)),
    ])
}

fn times(j: &J, s: f64) -> J {
    match j {
        J::Num(f) => J::Num(f * s + 0.0),
        J::Int(i) if s < 0.0 => J::Int(-i),
        _ => j.clone(),
    }
}

fn value(w: &Val, fs: &Files, r: &Recipe) -> J {
    let (stored, scale): (J, f64) = fs.stored(w);
    let now: Option<&J> = w.paths.iter().find_map(|p| changed(r, w.file, p));
    let base: J = times(&stored, scale);
    J::obj()
        .with("name", J::from(w.name))
        .with("unit", J::from(w.unit))
        .with("value", now.map_or_else(|| base.clone(), |n| times(n, scale)))
        .with("base", base)
        .with("changed", J::Bool(now.is_some()))
        .with("not_tried", J::Bool(!w.tried))
        .with("tried", J::from(if w.tried { "yes" } else { "no" }))
        .with("scale", J::Num(scale))
        .with("set", J::obj().with("file", J::from(w.file)).with("paths", J::strs(w.paths.iter().copied())))
        .with("read_only", J::Null)
}

pub struct Told {
    pub place: &'static str,
    pub name: &'static str,
    pub unit: &'static str,
    pub was: J,
    pub scale: f64,
    pub twin: bool,
}

pub fn told(fs: &Files, r: &Recipe, file: &str, path: &str) -> Option<Told> {
    let mut all = STATES.iter().map(|s| (s.title, s.vals)).chain(ARROWS.iter().map(|a| (a.title.unwrap_or_default(), a.vals)));
    let (place, w): (&'static str, &'static Val) = all.find_map(|(t, vs)| vs.iter().find(|w| w.file == file && w.paths.contains(&path)).map(|w| (t, w)))?;
    let (was, scale): (J, f64) = fs.stored(w);
    let twin: bool = w.paths[0] != path && changed(r, file, w.paths[0]).is_some_and(|x| Some(x) == changed(r, file, path));
    Some(Told { place, name: w.name, unit: w.unit, was, scale, twin })
}

fn rows(ro: &[(&str, &str)]) -> J {
    J::Arr(ro.iter().map(|(n, t)| J::obj().with("name", J::from(*n)).with("text", J::from(*t))).collect())
}

fn opt(s: Option<&str>) -> J {
    s.map_or(J::Null, J::from)
}

fn stands(es: &[Entry], base: &str) -> Result<(), String> {
    let m: String = module_name(es)?;
    let stem: &str = &m["AI/".len()..m.len() - MODULE_END.len()];
    let root: String = format!("{base}.brain.root");
    let mut checks: Vec<(String, Option<usize>, &str)> = Vec::new();
    if base == "Enemy_Moblin_Club" {
        checks.push((format!("{stem}.brain.wait.module"), None, "Waiting and Notices Link"));
        checks.push((format!("{stem}.brain.landbattle.module"), None, "Fight and Loses Link"));
    }
    checks.push((root, Some(0), "where Loses Link leads"));
    for (name, node, what) in &checks {
        let a: Ainb = graph_in(es, &format!("AI/{name}.ainb")).map_err(|e| format!("The overview shows {what} from {name}, and {e}"))?;
        if let Some(n) = node {
            if a.els.len() <= *n {
                return Err(format!("The overview shows {what} from {name} node {n}, and it has no node {n}"));
            }
        }
    }
    Ok(())
}

pub fn json(es: &[Entry], fs: &Files, r: &Recipe, base: &str) -> J {
    let top: J = J::obj().with("id", J::from("overview")).with("title", J::from("Overview"));
    if let Err(e) = stands(es, base) {
        return top.with("error", J::from(e.as_str())).with("states", J::Arr(Vec::new())).with("arrows", J::Arr(Vec::new()));
    }
    let states: Vec<J> = STATES
        .iter()
        .map(|s| {
            J::obj()
                .with("id", J::from(s.id))
                .with("title", J::from(s.title))
                .with("kind", J::from(s.kind))
                .with("says", J::from(s.says))
                .with("open", opt(s.open))
                .with("values", J::Arr(s.vals.iter().map(|w| value(w, fs, r)).collect()))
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
                .with("values", J::Arr(a.vals.iter().map(|w| value(w, fs, r)).collect()))
                .with("read_only", rows(a.ro))
        })
        .collect();
    top.with("error", J::Null).with("states", J::Arr(states)).with("arrows", J::Arr(arrows))
}
