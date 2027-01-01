use std::path::Path as P;

use ootrr_core::error::{Error as E, Res};
use ootrr_core::map_pins_probe::build;

pub fn run(a: &[String]) -> Res<()> {
    let [root, out]: &[String; 2] = a.try_into().map_err(|_| E::Format("map-pins-probe takes <romfs_root> <out_mod_dir>"))?;
    print!("{}", build(P::new(root), P::new(out))?);
    Ok(())
}
