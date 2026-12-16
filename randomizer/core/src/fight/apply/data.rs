use crate::byml::Node as Nd;
use crate::fight::recipe::{Kind, Mode, Refusal};
use crate::json::Json as J;

fn shown(n: &Nd) -> &'static str {
    match n {
        Nd::Null => "nothing",
        Nd::Bool(_) => "a true or false",
        Nd::I32(_) | Nd::U32(_) | Nd::I64(_) | Nd::U64(_) => "a whole number",
        Nd::F32(_) | Nd::F64(_) => "a number",
        Nd::Str(_) => "a text",
        Nd::Bin(_) => "binary data",
        Nd::Arr(_) => "a list",
        Nd::Map(_) => "a group of values",
    }
}

fn typed(was: &Nd, to: &J) -> Option<Nd> {
    Some(match (was, to) {
        (Nd::Bool(_), J::Bool(b)) => Nd::Bool(*b),
        (Nd::Str(_), J::Str(s)) => Nd::Str(s.clone()),
        (Nd::F32(_), J::Int(i)) => Nd::F32(*i as f32),
        (Nd::F32(_), J::Num(f)) if f.is_finite() => Nd::F32(*f as f32),
        (Nd::F64(_), J::Int(i)) => Nd::F64(*i as f64),
        (Nd::F64(_), J::Num(f)) if f.is_finite() => Nd::F64(*f),
        (Nd::I32(_), J::Int(i)) => Nd::I32(i32::try_from(*i).ok()?),
        (Nd::U32(_), J::Int(i)) => Nd::U32(u32::try_from(*i).ok()?),
        (Nd::I64(_), J::Int(i)) => Nd::I64(*i),
        (Nd::U64(_), J::Int(i)) => Nd::U64(u64::try_from(*i).ok()?),
        _ => return None,
    })
}

fn fresh(to: &J) -> Option<Nd> {
    Some(match to {
        J::Bool(b) => Nd::Bool(*b),
        J::Str(s) => Nd::Str(s.clone()),
        J::Int(i) => match i32::try_from(*i) {
            Ok(v) => Nd::I32(v),
            Err(_) => Nd::I64(*i),
        },
        J::Num(f) if f.is_finite() => Nd::F32(*f as f32),
        _ => return None,
    })
}

fn bad(kind: Kind, text: String, path: &str) -> Refusal {
    Refusal::new(kind, text).at_card(path)
}

pub fn change(root: &mut Nd, path: &str, mode: Mode, to: Option<&J>) -> Result<Option<String>, Refusal> {
    let names: Vec<&str> = path.split('/').collect();
    let Some((last, walk)) = names.split_last() else {
        return Err(bad(Kind::DataPath, "the path is empty".to_string(), path));
    };
    let mut at: &mut Nd = root;
    for s in walk {
        at = at.get_mut(s).ok_or_else(|| bad(Kind::DataPath, format!("{path}: no value named {s}"), path))?;
        if !matches!(at, Nd::Map(_)) {
            return Err(bad(Kind::DataPath, format!("{path}: {s} is {}, not a group of values", shown(at)), path));
        }
    }
    if !matches!(at, Nd::Map(_)) {
        return Err(bad(Kind::DataPath, format!("{path}: the file holds {}, not a group of values", shown(at)), path));
    }
    match mode {
        Mode::Remove => {
            if !at.remove(last) {
                return Err(bad(Kind::DataPath, format!("{path}: there is no {last} to remove"), path));
            }
            Ok(None)
        }
        Mode::Add => {
            if at.get(last).is_some() {
                return Err(bad(Kind::DataPath, format!("{path}: {last} is already there, use set"), path));
            }
            let v: Nd = to.and_then(fresh).ok_or_else(|| bad(Kind::DataType, format!("{path}: a new value is a number, a text or true or false"), path))?;
            at.set(last, v);
            Ok(None)
        }
        Mode::Set => {
            let was: Nd = at.get(last).cloned().ok_or_else(|| bad(Kind::DataPath, format!("{path}: there is no {last} to set, use add"), path))?;
            let v: Nd = to
                .and_then(|j| typed(&was, j))
                .ok_or_else(|| bad(Kind::DataType, format!("{path}: {last} is {}, the value does not fit it", shown(&was)), path))?;
            if v == was {
                return Ok(Some(format!("{path} already holds that value, nothing changed")));
            }
            at.set(last, v);
            Ok(None)
        }
    }
}
