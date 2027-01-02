use super::*;
use crate::ainb::graft::{graft, root};

const DROP_REF: &str = "DropRef";
const TABLES: &str = "DropTableResourceList";
const SUBS: &str = "SubTableList";
const TABLE_NAME: &str = "DropTableName";
const FLAG_QUERY: &str = "QueryGetNonStructGameDataBool";
const FLAG_NAME: &str = "GameDataFullName";
const MASK_FLAG: &str = "CanEquippedWithMask.Npc_SkullKid_Child";
const FLAG_OUT: &str = "Value";
const PARALLEL: u16 = 3;

pub(super) const CARD: BehaviorCardDef = BehaviorCardDef {
    id: "mask_rupee_drop",
    name: "Mask Rupee Drop",
    summary: "Give a Skull Kid a second drop, used until the Skull Mask has been handed over; after that he keeps his own drop.",
    params: &[
        ParamDef { key: "drop_actor", title: "Drop before the mask", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("Obj_Rupee_Green"), tried: Tried::No, choices: &[], note: "Actor dropped in place of his own drop, with the same count and chance." },
        ParamDef { key: "table_name", title: "Drop table name", unit: Unit::Text, ty: Type::Str, default: ParamDefault::Str("SkullKid_OneRupee"), tried: Tried::No, choices: &[], note: "DropTableName of the added table, written to Drop__DropTableOverWrite." },
    ],
    heap_extra: 0,
};

fn only_ref(y: &By, key: &'static str) -> Result<String, Fail> {
    let Some([one]) = y.root.get(key).and_then(Nd::as_arr) else {
        return Err(E::Msg(format!("mask_rupee_drop: {key} needs exactly one entry")).into());
    };
    Ok(one.as_str().and_then(super::super::resolve_ref).ok_or_else(|| E::Msg(format!("mask_rupee_drop: {key} is not a file")))?)
}

fn add_table(es: &[Entry], n: &Names, st: &mut State, actor: &str, table: &str) -> Result<(), Fail> {
    let param_old: String = refd_opt(es, &pk::actor_file(&n.base), &format!("Components/{DROP_REF}")).ok_or(E::Format("mask_rupee_drop: actor has no DropRef"))?;
    let table_old: String = only_ref(&By::parse(&find_entry(es, &param_old)?.data)?, TABLES)?;
    let mut table_by: By = By::parse(&find_entry(es, &table_old)?.data)?;
    let sub_old: String = only_ref(&table_by, SUBS)?;
    let mut sub_by: By = By::parse(&find_entry(es, &sub_old)?.data)?;
    let table_new: String = format!("Drop/DropTable/{}_BeforeMask.game__drop__DropTable.bgyml", n.enemy);
    let sub_new: String = format!("Drop/DropSubTable/{}_BeforeMask.game__drop__DropSubTable.bgyml", n.enemy);

    let Some([item]) = sub_by.root.get_mut("Items").and_then(Nd::as_arr_mut).map(Vec::as_mut_slice) else {
        return Err(E::Format("mask_rupee_drop: the drop needs exactly one item").into());
    };
    item.set("DropActorName", Nd::Str(format!("Work/Actor/{actor}.engine__actor__ActorParam.gyml")));
    table_by.root.set(TABLE_NAME, Nd::Str(table.to_string()));
    table_by.root.set(SUBS, Nd::Arr(vec![Nd::Str(pk::work(&sub_new))]));

    let param_new: String = st.ensure_byml(es, &param_old, n.new(&param_old))?;
    let (_, param_by): &mut (String, By) = st.bymls.get_mut(&param_old).ok_or(E::Format("mask_rupee_drop: DropParam missing"))?;
    param_by
        .root
        .get_mut(TABLES)
        .and_then(Nd::as_arr_mut)
        .ok_or(E::Format("mask_rupee_drop: DropParam has no tables"))?
        .push(Nd::Str(pk::work(&table_new)));
    st.set_actor_ref(DROP_REF, &param_new);
    st.add_own_raw(table_new, table_by.write()?);
    st.add_own_raw(sub_new, sub_by.write()?);
    Ok(())
}

fn pick_table(a: &mut Ainb, brain: &Ainb, table: &str) -> Res<()> {
    let top: usize = root(a).ok_or(E::Format("mask_rupee_drop: the utility graph has no root"))?;
    if a.el_type(top) != PARALLEL {
        return Err(E::Format("mask_rupee_drop: the utility root does not run side by side"));
    }
    let asks: Vec<usize> = brain.find_els(FLAG_QUERY).into_iter().filter(|&i| brain.in_str(i, FLAG_NAME) == Some(MASK_FLAG)).collect();
    if asks.len() != 1 {
        return Err(E::Format("mask_rupee_drop: brain root needs exactly one Skull Mask query"));
    }
    let query: usize = *graft(a, brain, &asks, "ootrr-mask-drop#flag")?.first().ok_or(E::Format("mask_rupee_drop: the Skull Mask query was not copied"))?;
    a.read_out(query, 1, FLAG_OUT)?;
    let idle: usize = ll_idle(a, "ootrr-mask-drop#keep")?;
    let write: usize = ll_pick_drop(a, "ootrr-mask-drop#write", table)?;
    let gate: usize = a.add_node(&hook::switch("ootrr-mask-drop#gate", query, idle, write))?;
    let unnamed: u32 = a.pool.add("");
    let last: usize = a.params[top].group(2).len();
    a.params[top].add_plug(2, last, Plug { a: gate as u32, b: unnamed, extra: Vec::new() })
}

pub(super) fn apply(es: &[Entry], rf: &mut Romfs, n: &Names, st: &mut State, at: usize, values: &[(String, J)]) -> Result<(), Fail> {
    let actor: String = param_str(&CARD, values, "drop_actor", at)?;
    let table: String = param_str(&CARD, values, "table_name", at)?;
    if actor.is_empty() || table.is_empty() {
        return Err(Refusal::new(Kind::BadValue, format!("{}: drop_actor and table_name are both required", n.enemy)).at_change(at).at_card(CARD.id).into());
    }
    add_table(es, n, st, &actor, &table)?;
    let brain: String = resolve_graph(es, n, &Graph::Brain(None)).map_err(|f| match f {
        Fail::Refused(r) => Fail::Refused(r.at_change(at).at_card(CARD.id)),
        other => other,
    })?;
    let brain: Ainb = Ainb::parse(&find_entry(es, &brain)?.data)?;
    let (utility, _): (String, String) = ensure_bsa_slot_ainb(es, rf, n, st, "UtilityAinPath", at, CARD.id)?;
    let (_, a): &mut (String, Ainb) = st.ainbs.get_mut(&utility).ok_or(E::Format("mask_rupee_drop: utility root missing"))?;
    Ok(pick_table(a, &brain, &table)?)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf as PB;

    use super::*;
    use crate::ainb::build::LINKED;
    use crate::custom_enemies::skull_kid;
    use crate::fight::recipe::Layers;
    use crate::rsizetable::{self, Rst};
    use crate::staging::Out;

    const VANILLA_TABLE: &str = "Drop/DropTable/Enemy_SkullKid.game__drop__DropTable.bgyml";
    const GREEN_DONOR: &str = "Enemy_FlyingPot";
    const GREEN_SUB: &str = "Drop/DropSubTable/DropTable_Enemy_Rupee_02.game__drop__DropSubTable.bgyml";
    const LIKE_LIKE: &str = "Enemy_LikeLike";
    const LIKE_LIKE_GRAPH: &str = "AI/Enemy_LikeLike.utility.root.ainb";

    fn romfs() -> Option<Romfs> {
        let dir: PB = ootrr_game::test_romfs::path();
        if !dir.join("Pack").is_dir() {
            return None;
        }
        Romfs::open(&dir).ok()
    }

    fn byml_at(es: &[Entry], path: &str) -> By {
        By::parse(&find_entry(es, path).unwrap().data).unwrap()
    }

    fn kid(a: &Ainb, el: usize, name: &str) -> usize {
        a.params[el].group(2).iter().find(|p| a.s(p.b) == name).unwrap().a as usize
    }

    fn refs(y: &By, key: &str) -> Vec<String> {
        y.root.get(key).and_then(Nd::as_arr).unwrap().iter().map(|x| super::super::super::resolve_ref(x.as_str().unwrap()).unwrap()).collect()
    }

    #[test]
    fn feat_custom_skull_kid_drops_one_rupee_until_the_mask_is_given_then_his_gold_rupee() {
        let Some(mut rf) = romfs() else { return };
        let mut rst: Rst = rsizetable::load(&mut rf).unwrap();
        let vanilla: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(skull_kid::BASE)).unwrap()).unwrap();
        let green: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(GREEN_DONOR)).unwrap()).unwrap();
        let like: Vec<Entry> = sarc::parse(&rf.read_zs(&pk::pack_of(LIKE_LIKE)).unwrap()).unwrap();
        for enhanced in [false, true] {
            let made: pk::Made = skull_kid::stage_with(&mut rf, &|_| None, &rst, &Layers::enhanced(enhanced)).unwrap();
            let out: &Out = made.outs.iter().find(|o| o.path == pk::pack_of(skull_kid::CLASS)).unwrap();
            let es: Vec<Entry> = sarc::parse(&rf.zs.decompress(&out.z).unwrap()).unwrap();
            let param: String = refd_opt(&es, &pk::actor_file(skull_kid::CLASS), "Components/DropRef").unwrap();
            assert!(param.contains(skull_kid::CLASS), "{param}");
            let tables: Vec<String> = refs(&byml_at(&es, &param), TABLES);
            assert_eq!(tables.len(), 2);
            assert_eq!(tables[0], VANILLA_TABLE);
            let table: By = byml_at(&es, &tables[1]);
            assert_eq!(table.root.get(TABLE_NAME).and_then(Nd::as_str), Some("SkullKid_OneRupee"));
            let subs: Vec<String> = refs(&table, SUBS);
            assert_eq!(subs.len(), 1);
            assert_eq!(byml_at(&es, &subs[0]).root, byml_at(&green, GREEN_SUB).root);

            let brain: Ainb = Ainb::parse(&find_entry(&es, &slot(&es, "BrainAinPath")).unwrap().data).unwrap();
            assert!(brain.find_els(LL_SET_TEXT).is_empty());
            let utility: String = slot(&es, "UtilityAinPath");
            assert!(utility.contains(skull_kid::CLASS), "{utility}");
            let a: Ainb = Ainb::parse(&find_entry(&es, &utility).unwrap().data).unwrap();
            assert!(audit(&a).is_empty(), "{:?}", audit(&a));
            let was: Ainb = Ainb::parse(&find_entry(&vanilla, "AI/Enemy_SkullKid.utility.root.ainb").unwrap().data).unwrap();
            assert_eq!(a.els.len(), was.els.len() + 4);
            let top: usize = root(&a).unwrap();
            assert_eq!(a.el_type(top), PARALLEL);
            let runs = |x: &Ainb| -> Vec<u32> { x.params[top].group(2).iter().map(|p| p.a).collect() };
            assert_eq!(runs(&a)[..runs(&was).len()], runs(&was)[..]);
            assert_eq!(runs(&a).len(), runs(&was).len() + 1);
            let writes: Vec<usize> = a.find_els(LL_SET_TEXT).into_iter().filter(|&i| a.prop_str(i, "BlackboardKey") == Some(LL_TABLE_KEY)).collect();
            assert_eq!(writes.len(), 1);
            let write: usize = writes[0];
            let gate: usize = a.params[top].group(2).last().unwrap().a as usize;
            assert_eq!(kid(&a, gate, "False"), write);
            assert!(a.find_els(LL_IDLE).contains(&kid(&a, gate, "True")));
            let input: usize = a.find_in(gate, 1, "Input").unwrap();
            let query: usize = a.input(1, input).unwrap().src as usize;
            assert_eq!(a.in_str(query, FLAG_NAME), Some(MASK_FLAG));
            assert_ne!(a.out_word(query, 1, 0).unwrap() & LINKED, 0);
            assert_eq!(a.queries_read(gate), a.queries_listed(gate));
            assert_eq!(a.prop_str(write, "BlackboardKey"), Some(LL_TABLE_KEY));
            assert_eq!(a.in_str(write, "String"), Some("SkullKid_OneRupee"));

            let l: Ainb = Ainb::parse(&find_entry(&like, LIKE_LIKE_GRAPH).unwrap().data).unwrap();
            let donor: usize = l.find_els(LL_SET_TEXT)[0];
            for name in ["BlackboardType", "ExecuteOnce", "IsIgnoreNotExistsError"] {
                assert_eq!(a.prop_s32(write, name), l.prop_s32(donor, name), "{name}");
                assert_eq!(a.prop_bool(write, name), l.prop_bool(donor, name), "{name}");
            }

            for e in es.iter().filter(|e| !vanilla.iter().any(|v| v.name == e.name)) {
                assert!(e.name.len() <= 159, "{}", e.name);
                assert!(made.sizes.iter().any(|(p, _)| *p == e.name), "{} has no size", e.name);
            }
            pk::sized(&mut rf, &mut rst, &made).unwrap();
            for path in [&param, &tables[1], &subs[0], &utility] {
                assert!(rst.get(path).is_some(), "{path}");
            }
        }
    }

    fn slot(es: &[Entry], key: &str) -> String {
        let bsa: String = refd_opt(es, &pk::actor_file(skull_kid::CLASS), "Components/BSARef").unwrap();
        let ain: String = byml_at(es, &bsa).root.get(key).and_then(Nd::as_str).unwrap().to_string();
        let file: &str = ain.rsplit('/').next().unwrap();
        format!("{AI_DIR}{}.ainb", file.strip_suffix(".ain").unwrap())
    }
}
