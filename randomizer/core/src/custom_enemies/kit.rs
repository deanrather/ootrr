use crate::ainb::build::{Spec, QUERY};
use crate::ainb::{audit, Ainb};
use crate::byml::{Byml, Node};
use crate::custom_enemies::pack as pk;
use crate::difficulty::backup::{feed, MAT33};
use crate::difficulty::hook::{flag, PARALLEL};
use crate::error::{Error as E, Res};
use crate::sarc::Entry;

const COLOR4F: &str = "sead::Color4f";

fn find_comp<'a>(es: &'a [Entry], exact: &str) -> Res<&'a Entry> {
    es.iter()
        .find(|e| e.name == exact)
        .ok_or_else(|| E::Msg(format!("custom enemy kit: pack has no {exact}")))
}

fn bsa_file(name: &str) -> String {
    format!("Component/BSAParam/{name}.game__component__BSAParam.bgyml")
}

fn life_file(name: &str) -> String {
    format!("Component/LifeParam/{name}.game__component__LifeParam.bgyml")
}

fn life_params_file(name: &str) -> String {
    format!("Life/LifeParameters/{name}.game__life__LifeParameters.bgyml")
}

fn byml_map(pairs: Vec<(&str, Node)>) -> Res<Vec<u8>> {
    let by: Byml = Byml {
        version: 7,
        big: false,
        root: Node::Map(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()),
    };
    by.write()
}

pub fn attach_utility(
    out: &mut Vec<Entry>,
    base: &[Entry],
    class: &str,
    bsa_base: &str,
    util_dst: &str,
    util_ainb: Vec<u8>,
) -> Res<(&'static str, String)> {
    out.push(Entry { name: util_dst.to_string(), data: util_ainb });
    let bsrc: &Entry = find_comp(base, &bsa_file(bsa_base))?;
    let mut by: Byml = Byml::parse(&bsrc.data)?;
    let util_ain: String = util_dst.strip_prefix("AI/").and_then(|s| s.strip_suffix('b')).unwrap_or(util_dst).to_string();
    by.root.set("UtilityAinPath", Node::Str(format!("Work/AI/Root/Enemy/{util_ain}")));
    let bdst: String = bsa_file(class);
    out.push(Entry { name: bdst.clone(), data: by.write()? });
    Ok(("BSARef", format!("?{bdst}")))
}

pub fn override_life(out: &mut Vec<Entry>, base: &[Entry], class: &str, life_base: &str, max_life: i32) -> Res<(&'static str, String)> {
    let lp_dst: String = life_params_file(class);
    out.push(Entry { name: lp_dst.clone(), data: byml_map(vec![("MaxLife", Node::I32(max_life))])? });
    let lsrc: &Entry = find_comp(base, &life_file(life_base))?;
    let mut ly: Byml = Byml::parse(&lsrc.data)?;
    ly.root.set("LifeParameters", Node::Str(pk::work(&lp_dst)));
    let ldst: String = life_file(class);
    out.push(Entry { name: ldst.clone(), data: ly.write()? });
    Ok(("LifeRef", format!("?{ldst}")))
}

pub struct Graph {
    a: Ainb,
}

impl Graph {
    fn from_base(raw: &[u8]) -> Res<Self> {
        Ok(Self { a: Ainb::parse(raw)? })
    }

    pub fn parallel(&mut self, seed: &str, end_policy: i32, result_policy: i32, kids: &[usize]) -> Res<usize> {
        let mut sp: Spec = Spec::composite(PARALLEL, seed)
            .prop(0, "EndPolicy", end_policy.to_le_bytes().to_vec())
            .prop(0, "ResultPolicy", result_policy.to_le_bytes().to_vec());
        for k in kids {
            sp = sp.kid(*k, "");
        }
        self.a.add_node(&sp)
    }

    pub fn change_scale(&mut self, seed: &str, scale: f32) -> Res<usize> {
        self.a.add_node(&Spec::node("ExecuteActorChangeScale", seed).constant(2, "Scale", scale.to_le_bytes().to_vec()))
    }

    pub fn glow(&mut self, seed: &str, red: bool, blue: bool) -> Res<usize> {
        if !red && !blue {
            return Err(E::Msg("custom enemy kit: glow requires red or blue when Color is unbound".to_string()));
        }
        self.a.add_node(
            &Spec::node("ExecuteSetModelExtraColor", seed)
                .constant(1, "DefaulBlue", flag(blue))
                .constant(1, "DefaultRed", flag(red))
                .idle_ptr("Color", COLOR4F),
        )
    }

    pub fn player_dir_dist(&mut self, tag: &str) -> Res<usize> {
        let self_pos: usize = self.a.add_node(&Spec::query("QueryActorGetPosition", &format!("{tag} self")).out(4, "Position"))?;
        let player: usize = self.a.add_node(
            &Spec::query("QueryDungeonGetPlayerPos", &format!("{tag} pl"))
                .out(4, "Position")
                .spare(4, "Speed")
                .spare_ptr("Rot", MAT33),
        )?;
        let calc_tag: String = format!("{tag} calc");
        let mut calc_spec: Spec = Spec::node("QueryMathCalcDirAndDistToTarget", &calc_tag)
            .prop(1, "CalcOnXZPlane", flag(false))
            .prop(1, "OutputOnlyOnEnter", flag(false))
            .linked(4, "StartPosition", self_pos, 0)
            .linked(4, "TargetPosition", player, 0)
            .out(2, "TargetDistance")
            .spare(2, "TargetWorldYDistance")
            .spare(4, "TargetDirection");
        calc_spec.role = QUERY;
        let calc: usize = self.a.add_node(&calc_spec)?;
        feed(&mut self.a, self_pos, calc, "Position")?;
        feed(&mut self.a, player, calc, "Position")?;
        Ok(calc)
    }

    pub fn when_within(&mut self, tag: &str, calc: usize, limit: f32, on_near: usize, on_far: usize) -> Res<usize> {
        self.a.add_node(
            &Spec::node("SelectorMathLessOrEqualF32", &format!("{tag} le"))
                .prop(1, "NoChangeWhenChildIsBusy", flag(false))
                .prop(1, "SelectChildOnEnterOnly", flag(false))
                .linked(2, "F32", calc, 0)
                .constant(2, "F32Base", limit.to_le_bytes().to_vec())
                .kid(on_far, "if_false")
                .kid(on_near, "if_true"),
        )
    }

    fn finish(mut self, root: usize, root_name: &str) -> Res<Vec<u8>> {
        let fname: u32 = self.a.pool.add(root_name);
        self.a.hdr[0x08..0x0c].copy_from_slice(&fname.to_le_bytes());
        crate::ainb::set_root(&mut self.a, root)?;
        let bad: Vec<String> = audit(&self.a);
        if !bad.is_empty() {
            return Err(E::Msg(format!("{root_name}: {}", bad.join("; "))));
        }
        let out: Vec<u8> = self.a.write()?;
        let back: Ainb = Ainb::parse(&out)?;
        if back.write()? != out || back.params != self.a.params || back.ins != self.a.ins || back.outs != self.a.outs || back.qids != self.a.qids {
            return Err(E::Format("custom enemy kit: written graph does not read back"));
        }
        Ok(out)
    }
}

pub fn attach_parallel<F>(raw: &[u8], root_name: &str, seed: &str, branch: F) -> Res<Vec<u8>>
where
    F: FnOnce(&mut Graph) -> Res<usize>,
{
    let mut g: Graph = Graph::from_base(raw)?;
    let old_root: usize = crate::ainb::root(&g.a).ok_or(E::Format("custom enemy kit: graph has no root"))?;
    let extra: usize = branch(&mut g)?;
    let top: usize = g.parallel(seed, 0, 0, &[old_root, extra])?;
    g.finish(top, root_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ainb::show::show;
    use crate::difficulty::hook;
    use crate::romfs::Romfs;
    use crate::sarc;
    use std::path::PathBuf as PB;

    fn test_romfs() -> Option<Romfs> {
        let p: PB = ootrr_game::test_romfs::env_os().map(PB::from)?;
        if p.is_dir() { Some(Romfs::open(&p).unwrap()) } else { None }
    }

    fn shape(a: &Ainb, i: usize) -> Vec<String> {
        let all: String = show(a);
        let from: usize = all.find(&format!("element {i} type")).unwrap();
        let body: &str = &all[from..];
        let end: usize = body[1..].find("\nelement ").map(|e| e + 1).unwrap_or(body.len());
        body[..end]
            .lines()
            .skip(1)
            .filter(|l| !l.contains("plug "))
            .map(|l| l.split(" = ").next().unwrap_or(l).split(" from ").next().unwrap_or(l).to_string())
            .collect()
    }

    fn pack_entries(rf: &mut Romfs, pack: &str) -> Vec<Entry> {
        let raw: Vec<u8> = rf.read_zs(pack).unwrap();
        sarc::parse(&raw).unwrap()
    }

    fn find_vanilla_node(rf: &mut Romfs, name: &str) -> (Ainb, usize) {
        let mut packs: Vec<String> = vec![hook::GLOBAL.to_string()];
        packs.extend(rf.list("Pack/Actor").unwrap());
        for p in packs {
            let Ok(raw) = rf.read_zs(&p) else { continue };
            let Ok(es) = sarc::parse(&raw) else { continue };
            for e in es.iter().filter(|e| e.name.ends_with(".ainb")) {
                let Ok(a) = Ainb::parse(&e.data) else { continue };
                let ids: Vec<usize> = a.find_els(name);
                if let Some(&i) = ids.first() {
                    return (a, i);
                }
            }
        }
        panic!("no vanilla graph contains {name}");
    }

    #[test]
    fn kit_nodes_match_vanilla_romfs_shapes() {
        let Some(mut rf) = test_romfs() else { return };

        let tek_es: Vec<Entry> = pack_entries(&mut rf, &pk::pack_of("Enemy_Tektite_Red"));
        let tek_u: &Entry = tek_es.iter().find(|e| e.name == "AI/Enemy_Tektite_Red.utility.root.ainb").unwrap();
        let tek_v: Ainb = Ainb::parse(&tek_u.data).unwrap();
        let tek_bsa: &Entry = tek_es.iter().find(|e| e.name == bsa_file("Enemy_Tektite_Red")).unwrap();
        let tek_bsa_y: Byml = Byml::parse(&tek_bsa.data).unwrap();
        let tek_util_path: &str = tek_bsa_y.root.get("UtilityAinPath").and_then(Node::as_str).unwrap();
        assert!(tek_util_path.starts_with("Work/AI/Root/Enemy/") && tek_util_path.ends_with(".ain"), "{tek_util_path}");

        let gos_es: Vec<Entry> = pack_entries(&mut rf, &pk::pack_of("Obj_GossipStone_A_01"));
        let gos_m: &Entry = gos_es.iter().find(|e| e.name == "AI/_LocalModule_f9e82ae9180e.module.ainb").unwrap();
        let gos_v: Ainb = Ainb::parse(&gos_m.data).unwrap();

        let (pl_v, pl_i): (Ainb, usize) = find_vanilla_node(&mut rf, "QueryDungeonGetPlayerPos");
        let par_i: usize = (0..tek_v.els.len()).find(|i| tek_v.el_type(*i) == PARALLEL).unwrap();
        let aidefn_raw: Vec<u8> = rf.read_zs("AI/NodeDefinition/Node.Product.111.aidefn.byml.zs").unwrap();
        let aidefn: Byml = Byml::parse(&aidefn_raw).unwrap();
        let scale_def: &Node = aidefn.root.get("ExecuteActorChangeScale").unwrap();
        let Some(Node::Map(scale_ins)) = scale_def.get("Inputs") else { panic!("no Inputs map") };
        assert_eq!(scale_ins.len(), 1);
        assert_eq!(scale_ins[0].0, "Float");
        let Node::Map(scale_floats) = &scale_ins[0].1 else { panic!("no Float map") };
        assert_eq!(scale_floats.len(), 1);
        assert_eq!(scale_floats[0].0, "Scale");
        assert!(scale_def.get("Outputs").is_none());
        assert!(scale_def.get("Internal").is_none());

        let old_n: usize = tek_v.els.len();
        let built: Vec<u8> = attach_parallel(&tek_u.data, "TestKit.utility.root", "tk root", |g: &mut Graph| {
            assert!(g.glow("tk bad gl", false, false).is_err());
            let calc: usize = g.player_dir_dist("tk dist")?;
            let calm: usize = g.change_scale("tk calm sc", 0.65)?;
            let rage_sc: usize = g.change_scale("tk rage sc", 2.2)?;
            let rage_gl: usize = g.glow("tk rage gl", true, false)?;
            let rage: usize = g.parallel("tk rage", 0, 0, &[rage_sc, rage_gl])?;
            g.when_within("tk range", calc, 8.0, rage, calm)
        })
        .unwrap();
        let a: Ainb = Ainb::parse(&built).unwrap();
        assert!(audit(&a).is_empty(), "{:?}", audit(&a));

        for i in old_n..a.els.len() {
            match (a.el_type(i), a.el_name(i)) {
                (0, "QueryActorGetPosition") => {
                    assert_eq!(shape(&a, i), shape(&tek_v, tek_v.find_els("QueryActorGetPosition")[0]));
                }
                (0, "QueryDungeonGetPlayerPos") => {
                    assert_eq!(shape(&a, i), shape(&pl_v, pl_i));
                }
                (0, "QueryMathCalcDirAndDistToTarget") => {
                    assert_eq!(shape(&a, i), shape(&tek_v, tek_v.find_els("QueryMathCalcDirAndDistToTarget")[0]));
                }
                (0, "SelectorMathLessOrEqualF32") => {
                    assert_eq!(shape(&a, i), shape(&tek_v, tek_v.find_els("SelectorMathLessOrEqualF32")[0]));
                    let kids: Vec<&str> = a.params[i].group(2).iter().map(|g| a.s(g.b)).collect();
                    assert_eq!(kids, vec!["if_false", "if_true"]);
                }
                (0, "ExecuteSetModelExtraColor") => {
                    assert_eq!(shape(&a, i), shape(&gos_v, gos_v.find_els("ExecuteSetModelExtraColor")[0]));
                    assert!(shape(&a, i).iter().any(|l| l.contains("DefaulBlue")));
                }
                (0, "ExecuteActorChangeScale") => {
                    assert_eq!(shape(&a, i), vec!["  in f32 Scale"]);
                }
                (PARALLEL, _) => {
                    assert_eq!(shape(&a, i), shape(&tek_v, par_i));
                }
                other => panic!("unexpected kit node {other:?}"),
            }
        }
    }
}
