use super::content::Plan;
use super::quest::Quest;
use crate::error::Res;

mod endgame;
mod goals;
mod great_fairies;
mod master_sword;

pub fn all(p: &Plan) -> Res<Vec<Quest>> {
    Ok([great_fairies::quests(p)?, master_sword::quests(p)?, goals::quests(p)?, endgame::quests(p)?].concat())
}
