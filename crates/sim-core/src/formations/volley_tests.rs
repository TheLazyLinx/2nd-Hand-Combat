//! Volley cadence tests (ADR 0018 §4 amendment): a volley squad fires at its rifles' sustained
//! cycle, so a Lebel squad (3.5 s bolt + 2.0 s per round) volleys every 5.5 s even with eight
//! rounds in the tube, and a Gewehr 98 squad (2.7 s bolt + 4.5 s per 5-round clip) every 3.6 s.

use super::volley::sustained_cycle_seconds;
use super::*;
use crate::{
    default_factions,
    definitions::{
        weapon_spec,
        ww1::{WEAPON_GEWEHR_98, WEAPON_LEBEL},
        STEP,
    },
    Battle,
};

#[test]
fn sustained_cycle_adds_reload_time_per_round_to_the_bolt_cycle() {
    assert!((sustained_cycle_seconds(weapon_spec(WEAPON_LEBEL)) - 5.5).abs() < 1e-9);
    assert!((sustained_cycle_seconds(weapon_spec(WEAPON_GEWEHR_98)) - 3.6).abs() < 1e-9);
}

/// An 8-man `Volley` squad of `definition` in Line, holding 130 m from two unarmed, unkillable
/// targets. Returns the tick each volley burst starts (first shot after a 1 s silence).
fn volley_bursts(definition: &str, seconds: f64) -> Vec<u32> {
    let squad = (1..=8u32).map(|id| UnitPlacement {
        id,
        faction: 0,
        definition_id: definition.into(),
        position: Point {
            x: 20.5,
            y: 14.5 + f64::from(id) * 1.5,
        },
        group: Some(1),
        ..Default::default()
    });
    let targets = [(20, 19.5), (21, 21.5)].map(|(id, y)| UnitPlacement {
        id,
        faction: 1,
        definition_id: "infantry".into(),
        position: Point { x: 150.5, y },
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            engagement_distance: Some(10.0),
            ..Default::default()
        },
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    });
    let mut battle = Battle::new(Scenario {
        map: ArenaMap::flat(180, 40),
        seed: 11,
        factions: default_factions(),
        groups: vec![GroupDefinition {
            id: 1,
            name: "Squad".into(),
            faction: 0,
            parent: None,
            leader: Some(1),
            doctrine: DoctrineOverrides {
                formation: Some(Formation::Line),
                formation_over_cover: Some(true),
                fire_discipline: Some(FireDiscipline::Volley),
                mission: Some(Mission::Hold),
                engagement_distance: Some(200.0),
                fire_posture: Some(FirePosture::Standing),
                ..Default::default()
            },
            standing_plan: None,
        }],
        loadouts: vec![],
        units: squad.chain(targets).collect(),
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    })
    .unwrap();
    let (mut bursts, mut last_shot, mut seen) = (Vec::new(), None::<u32>, 0);
    for _ in 0..(seconds / STEP) as usize {
        for u in battle.units_mut_for_test().iter_mut() {
            if u.placement.faction == 1 {
                u.vitals.wounds = None;
                u.vitals.hp = u.vitals.max_hp;
            }
            if let Some(m) = u.morale.as_mut() {
                (m.morale, m.suppression) = (100.0, 0.0);
            }
        }
        battle.step();
        let shots: u32 = battle
            .units_for_test()
            .iter()
            .filter(|u| u.placement.faction == 0)
            .map(|u| u.combat.shots)
            .sum();
        if shots > seen {
            let t = battle.tick();
            if last_shot.is_none_or(|l| t > l + (1.0 / STEP) as u32) {
                bursts.push(t);
            }
            last_shot = Some(t);
            seen = shots;
        }
    }
    bursts
}

fn min_gap(bursts: &[u32]) -> u32 {
    bursts.windows(2).map(|w| w[1] - w[0]).min().unwrap_or(0)
}

#[test]
fn lebel_volleys_keep_the_sustained_cadence_instead_of_emptying_the_tube_at_bolt_speed() {
    let bursts = volley_bursts("fr-infantry-1914", 40.0);
    assert!(bursts.len() >= 5, "volleys fired: {bursts:?}");
    // Ripple offsets spread a volley over up to 5 ticks; the window opens every 5.5 s (110 ticks).
    assert!(min_gap(&bursts) >= 110 - 5, "volley starts {bursts:?}");
}

#[test]
fn gewehr_98_volleys_come_faster_than_lebel_volleys() {
    let g98 = volley_bursts("de-infantry-1914", 40.0);
    let lebel = volley_bursts("fr-infantry-1914", 40.0);
    assert!(min_gap(&g98) >= 72 - 5, "G98 volley starts {g98:?}");
    assert!(
        g98.len() > lebel.len(),
        "G98 {} volleys vs Lebel {}",
        g98.len(),
        lebel.len()
    );
}
