//! `entrenchOnHold` (ADR 0032 §2): with the same scenario and seed, a holding rifleman with an
//! entrenching tool scrapes a rifle pit when his doctrine allows it, and never starts one when
//! it does not.

use super::*;
use crate::{test_builders::hold_soldier, Battle};

/// A French rifleman with a tool holding on open ground at (5.5, 10.5), a German far off behind
/// a wall, and the rifleman's `entrenchOnHold` set to `entrench` (or left to the default).
fn battle(entrench: Option<bool>) -> Battle {
    let mut map = ArenaMap::flat(60, 20);
    map.obstacles.push(Obstacle {
        x: 30,
        y: 0,
        width: 1,
        height: 20,
        height_metres: 3.0,
    });
    let mut digger = hold_soldier(1, 0, "fr-infantry-1914", Point { x: 5.5, y: 10.5 }, None);
    digger.doctrine.entrench_on_hold = entrench;
    digger.loadout = Some(UnitLoadout::Inline {
        entries: vec![LoadoutEntry {
            item_id: "entrenching-tool".into(),
            quantity: 1,
        }],
    });
    let mut enemy = hold_soldier(2, 1, "de-infantry-1914", Point { x: 55.5, y: 10.5 }, None);
    enemy.loadout = Some(UnitLoadout::Inline { entries: vec![] });
    Battle::new(crate::test_builders::scenario(map, vec![digger, enemy])).expect("valid scenario")
}

/// Steps 60 s; returns whether he ever took up a spade and whether a scrape was finished.
fn dug(mut battle: Battle) -> (bool, bool) {
    let mut started = false;
    for _ in 0..(60.0 / STEP) as usize {
        battle.step();
        started |= battle.units_for_test()[0].combat.digging.is_some();
    }
    (started, battle.earthworks_for_test().finished_cells() > 0)
}

#[test]
fn entrench_on_hold_decides_whether_a_holding_rifleman_digs() {
    assert_eq!(dug(battle(None)), (true, true), "he digs in by default");
    assert_eq!(dug(battle(Some(true))), (true, true));
    assert_eq!(
        dug(battle(Some(false))),
        (false, false),
        "with entrenchOnHold off he never starts a scrape"
    );
}
