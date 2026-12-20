//! Built-in 1914 squad templates (France and Germany): rifle squads at their historical strength,
//! platoon headquarters, heavy MG teams with their emplaced gun, and the full-strength French
//! section (61) and German Zug (73) with their squads under the officer, for one-action
//! deployment in Skirmish and Map Maker.
//!
//! Invariant: each template (and each of its subsquads) names known unit and mount definitions,
//! has exactly one leader, and keeps every pair of soldiers at least 0.5 m apart, so a template
//! placed on open ground passes scenario validation (tested in `squads_tests.rs` and
//! `squads_platoon_tests.rs`). Rifle squads also carry layouts for each drill formation, taken
//! from the simulation's own slot geometry (`formations::local_offset`); a section or Zug lays its
//! squads out in every formation they offer.

use super::nations::nation_of;
use crate::{formations::local_offset, types::*};

/// The drill formations a rifle squad can be deployed in (besides open order).
const DRILL_FORMATIONS: [Formation; 3] =
    [Formation::Line, Formation::SkirmishLine, Formation::Column];

/// Interval between neighbours in a deployed rifle line, in metres.
const LINE_INTERVAL_M: f64 = 1.5;
/// Distance the squad leader stands behind his line, in metres.
const LEADER_BEHIND_M: f64 = 2.0;
/// Gap between neighbouring squads of a section or Zug, across a row and between rows, in metres.
const SQUAD_GAP_M: f64 = 6.0;
/// Most squads abreast in one row of a section or Zug; a Zug of eight forms two rows.
const SQUADS_PER_ROW: usize = 4;
/// Widest frontage a section or Zug template takes; squads that do not fit abreast form further
/// rows behind (a section in Skirmish Line deploys two lines of two escouades).
const MAX_FRONTAGE_M: f64 = 160.0;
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

// A compact detachment for the playable map. The officer observes from behind the gun.
fn field_crew(officer: &str, gunner: &str) -> Vec<SquadMember> {
    vec![
        member(officer, at(-2.8, -1.6), true),
        member(gunner, at(0., 0.), false),
        member(gunner, at(-0.9, 0.8), false),
        member(gunner, at(-1.3, -0.8), false),
        member(gunner, at(-2.4, 0.), false),
        member(gunner, at(-2.4, 1.6), false),
    ]
}

pub(super) fn french_75() -> SquadTemplate {
    gun_team(
        "fr-75-team-1914",
        "French 75 mm gun team",
        "Section de 75",
        "An emplaced Canon de 75 with an artillery officer, five gunners and 30 shells.",
        field_crew(
            super::ww1::FR_ARTILLERY_OFFICER.id,
            super::ww1::FR_GUNNER.id,
        ),
        "canon-75",
        30,
    )
}
pub(super) fn german_77() -> SquadTemplate {
    gun_team(
        "de-77-team-1914",
        "German 77 mm gun team",
        "Feldkanone",
        "An emplaced 77 mm field gun with an artillery officer, five gunners and 24 shells.",
        field_crew(
            super::ww1::DE_ARTILLERY_OFFICER.id,
            super::ww1::DE_GUNNER.id,
        ),
        "fk-77",
        24,
    )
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
        subsquads: Vec::new(),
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

fn gun_team(
    id: &str,
    name: &str,
    group_name: &str,
    description: &str,
    crew: Vec<SquadMember>,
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
        ..template(id, name, group_name, description, crew)
    }
}

/// Where `count` squads laid out as `offsets` stand in a section or Zug, as a shift per squad,
/// and where its officer stands: rows of as many squads abreast as fit in `MAX_FRONTAGE_M` (at
/// least one, at most `SQUADS_PER_ROW`), `SQUAD_GAP_M` apart across and between rows, the first
/// row forward, the officer centred half a gap behind it.
fn platoon_layout(offsets: &[Point], count: usize) -> (Vec<Point>, Point) {
    let (min_f, max_f, min_r, max_r) = offsets.iter().fold(
        (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ),
        |(a, b, c, d), o| (a.min(o.x), b.max(o.x), c.min(o.y), d.max(o.y)),
    );
    let (depth, width) = (max_f - min_f, max_r - min_r);
    let fit = ((MAX_FRONTAGE_M + SQUAD_GAP_M) / (width + SQUAD_GAP_M)).floor() as usize;
    let per_row = fit.clamp(1, SQUADS_PER_ROW);
    let shifts = (0..count)
        .map(|k| {
            let (row, col) = (k / per_row, k % per_row);
            let in_row = (count - row * per_row).min(per_row);
            let right = (col as f64 - (in_row as f64 - 1.0) / 2.0) * (width + SQUAD_GAP_M)
                - (min_r + max_r) / 2.0;
            at(-(row as f64) * (depth + SQUAD_GAP_M), right)
        })
        .collect();
    (shifts, at(min_f - SQUAD_GAP_M / 2.0, 0.0))
}

fn shifted(offsets: impl Iterator<Item = Point>, by: Point) -> Vec<Point> {
    offsets.map(|o| at(o.x + by.x, o.y + by.y)).collect()
}

/// A section or Zug at full strength: `officer` commanding `count` copies of `squad`, laid out
/// by `platoon_layout` in open order and in each drill formation `squad` offers. The officer's
/// own group holds only him; each squad keeps its own leader and doctrine.
fn platoon(
    id: &str,
    name: &str,
    group_name: &str,
    description: &str,
    officer: &str,
    squad: &SquadTemplate,
    count: usize,
) -> SquadTemplate {
    let open: Vec<Point> = squad.members.iter().map(|m| m.offset).collect();
    let (shifts, officer_at) = platoon_layout(&open, count);
    let mut subsquads: Vec<SubSquad> = shifts
        .iter()
        .map(|&by| {
            let mut members = squad.members.clone();
            for (m, o) in members.iter_mut().zip(shifted(open.iter().copied(), by)) {
                m.offset = o;
            }
            SubSquad {
                template_id: squad.id.clone(),
                group_name: squad.group_name.clone(),
                members,
                doctrine: squad.doctrine.clone(),
                formations: Vec::new(),
            }
        })
        .collect();
    let mut formations = Vec::with_capacity(squad.formations.len());
    for layout in &squad.formations {
        let (shifts, officer_in_formation) = platoon_layout(&layout.offsets, count);
        for (child, &by) in subsquads.iter_mut().zip(&shifts) {
            child.formations.push(SquadFormationLayout {
                formation: layout.formation,
                offsets: shifted(layout.offsets.iter().copied(), by),
            });
        }
        formations.push(SquadFormationLayout {
            formation: layout.formation,
            offsets: vec![officer_in_formation],
        });
    }
    SquadTemplate {
        formations,
        subsquads,
        ..template(
            id,
            name,
            group_name,
            description,
            vec![member(officer, officer_at, true)],
        )
    }
}

pub fn squad_templates() -> Vec<SquadTemplate> {
    let escouade = rifle_squad(
        "fr-escouade-1914",
        "French rifle squad (escouade)",
        "Escouade",
        "A caporal and 14 soldats with the Lebel, the 1914 French squad at full strength.",
        rifle_line("fr-infantry-1914", 14),
    );
    let gruppe = rifle_squad(
        "de-gruppe-1914",
        "German rifle squad (Gruppe)",
        "Gruppe",
        "An Unteroffizier and 8 men with the Gewehr 98, the 1914 German Gruppe.",
        rifle_line("de-infantry-1914", 8),
    );
    vec![
        escouade.clone(),
        template(
            "fr-hq-1914",
            "French platoon HQ",
            "Chef de section",
            "A lieutenant leading the section, with two runners to carry his orders.",
            headquarters("fr-officer-1914", "fr-infantry-1914"),
        ),
        platoon(
            "fr-section-1914",
            "French section (61)",
            "Section",
            "A lieutenant commanding four escouades of 15 abreast: the 1914 French section at \
             full strength, 61 men.",
            "fr-officer-1914",
            &escouade,
            4,
        ),
        gun_team(
            "fr-mg-team-1914",
            "French MG team (St-Étienne Mle 1907)",
            "Mitrailleuse",
            "A St-Étienne on its tripod, emplaced, with its five-man team: chef de pièce, tireur, \
             chargeur, aide-chargeur and a pourvoyeur.",
            mg_crew(&super::ww1::FR_MG_TEAM),
            "st-etienne-1907",
            ST_ETIENNE_ROUNDS,
        ),
        french_75(),
        gruppe.clone(),
        template(
            "de-hq-1914",
            "German platoon HQ (Zugtrupp)",
            "Zugtrupp",
            "A Leutnant leading the Zug, with two runners to carry his orders.",
            headquarters("de-officer-1914", "de-infantry-1914"),
        ),
        platoon(
            "de-zug-1914",
            "German Zug (73)",
            "Zug",
            "A Leutnant commanding eight Gruppen of 9 in two rows of four: the 1914 German Zug at \
             full strength, 73 men.",
            "de-officer-1914",
            &gruppe,
            8,
        ),
        gun_team(
            "de-mg-team-1914",
            "German MG team (MG 08)",
            "MG-Trupp",
            "An MG 08 on its sled, emplaced, with its five-man team: Gewehrführer, gunner, helper \
             and two ammunition bearers, all with the Pistole 08.",
            mg_crew(&super::ww1::DE_MG_TEAM),
            "mg-08",
            MG_08_ROUNDS,
        ),
        german_77(),
    ]
}
