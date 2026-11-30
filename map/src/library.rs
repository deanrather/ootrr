use ootrr_core::byml::Node;
use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;

use crate::actors::Actors;
use crate::body::{Ground, Places, World, add_places};
use crate::boxes;
use crate::diff::{self, Docs, KINDS};
use crate::files::Files;
use crate::maps::{self, Cell, Def, Grid};
use crate::mods::Mod;
use crate::names::{Names, Scope};
use crate::seeds;
use crate::tile;

pub const COMMIT: &str = env!("OOTRR_MAP_COMMIT");

pub struct Library {
    pub fs: Files,
    pub defs: Vec<Def>,
    pub mods: Vec<Mod>,
    pub actors: Actors,
}

pub struct Open {
    pub def: Def,
    pub places: Places,
    pub grid: Res<Option<Grid>>,
}

pub fn age(base: &str) -> &'static str {
    if base.contains("_Adult") {
        "adult"
    } else if base.contains("_Child") {
        "child"
    } else {
        ""
    }
}

impl Library {
    pub fn open(mut fs: Files, mods: Vec<Mod>) -> Res<Library> {
        let defs: Vec<Def> = maps::list(&mut fs)?;
        Ok(Library { fs, defs, mods, actors: Actors::default() })
    }

    fn def(&self, base: &str) -> Res<Def> {
        self.defs.iter().find(|d| d.base == base).cloned().ok_or_else(|| Error::Msg(format!("{base} is not a map the game has a collision body for")))
    }

    fn doc(&mut self, rel: &str) -> Res<Node> {
        self.fs.view(rel)
    }

    pub fn map(&mut self, base: &str) -> Res<Open> {
        let def: Def = self.def(base)?;
        let mut places: Places = Places::new();
        for kind in ["Dynamic", "Static"] {
            let doc: Node = self.doc(&def.banc_rel(kind))?;
            add_places(&doc, &mut places);
        }
        let param: Node = maps::merged(&mut self.fs, &def.body)?;
        let grid: Res<Option<Grid>> = def.grid(&param);
        Ok(Open { def, places, grid })
    }

    fn compared(&self) -> (Vec<Option<Mod>>, Vec<String>) {
        let mods: Vec<Option<Mod>> = self.mods.iter().map(|m| (!seeds::race_mod(&m.root)).then(|| m.clone())).collect();
        let notes: Vec<String> = self.mods.iter().zip(&mods).filter(|m| m.1.is_none()).map(|m| format!("{} is built from a race seed, so it isn't compared: the game's own actors are shown", m.0.name)).collect();
        (mods, notes)
    }

    pub fn list(&self, names: &Names) -> Json {
        let (mods, mut notes): (Vec<Option<Mod>>, Vec<String>) = self.compared();
        let mut out: Vec<Json> = Vec::new();
        for d in &self.defs {
            let with: Vec<Json> = mods.iter().enumerate().filter(|m| m.1.as_ref().is_some_and(|m| m.has(d))).map(|m| Json::Int(m.0 as i64)).collect();
            let j: Json = Json::obj()
                .with("name", d.base.as_str().into())
                .with("area", d.area.as_str().into())
                .with("tiles", Json::Int(d.cells().len() as i64))
                .with("age", age(&d.base).into())
                .with("mods", Json::Arr(with))
                .with("variant", if d.variant { d.body.as_str().into() } else { "".into() });
            out.push(j);
        }
        notes.extend(mods.iter().flatten().filter_map(|m| m.lost(&self.defs)));
        let filters: Vec<Json> = names
            .filters
            .iter()
            .map(|f| Json::obj().with("id", f.id.into()).with("setting", f.setting.into()).with("label", f.label.as_str().into()).with("why", f.why.as_str().into()))
            .collect();
        let unmappable: Vec<Json> = names
            .lost()
            .iter()
            .map(|e| Json::obj().with("n", e.name.as_str().into()).with("file", e.file.into()).with("k", e.kind.as_str().into()).with("f", Json::strs(e.filters.iter().copied())))
            .collect();
        Json::obj()
            .with("maps", Json::Arr(out))
            .with("mods", Json::Arr(self.mods.iter().map(|m| Json::obj().with("name", m.name.as_str().into())).collect()))
            .with("notes", Json::strs(notes.iter().map(String::as_str)))
            .with("source", Json::obj().with("text", COMMIT.into()))
            .with("named", Json::obj().with("filters", Json::Arr(filters)).with("unmappable", Json::Arr(unmappable)))
    }

    pub fn page(&mut self, base: &str, names: &Names) -> Res<Json> {
        let d: Def = self.def(base)?;
        let (open, mut notes): (Vec<Option<Mod>>, Vec<String>) = self.compared();
        let mut docs: Docs = [None, None];
        for (o, k) in docs.iter_mut().zip(KINDS) {
            match self.doc(&d.banc_rel(k)) {
                Ok(n) => *o = Some(n),
                Err(e) => notes.push(format!("The game's own placement file {} can't be read, so no actor of it is shown: {e}", d.banc_rel(k))),
            }
        }
        let whole: bool = docs.iter().all(Option::is_some);
        let mut mods: Vec<(String, Docs)> = Vec::new();
        for (m, o) in self.mods.clone().iter().zip(open) {
            let got: Res<Docs> = match o {
                Some(o) if whole => o.docs(&d, &mut self.fs),
                _ => Ok([None, None]),
            };
            mods.push((
                m.name.clone(),
                got.unwrap_or_else(|e| {
                    notes.push(format!("{}: its placement files can't be read, so nothing it changes is shown: {e}", m.name));
                    [None, None]
                }),
            ));
        }
        let scope: Scope = Scope::new(KINDS.map(|k| d.banc_rel(k)), [d.base.clone(), d.body.clone()]);
        let got: Json = diff::actors(&docs, &mods, &d.body, names, &scope);
        notes.extend(got.get("notes").and_then(Json::as_arr).unwrap_or(&[]).iter().filter_map(Json::as_str).map(str::to_string));
        if d.variant {
            notes.push(format!("The game switches to this state of {0} by a flag. Its collision and actors are {0}'s: the files hold no others", d.body));
        }
        let param: Node = maps::merged(&mut self.fs, &d.body)?;
        let grid: Option<Grid> = d.grid(&param).unwrap_or_else(|e| {
            notes.push(e.to_string());
            None
        });
        let mut tiles: Vec<Json> = Vec::new();
        for c in d.cells() {
            let at: [f64; 3] = match (&grid, c) {
                (Some(g), Some(c)) => g.origin(c),
                _ => [0.0; 3],
            };
            let cell: Json = c.map(|(x, z)| Json::Arr(vec![Json::Int(x as i64), Json::Int(z as i64)])).unwrap_or(Json::Null);
            tiles.push(Json::obj().with("id", d.id(c).into()).with("tile", cell).with("at", Json::Arr(at.map(Json::Num).to_vec())));
        }
        let mut out: Json = Json::obj()
            .with("name", base.into())
            .with("area", d.area.as_str().into())
            .with("body", d.body.as_str().into())
            .with("mods", Json::strs(self.mods.iter().map(|m| m.name.as_str())))
            .with("tags", Json::strs(diff::TAGS))
            .with("tiles", Json::Arr(tiles))
            .with("notes", Json::strs(notes.iter().map(String::as_str)));
        if let Json::Obj(v) = got {
            for (k, v) in v.into_iter().filter(|e| e.0 != "notes") {
                out.put(&k, v);
            }
        }
        Ok(out)
    }

    pub fn boxes(&mut self) -> Res<Json> {
        let mods: Vec<Option<Mod>> = self.compared().0;
        boxes::all(&mut self.fs, &mods)
    }

    pub fn tiles(&mut self, base: &str, ids: &[&str]) -> Res<Vec<u8>> {
        let map: Open = self.map(base)?;
        let mut out: Vec<u8> = Vec::new();
        for id in ids {
            let cell: Option<Cell> = map.def.cells().into_iter().find(|c| map.def.id(*c) == *id).ok_or_else(|| Error::Msg(format!("{id} is not a tile of {base}")))?;
            let (ok, b): (u32, Vec<u8>) = match map.tile(cell, &mut self.fs, &mut self.actors) {
                Ok(b) => (1, b),
                Err(e) => (0, e.to_string().into_bytes()),
            };
            for v in [id.len() as u32, ok, b.len() as u32] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(id.as_bytes());
            out.extend_from_slice(&b);
        }
        Ok(out)
    }
}

impl Open {
    pub fn tile(&self, cell: Option<Cell>, fs: &mut Files, actors: &mut Actors) -> Res<Vec<u8>> {
        let b: Vec<u8> = fs.read_zs(&self.def.body_rel(cell))?;
        let origin: Option<[f64; 3]> = match (&self.grid, cell) {
            (Ok(Some(g)), Some(c)) => Some(g.origin(c)),
            (Err(e), Some(_)) => return Err(Error::Msg(e.to_string())),
            _ => None,
        };
        let g: Ground = World { places: &self.places, origin, fs, actors }.read(&b)?;
        drop(b);
        Ok(tile::pack(&g))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap as BM;
    use std::fs;
    use std::path::{Path as P, PathBuf as PB};

    use ootrr_core::race;
    use ootrr_core::settings::Settings;
    use ootrr_core::settings::seed::SeedFile;
    use ootrr_core::slice::data::Data;

    const MAP: &str = "KokiriForest_Child";

    fn ints(j: &Json, k: &str) -> Vec<i64> {
        j.get("totals").and_then(Json::as_arr).unwrap().iter().map(|t| t.get(k).and_then(Json::as_i64).unwrap()).collect()
    }

    fn strs(j: &Json, k: &str) -> Vec<String> {
        j.get(k).and_then(Json::as_arr).unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn a_mod_built_from_a_race_seed_is_not_compared() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let dir: PB = std::env::temp_dir().join(format!("ootrr-map-compared-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let game: Files = Files::folder(P::new(&root)).unwrap();
        let put = |rel: &str, b: &[u8]| {
            let p: PB = dir.join("romfs").join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b).unwrap();
        };
        put(&format!("Banc/KokiriForest/{MAP}_Dynamic.bcett.byml.zs"), &game.read("Banc/KokiriForest/KokiriForest_Adult_Dynamic.bcett.byml.zs").unwrap());
        put("Banc/KokiriForest/Added_Static.bcett.byml.zs", b"x");
        let table: String = game.list("RSDB").unwrap().into_iter().filter(|f| f.contains("/ActorInfo.Product.")).max().unwrap();
        put(&table, &game.read(&table).unwrap());
        let names: Names = Names::load().unwrap();
        let mut plain: Library = Library::open(Files::folder(P::new(&root)).unwrap(), Vec::new()).unwrap();
        let mut lib: Library = Library::open(game, crate::mods::all(std::slice::from_ref(&dir)).unwrap()).unwrap();
        let own: Json = plain.page(MAP, &names).unwrap();
        let mut sf: SeedFile = SeedFile::new("s", &Settings::default(), &Data::load().unwrap().scan.game, BM::new()).unwrap();
        let normal: String = sf.to_text();
        sf.seed = race::rolled("s");
        let cut: String = "{\"format\":\"ootrr-race\",\"version\":99}".to_string();
        for (seed, hidden) in [(None, false), (Some(normal), false), (Some(sf.to_text()), true), (Some(cut), true)] {
            if let Some(t) = &seed {
                fs::write(dir.join(seeds::SEED), t).unwrap();
            }
            let j: Json = lib.page(MAP, &names).unwrap();
            let list: Json = lib.list(&names);
            let boxes: Json = lib.boxes().unwrap();
            let with: usize = list.get("maps").and_then(Json::as_arr).unwrap().iter().filter(|m| !m.get("mods").and_then(Json::as_arr).unwrap().is_empty()).count();
            let said = |j: &Json, t: &str| strs(j, "notes").iter().any(|n| n.contains(t));
            assert_eq!(j.get("rows") == own.get("rows"), hidden, "{seed:?}");
            assert_eq!(ints(&j, "rows").iter().all(|n| *n == 0), hidden, "{seed:?}");
            assert_eq!(with == 0, hidden, "{seed:?}");
            assert_eq!(boxes.get("mods").and_then(Json::as_arr).unwrap()[0] == Json::Null, hidden, "{seed:?}");
            assert_eq!((said(&j, "race seed"), said(&list, "race seed"), said(&list, "Added_Static")), (hidden, hidden, !hidden), "{seed:?}");
            assert_eq!(strs(&j, "mods").len(), 1);
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
