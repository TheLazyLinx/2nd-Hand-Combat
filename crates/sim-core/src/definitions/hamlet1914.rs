//! Separate combined-arms variant. The original fixture remains the calibration baseline.
use super::la_ferte1914::la_ferte_without_orders;
use crate::types::*;

pub(super) fn hamlet() -> ScenarioPreset {
    let mut preset = la_ferte_without_orders();
    preset.id = "hamlet-1914".into();
    preset.name = "The mill hamlet, September 1914".into();
    preset.description = "A French section attacks a German Halbzug behind the terrace walls of a ridge, across a valley with two cottages. While a 75 and scheduled HE shell the ridge, two escouades turn it through a sunken lane on the northern flank and the rest cover them from the crest. A 77 and an MG 08 guard the ridge. Watch the first shells fall at 10 seconds, or redirect your battery in Officer Mode.".into();
    let s = &mut preset.scenario;
    // Keep the ridge's command hierarchy, facing and original leader IDs.
    for (group, team) in [
        (6, super::squads::french_75()),
        (106, super::squads::german_77()),
    ] {
        let gun = s
            .emplaced_weapons
            .iter_mut()
            .find(|g| g.assigned_group == Some(group))
            .unwrap();
        // The inherited MG sits inside the copse at the crest's eastern edge, where a 75 has no
        // open lane, and beside it was swept by rifles and the MG 08 in the first seconds. The 75
        // stands hull-down at the western edge instead, laid on the middle of the ridge.
        if group == 6 {
            gun.position = Point { x: 72.5, y: 76.0 };
            gun.facing_rad = 0.31;
        }
        let spec = team.gun.unwrap();
        gun.definition_id = spec.definition_id;
        gun.ammo_rounds = spec.ammo_rounds;
        let first = s
            .groups
            .iter()
            .find(|g| g.id == group)
            .unwrap()
            .leader
            .unwrap();
        s.units.retain(|u| u.group != Some(group));
        let (sin, cos) = gun.facing_rad.sin_cos();
        for (i, member) in team.members.into_iter().enumerate() {
            let p = member.offset;
            s.units.push(UnitPlacement {
                id: first + i as u32,
                faction: gun.initial_faction.unwrap(),
                group: Some(group),
                definition_id: member.definition_id,
                position: Point {
                    x: gun.position.x + p.x * cos - p.y * sin,
                    y: gun.position.y + p.x * sin + p.y * cos,
                },
                ..Default::default()
            });
        }
    }
    s.units.sort_by_key(|u| u.id);
    for g in &mut s.groups {
        match g.id {
            6 => {
                g.name = "Section de 75".into();
                g.doctrine.fire_discipline = Some(FireDiscipline::AtWill);
            }
            106 => g.name = "Feldkanone Süd".into(),
            _ => {}
        }
    }
    super::la_ferte_orders1914::give_escouades(&mut s.groups);
    s.map.battlefield = Some(Battlefield {
        rooms: vec![
            Room {
                x: 213,
                y: 103,
                material: Material::Brick,
                ..Default::default()
            },
            Room {
                x: 213,
                y: 116,
                material: Material::Timber,
                ..Default::default()
            },
        ],
        batteries: vec![
            Battery {
                faction: 0,
                gun: "canon-75".into(),
                target: Point { x: 216.5, y: 106.5 },
                shell: Shell::He,
                rounds: 10,
                start_seconds: 10,
                interval_seconds: 5,
                hold_for_orders: false,
                lift_for_friendlies: true,
                ..Default::default()
            },
            Battery {
                faction: 1,
                gun: "fk-77".into(),
                target: Point { x: 182., y: 129. },
                shell: Shell::Shrapnel,
                rounds: 8,
                start_seconds: 50,
                interval_seconds: 6,
                hold_for_orders: false,
                lift_for_friendlies: true,
                ..Default::default()
            },
        ],
    });
    preset
}
