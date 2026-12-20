//! Separate combined-arms variant. The original fixture remains the calibration baseline.
use super::la_ferte1914::la_ferte_1914;
use crate::types::*;

pub(super) fn hamlet() -> ScenarioPreset {
    let mut preset = la_ferte_1914();
    preset.id = "hamlet-1914".into();
    preset.name = "The mill hamlet, September 1914".into();
    preset.description = "A French 75 and scheduled HE support an advance past two cottages. A German 77 and an MG 08 guard the ridge. Watch the first shells fall at 10 seconds, or redirect your battery in Officer Mode.".into();
    let s = &mut preset.scenario;
    for gun in &mut s.emplaced_weapons {
        if gun.id == 2 {
            gun.definition_id = "fk-77".into();
            gun.ammo_rounds = 24;
        }
        if gun.id == 3 {
            gun.definition_id = "canon-75".into();
            gun.ammo_rounds = 30;
        }
    }
    for g in &mut s.groups {
        match g.id {
            6 => {
                g.name = "Section de 75".into();
                g.standing_plan = None;
                g.doctrine.fire_discipline = Some(FireDiscipline::AtWill);
            }
            106 => g.name = "Feldkanone Süd".into(),
            _ => {}
        }
    }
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
            },
        ],
    });
    preset
}
