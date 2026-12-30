use std::collections::BTreeMap as BM;

use crate::ap::saved;
use crate::byml::Byml;
use crate::error::Res;
use crate::map_tracker::{flag_name, Badge};

pub fn patch(raw: &[u8], pins: &BM<&'static str, Badge>) -> Res<Vec<u8>> {
    let mut y: Byml = Byml::parse(raw)?;
    let names: Vec<String> = pins.keys().map(|p| flag_name(p)).collect();
    saved::add_floats(&mut y, &names)?;
    y.write()
}
