#[cfg(test)]
mod tests {
    use crate::enemy_rando::data::{data, Anchor as A, Kind, Placement as Pl, ANCHORS};
    use crate::enemy_rando::points::{points, Row};
    use crate::enemy_rando::pose::{pose, Pose};
    use crate::enemy_rando::swap_why::Why as W;
    use crate::json::{self as js, Json as J};

    const FILE: &str = include_str!("../../../../data/enemy_fit_cases.json");

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Expect {
        Refuse,
        Pose,
        Either,
    }

    fn strs(c: &J, key: &str) -> Vec<String> {
        c.get(key).and_then(J::as_arr).map(|a| a.iter().filter_map(J::as_str).map(str::to_string).collect()).unwrap_or_default()
    }

    fn judge(c: &J, id: &str, k: &Kind, p: &Pl, r: &Row, ex: Expect) -> Option<String> {
        let got: Result<Pose, W> = pose(k, p, r, 1.0);
        let got_text: String = match &got {
            Ok(q) => format!("pose {:?} at {:?}", q.group, q.pos),
            Err(w) => format!("refused {}", w.key()),
        };
        let want_text: String = match ex {
            Expect::Refuse => "refuse".to_string(),
            Expect::Pose => "pose".to_string(),
            Expect::Either => "refuse or pose".to_string(),
        };
        let wrong: bool = match (&got, ex) {
            (Ok(_), Expect::Refuse) | (Err(_), Expect::Pose) => true,
            (Ok(q), _) => {
                let y: f64 = q.pos[1];
                c.get("min_y").and_then(J::as_f64).is_some_and(|m| y < m) || c.get("max_y").and_then(J::as_f64).is_some_and(|m| y > m)
            }
            (Err(_), _) => false,
        };
        let range: String = format!("{}{}", c.get("min_y").and_then(J::as_f64).map(|m| format!(" min_y {m}")).unwrap_or_default(), c.get("max_y").and_then(J::as_f64).map(|m| format!(" max_y {m}")).unwrap_or_default());
        wrong.then(|| format!("{id}: {} at {}: {got_text}; wanted {want_text}{range}", k.id, p.id))
    }

    #[test]
    fn every_known_case_gets_the_answer_somebody_saw_in_the_game() {
        let doc: J = js::parse(FILE).unwrap();
        let d: &crate::enemy_rando::data::Data = data().unwrap();
        let cases: &[J] = doc.get("cases").and_then(J::as_arr).unwrap();
        let mut bad: Vec<String> = Vec::new();
        let mut rows: usize = 0;
        let mut ids: Vec<&str> = Vec::new();
        for c in cases {
            let id: &str = c.get("id").and_then(J::as_str).unwrap();
            assert!(!ids.contains(&id), "case id {id} twice");
            ids.push(id);
            let ex: Expect = match c.get("expect").and_then(J::as_str).unwrap() {
                "refuse" => Expect::Refuse,
                "pose" => Expect::Pose,
                _ => Expect::Either,
            };
            let gap: Option<&str> = c.get("known_gap").and_then(J::as_str);
            let anchors: Option<Vec<A>> = c.get("with_anchors").map(|_| {
                strs(c, "with_anchors")
                    .iter()
                    .map(|n| ANCHORS.iter().find(|(s, _)| s == n).map(|(_, a)| *a).unwrap_or_else(|| panic!("{id}: unknown anchor {n}")))
                    .collect()
            });
            let mut mine: Vec<String> = Vec::new();
            let mut n: usize = 0;
            for kid in strs(c, "kinds") {
                let Some(base) = d.kind(&kid) else {
                    bad.push(format!("{id}: unknown kind {kid}"));
                    continue;
                };
                let mut k: Kind = base.clone();
                if let Some(a) = &anchors {
                    k.anchors = a.clone();
                }
                for pid in strs(c, "placements") {
                    let (Some(p), Some(r)) = (d.placement(&pid), points().unwrap().row(&pid)) else {
                        bad.push(format!("{id}: unknown placement {pid}"));
                        continue;
                    };
                    n += 1;
                    if let Some(m) = judge(c, id, &k, p, r, ex) {
                        mine.push(m);
                    }
                }
            }
            rows += n;
            match gap {
                Some(_) if mine.is_empty() && n > 0 => bad.push(format!("gap cured: take known_gap out of {id}")),
                Some(_) => {}
                None => bad.extend(mine),
            }
        }
        println!("FITCASES {} cases, {rows} kind and place rows, {} wrong", cases.len(), bad.len());
        assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.join("\n"));
        assert!(rows > 50);
    }
}
