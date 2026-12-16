use ootrr_core::error::Res;
use ootrr_core::json::Json;
use ootrr_core::tex::bntx::{self, Tex};
use ootrr_core::tex::image::Img;
use ootrr_core::tex::png;
use ootrr_core::tex::surface;

use crate::check_actor::{model_file, read_dec};
use crate::library::Library;

pub const MAX_NAME: usize = 96;
const SUFFIX: &str = "_Alb";

pub fn valid(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_NAME && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn names(model: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut at: usize = 0;
    while at < model.len() {
        if !(model[at].is_ascii_alphanumeric() || model[at] == b'_') {
            at += 1;
            continue;
        }
        let mut end: usize = at;
        while end < model.len() && (model[end].is_ascii_alphanumeric() || model[end] == b'_') {
            end += 1;
        }
        let run: &str = std::str::from_utf8(&model[at..end]).unwrap_or_default();
        if run.ends_with(SUFFIX) && run.len() <= MAX_NAME {
            out.push(run.to_string());
        }
        at = end;
    }
    out
}

fn tex_path(name: &str) -> String {
    format!("Tex/{name}.bntx.zs")
}

fn read_tex(lib: &mut Library, name: &str) -> Res<Option<(Vec<u8>, Tex)>> {
    let Some(raw) = read_dec(lib, &tex_path(name), None)? else {
        return Ok(None);
    };
    let all: Vec<Tex> = bntx::parse(&raw)?;
    let found: Option<Tex> = bntx::find(&all, name).cloned().or_else(|| all.first().cloned());
    Ok(found.map(|t| (raw, t)))
}

pub fn list(lib: &mut Library, kind: &str) -> Res<Result<Json, String>> {
    let path: String = match model_file(lib, kind, None)? {
        Ok(p) => p,
        Err(why) => return Ok(Err(format!("{kind} has no model to read: {why}"))),
    };
    let Some(model) = read_dec(lib, &path, None)? else {
        return Ok(Err(format!("the game has no model file {path}")));
    };
    let mut seen: Vec<String> = Vec::new();
    let mut rows: Vec<Json> = Vec::new();
    for n in names(&model) {
        if seen.contains(&n) {
            continue;
        }
        seen.push(n.clone());
        if let Some((_, t)) = read_tex(lib, &n)? {
            rows.push(Json::obj().with("name", n.as_str().into()).with("w", Json::Int(t.w as i64)).with("h", Json::Int(t.h as i64)));
        }
    }
    Ok(Ok(Json::obj().with("kind", kind.into()).with("model", path.as_str().into()).with("skins", Json::Arr(rows))))
}

pub fn png_of(lib: &mut Library, name: &str) -> Res<Result<Vec<u8>, String>> {
    if !name.ends_with(SUFFIX) {
        return Ok(Err(format!("{name} is not a skin: skin names end in {SUFFIX}")));
    }
    let Some((raw, t)) = read_tex(lib, name)? else {
        return Ok(Err(format!("the game has no texture {name}")));
    };
    let mut im: Img = match surface::decode(&raw, &t) {
        Ok(d) => d,
        Err(e) => return Ok(Err(format!("{name} can't be read as a picture: {e}"))),
    };
    im.pick(t.comp);
    Ok(Ok(png::encode(&im)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Files;
    use std::time::Instant as Tm;

    fn lib() -> Option<Library> {
        let root: String = std::env::var("OOTRR_ROMFS").ok().filter(|r| !r.is_empty())?;
        Library::open(Files::folder(std::path::Path::new(&root)).unwrap(), Vec::new()).ok()
    }

    #[test]
    fn names_hold_only_letters_digits_and_underscores() {
        for ok in ["Enemy_LikeLike", "Mt_Body_Enemy_LikeLike_Alb", "a1_B2"] {
            assert!(valid(ok), "{ok}");
        }
        let long: String = "a".repeat(MAX_NAME + 1);
        for bad in ["", "a b", "a/b", "..", "a.b", "a\\b", "a%20b", "é", long.as_str()] {
            assert!(!valid(bad), "{bad}");
        }
    }

    #[test]
    fn skin_names_are_picked_out_of_a_model_by_their_ending() {
        let mut m: Vec<u8> = b"\0\x1aMt_Body_Enemy_LikeLike_Alb\0\x08Eye_Body\0".to_vec();
        m.extend_from_slice(b"\x1bMt_Body_Enemy_LikeLike_Nrm\0\x05X_Alb\0");
        assert_eq!(names(&m), ["Mt_Body_Enemy_LikeLike_Alb", "X_Alb"]);
    }

    #[test]
    fn like_like_lists_its_one_skin_and_gives_it_as_a_png() {
        let Some(mut lib) = lib() else {
            return;
        };
        let j: Json = list(&mut lib, "Enemy_LikeLike").unwrap().unwrap();
        let skins: &[Json] = j.get("skins").and_then(Json::as_arr).unwrap();
        assert_eq!(skins.len(), 1);
        assert_eq!(skins[0].get("name").and_then(Json::as_str), Some("Mt_Body_Enemy_LikeLike_Alb"));
        assert_eq!(skins[0].get("w").and_then(Json::as_i64), Some(1152));
        assert_eq!(skins[0].get("h").and_then(Json::as_i64), Some(1152));
        let t: Tm = Tm::now();
        let b: Vec<u8> = png_of(&mut lib, "Mt_Body_Enemy_LikeLike_Alb").unwrap().unwrap();
        eprintln!("like like skin decoded and encoded in {} ms", t.elapsed().as_millis());
        assert!(png::looks_ok(&b));
    }

    #[test]
    fn unknown_kinds_and_textures_answer_with_a_sentence() {
        let Some(mut lib) = lib() else {
            return;
        };
        assert!(list(&mut lib, "Enemy_NoSuchThing").unwrap().is_err());
        assert!(png_of(&mut lib, "No_Such_Alb").unwrap().is_err());
        assert!(png_of(&mut lib, "Mt_Body_Enemy_LikeLike_Nrm").unwrap().is_err());
    }
}
