//! *The counterattack, September 1914*: two linked battles in the other order (#272). The French
//! section of *The cottages* holds them against a German attack. About an hour later, with the men it
//! has left and a fresh escouade, it takes the wood behind the ridge from the rear guard.
//!
//! Both battles are fought on the ground of the cottages' defence (`cottages1914.rs`), so the map
//! does not move. The forces come from there too; the rear guard and the French plans are here. The
//! numbers are those of the trial in #236. The wood was the better place for the rear guard: the
//! ridge hides whoever attacks it until he is close.

use super::{
    cottages1914::{
        area, at, attacking, battle, defence_ground, factions, holding, posten, posts, section,
        zug, FRENCH, GERMAN,
    },
    cottages_orders1914::{charge, counterattack, follow, squad},
    la_ferte_orders1914::{advance, hold},
    scenarios::deployed_line,
};
use crate::{
    operation::{
        DeploymentArea, DeploymentAreas, OperationPlan, OperationPreset, OperationSetup, SquadPlan,
    },
    types::*,
};
use RoutePreference::Protected;

/// With the Leutnant they are 55 men.
const GRUPPEN: u32 = 6;
const WOOD: u32 = 2;
/// Where the rear guard lies, just inside the western edge of the wood.
const WOOD_EDGE_X_M: f64 = 246.5;
/// The middle of the wood's edge and of the attack, from north to south.
const MIDDLE_Y_M: f64 = 118.5;
/// Beside the lower terrace wall, and behind the upper one.
const LOWER_WALL_X_M: f64 = 150.0;
const UPPER_WALL_X_M: f64 = 200.0;
/// How long an escouade fires from the upper wall before it goes in.
const FIRE_SECONDS: f64 = 30.0;
/// Each escouade and the `y` it attacks along. The last is the one that joins for the attack.
const ESCOUADES: [(u32, f64); 4] = [(2, 84.5), (SECOND, 118.5), (4, 152.5), (5, 101.5)];
const SECOND: u32 = 3;

/// The Germans who are left to hold the wood.
fn rear_guard() -> (Vec<GroupDefinition>, Vec<UnitPlacement>) {
    let gruppe = |id: u32, first: u32, name: &str, y: f64| {
        let places: Vec<_> = (0..9)
            .map(|i| (WOOD_EDGE_X_M, y - 8.0 + 2.0 * f64::from(i)))
            .collect();
        posten(id, first, name, &places)
    };
    let (north, mut units) = gruppe(301, 2001, "Nachhut Nord", MIDDLE_Y_M - 9.0);
    let (south, others) = gruppe(302, 2021, "Nachhut Süd", MIDDLE_Y_M + 9.0);
    units.extend(others);
    (vec![north, south], units)
}

/// Where the French form up, in the low ground west of the cottages. Each area has two lines, and
/// the men who come up behind an escouade take the second.
fn jump_off() -> DeploymentAreas {
    let form_up = |name, y: f64| -> DeploymentArea {
        let line = |x| deployed_line(x - 3.0, x, y, 14, 2.0);
        let places = [line(100.5), line(90.5)].concat();
        area(name, (80.0, 106.0), (y - 17.0, y + 17.0), places)
    };
    DeploymentAreas(vec![
        form_up("Left", 84.5),
        form_up("Centre", 118.5),
        form_up("Right", 152.5),
    ])
}

/// Up the terraces along `y`, a pause to fire from behind the upper wall, and into the wood.
fn go_in((group, y): (u32, f64)) -> SquadPlan {
    let target = at(WOOD_EDGE_X_M, MIDDLE_Y_M + (y - MIDDLE_Y_M) * 0.35);
    let pause = StepCompletion::AfterSeconds {
        seconds: FIRE_SECONDS,
    };
    let steps = vec![
        advance(at(LOWER_WALL_X_M, y), Protected, 6.0),
        advance(at(UPPER_WALL_X_M, y), Protected, 6.0),
        hold(pause),
        charge(target),
    ];
    squad(group, steps, vec![])
}

/// Up to the upper wall, to fire from there while the others go in.
fn cover((group, y): (u32, f64)) -> SquadPlan {
    let steps = vec![
        advance(at(UPPER_WALL_X_M - 1.0, y), Protected, 6.0),
        hold(StepCompletion::Immediate),
    ];
    squad(group, steps, vec![])
}

/// The plans for the attack on the wood, the default first.
fn plans() -> Vec<OperationPlan> {
    let lieutenant = || {
        let steps = vec![
            advance(at(140.0, MIDDLE_Y_M), Protected, 6.0),
            hold(StepCompletion::Immediate),
        ];
        squad(1, steps, vec![])
    };
    let all = ESCOUADES.map(go_in);
    let covered = ESCOUADES.map(|e| if e.0 == SECOND { cover(e) } else { go_in(e) });
    vec![
        OperationPlan {
            name: "All together".into(),
            description: "Every escouade goes up over the terraces, fires from the upper wall for \
                          half a minute and charges into the wood."
                .into(),
            squads: [vec![lieutenant()], all.into()].concat(),
        },
        OperationPlan {
            name: "Under covering fire".into(),
            description: "The 2e escouade stays at the upper wall and keeps firing while the \
                          others charge into the wood."
                .into(),
            squads: [vec![lieutenant()], covered.into()].concat(),
        },
    ]
}

pub(super) fn counterattack_1914() -> OperationPreset {
    let start_areas = posts();
    // One escouade at each cottage and one on the crest behind them.
    let posted: Vec<Vec<Point>> = (start_areas.0.iter())
        .map(|area| area.places[..15].to_vec())
        .collect();
    let mut first = battle(
        defence_ground(),
        factions(holding(), attacking()),
        section(at(116.5, 112.5), &posted),
        zug(GRUPPEN),
        (110.0, FRENCH),
        600.0,
    );
    follow(&mut first.groups, &counterattack(GRUPPEN));

    let deployment_areas = jump_off();
    let formed_up: Vec<Vec<Point>> = (deployment_areas.0.iter())
        .map(|area| area.places[..15].to_vec())
        .chain([deployment_areas.0[1].places[15..].to_vec()])
        .collect();
    let mut second = battle(
        defence_ground(),
        factions(attacking(), holding()),
        section(at(104.0, MIDDLE_Y_M), &formed_up),
        rear_guard(),
        (110.0, FRENCH),
        600.0,
    );
    second.objective_zones = vec![ObjectiveZoneDefinition {
        id: WOOD,
        name: "The wood behind the ridge".into(),
        shape: ObjectiveZoneShape::Rect {
            x: 242.0,
            y: 103.0,
            width: 15.0,
            height: 31.0,
        },
        hold_seconds: 45.0,
        initial_owner: Some(GERMAN),
    }];
    let second_plans = plans();
    follow(&mut second.groups, &second_plans[0].squads);

    OperationPreset {
        id: "counterattack-1914".into(),
        name: "The counterattack, September 1914".into(),
        description:
            "Hold the two cottages for ten minutes against a German attack. About an hour \
                      later, take the wood behind the ridge with the men you have left and a fresh \
                      escouade. Fictional."
                .into(),
        setup: OperationSetup {
            faction: FRENCH,
            first,
            start_areas,
            second,
            map_shift: 0,
            deployment_areas,
        },
        plans: vec![],
        second_plans,
    }
}

#[cfg(test)]
#[path = "counterattack1914_tests.rs"]
mod tests;
