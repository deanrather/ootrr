use super::content::Plan;
use super::quest::Quest;
use crate::error::Res;

mod beans;
mod cows;
mod endgame;
mod foes;
mod goals;
mod great_fairies;
pub mod keys;
mod master_sword;
mod mighty_foes;
mod minigames;
mod side;
mod silver;
mod skulltula;
mod trading;

pub fn all(p: &Plan) -> Res<Vec<Quest>> {
    Ok([
        great_fairies::quests(p)?,
        master_sword::quests(p)?,
        goals::quests(p)?,
        skulltula::quests(p)?,
        trading::quests(p)?,
        minigames::quests(p)?,
        mighty_foes::quests(p)?,
        foes::quests(p)?,
        keys::quests(p)?,
        silver::quests(p)?,
        side::quests(p)?,
        endgame::quests(p)?,
        cows::quests(p)?,
        beans::quests(p)?,
    ]
    .concat())
}
