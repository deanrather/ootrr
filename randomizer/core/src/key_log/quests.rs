use super::content::Plan;
use super::quest::Quest;
use crate::error::Res;

mod great_fairies;

pub fn all(p: &Plan) -> Res<Vec<Quest>> {
    great_fairies::quests(p)
}
