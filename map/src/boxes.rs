use ootrr_core::byml::{Byml, Node};
use ootrr_core::error::{Error, Res};
use ootrr_core::json::Json;

use crate::files::Files;
use crate::maps::num;
use crate::mods::Mod;

const DIR: &str = "RSDB";
const START: &str = "ActorInfo.Product.";
const END: &str = ".rstbl.byml.zs";
pub const ENEMY: &str = "Enemy_";

type Corners = [[f64; 3]; 2];

fn version(path: &str) -> Option<u32> {
    path.rsplit('/').next()?.strip_prefix(START)?.strip_suffix(END)?.parse().ok()
}

fn corner(row: &Node, k: &str) -> Option<[f64; 3]> {
    let p: &Node = row.get(k)?;
    let at = |a: &str| p.get(a).and_then(num).filter(|v| v.is_finite()).map(|v| (v * 1000.0).round() / 1000.0);
    Some([at("X")?, at("Y")?, at("Z")?])
}

fn corners(row: &Node) -> Option<Corners> {
    let (lo, hi): ([f64; 3], [f64; 3]) = (corner(row, "ModelAabbMin")?, corner(row, "ModelAabbMax")?);
    let sound: bool = (0..3).all(|i| lo[i] <= hi[i]) && (0..3).any(|i| lo[i] < hi[i]);
    sound.then_some([lo, hi])
}

fn boxes(table: &Node) -> Res<Json> {
    let rows: &[Node] = table.as_arr().ok_or(Error::Format("the game's actor table is not a list"))?;
    let mut out: Vec<(&str, Corners)> = Vec::new();
    for r in rows {
        let Some(n) = r.get("__RowId").and_then(Node::as_str).filter(|n| n.starts_with(ENEMY)) else {
            continue;
        };
        out.extend(corners(r).map(|c| (n, c)));
    }
    out.sort_by(|a, b| a.0.cmp(b.0));
    let mut j: Json = Json::obj();
    for (n, c) in out {
        j.put(n, Json::Arr(c.map(|p| Json::Arr(p.map(Json::Num).to_vec())).to_vec()));
    }
    Ok(j)
}

fn table(fs: &Files) -> Res<String> {
    let all: Vec<String> = fs.list(DIR)?;
    let newest: Option<(u32, String)> = all.into_iter().filter_map(|f| Some((version(&f)?, f))).max();
    newest.map(|n| n.1).ok_or_else(|| Error::Msg(format!("the game has no {DIR}/{START}*{END}, so the enemies' sizes are not known")))
}

pub fn all(fs: &mut Files, mods: &[Option<Mod>]) -> Res<Json> {
    let rel: String = table(fs)?;
    let game: Json = boxes(&fs.view(&rel)?)?;
    let mut own: Vec<Json> = Vec::new();
    for m in mods {
        own.push(match m.as_ref().map(|m| m.read(&rel)).transpose()?.flatten() {
            Some(b) => boxes(&Byml::view(&fs.unpack(&b)?)?)?,
            None => Json::Null,
        });
    }
    Ok(Json::obj().with("game", game).with("mods", Json::Arr(own)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xyz(v: [f32; 3]) -> Node {
        Node::Map(["X", "Y", "Z"].iter().zip(v).map(|(k, v)| (k.to_string(), Node::F32(v))).collect())
    }

    fn row(n: &str, lo: [f32; 3], hi: [f32; 3]) -> Node {
        Node::Map(vec![("ModelAabbMax".into(), xyz(hi)), ("ModelAabbMin".into(), xyz(lo)), ("__RowId".into(), Node::Str(n.into()))])
    }

    #[test]
    fn only_enemies_with_a_size_have_a_box() {
        let t: Node = Node::Arr(vec![
            row("Enemy_B", [-1.0, 0.0, -2.0], [1.0, 2.5, 3.0]),
            row("Enemy_Flat", [0.0; 3], [0.0; 3]),
            row("Enemy_Wrong", [1.0, 0.0, 0.0], [0.0, 1.0, 1.0]),
            row("Enemy_Nan", [f32::NAN, 0.0, 0.0], [1.0, 1.0, 1.0]),
            row("Obj_A", [-1.0; 3], [1.0; 3]),
            Node::Map(vec![("__RowId".into(), Node::Str("Enemy_None".into()))]),
        ]);
        assert_eq!(boxes(&t).unwrap().to_string(), "{\"Enemy_B\":[[-1.0,0.0,-2.0],[1.0,2.5,3.0]]}");
        assert!(boxes(&Node::Map(Vec::new())).is_err());
    }

    #[test]
    fn the_table_is_told_by_its_whole_name() {
        assert_eq!(version("RSDB/ActorInfo.Product.111.rstbl.byml.zs"), Some(111));
        for n in ["RSDB/GameActorInfo.Product.111.rstbl.byml.zs", "RSDB/ActorInfo.Product.x.rstbl.byml.zs", "RSDB/ActorInfo.Product.111.rstbl.byml"] {
            assert_eq!(version(n), None, "{n}");
        }
    }

    #[test]
    fn the_game_s_own_enemies_have_boxes() {
        let Ok(root) = std::env::var("OOTRR_ROMFS") else {
            return;
        };
        let mut fs: Files = Files::folder(std::path::Path::new(&root)).unwrap();
        let j: Json = all(&mut fs, &[]).unwrap();
        for n in ["Enemy_Stalfos", "Enemy_Keese", "Enemy_Moblin", "Enemy_Skullwalltula"] {
            assert!(j.get("game").unwrap().get(n).is_some(), "{n}");
        }
        assert!(j.get("game").unwrap().get("Obj_Kokiri_Door_A").is_none());
    }
}
