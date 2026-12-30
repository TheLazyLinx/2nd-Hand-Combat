//! A French platoon and one German out of sight, for tests of linked battles.

use super::*;
use crate::{
    morale::Band,
    test_builders::{hold_soldier, scenario},
};

pub(crate) const FR: u32 = 0;
pub(crate) const DE: u32 = 1;
pub(crate) const HQ: u32 = 1;
pub(crate) const FIRST: u32 = 2;
pub(crate) const SECOND: u32 = 3;
pub(crate) const GERMAN: u32 = 900;

pub(crate) fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}

pub(crate) fn group(id: u32, parent: Option<u32>, leader: u32) -> GroupDefinition {
    GroupDefinition {
        id,
        name: format!("Group {id}"),
        faction: FR,
        parent,
        leader: Some(leader),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    }
}

/// A lieutenant and his orderly (1, 2), two squads of 15 (11 to 25 and 31 to 45), one Frenchman in
/// no group (60), and a German behind a high wall whom nobody sees.
pub(crate) fn platoon() -> Scenario {
    let mut map = ArenaMap::flat(200, 120);
    map.obstacles.push(Obstacle {
        x: 150,
        y: 0,
        width: 1,
        height: 120,
        height_metres: 3.0,
    });
    let man = |id, x, y, group| hold_soldier(id, FR, "fr-infantry-1914", pt(x, y), group);
    let mut units = vec![
        hold_soldier(1, FR, "fr-officer-1914", pt(10.5, 58.5), Some(HQ)),
        man(2, 10.5, 60.5, Some(HQ)),
        man(60, 10.5, 64.5, None),
        hold_soldier(GERMAN, DE, "de-infantry-1914", pt(190.5, 60.5), None),
    ];
    for i in 0..15 {
        let y = 45.5 + 2.0 * f64::from(i);
        units.push(man(11 + i, 20.5, y, Some(FIRST)));
        units.push(man(31 + i, 30.5, y, Some(SECOND)));
    }
    Scenario {
        groups: vec![
            group(HQ, None, 1),
            group(FIRST, Some(HQ), 11),
            group(SECOND, Some(HQ), 31),
        ],
        ..scenario(map, units)
    }
}

pub(crate) fn edit(b: &mut Battle, id: u32, change: impl FnOnce(&mut Unit)) {
    let i = b.units.iter().position(|u| u.placement.id == id).unwrap();
    change(&mut b.units[i]);
}

pub(crate) fn kill(u: &mut Unit) {
    u.vitals.hp = 0.0;
}

pub(crate) fn injure(u: &mut Unit, injury: InjuryState) {
    u.vitals.wounds.as_mut().unwrap().injury = injury;
}

pub(crate) fn band(u: &mut Unit, band: Band, morale: f64) {
    let m = u.morale.as_mut().unwrap();
    (m.band, m.morale) = (band, morale);
}

/// Ends the battle at once: its only German falls.
pub(crate) fn finish(b: &mut Battle) {
    edit(b, GERMAN, kill);
    b.step();
    assert!(b.is_finished());
}

pub(crate) fn finished(s: Scenario) -> Battle {
    let mut b = Battle::new(s).expect("valid scenario");
    finish(&mut b);
    b
}

/// The second battle for the platoon: every man has a place on the ground he attacked, in the east
/// of the map, and the German is behind another wall still further east. The French are told to
/// hold.
pub(crate) fn second() -> Scenario {
    let mut s = platoon();
    s.seed = 7;
    s.map.obstacles[0].x = 180;
    for u in &mut s.units {
        u.position.x += if u.id == GERMAN { 5.0 } else { 140.0 };
        u.doctrine = DoctrineOverrides::default();
    }
    for f in &mut s.factions {
        f.doctrine.mission = Some(Mission::Hold);
        f.doctrine.charge_distance = Some(0.0);
    }
    s
}

/// The battle `s` puts the men fit after `first` into.
pub(crate) fn resumed(first: &Battle, s: Scenario) -> Battle {
    let record = first.engagement_record().expect("a finished battle");
    let s = record.muster(FR, s).expect("a second battle");
    Battle::resume(s, &record, FR).expect("a valid second battle")
}

/// The player commands `faction` through `commander`.
pub(crate) fn commanded(s: &mut Scenario, faction: u32, commander: u32) {
    s.officer_mode = Some(OfficerModeConfig {
        player_faction: faction,
        commander_unit_id: Some(commander),
        allow_all_seeing_viewer: false,
    });
}

pub(crate) fn soldier(b: &Battle, id: u32) -> &Unit {
    b.units.iter().find(|u| u.placement.id == id).unwrap()
}
