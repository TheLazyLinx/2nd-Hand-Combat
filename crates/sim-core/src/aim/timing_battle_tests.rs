//! Aiming time in battle (ADR 0026 §1–5): a rifleman does not fire on a newly seen target before
//! his line-up and aim; `rapid` fires more and hits less than `deliberate` at 300 m, but not at
//! 50 m; wounds, fatigue and (by drill) suppression slow his cycling; and the same seed repeats.

use super::*;
use crate::{
    default_factions,
    definitions::{
        weapon_spec,
        ww1::{FR_INFANTRY, WEAPON_LEBEL},
        UnitSpec, LINE_INFANTRY_AIM,
    },
    Battle,
};

/// `shooters` French riflemen in a line at x = 10.5 and one unarmed standing dummy `distance`
/// metres east, everyone holding.
fn range_battle(shooters: u32, distance: f64, tempo: FireTempo, seed: u32) -> Battle {
    let hold = |tempo: Option<FireTempo>| DoctrineOverrides {
        mission: Some(Mission::Hold),
        fire_posture: Some(FirePosture::Standing),
        fire_tempo: tempo,
        tempo_latitude: Some(TempoLatitude::Strict),
        engagement_distance: Some(distance + 50.0),
        ..Default::default()
    };
    let mut units: Vec<UnitPlacement> = (1..=shooters)
        .map(|id| UnitPlacement {
            id,
            faction: 0,
            definition_id: "fr-infantry-1914".into(),
            position: Point {
                x: 10.5,
                y: 10.5 + 2.0 * f64::from(id),
            },
            doctrine: hold(Some(tempo)),
            ..Default::default()
        })
        .collect();
    units.push(UnitPlacement {
        id: 50,
        faction: 1,
        definition_id: "fr-infantry-1914".into(),
        position: Point {
            x: 10.5 + distance,
            y: 10.5 + f64::from(shooters),
        },
        doctrine: hold(None),
        loadout: Some(UnitLoadout::Inline { entries: vec![] }),
        ..Default::default()
    });
    Battle::new(Scenario {
        map: ArenaMap::flat(distance as u32 + 40, 40),
        seed,
        factions: default_factions(),
        groups: vec![],
        loadouts: vec![],
        units,
        objective_zones: vec![],
        emplaced_weapons: vec![],
        officer_mode: None,
        time_limit: None,
    })
    .unwrap()
}

/// Keeps everyone unhurt and calm, so only aiming differs between runs.
fn keep_calm(battle: &mut Battle) {
    for u in battle.units_mut_for_test() {
        u.vitals.wounds = None;
        (u.vitals.hp, u.vitals.max_hp) = (10_000.0, 10_000.0);
        if let Some(m) = u.morale.as_mut() {
            (m.morale, m.suppression) = (100.0, 0.0);
        }
    }
}

/// Shots fired and rounds that struck the dummy in `seconds`.
fn shots_and_hits(battle: &mut Battle, seconds: f64) -> (usize, usize) {
    let (mut shots, mut hits) = (0, 0);
    for _ in 0..(seconds / STEP) as usize {
        let before = battle.tick();
        keep_calm(battle);
        battle.step();
        for e in battle.impacts_since(before) {
            if e.shooter_id < 50 {
                shots += 1;
                hits += usize::from(e.hit_unit_id == Some(50));
            }
        }
    }
    (shots, hits)
}

#[test]
fn a_rifleman_does_not_fire_on_a_new_target_before_his_line_up_and_aim() {
    let mut battle = range_battle(1, 150.0, FireTempo::Aimed, 3);
    let (mut started, mut first_shot) = (None, None);
    for _ in 0..200 {
        keep_calm(&mut battle);
        battle.step();
        let u = &battle.units_for_test()[0];
        if u.combat.aim.target.is_some() && started.is_none() {
            started = Some((battle.tick(), u.combat.aim));
        }
        if u.combat.shots > 0 {
            first_shot.get_or_insert(battle.tick());
        }
    }
    let ((start, aim), shot) = (started.expect("aims"), first_shot.expect("fires"));
    // Lebel line-up on a fully exposed man in the open at ~150 m: (1.2 + 0.3) s × 0.85.
    let units = battle.units_for_test();
    let distance = units[0].nav.position.distance(units[1].nav.position);
    let lebel = weapon_spec(WEAPON_LEBEL);
    let line_up = line_up_seconds(&LINE_INFANTRY_AIM, lebel, distance, false, 1.0, 1.0);
    assert_eq!(aim.aim_from_tick - start, seconds_to_ticks(line_up));
    assert!(aim.ready_tick > aim.aim_from_tick);
    assert_eq!(shot, aim.ready_tick, "fires once line-up and aim are done");
}

#[test]
fn rapid_fire_fires_more_and_hits_less_than_deliberate_at_300_m_but_not_at_50_m() {
    let run = |distance: f64, tempo: FireTempo| {
        let mut battle = range_battle(6, distance, tempo, 5);
        shots_and_hits(&mut battle, 60.0)
    };
    let rate = |(shots, hits): (usize, usize)| hits as f64 / shots.max(1) as f64;
    let (far_rapid, far_slow) = (
        run(300.0, FireTempo::Rapid),
        run(300.0, FireTempo::Deliberate),
    );
    assert!(
        far_rapid.0 > far_slow.0,
        "shots {far_rapid:?} vs {far_slow:?}"
    );
    assert!(
        rate(far_rapid) < rate(far_slow),
        "{far_rapid:?} vs {far_slow:?}"
    );
    // On the target, tempo decides much at 300 m (deliberate scores twice as many hits) and
    // little at 50 m, where rapid's volume makes up for its spread.
    assert!(
        far_slow.1 >= 2 * far_rapid.1,
        "hits at 300 m {far_rapid:?} vs {far_slow:?}"
    );
    let (close_rapid, close_slow) = (
        run(50.0, FireTempo::Rapid),
        run(50.0, FireTempo::Deliberate),
    );
    let close_ratio = close_rapid.1 as f64 / close_slow.1.max(1) as f64;
    assert!(
        (0.75..=1.33).contains(&close_ratio),
        "hits at 50 m {close_rapid:?} vs {close_slow:?}"
    );
}

#[test]
fn wounds_and_fatigue_slow_cycling_and_suppression_slows_poorly_drilled_men() {
    let mut battle = range_battle(1, 150.0, FireTempo::Aimed, 3);
    let mut multiplier = |drill: f64, set: &dyn Fn(&mut crate::unit::Unit)| {
        let spec: &'static UnitSpec = Box::leak(Box::new(UnitSpec {
            drill,
            prone: None,
            ..FR_INFANTRY
        }));
        let u = &mut battle.units_mut_for_test()[0];
        (u.def, u.standing_def) = (spec, spec);
        u.vitals.hp = u.vitals.max_hp;
        let m = u.morale.as_mut().unwrap();
        (m.exertion, m.suppression) = (0.0, 0.0);
        set(u);
        cycle_multiplier(u)
    };
    assert_eq!(multiplier(0.85, &|_| {}), 1.0);
    // Fatigue: nothing up to 50 exertion, 1.3× at 100.
    assert_eq!(
        multiplier(0.85, &|u| u.morale.as_mut().unwrap().exertion = 50.0),
        1.0
    );
    let tired = multiplier(0.85, &|u| u.morale.as_mut().unwrap().exertion = 100.0);
    assert!((tired - 1.3).abs() < 1e-9);
    // Wounds: the ADR 0023 fitness curve.
    let wounded = multiplier(0.85, &|u| u.vitals.hp = 0.5 * u.vitals.max_hp);
    assert!((wounded - 1.3).abs() < 1e-9, "{wounded}");
    // Suppression: drill 0.3 is slowed far more than drill 0.9.
    let raw = multiplier(0.3, &|u| u.morale.as_mut().unwrap().suppression = 100.0);
    let drilled = multiplier(0.9, &|u| u.morale.as_mut().unwrap().suppression = 100.0);
    assert!(
        (raw - 1.7).abs() < 1e-9 && (drilled - 1.1).abs() < 1e-9,
        "{raw} {drilled}"
    );
}

#[test]
fn the_same_seed_repeats_aimed_fire_exactly() {
    let trace = || {
        let mut battle = range_battle(4, 200.0, FireTempo::Aimed, 9);
        let mut events = Vec::new();
        for _ in 0..600 {
            let before = battle.tick();
            keep_calm(&mut battle);
            battle.step();
            for e in battle.impacts_since(before) {
                events.push((
                    e.tick,
                    e.shooter_id,
                    e.impact.x.to_bits(),
                    e.impact.y.to_bits(),
                ));
            }
        }
        events
    };
    let first = trace();
    assert!(first.len() > 10, "{} rounds", first.len());
    assert_eq!(first, trace());
}
