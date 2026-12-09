use std::collections::{BTreeMap as Tree, BTreeSet as Set, HashMap as Map};

use crate::difficulty::enemy_data::{Age, Placement, Source};

pub const MAX_KINDS_NEAR: usize = 20;
pub const RADIUS: f64 = 100.0;

pub struct Near<'a> {
    pub ps: Vec<&'a Placement>,
    pub near: Vec<Vec<usize>>,
    pub at: Map<&'a str, usize>,
    pub native: Tree<&'a str, Set<&'a str>>,
}

fn meets(a: Age, b: Age) -> bool {
    !matches!((a, b), (Age::Child, Age::Adult) | (Age::Adult, Age::Child))
}

fn close(a: &Placement, b: &Placement) -> bool {
    let d: f64 = a.pos.iter().zip(b.pos.iter()).map(|(x, y)| (x - y) * (x - y)).sum();
    meets(a.age, b.age) && d <= RADIUS * RADIUS
}

impl<'a> Near<'a> {
    pub fn of(ps: Vec<&'a Placement>) -> Near<'a> {
        let mut maps: Tree<&str, Vec<usize>> = Tree::new();
        for (i, p) in ps.iter().enumerate() {
            maps.entry(p.map.as_str()).or_default().push(i);
        }
        let mut near: Vec<Vec<usize>> = vec![Vec::new(); ps.len()];
        for v in maps.values() {
            for (n, &i) in v.iter().enumerate() {
                near[i].push(i);
                for &j in &v[n + 1..] {
                    if close(ps[i], ps[j]) {
                        near[i].push(j);
                        near[j].push(i);
                    }
                }
            }
        }
        let at: Map<&'a str, usize> = ps.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
        let mut native: Tree<&'a str, Set<&'a str>> = Tree::new();
        for p in ps.iter().filter(|p| p.source == Source::Vanilla) {
            native.entry(p.map.as_str()).or_default().insert(p.kind.as_str());
        }
        Near { ps, near, at, native }
    }
}

pub struct Crowd<'a, 'g> {
    pub g: &'g Near<'a>,
    pub kind: Vec<Option<&'a str>>,
    seen: Vec<Tree<&'a str, u32>>,
}

impl<'a, 'g> Crowd<'a, 'g> {
    pub fn new(g: &'g Near<'a>, placed: usize) -> Crowd<'a, 'g> {
        let mut c: Crowd<'a, 'g> = Crowd { g, kind: vec![None; g.ps.len()], seen: vec![Tree::new(); g.ps.len()] };
        for v in 0..placed.min(g.ps.len()) {
            c.set(v, Some(g.ps[v].kind.as_str()));
        }
        c
    }

    pub fn node(&self, id: &str) -> Option<usize> {
        self.g.at.get(id).copied()
    }

    pub fn here(&self, v: usize) -> Vec<&'a str> {
        self.seen[v].keys().copied().collect()
    }

    pub fn native(&self, v: usize, k: &str) -> bool {
        self.g.native.get(self.g.ps[v].map.as_str()).is_some_and(|s| s.contains(k))
    }

    pub fn kinds(&self, v: usize) -> usize {
        self.seen[v].len()
    }

    pub fn fits(&self, v: usize, k: &str) -> bool {
        let old: Option<&str> = self.kind[v];
        if old == Some(k) {
            return true;
        }
        self.g.near[v].iter().all(|&u| {
            let c: &Tree<&str, u32> = &self.seen[u];
            let gone: bool = old.is_some_and(|o| c.get(o).copied() == Some(1));
            let after: usize = c.len() + usize::from(!c.contains_key(k)) - usize::from(gone);
            let live: bool = self.kind[u].is_some();
            (!live && u != v) || after <= MAX_KINDS_NEAR || (live && after <= c.len())
        })
    }

    pub fn set(&mut self, v: usize, k: Option<&'a str>) {
        let old: Option<&'a str> = self.kind[v];
        for &u in &self.g.near[v] {
            let c: &mut Tree<&'a str, u32> = &mut self.seen[u];
            if let Some(o) = old {
                if let Some(n) = c.get_mut(o) {
                    *n -= 1;
                    if *n == 0 {
                        c.remove(o);
                    }
                }
            }
            if let Some(n) = k {
                *c.entry(n).or_insert(0) += 1;
            }
        }
        self.kind[v] = k;
    }

    pub fn worst(&self, v: usize) -> usize {
        self.g.near[v].iter().filter(|u| self.kind[**u].is_some()).map(|u| self.seen[*u].len()).max().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::difficulty::enemy_data::{Scope, Source};

    fn at(id: &str, kind: &str, x: f64) -> Placement {
        Placement {
            id: id.to_string(),
            hash: None,
            source: Source::Vanilla,
            setting: None,
            shuffle: false,
            map: "M".to_string(),
            room: None,
            age: Age::Both,
            kind: kind.to_string(),
            scale: None,
            scope: Scope::Enemy,
            pos: [x, 0.0, 0.0],
            rot_y: 0.0,
            spot: None,
            drop: None,
            can_be_swapped: true,
            cannot_be_swapped_reason: None,
            always: false,
            behavior: None,
            generated: None,
        }
    }

    #[test]
    fn crowd_refuses_a_kind_that_pushes_a_neighbourhood_over_the_limit() {
        let ps: Vec<Placement> = (0..=MAX_KINDS_NEAR).map(|i| at(&format!("p{i}"), &format!("K{i}"), i as f64)).chain([at("far", "Far", RADIUS * 3.0)]).collect();
        let g: Near = Near::of(ps.iter().collect());
        let mut c: Crowd = Crowd::new(&g, MAX_KINDS_NEAR);
        assert_eq!(c.kinds(0), MAX_KINDS_NEAR);
        let last: usize = MAX_KINDS_NEAR;
        assert!(!c.fits(last, "K20"));
        assert!(c.fits(last, "K3"));
        assert!(c.fits(0, "K5"));
        assert!(c.fits(0, "New"));
        c.set(last, Some("K3"));
        assert_eq!(c.kinds(0), MAX_KINDS_NEAR);
        assert!(c.fits(0, "Other") && !c.fits(3, "Other"));
        assert!(c.fits(last + 1, "Far"));
        assert_eq!(g.near[last + 1], vec![last + 1]);
    }

    #[test]
    fn an_over_limit_vanilla_neighbourhood_gains_no_kind() {
        let k: usize = MAX_KINDS_NEAR + 2;
        let ps: Vec<Placement> = (0..k * 2).map(|i| at(&format!("p{i}"), &format!("K{}", i % k), (i / 2) as f64)).collect();
        let g: Near = Near::of(ps.iter().collect());
        let mut c: Crowd = Crowd::new(&g, ps.len());
        assert!((0..ps.len()).all(|v| c.kinds(v) == k));
        for v in 0..ps.len() {
            assert!(!c.fits(v, "New"), "{v}");
            assert!(c.fits(v, &format!("K{}", (v + 1) % k)), "{v}");
        }
        c.set(0, Some("K1"));
        assert!((0..ps.len()).all(|v| c.kinds(v) == k));
        assert!(!c.fits(0, "New") && !c.fits(5, "New"));
    }
}
