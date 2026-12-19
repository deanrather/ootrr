use std::collections::BTreeMap as BM;
use std::fs;
use std::io::ErrorKind as IK;
use std::path::{Path as P, PathBuf as PB};
use std::sync::MutexGuard as MG;

use ootrr_core::custom_enemies::pack as pk;
use ootrr_core::enemy_rando::data as ed;
use ootrr_core::error::Res;
use ootrr_core::fight::cards::{Cards as Cs, Names as Nm};
use ootrr_core::fight::recipe::{self as rc, Recipe as Rp};
use ootrr_core::fight::view::{self as fv, Inputs as In};
use ootrr_core::json::{self as jn, Json};
use ootrr_core::romfs::Romfs as Rf;
use ootrr_core::sarc::{self as sr, Entry as En};
use ootrr_web::error::{Fail, Hr};

pub const ENEMY: &str = "Enemy_C_MoblinClub";
#[cfg(test)]
pub const BASE: &str = "Enemy_Moblin_Club";

pub type Out = (u16, Json);

pub struct Entry {
    pub enemy: String,
    pub base: String,
    pub name: String,
    pub has_recipe: bool,
}

fn dir_of(data: &P) -> PB {
    data.join("behaviors")
}

pub(crate) fn file_of(data: &P, enemy: &str) -> PB {
    dir_of(data).join(format!("{enemy}.json"))
}

pub fn all(data: Option<&P>) -> Vec<Entry> {
    let mut map: BM<String, Entry> = BM::new();
    let kd: Option<&ed::Data> = ed::data().ok();
    if let Some(d) = kd {
        for k in d.kinds.values() {
            if k.source != ed::Source::Custom {
                continue;
            }
            let Some(base) = k.base.as_deref().filter(|b| !b.is_empty()) else {
                continue;
            };
            let has_recipe: bool = data.is_some_and(|dir| file_of(dir, &k.id).is_file());
            map.insert(k.id.clone(), Entry { enemy: k.id.clone(), base: base.to_string(), name: k.name.clone(), has_recipe });
        }
    }
    if let Some(dir) = data
        && let Ok(rd) = fs::read_dir(dir_of(dir))
    {
        for e in rd.flatten() {
            let p: PB = e.path();
            if p.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&p) else {
                continue;
            };
            let Ok(r) = rc::parse(&text) else {
                continue;
            };
            if let Some(cur) = map.get_mut(&r.enemy) {
                cur.has_recipe = true;
            } else {
                let name: String = kd.and_then(|d| d.kinds.get(&r.base)).map(|k| k.name.clone()).unwrap_or_else(|| r.enemy.trim_start_matches("Enemy_C_").to_string());
                map.insert(r.enemy.clone(), Entry { enemy: r.enemy, base: r.base, name, has_recipe: true });
            }
        }
    }
    let mut out: Vec<Entry> = map.into_values().collect();
    out.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.enemy.cmp(&b.enemy)));
    out
}

pub fn base_of(data: Option<&P>, enemy: &str) -> Option<String> {
    all(data).into_iter().find(|e| e.enemy == enemy).map(|e| e.base)
}

pub fn name_of(enemy: &str) -> String {
    all(None).into_iter().find(|e| e.enemy == enemy).map_or_else(|| "enemy".to_string(), |e| e.name)
}

pub fn list(data: Option<&P>) -> Json {
    let rows: Vec<Json> = all(data)
        .into_iter()
        .map(|e| Json::obj().with("enemy", Json::Str(e.enemy)).with("base", Json::Str(e.base)).with("name", Json::Str(e.name)).with("has_recipe", Json::Bool(e.has_recipe)))
        .collect();
    Json::obj().with("enemies", Json::Arr(rows))
}

fn other(enemy: &str) -> Fail {
    Fail::bad(&format!("{enemy} is not a known custom enemy"))
}

pub fn ours(data: Option<&P>, enemy: &str) -> Hr<String> {
    base_of(data, enemy).ok_or_else(|| other(enemy))
}

#[cfg(test)]
pub(crate) fn file(data: &P) -> PB {
    file_of(data, ENEMY)
}

fn empty_recipe(enemy: &str, base: &str) -> Json {
    Json::obj()
        .with("format", Json::Int(i64::from(rc::FORMAT_V2)))
        .with("enemy", Json::Str(enemy.to_string()))
        .with("base", Json::Str(base.to_string()))
        .with("changes", Json::Arr(Vec::new()))
}

fn look(game: &P, r: &Rp) -> Res<Json> {
    let mut rf: Rf = Rf::open(game)?;
    let pack: Vec<En> = sr::parse(&rf.read_zs(&pk::pack_of(&r.base))?)?;
    let asb_path: String = format!("AS/{}.root.asb.zs", r.base);
    let asb: Option<Vec<u8>> = if rf.has(&asb_path)? { Some(rf.read_zs(&asb_path)?) } else { None };
    let (cs, nm): (Cs, Nm) = (Cs::load()?, Nm::load()?);
    Ok(fv::view(&In { pack: &pack, recipe: r, cards: &cs, names: &nm, asb: asb.as_deref() }, &mut rf))
}

fn checked(game: Option<&P>, data: Option<&P>, rec: &Json) -> Hr<Result<(Rp, Json), Json>> {
    let enemy: &str = rec.get("enemy").and_then(Json::as_str).unwrap_or("");
    let want_base: String = ours(data, enemy)?;
    if rec.get("base").and_then(Json::as_str) != Some(want_base.as_str()) {
        return Err(other(enemy));
    }
    let r: Rp = match rc::parse(&rec.to_string()) {
        Ok(r) => r,
        Err(f) => return Ok(Err(Json::obj().with("refusal", f.json()))),
    };
    let g: &P = game.ok_or_else(|| Fail::new(409, "the behavior page reads the game from one folder or package: open it without an update"))?;
    let v: Json = look(g, &r)?;
    Ok(Ok((r, Json::obj().with("view", v).with("recipe", rec.clone()))))
}

fn need(data: Option<&P>) -> Hr<&P> {
    data.ok_or_else(|| Fail::new(404, "no ootrr data folder"))
}

pub fn view(game: Option<&P>, data: Option<&P>, enemy: &str) -> Hr<Out> {
    let base: String = ours(data, enemy)?;
    let p: PB = file_of(need(data)?, enemy);
    let rec: Json = match fs::read_to_string(&p) {
        Ok(text) => jn::parse(&text).map_err(|e| Fail::new(422, &format!("{}: {e}", p.display())))?,
        Err(e) if e.kind() == IK::NotFound => empty_recipe(enemy, &base),
        Err(e) => return Err(Fail::new(500, &format!("{} was not read: {e}", p.display()))),
    };
    check(game, data, &rec)
}

pub fn check(game: Option<&P>, data: Option<&P>, rec: &Json) -> Hr<Out> {
    Ok(match checked(game, data, rec)? {
        Ok((_, a)) => (200, a),
        Err(b) => (422, b),
    })
}

pub fn save(game: Option<&P>, data: Option<&P>, rec: &Json) -> Hr<Out> {
    let d: &P = need(data)?;
    let (r, a): (Rp, Json) = match checked(game, data, rec)? {
        Ok(x) => x,
        Err(b) => return Ok((422, b)),
    };
    if let Some(f) = a.get("view").and_then(|v| v.get("refusal")).filter(|f| **f != Json::Null) {
        let f: Json = f.clone();
        return Ok((422, a.with("refusal", f)));
    }
    let p: PB = file_of(d, &r.enemy);
    let _g: MG<'static, ()> = crate::data_lock::hold();
    let same: bool = match fs::read_to_string(&p) {
        Ok(t) => rc::parse(&t).is_ok_and(|o| o == r),
        Err(e) if e.kind() == IK::NotFound => false,
        Err(e) => return Err(Fail::new(500, &format!("{} was not read: {e}", p.display()))),
    };
    if !same {
        let fail = |e: String| Fail::new(500, &format!("{} was not saved: {e}", p.display()));
        fs::create_dir_all(dir_of(d)).map_err(|e| fail(e.to_string()))?;
        crate::logic_win::write_atomic(&p, &rc::write(&r)).map_err(|e| fail(e.to_string()))?;
    }
    Ok((200, a))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const SHIPPED: &str = include_str!("../../data/behaviors/Enemy_C_MoblinClub.json");

    pub fn game() -> Option<PB> {
        let p: PB = std::env::var_os(crate::opts::ENV).filter(|r| !r.is_empty()).map(PB::from)?;
        p.join("Pack").is_dir().then_some(p)
    }

    pub fn data(name: &str) -> PB {
        let d: PB = std::env::temp_dir().join(format!("ootrr-devtools-fight-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(dir_of(&d)).unwrap();
        fs::write(file(&d), SHIPPED).unwrap();
        d
    }

    pub fn changed() -> Json {
        let mut r: Rp = rc::parse(SHIPPED).unwrap();
        r.changes.pop();
        jn::parse(&rc::write(&r)).unwrap()
    }

    fn refusal(j: &Json) -> &Json {
        j.get("refusal").unwrap_or_else(|| panic!("no refusal in {j}"))
    }

    #[test]
    fn feat_the_view_shows_both_levels_of_his_saved_fight() {
        let Some(g) = game() else {
            return;
        };
        let d: PB = data("view");
        let (st, a): Out = view(Some(&g), Some(&d), ENEMY).unwrap();
        let v: &Json = a.get("view").unwrap();
        let ids: Vec<&str> = v.get("levels").and_then(Json::as_arr).unwrap().iter().filter_map(|l| l.get("id").and_then(Json::as_str)).collect();
        println!("levels {ids:?}, refusal {}", v.get("refusal").unwrap());
        assert_eq!((st, ids.len() >= 2, ids.contains(&"fight"), ids.contains(&"swing"), v.get("refusal")), (200, true, true, true, Some(&Json::Null)));
        assert_eq!(v.get("enemy").and_then(Json::as_str), Some(ENEMY));
        assert_eq!(a.get("recipe"), Some(&jn::parse(SHIPPED).unwrap()));
        let t: std::time::Instant = std::time::Instant::now();
        let (st, _): Out = check(Some(&g), Some(&d), &changed()).unwrap();
        println!("one check took {} ms", t.elapsed().as_millis());
        assert_eq!(st, 200);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn feat_a_recipe_that_does_not_parse_is_refused_with_the_view_s_refusal_fields() {
        let d: PB = data("parse");
        let bad: Json = jn::parse(&format!(r#"{{"format": 3, "enemy": "{ENEMY}", "base": "{BASE}", "changes": []}}"#)).unwrap();
        for (st, a) in [check(None, Some(&d), &bad).unwrap(), save(None, Some(&d), &bad).unwrap()] {
            let f: &Json = refusal(&a);
            let keys: Vec<&str> = f.as_obj().unwrap().iter().map(|(k, _)| k.as_str()).collect();
            assert_eq!((st, f.get("kind").and_then(Json::as_str)), (422, Some("format")), "{a}");
            assert_eq!(keys, ["kind", "change", "card", "exit", "count", "text"]);
        }
        assert_eq!(fs::read_to_string(file(&d)).unwrap(), SHIPPED);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn feat_a_recipe_the_view_refuses_is_not_saved_and_the_old_file_stays() {
        let Some(g) = game() else {
            return;
        };
        let d: PB = data("refused");
        let mut r: Rp = rc::parse(SHIPPED).unwrap();
        r.changes.push(r.changes[0].clone());
        if let Some(rc::Change::Set { node: rc::Card::Node(n), .. }) = r.changes.last_mut() {
            n.guid = "00000000000000000000000000000000".to_string();
        }
        let bad: Json = jn::parse(&rc::write(&r)).unwrap();
        let (st, a): Out = save(Some(&g), Some(&d), &bad).unwrap();
        println!("refused: {}", refusal(&a));
        assert_eq!((st, refusal(&a).get("kind").is_some()), (422, true));
        assert_eq!(fs::read(file(&d)).unwrap(), SHIPPED.as_bytes());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn feat_a_saved_recipe_reads_back_equal_and_the_shipped_one_is_left_byte_equal() {
        let Some(g) = game() else {
            return;
        };
        let d: PB = data("save");
        let shipped: Json = jn::parse(SHIPPED).unwrap();
        assert_eq!(save(Some(&g), Some(&d), &shipped).unwrap().0, 200);
        assert_eq!(fs::read(file(&d)).unwrap(), SHIPPED.as_bytes());
        let c: Json = changed();
        assert_eq!(save(Some(&g), Some(&d), &c).unwrap().0, 200);
        let back: Out = view(Some(&g), Some(&d), ENEMY).unwrap();
        assert_eq!(rc::parse(&back.1.get("recipe").unwrap().to_string()).unwrap(), rc::parse(&c.to_string()).unwrap());
        assert!(fs::read_dir(dir_of(&d)).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn feat_dinolfos_view_and_list_work() {
        let d: PB = data("dinolfos");
        fs::write(file_of(&d, "Enemy_C_Dinolfos"), include_str!("../../data/behaviors/Enemy_C_Dinolfos.json")).unwrap();
        let l: Json = list(Some(&d));
        let arr: &[Json] = l.get("enemies").and_then(Json::as_arr).unwrap();
        assert!(arr.len() >= 43, "expected >= 43 enemies, got {}", arr.len());
        let names: Vec<&str> = arr.iter().filter_map(|x| x.get("name").and_then(Json::as_str)).collect();
        let mut sorted: Vec<&str> = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
        let club: &Json = arr.iter().find(|x| x.get("enemy").and_then(Json::as_str) == Some(ENEMY)).unwrap();
        assert_eq!(club.get("has_recipe"), Some(&Json::Bool(true)));
        let dino: &Json = arr.iter().find(|x| x.get("enemy").and_then(Json::as_str) == Some("Enemy_C_Dinolfos")).unwrap();
        assert_eq!(dino.get("has_recipe"), Some(&Json::Bool(true)));
        let anubis: &Json = arr.iter().find(|x| x.get("enemy").and_then(Json::as_str) == Some("Enemy_C_Anubis")).unwrap();
        assert_eq!(anubis.get("has_recipe"), Some(&Json::Bool(false)));
        let Some(g) = game() else {
            let _ = fs::remove_dir_all(&d);
            return;
        };
        let (st, a): Out = view(Some(&g), Some(&d), "Enemy_C_Dinolfos").unwrap();
        let v: &Json = a.get("view").unwrap();
        assert_eq!((st, v.get("refusal")), (200, Some(&Json::Null)));
        assert_eq!(v.get("enemy_name").and_then(Json::as_str), Some("Dinolfos"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn feat_view_synthesizes_empty_v2_recipe_for_custom_enemy_without_file() {
        let Some(g) = game() else {
            return;
        };
        let d: PB = data("synth");
        for (enemy, base) in [("Enemy_C_Anubis", "Enemy_Anubis"), ("Enemy_C_KnuckleBlack", "Enemy_IronKnuckle_Black")] {
            assert!(!file_of(&d, enemy).exists());
            let (st, a): Out = view(Some(&g), Some(&d), enemy).unwrap();
            let v: &Json = a.get("view").unwrap();
            let r: &Json = a.get("recipe").unwrap();
            assert_eq!((st, v.get("refusal")), (200, Some(&Json::Null)), "{enemy}: {v}");
            assert_eq!(r.get("format"), Some(&Json::Int(2)));
            assert_eq!(r.get("enemy").and_then(Json::as_str), Some(enemy));
            assert_eq!(r.get("base").and_then(Json::as_str), Some(base));
            assert_eq!(r.get("changes").and_then(Json::as_arr).map(<[Json]>::len), Some(0));
            assert!(!file_of(&d, enemy).exists());
        }
        let _ = fs::remove_dir_all(&d);
    }
}
