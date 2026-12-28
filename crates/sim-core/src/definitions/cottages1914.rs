//! *The cottages, September 1914*: two linked battles on the mill hamlet's ground (#243). A French
//! section of three escouades takes two cottages from a German outpost. About an hour later, with the
//! men it has left and a fresh escouade, it holds them against a Zug at full strength.
//!
//! The ground is La Ferté's with the hamlet's cottages. The forces, orders and areas are this
//! operation's own. The second map lies `SHIFT` metres further east: the wood the French came from
//! drops off its western edge, and new ground beyond the German ridge comes on in the east.
//!
//! Positions of the second battle are given on its own map. `cottages_orders1914.rs` has the orders.

use super::{
    cottages_orders1914 as orders,
    hamlet1914::cottages,
    la_ferte1914::la_ferte_map,
    scenarios::{command, deployed_line, paint, H, W},
};
use crate::{
    operation::{DeploymentArea, DeploymentAreas, OperationPreset, OperationSetup},
    types::*,
};

pub(super) const FRENCH: u32 = 0;
pub(super) const GERMAN: u32 = 1;
/// How many metres further east the second map lies.
const SHIFT: u32 = 100;
/// The objective, the same in both battles.
const COTTAGES: u32 = 1;
const ASSAULT_SECONDS: f64 = 600.0;
const DEFENCE_SECONDS: f64 = 600.0;

/// The German Zug's own group; its Gruppen follow.
pub(super) const ZUG: u32 = 200;
/// With the Leutnant they are 91 men, however long the assault took: word has to reach their line and
/// they have to form up and march, so they all have the time to come (owner, 28 December 2026).
const GRUPPEN: u32 = 10;

pub(super) fn at(x: f64, y: f64) -> Point {
    Point { x, y }
}

/// The hamlet's ground, without its guns and batteries.
fn assault_ground() -> ArenaMap {
    let mut map = la_ferte_map();
    map.battlefield = Some(Battlefield {
        rooms: cottages(),
        batteries: vec![],
    });
    map
}

/// The same ground `SHIFT` metres further east. Beyond the ridge lie open fields, then the wood the
/// Germans form up in.
pub(super) fn defence_ground() -> ArenaMap {
    let first = assault_ground();
    let mut map = ArenaMap::flat(W, H);
    for y in 0..=H {
        for x in 0..=W - SHIFT {
            let (to, from) = (y * (W + 1) + x, y * (W + 1) + x + SHIFT);
            map.elevations[to as usize] = first.elevations[from as usize];
            if x < W - SHIFT && y < H {
                let (to, from) = (y * W + x, y * W + x + SHIFT);
                map.surfaces[to as usize] = first.surfaces[from as usize];
            }
        }
    }
    map.obstacles = (first.obstacles.into_iter())
        .filter_map(|o| {
            Some(Obstacle {
                x: o.x.checked_sub(SHIFT)?,
                ..o
            })
        })
        .collect();
    let rooms = cottages().into_iter();
    map.battlefield = Some(Battlefield {
        rooms: rooms
            .map(|r| Room {
                x: r.x - SHIFT,
                ..r
            })
            .collect(),
        batteries: vec![],
    });
    paint(&mut map, 296, 40, 318, 72, Surface::Brush);
    paint(&mut map, 296, 176, 318, 204, Surface::Brush);
    paint(&mut map, 336, 50, W, 206, Surface::Woodland);
    map.patrol = vec![at(24.5, 113.5), at(116.5, 113.5), at(350.5, 113.5)];
    map
}

/// The French command: a lieutenant and escouades of 15, each on the given places. The fourth is the
/// one that joins for the defence.
pub(super) fn section(
    lieutenant: Point,
    escouades: &[Vec<Point>],
) -> (Vec<GroupDefinition>, Vec<UnitPlacement>) {
    command(
        FRENCH,
        1,
        1,
        "2e section, 5e compagnie",
        ("fr-officer-1914", lieutenant, None),
        &["1re escouade", "2e escouade", "3e escouade", "4e escouade"],
        "fr-infantry-1914",
        escouades,
    )
}

/// The German outpost: a Posten in each cottage, with half its men in pits outside.
fn outpost() -> (Vec<GroupDefinition>, Vec<UnitPlacement>) {
    let north = [
        (214.5, 106.5),
        (214.5, 104.5),
        (212.5, 100.5),
        (212.5, 102.5),
        (212.0, 109.5),
        (212.0, 111.0),
        (212.0, 112.5),
    ];
    let south = [
        (214.5, 119.5),
        (214.5, 121.5),
        (212.0, 114.5),
        (212.0, 116.0),
        (212.5, 124.0),
        (212.5, 126.0),
    ];
    let (north, mut units) = posten(101, 101, "Posten Nord", &north);
    let (south, others) = posten(102, 121, "Posten Süd", &south);
    units.extend(others);
    (vec![north, south], units)
}

/// A German group on its own under an Unteroffizier, with a man on each of `places` and IDs from
/// `first`.
pub(super) fn posten(
    group: u32,
    first: u32,
    name: &str,
    places: &[(f64, f64)],
) -> (GroupDefinition, Vec<UnitPlacement>) {
    let private = "de-infantry-1914";
    let units = (first..).zip(places).map(|(id, &(x, y))| UnitPlacement {
        id,
        faction: GERMAN,
        group: Some(group),
        definition_id: if id == first {
            super::ww1::nco_of(private).into()
        } else {
            private.into()
        },
        position: at(x, y),
        ..Default::default()
    });
    let definition = GroupDefinition {
        id: group,
        name: name.into(),
        faction: GERMAN,
        parent: None,
        leader: Some(first),
        doctrine: DoctrineOverrides::default(),
        standing_plan: None,
    };
    (definition, units.collect())
}

/// The first `count` Gruppen of the Zug that comes for the cottages, in waves of five in the eastern
/// wood, and its Leutnant.
pub(super) fn zug(count: u32) -> (Vec<GroupDefinition>, Vec<UnitPlacement>) {
    let gruppen: Vec<Vec<Point>> = (0..count)
        .map(|i| {
            let x = 344.5 + 10.0 * f64::from(i / 5);
            deployed_line(x + 3.0, x, orders::front_of(i), 8, 2.0)
        })
        .collect();
    let names: Vec<String> = (1..=count).map(|n| format!("{n}. Gruppe")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (mut groups, units) = command(
        GERMAN,
        ZUG,
        1001,
        "3. Zug, 6. Kompanie",
        ("de-officer-1914", at(362.5, 113.5), None),
        &names,
        "de-infantry-1914",
        &gruppen,
    );
    for (i, gruppe) in (0..).zip(&mut groups[1..]) {
        gruppe.doctrine.engagement_distance = Some(orders::engagement_of(i));
    }
    (groups, units)
}

pub(super) fn attacking() -> DoctrineOverrides {
    DoctrineOverrides {
        mission: Some(Mission::Patrol),
        engagement_distance: Some(260.0),
        charge_distance: Some(45.0),
        bayonet: Some(BayonetPolicy::OnCharge),
        formation: Some(Formation::SkirmishLine),
        ..steadfast()
    }
}

pub(super) fn holding() -> DoctrineOverrides {
    DoctrineOverrides {
        mission: Some(Mission::Hold),
        engagement_distance: Some(300.0),
        charge_distance: Some(0.0),
        fire_at_suspected: Some(true),
        ..steadfast()
    }
}

/// What both sides have in common, whatever they do: a light wound sends nobody back.
fn steadfast() -> DoctrineOverrides {
    DoctrineOverrides {
        fire_while_moving: Some(false),
        fallback_hp: Some(0.0),
        out_of_ammo_behavior: Some(OutOfAmmoBehavior::ContinueDoctrine),
        max_shooters_per_target: Some(3),
        ..DoctrineOverrides::default()
    }
}

pub(super) fn factions(
    french: DoctrineOverrides,
    german: DoctrineOverrides,
) -> Vec<FactionDefinition> {
    let side = |id, name: &str, color, patrol_direction, doctrine| FactionDefinition {
        id,
        name: name.into(),
        color,
        patrol_direction,
        doctrine,
    };
    let (east, west) = (PatrolDirection::Forward, PatrolDirection::Reverse);
    vec![
        side(FRENCH, "Republic of France", 0x3b5ba5, east, french),
        side(GERMAN, "German Empire", 0x6b6f5a, west, german),
    ]
}

/// A battle for the cottages, which lie at `x` on its map and belong to `owner`.
pub(super) fn battle(
    map: ArenaMap,
    factions: Vec<FactionDefinition>,
    (mut groups, mut units): (Vec<GroupDefinition>, Vec<UnitPlacement>),
    enemy: (Vec<GroupDefinition>, Vec<UnitPlacement>),
    (x, owner): (f64, u32),
    time_limit: f64,
) -> Scenario {
    groups.extend(enemy.0);
    units.extend(enemy.1);
    Scenario {
        map,
        seed: 1914,
        factions,
        groups,
        loadouts: vec![],
        units,
        objective_zones: vec![ObjectiveZoneDefinition {
            id: COTTAGES,
            name: "The cottages".into(),
            shape: ObjectiveZoneShape::Rect {
                x,
                y: 101.0,
                width: 15.0,
                height: 24.0,
            },
            hold_seconds: 45.0,
            initial_owner: Some(owner),
        }],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: Some(time_limit),
    }
}

pub(super) fn area(name: &str, x: (f64, f64), y: (f64, f64), places: Vec<Point>) -> DeploymentArea {
    DeploymentArea {
        name: name.into(),
        shape: ObjectiveZoneShape::Rect {
            x: x.0,
            y: y.0,
            width: x.1 - x.0,
            height: y.1 - y.0,
        },
        places,
    }
}

/// Where the French may stand to hold the cottages. One man fits at each eastern window; the others
/// lie in the gap and beside the walls, where they can fire and dig. The rear is on the crest the
/// assault came over, from where they see over the terrace walls.
pub(super) fn posts() -> DeploymentAreas {
    let line = |from: f64, step: f64| (0..).map(move |i| from + step * f64::from(i));
    // The line leaves the view from the window open.
    let north = line(112.0, -1.5)
        .filter(|y| (y - 106.5).abs() > 1.2)
        .take(20);
    let south = line(114.0, 1.5)
        .filter(|y| (y - 119.5).abs() > 1.2)
        .take(20);
    let window = |y: f64| std::iter::once(at(118.5, y));
    let north = window(106.5).chain(north.map(|y| at(122.5, y))).collect();
    let south = window(119.5).chain(south.map(|y| at(122.5, y))).collect();
    let rear = (0..30)
        .map(|i| at(16.5, 91.5 + 1.5 * f64::from(i)))
        .collect();
    DeploymentAreas(vec![
        area("North cottage", (106.0, 126.0), (76.0, 113.0), north),
        area("South cottage", (106.0, 126.0), (113.0, 150.0), south),
        area("Rear", (8.0, 28.0), (84.0, 144.0), rear),
    ])
}

pub(super) fn cottages_1914() -> OperationPreset {
    let lines: Vec<Vec<Point>> = [84.5, 118.5, 152.5]
        .iter()
        .map(|&y| deployed_line(28.5, 32.5, y, 14, 2.0))
        .collect();
    let mut first = battle(
        assault_ground(),
        factions(attacking(), holding()),
        section(at(24.5, 118.5), &lines),
        outpost(),
        (210.0, GERMAN),
        ASSAULT_SECONDS,
    );
    let plans = orders::plans();
    orders::follow(&mut first.groups, &plans[0].squads);

    let deployment_areas = posts();
    // One escouade at each cottage, and two in depth on the crest behind them.
    let squads: Vec<Vec<Point>> = (deployment_areas.0.iter())
        .map(|area| area.places[..15].to_vec())
        .chain([deployment_areas.0[2].places[15..].to_vec()])
        .collect();
    let mut second = battle(
        defence_ground(),
        factions(holding(), attacking()),
        section(at(116.5, 112.5), &squads),
        zug(GRUPPEN),
        (110.0, FRENCH),
        DEFENCE_SECONDS,
    );
    orders::follow(&mut second.groups, &orders::counterattack(GRUPPEN));

    OperationPreset {
        id: "cottages-1914".into(),
        name: "The cottages, September 1914".into(),
        description: "Take the two cottages within ten minutes. About an hour later the Germans \
                      come back for them in strength. Hold them for ten minutes, until you are \
                      relieved, with the men you have left and a fresh escouade. Fictional."
            .into(),
        setup: OperationSetup {
            faction: FRENCH,
            first,
            start_areas: DeploymentAreas::default(),
            second,
            map_shift: SHIFT as i32,
            deployment_areas,
        },
        plans,
        second_plans: vec![],
    }
}

#[cfg(test)]
#[path = "cottages1914_tests.rs"]
mod tests;
