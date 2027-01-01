use crate::error::{Error as E, Res};
use crate::flags::hash_name as hn;

const VERSION: u32 = 0x41b;
const HEAD: usize = 0x80;
const COMMAND: usize = 48;
const NODE: usize = 36;
const COMMANDS: usize = 3;
const NODES: usize = 5;
const EVENTS: usize = 7;
const BODIES: usize = 8;
const POOL: usize = 15;
const POOL_SIZE: usize = 24;
const TAIL: usize = 12;
const MOVED: [usize; 14] = [10, 12, 13, 14, 15, 16, 17, 18, 21, 23, 25, 26, 27, 28];
const LAST: usize = 31;
const BODY_AT: usize = 8;
const GUID_AT: usize = 20;
const ROOT_AT: usize = 44;
const NAME_AT: usize = 8;
const SWITCH: u8 = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub head: Vec<u8>,
    pub body: Vec<u8>,
    pub links: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Asb {
    pub head: Vec<u32>,
    pub commands: Vec<Vec<u8>>,
    pub nodes: Vec<Node>,
    pub tail: Vec<u8>,
    pub pool: Vec<u8>,
}

fn bad(m: &str) -> E {
    E::Msg(format!("asb: {m}"))
}

fn cut(b: &[u8], from: usize, to: usize) -> Res<&[u8]> {
    b.get(from..to).ok_or_else(|| bad("a part leaves the file"))
}

pub fn u32_at(b: &[u8], o: usize) -> Res<u32> {
    let x: [u8; 4] = cut(b, o, o + 4)?.try_into().map_err(|_| bad("a short number"))?;
    Ok(u32::from_le_bytes(x))
}

fn at(b: &[u8], o: usize) -> Res<usize> {
    Ok(u32_at(b, o)? as usize)
}

pub fn put(b: &mut [u8], o: usize, v: u32) -> Res<()> {
    b.get_mut(o..o + 4).ok_or_else(|| bad("a number leaves its part"))?.copy_from_slice(&v.to_le_bytes());
    Ok(())
}

fn small(n: usize) -> Res<u32> {
    u32::try_from(n).map_err(|_| bad("the file is too large"))
}

fn guid(name: &str) -> Vec<u8> {
    (0..4).flat_map(|n| hn(&format!("OOTRR {name} {n}")).to_le_bytes()).collect()
}

impl Node {
    fn target(&self, link: usize) -> Res<usize> {
        Ok(at(&self.body, link)? + if self.head[0] == SWITCH { 8 } else { 0 })
    }

    pub fn kids(&self) -> Res<Vec<usize>> {
        self.links.iter().map(|l| at(&self.body, self.target(*l)?)).collect()
    }

    fn set_kid(&mut self, n: usize, to: usize) -> Res<()> {
        let link: usize = *self.links.get(n).ok_or_else(|| bad("a node has too few children"))?;
        let o: usize = self.target(link)?;
        put(&mut self.body, o, small(to)?)
    }
}

impl Asb {
    pub fn parse(b: &[u8]) -> Res<Asb> {
        if b.get(..4) != Some(b"ASB ".as_slice()) || u32_at(b, 4)? != VERSION {
            return Err(bad("not a version 0x41b file"));
        }
        let head: Vec<u32> = (0..HEAD / 4).map(|n| u32_at(b, 4 * n)).collect::<Res<Vec<u32>>>()?;
        let h = |n: usize| -> usize { head[n] as usize };
        let nodes_at: usize = HEAD + COMMAND * h(COMMANDS);
        let bodies: usize = nodes_at + NODE * h(NODES);
        let (tail, pool): (usize, usize) = (h(TAIL), h(POOL));
        if h(4) != HEAD || h(6) != nodes_at || h(BODIES) != bodies || pool + h(POOL_SIZE) != b.len() || tail < bodies {
            return Err(bad("the parts are not in the known order"));
        }
        if MOVED.iter().chain([&LAST]).any(|n| h(*n) < tail) {
            return Err(bad("a header offset points before the last part"));
        }
        let commands: Vec<Vec<u8>> = (0..h(COMMANDS)).map(|n| cut(b, HEAD + COMMAND * n, HEAD + COMMAND * (n + 1)).map(<[u8]>::to_vec)).collect::<Res<Vec<Vec<u8>>>>()?;
        let mut nodes: Vec<Node> = Vec::new();
        for n in 0..h(NODES) {
            let o: usize = nodes_at + NODE * n;
            let mut raw: Vec<u8> = cut(b, o, o + NODE)?.to_vec();
            let from: usize = at(&raw, BODY_AT)?;
            let to: usize = if n + 1 < h(NODES) { at(b, o + NODE + BODY_AT)? } else { tail };
            let mut body: Vec<u8> = cut(b, from, to)?.to_vec();
            let mut links: Vec<usize> = Vec::new();
            for k in (0..body.len()).step_by(4) {
                let v: usize = at(&body, k)?;
                if v >= from && v < to {
                    put(&mut body, k, small(v - from)?)?;
                    links.push(k);
                }
            }
            put(&mut raw, BODY_AT, 0)?;
            nodes.push(Node { head: raw, body, links });
        }
        let (tail, pool): (Vec<u8>, Vec<u8>) = (cut(b, tail, pool)?.to_vec(), cut(b, pool, b.len())?.to_vec());
        let a: Asb = Asb { head, commands, nodes, tail, pool };
        for n in &a.nodes {
            if n.kids()?.iter().any(|k| *k >= a.nodes.len()) {
                return Err(bad("a child is not a node"));
            }
        }
        Ok(a)
    }

    pub fn write(&self) -> Res<Vec<u8>> {
        let nodes_at: usize = HEAD + COMMAND * self.commands.len();
        let bodies: usize = nodes_at + NODE * self.nodes.len();
        let tail: usize = bodies + self.nodes.iter().map(|n| n.body.len()).sum::<usize>();
        let mut h: Vec<u32> = self.head.clone();
        let old: u32 = self.head[TAIL];
        for n in MOVED.into_iter().chain([LAST]) {
            h[n] = self.head[n] - old + small(tail)?;
        }
        h[COMMANDS] = small(self.commands.len())?;
        h[NODES] = small(self.nodes.len())?;
        h[6] = small(nodes_at)?;
        h[BODIES] = small(bodies)?;
        h[POOL_SIZE] = small(self.pool.len())?;
        let mut out: Vec<u8> = h.iter().flat_map(|v| v.to_le_bytes()).collect();
        out.extend(self.commands.iter().flatten());
        let mut o: usize = bodies;
        let mut all: Vec<u8> = Vec::new();
        for n in &self.nodes {
            let (mut head, mut body): (Vec<u8>, Vec<u8>) = (n.head.clone(), n.body.clone());
            put(&mut head, BODY_AT, small(o)?)?;
            for k in &n.links {
                let v: usize = at(&body, *k)? + o;
                put(&mut body, *k, small(v)?)?;
            }
            o += body.len();
            out.extend(head);
            all.extend(body);
        }
        out.extend(all);
        out.extend(&self.tail);
        out.extend(&self.pool);
        Ok(out)
    }

    pub fn text(&self, o: usize) -> Option<&str> {
        let b: &[u8] = self.pool.get(o..)?;
        std::str::from_utf8(&b[..b.iter().position(|c| *c == 0)?]).ok()
    }

    fn name(&mut self, s: &str) -> Res<u32> {
        let o: u32 = small(self.pool.len())?;
        self.pool.extend(s.as_bytes());
        self.pool.push(0);
        Ok(o)
    }

    pub fn command(&self, name: &str) -> Option<usize> {
        self.commands.iter().position(|c| at(c, 0).ok().and_then(|o| self.text(o)) == Some(name))
    }

    pub fn root(&self, name: &str) -> Res<usize> {
        let c: usize = self.command(name).ok_or_else(|| bad(&format!("no command {name}")))?;
        at(&self.commands[c], ROOT_AT)
    }

    pub fn clip(&self, n: usize) -> Option<&str> {
        self.nodes.get(n).and_then(|x| at(&x.body, NAME_AT).ok()).and_then(|o| self.text(o))
    }

    fn insert(&mut self, n: Node) -> Res<usize> {
        let to: usize = self.nodes.len().checked_sub(self.head[EVENTS] as usize).ok_or_else(|| bad("more events than nodes"))?;
        self.nodes.insert(to, n);
        for x in self.nodes.iter_mut() {
            let kids: Vec<usize> = x.kids()?;
            for (i, k) in kids.into_iter().enumerate().filter(|(_, k)| *k >= to) {
                x.set_kid(i, k + 1)?;
            }
        }
        Ok(to)
    }

    fn copy(&mut self, from: usize, seed: &str) -> Res<Node> {
        let mut n: Node = self.nodes.get(from).ok_or_else(|| bad("no such node"))?.clone();
        n.head[GUID_AT..NODE].copy_from_slice(&guid(seed));
        Ok(n)
    }

    pub fn add_command(&mut self, name: &str, clips: [(usize, &str); 2]) -> Res<()> {
        if self.command(name).is_some() {
            return Err(bad(&format!("{name} is already a command")));
        }
        let host: usize = self.command("Off").ok_or_else(|| bad("no command Off"))?;
        let pair: usize = self.root("Off")?;
        let mut made: Vec<usize> = Vec::new();
        for (from, clip) in clips {
            let mut n: Node = self.copy(from, &format!("{name} {clip}"))?;
            let o: u32 = self.name(clip)?;
            put(&mut n.body, NAME_AT, o)?;
            made.push(self.insert(n)?);
        }
        let mut both: Node = self.copy(pair, name)?;
        for (i, k) in made.into_iter().enumerate() {
            both.set_kid(i, k)?;
        }
        let top: usize = self.insert(both)?;
        let mut c: Vec<u8> = self.commands[host].clone();
        put(&mut c, 0, self.name(name)?)?;
        c[ROOT_AT - 16..ROOT_AT].copy_from_slice(&guid(&format!("{name} command")));
        put(&mut c, ROOT_AT, small(top)?)?;
        let to: usize = self.commands.iter().position(|x| at(x, 0).ok().and_then(|o| self.text(o)).is_some_and(|s| s > name)).unwrap_or(self.commands.len());
        self.commands.insert(to, c);
        Ok(())
    }
}
