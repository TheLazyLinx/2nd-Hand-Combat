//! Built-in 1914 squad templates (France and Germany): rifle squads at their historical strength,
//! platoon headquarters, and heavy MG teams with their emplaced gun, for one-action deployment in
//! Skirmish and Map Maker.
//!
//! Invariant: each template names known unit and mount definitions, has exactly one leader, and
//! keeps every pair of soldiers at least 0.5 m apart, so a template placed on open ground passes
//! scenario validation (tested in `squads_tests.rs`). Rifle squads also carry layouts for each
//! drill formation, taken from the simulation's own slot geometry (`formations::local_offset`).

use super::nations::nation_of;
use crate::{formations::local_offset, types::*};

/// The drill formations a rifle squad can be deployed in (besides open order).
const DRILL_FORMATIONS: [Formation; 3] =
    [Formation::Line, Formation::SkirmishLine, Formation::Column];

/// Interval between neighbours in a deployed rifle line, in metres.
const LINE_INTERVAL_M: f64 = 1.5;
/// Distance the squad leader stands behind his line, in metres.
const LEADER_BEHIND_M: f64 = 2.0;
/// Starting rounds for a template's heavy MG, matching the built-in 1914 presets.
const MG_08_ROUNDS: u32 = 1500;
const ST_ETIENNE_ROUNDS: u32 = 1200;

fn at(forward: f64, right: f64) -> Point {
    Point {
        x: forward,
        y: right,
    }
}

fn member(definition_id: &str, offset: Point, leader: bool) -> SquadMember {
    SquadMember {
        definition_id: definition_id.into(),
        offset,
        leader,
    }
}

/// A leader (his nation's NCO, ADR 0028) behind the centre of a single line of `riflemen`
/// soldiers abreast.
fn rifle_line(rifleman: &str, riflemen: usize) -> Vec<SquadMember> {
    let half = (riflemen as f64 - 1.0) / 2.0;
    let leader = super::ww1::nco_of(rifleman);
    std::iter::once(member(leader, at(-LEADER_BEHIND_M, 0.0), true))
        .chain((0..riflemen).map(|k| {
            let right = (k as f64 - half) * LINE_INTERVAL_M;
            member(rifleman, at(0.0, right), false)
        }))
        .collect()
}

/// An officer with two runners a pace behind him on either side.
fn headquarters(officer: &str, runner: &str) -> Vec<SquadMember> {
    vec![
        member(officer, at(0.0, 0.0), true),
        member(runner, at(-1.5, -1.5), false),
        member(runner, at(-1.5, 1.5), false),
    ]
}

/// A five-man MG team (ADR 0029) placed as the built-in presets place theirs: the gunner on the
/// gun, loader and number three lying 0.9 m behind it 0.8 m to either side, the leader and number
/// four further back. `team` lists the roles leader first, as `ww1::FR_MG_TEAM`.
fn mg_crew(team: &[&str; 5]) -> Vec<SquadMember> {
    let spots = [
        at(-1.8, -1.6),
        at(0.0, 0.0),
        at(-0.9, 0.8),
        at(-0.9, -0.8),
        at(-2.34, 0.0),
    ];
    spots
        .into_iter()
        .zip(team)
        .enumerate()
        .map(|(k, (offset, def))| member(def, offset, k == 0))
        .collect()
}

fn hold_doctrine() -> DoctrineOverrides {
    DoctrineOverrides {
        mission: Some(Mission::Hold),
        ..DoctrineOverrides::default()
    }
}

fn template(
    id: &str,
    name: &str,
    group_name: &str,
    description: &str,
    members: Vec<SquadMember>,
) -> SquadTemplate {
    SquadTemplate {
        id: id.into(),
        name: name.into(),
        group_name: group_name.into(),
        description: description.into(),
        nation: members.first().and_then(|m| nation_of(&m.definition_id)),
        members,
        gun: None,
        doctrine: DoctrineOverrides::default(),
        formations: Vec::new(),
    }
}

/// `members` laid out in `formation`: the leader at the slot origin, follower `k` in slot `k`,
/// shifted so the followers' centre sits on the anchor. Local frame: `x` forward, `y` right.
fn formation_layout(members: &[SquadMember], formation: Formation) -> SquadFormationLayout {
    let followers = members.iter().filter(|m| !m.leader).count();
    let mut rank = 0;
    let mut offsets: Vec<Point> = members
        .iter()
        .map(|m| {
            if m.leader {
                return at(0.0, 0.0);
            }
            let (lateral, depth) = local_offset(formation, rank, followers, 0.0);
            rank += 1;
            at(depth, lateral)
        })
        .collect();
    let n = followers.max(1) as f64;
    let (cx, cy) = members
        .iter()
        .zip(&offsets)
        .filter(|(m, _)| !m.leader)
        .fold((0.0, 0.0), |(x, y), (_, o)| (x + o.x / n, y + o.y / n));
    for o in &mut offsets {
        *o = at(o.x - cx, o.y - cy);
    }
    SquadFormationLayout { formation, offsets }
}

/// A rifle squad: `template` with a layout for each drill formation.
fn rifle_squad(
    id: &str,
    name: &str,
    group_name: &str,
    description: &str,
    members: Vec<SquadMember>,
) -> SquadTemplate {
    let formations = DRILL_FORMATIONS
        .iter()
        .map(|&f| formation_layout(&members, f))
        .collect();
    SquadTemplate {
        formations,
        ..template(id, name, group_name, description, members)
    }
}

fn mg_team(
    id: &str,
    name: &str,
    group_name: &str,
    description: &str,
    team: &[&str; 5],
    gun: &str,
    ammo_rounds: u32,
) -> SquadTemplate {
    SquadTemplate {
        gun: Some(SquadGun {
            definition_id: gun.into(),
            offset: at(0.0, 0.0),
            ammo_rounds,
        }),
        doctrine: hold_doctrine(),
        ..template(id, name, group_name, description, mg_crew(team))
    }
}

pub fn squad_templates() -> Vec<SquadTemplate> {
    vec![
        rifle_squad(
            "fr-escouade-1914",
            "French rifle squad (escouade)",
            "Escouade",
            "A caporal and 14 soldats with the Lebel, the 1914 French squad at full strength.",
            rifle_line("fr-infantry-1914", 14),
        ),
        template(
            "fr-hq-1914",
            "French platoon HQ",
            "Chef de section",
            "A lieutenant leading the section, with two runners to carry his orders.",
            headquarters("fr-officer-1914", "fr-infantry-1914"),
        ),
        mg_team(
            "fr-mg-team-1914",
            "French MG team (St-Étienne Mle 1907)",
            "Mitrailleuse",
            "A St-Étienne on its tripod, emplaced, with its five-man team: chef de pièce, tireur, \
             chargeur, aide-chargeur and a pourvoyeur.",
            &super::ww1::FR_MG_TEAM,
            "st-etienne-1907",
            ST_ETIENNE_ROUNDS,
        ),
        rifle_squad(
            "de-gruppe-1914",
            "German rifle squad (Gruppe)",
            "Gruppe",
            "An Unteroffizier and 8 men with the Gewehr 98, the 1914 German Gruppe.",
            rifle_line("de-infantry-1914", 8),
        ),
        template(
            "de-hq-1914",
            "German platoon HQ (Zugtrupp)",
            "Zugtrupp",
            "A Leutnant leading the Zug, with two runners to carry his orders.",
            headquarters("de-officer-1914", "de-infantry-1914"),
        ),
        mg_team(
            "de-mg-team-1914",
            "German MG team (MG 08)",
            "MG-Trupp",
            "An MG 08 on its sled, emplaced, with its five-man team: Gewehrführer, gunner, helper \
             and two ammunition bearers, all with the Pistole 08.",
            &super::ww1::DE_MG_TEAM,
            "mg-08",
            MG_08_ROUNDS,
        ),
    ]
}
