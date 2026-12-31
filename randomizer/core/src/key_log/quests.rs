use super::content::Plan;
use super::quest::Quest;
use crate::error::Res;

pub fn all(_p: &Plan) -> Res<Vec<Quest>> {
    Ok(Vec::new())
}
