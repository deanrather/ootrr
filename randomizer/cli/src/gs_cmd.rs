use std::collections::BTreeMap as BM;
use std::path::Path as P;

use ootrr_core::difficulty::gs_move::{census, found_json, scan, Found, Seen};
use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;
use ootrr_core::romfs::Romfs;
use ootrr_core::slice::data::Data;
use ootrr_core::slice::skull_names;
use ootrr_core::slice::skulls::KIND;

fn arg<'a>(a: &'a [String], i: usize, what: &'static str) -> Res<&'a str> {
    a.get(i).map(|s| s.as_str()).ok_or(Error::Format(what))
}

fn names(d: &Data) -> BM<u64, (String, String, String, String)> {
    let mut by_hash: BM<u64, (String, String, String, String)> = BM::new();
    let mut all: Vec<String> = d.cat.locs.iter().filter(|l| l.kind == KIND).map(|l| l.name.clone()).collect();
    if let Some(t) = skull_names::shared() {
        for s in &t.spots {
            if !all.contains(&s.name) {
                all.push(s.name.clone());
            }
        }
    }
    for n in all {
        let (area, age, conf): (String, String, String) = match d.cat.by_name(&n) {
            Some(l) => (l.area.clone(), l.age.clone(), format!("{:?}", l.conf)),
            None => (String::new(), String::new(), "named from the remake hash".to_string()),
        };
        let grade: String = skull_names::shared().and_then(|t| t.spot(&n)).map(|s| format!("{:?}", s.grade)).unwrap_or_default();
        for h in skull_names::hashes(d, &n) {
            by_hash.insert(h, (n.clone(), area.clone(), age.clone(), format!("{conf} {grade}").trim().to_string()));
        }
    }
    by_hash
}

pub fn list(a: &[String]) -> Res<()> {
    let root: &str = arg(a, 0, "missing romfs_root")?;
    let out: &str = arg(a, 1, "missing out_json")?;
    let mut rf: Romfs = Romfs::open(P::new(root))?;
    let d: Data = Data::load()?;
    let by_hash: BM<u64, (String, String, String, String)> = names(&d);
    let found: Vec<Found> = scan(&mut rf)?;
    let mut rows: Vec<Json> = Vec::new();
    for f in &found {
        let mut j: Json = found_json(f);
        match by_hash.get(&f.hash) {
            Some((n, area, age, conf)) => {
                j.put("name", Json::Str(n.clone()));
                j.put("area", Json::Str(area.clone()));
                j.put("age", Json::Str(age.clone()));
                j.put("conf", Json::Str(conf.clone()));
            }
            None => j.put("name", Json::Str(String::new())),
        }
        rows.push(j);
    }
    let named: usize = found.iter().filter(|f| by_hash.contains_key(&f.hash)).count();
    println!("{} Gold Skulltula actors in the map files, {named} with a randomizer name, {} names in the randomizer", found.len(), by_hash.len());
    let doc: Json = Json::obj().with("format", Json::Int(1)).with("actors", Json::Arr(rows));
    std::fs::write(out, doc.pretty())?;
    Ok(())
}

pub fn find(a: &[String]) -> Res<()> {
    let root: &str = arg(a, 0, "missing romfs_root")?;
    let part: &str = arg(a, 1, "missing actor name part")?;
    let mut rf: Romfs = Romfs::open(P::new(root))?;
    for s in census(&mut rf, part)? {
        let Seen { file, gyaml, hash, at, rot, scale, dynamic } = s;
        println!("{file}\t{gyaml}\t{hash}\tat {at:?}\trot {rot:?}\tscale {scale:?}\t{dynamic}");
    }
    Ok(())
}
