use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::difficulty::ambush::{actor, fresh, vec3};
use crate::difficulty::gates::id_for;
use crate::error::{Error as E, Res};
use crate::placement::hash_of;
use crate::pot_slice::twin::logic::{self, Member, ACTOR, BOOL, CREATE, DEAD, NAME, STR};
use crate::pot_slice::twin::place::{before, claimed, group, FIXED, MOTION, PLAIN, PRESENCE, ROOM};
use crate::romfs::Romfs;
use crate::slice::edit::Edited;

pub const HEAD: &str = "RandoEnm.";
pub const SEED: &str = "ootrr enemy insanity spike";
pub const ITEM: &str = "Obj_Rupee_Blue";
pub const TELL: &str = "EftLoc_HrlField_Firefly_01";
pub const LIFT: f32 = 0.5;
pub const TAG: u16 = 0xe500;

/// One hand-picked vanilla placement. `file` is the Static map it stands in, `drop` is the height
/// of the enemy above the floor (the item stands on the floor point below it).
pub struct Spot {
    pub label: &'static str,
    pub dir: &'static str,
    pub map: &'static str,
    pub hash: u64,
    pub drop: f32,
    pub tell: bool,
    pub dynamic: bool,
}

pub const SWAPPED: u64 = 0x616f_c451_aa07_73c2;
pub const SWAP_KIND: &str = "Enemy_Wolfos";

pub const SPOTS: [Spot; 5] = [
    Spot { label: "a-stalfos", dir: "GerudoTrainingGround", map: "GerudoTrainingGround", hash: 0xae94_92a5_cba2_55ac, drop: 0.167, tell: false, dynamic: false },
    Spot { label: "b-keese", dir: "BottomOfTheWell", map: "BottomOfTheWell", hash: 0xc1de_10fa_c4d9_d93a, drop: 0.954, tell: false, dynamic: false },
    Spot { label: "c-peahat", dir: "HyruleField", map: "HyruleField_Child", hash: 0x0718_e3d0_b275_3571, drop: 0.0, tell: false, dynamic: true },
    Spot { label: "c2-skulltula", dir: "HyruleField", map: "HyruleField_Child", hash: 0x71f7_a4be_b586_811d, drop: 5.149, tell: true, dynamic: false },
    Spot { label: "d-swapped", dir: "GerudoTrainingGround", map: "GerudoTrainingGround", hash: SWAPPED, drop: 0.17, tell: false, dynamic: false },
];

#[derive(Debug, Clone, Default)]
pub struct Done {
    pub picks: Vec<u64>,
    pub flags: Vec<String>,
    pub graphs: Vec<(String, Vec<u8>)>,
    pub notes: Vec<String>,
}

pub fn flag_of(h: u64) -> String {
    format!("{HEAD}{h:016x}")
}

pub fn path_of(s: &Spot) -> String {
    format!("Banc/{}/{}_Static.bcett.byml.zs", s.dir, s.map)
}

fn enemy_node(a: &mut Ainb, id: &str, create: bool) -> Res<usize> {
    logic::unused(a, id)?;
    let zero: Vec<u8> = 0u32.to_le_bytes().to_vec();
    let on: Vec<u8> = u32::from(create).to_le_bytes().to_vec();
    let name: Vec<u8> = a.pool.add(id).to_le_bytes().to_vec();
    let seed: String = format!("{SEED} {id}");
    let mut s: Spec = Spec::node(ACTOR, &seed).prop(STR, NAME, name).idle(BOOL, CREATE, on);
    s = s.idle(BOOL, "Logic_Delete", zero.clone()).idle(BOOL, "RespawnTrigger", zero).out(BOOL, DEAD).spare(BOOL, "Logic_Alive");
    s.role = QUERY;
    a.add_node(&s)
}

pub fn graph(template: &[u8], enemy: &str, create: bool, pick: &str, flag: &str) -> Res<Vec<u8>> {
    let mut a: Ainb = Ainb::parse(template)?;
    let at: usize = enemy_node(&mut a, enemy, create)?;
    logic::reveal(&mut a, at, &Member { id: enemy.to_string(), pick: pick.to_string(), flag: flag.to_string() })?;
    let bad: Vec<String> = audit(&a);
    if !bad.is_empty() {
        return Err(E::Msg(format!("enemy insanity spike: the graph no longer checks out: {}", bad.join(", "))));
    }
    let out: Vec<u8> = a.write()?;
    if Ainb::parse(&out)?.write()? != out {
        return Err(E::Format("enemy insanity spike: the graph does not read back"));
    }
    Ok(out)
}

pub fn pick_hash(h: u64) -> u64 {
    crate::pot_slice::twin::pick_hash(h ^ 0x454e_4d00_0000_0000)
}

fn edit(y: &mut Byml, raw: &[u8], s: &Spot, tag: u16, template: &[u8], out: &mut Done) -> Res<()> {
    let owned: bool = claimed(y, s.hash);
    let acts: &mut Vec<Node> = y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()).ok_or(E::Format("enemy insanity spike: no actor list"))?;
    let at: usize = acts.iter().position(|a| hash_of(a) == Some(s.hash)).ok_or_else(|| E::Msg(format!("enemy insanity spike: {} {:016x} is not in the static map of {}", s.label, s.hash, s.map)))?;
    let from: Node = acts[at].clone();
    let kind: String = from.get("Gyaml").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let base: [f32; 3] = vec3(&from, "Translate").ok_or(E::Format("enemy insanity spike: the enemy has no position"))?;
    let ph: u64 = pick_hash(s.hash);
    if raw.windows(8).any(|w| w == ph.to_le_bytes()) {
        return Err(E::Msg(format!("enemy insanity spike: the hash {ph} is already used in {}", s.map)));
    }
    let flag: String = flag_of(s.hash);
    let seat: [f32; 3] = [base[0], base[1] - s.drop + LIFT, base[2]];
    let mut p: Node = actor(ITEM, ph, seat, [0.0; 3]);
    let mut dynamic: Node = Node::Map(Vec::new());
    if let Some(r) = from.get("Dynamic").and_then(|d| d.get(ROOM)).cloned() {
        dynamic.set(ROOM, r);
    }
    if !FIXED.contains(&ITEM) {
        dynamic.set(MOTION, Node::I32(PLAIN));
    }
    p.set("Dynamic", dynamic);
    p.set(PRESENCE, before(&flag));
    acts.push(p);
    if s.tell {
        let th: u64 = pick_hash(s.hash ^ 1);
        let mut t: Node = actor(TELL, th, [base[0], base[1] - s.drop + 1.0, base[2]], [0.0; 3]);
        t.set(PRESENCE, before(&flag));
        acts.push(t);
    }
    let (module, path): (String, String) = logic::names(tag);
    let enemy_id: String = id_for(&kind, &format!("{SEED} {} enemy", s.label), &[]);
    let pick_id: String = id_for(ITEM, &format!("{SEED} {} pick", s.label), &[enemy_id.clone()]);
    group(y, fresh(&[raw], &format!("{SEED} {} group", s.label)), &module, &[(enemy_id.clone(), s.hash), (pick_id.clone(), ph)])?;
    out.graphs.push((path, graph(template, &enemy_id, !owned, &pick_id, &flag)?));
    out.picks.push(ph);
    out.flags.push(flag);
    out.notes.push(format!("{} {} {:016x} in {}: pickup {ph:016x}, {}{}", s.label, kind, s.hash, s.map, if owned { "owned by a room group, node Create=0" } else { "no group, node Create=1" }, if s.tell { ", tell on" } else { "" }));
    Ok(())
}

fn load(rf: &mut Romfs, edits: &[Edited], f: &str) -> Res<(Vec<u8>, usize, Option<usize>)> {
    let at: Option<usize> = edits.iter().position(|e| e.file == f);
    match at {
        Some(k) => Ok((edits[k].bytes.clone(), edits[k].old_len, at)),
        None => {
            let b: Vec<u8> = rf.read_zs(f)?;
            let l: usize = b.len();
            Ok((b, l, None))
        }
    }
}

fn store(edits: &mut Vec<Edited>, f: &str, old: usize, at: Option<usize>, bytes: Vec<u8>) {
    match at {
        Some(k) => edits[k].bytes = bytes,
        None => edits.push(Edited { file: f.to_string(), old_len: old, bytes, hits: Vec::new(), used: Vec::new(), hearts: Vec::new(), wraps: Vec::new(), touched: Vec::new() }),
    }
}

pub fn dynamic_path(s: &Spot) -> String {
    format!("Banc/{}/{}_Dynamic.bcett.byml.zs", s.dir, s.map)
}

pub fn apply(rf: &mut Romfs, edits: &mut Vec<Edited>) -> Res<Done> {
    let mut out: Done = Done::default();
    let template: Vec<u8> = rf.read(logic::GRAPH)?;
    for (i, s) in SPOTS.iter().enumerate() {
        let mut moved: Option<Node> = None;
        if s.dynamic {
            let fd: String = dynamic_path(s);
            let (rd, od, ad): (Vec<u8>, usize, Option<usize>) = load(rf, edits, &fd)?;
            let mut yd: Byml = Byml::parse(&rd)?;
            let list: &mut Vec<Node> = yd.root.get_mut("Actors").and_then(|a| a.as_arr_mut()).ok_or(E::Format("enemy insanity spike: no dynamic actor list"))?;
            let k: usize = list.iter().position(|a| hash_of(a) == Some(s.hash)).ok_or_else(|| E::Msg(format!("enemy insanity spike: {} is not in the dynamic map of {}", s.label, s.map)))?;
            moved = Some(list.remove(k));
            let bytes: Vec<u8> = yd.write()?;
            store(edits, &fd, od, ad, bytes);
        }
        let f: String = path_of(s);
        let (raw, old, at): (Vec<u8>, usize, Option<usize>) = load(rf, edits, &f)?;
        let mut y: Byml = Byml::parse(&raw)?;
        if let Some(n) = moved {
            y.root.get_mut("Actors").and_then(|a| a.as_arr_mut()).ok_or(E::Format("enemy insanity spike: no actor list"))?.push(n);
        }
        edit(&mut y, &raw, s, TAG + 1 + i as u16, &template, &mut out)?;
        let bytes: Vec<u8> = y.write()?;
        store(edits, &f, old, at, bytes);
    }
    for (p, _) in &out.graphs {
        if rf.has(p)? {
            return Err(E::Msg(format!("enemy insanity spike: the game already ships {p}")));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn static_groups_name_dynamic_actors() {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        for map in std::env::var("EI_XREF").unwrap().split(',') {
            let dir: &str = map.split('_').next().unwrap();
            let ys: Byml = rf.read_byml(&format!("Banc/{dir}/{map}_Static.bcett.byml.zs")).unwrap();
            let yd: Byml = rf.read_byml(&format!("Banc/{dir}/{map}_Dynamic.bcett.byml.zs")).unwrap();
            let hs = |y: &Byml| -> std::collections::BTreeSet<u64> { y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[]).iter().filter_map(hash_of).collect() };
            let (s, d): (std::collections::BTreeSet<u64>, std::collections::BTreeSet<u64>) = (hs(&ys), hs(&yd));
            let (mut in_s, mut in_d, mut none): (usize, usize, usize) = (0, 0, 0);
            for g in ys.root.get("AiGroups").and_then(|a| a.as_arr()).unwrap_or(&[]) {
                for r in g.get("References").and_then(|r| r.as_arr()).unwrap_or(&[]) {
                    if let Some(Node::U64(h)) = r.get("Reference") {
                        if s.contains(h) { in_s += 1 } else if d.contains(h) { in_d += 1 } else { none += 1 }
                    }
                }
            }
            println!("XREF {map}: static {in_s} dynamic {in_d} neither {none}");
        }
    }

    #[test]
    #[ignore]
    fn find_candidates() {
        let root: std::path::PathBuf = ootrr_game::test_romfs::path();
        let mut rf: Romfs = Romfs::open(&root).unwrap();
        let want: Vec<(String, String)> = std::env::var("EI_FIND").unwrap().split(',').filter_map(|s| s.split_once(':').map(|(a, b)| (a.to_string(), b.to_string()))).collect();
        for (map, kind) in want {
            let dir: &str = map.split('_').next().unwrap();
            for part in ["Static", "Dynamic"] {
                let f: String = format!("Banc/{dir}/{map}_{part}.bcett.byml.zs");
                if !rf.has(&f).unwrap() {
                    continue;
                }
                let y: Byml = rf.read_byml(&f).unwrap();
                let acts: &[Node] = y.root.get("Actors").and_then(|a| a.as_arr()).unwrap_or(&[]);
                for a in acts.iter().filter(|a| a.get("Gyaml").and_then(|v| v.as_str()) == Some(kind.as_str())) {
                    let h: u64 = hash_of(a).unwrap();
                    let t: Vec<String> = a.get("Translate").and_then(|v| v.as_arr()).unwrap_or(&[]).iter().map(|n| format!("{n:?}")).collect();
                    println!("CAND {f} {h:016x} claimed={} presence={} links={} at={}", claimed(&y, h), a.get("Presence").is_some(), a.get("Links").is_some(), t.join(","));
                }
            }
        }
    }
}
