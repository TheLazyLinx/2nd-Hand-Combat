//! Heavy-MG bursts at the cyclic rate (ADR 0029): exact cadence over many bursts, the cycle
//! between bursts, and halting mid-burst when the gun jams, empties, or loses its gunner.

use super::super::tests::{crew_unit, mg_scenario};
use super::TICKS_PER_MINUTE;
use crate::{definitions::STEP, types::*, Battle};

const MG_08_RPM: u64 = 480;
const ST_ETIENNE_RPM: u64 = 400;

/// A crewed gun ranged in on an unarmed, unbreakable soldier 150 m down its facing.
fn gun_battle(gun: &str, crew: &str, ammo_rounds: u32) -> Battle {
    let target = Point { x: 170.5, y: 30.5 };
    let units = vec![
        crew_unit(1, 0, crew, Point { x: 20.5, y: 30.5 }, Some(1), vec![]),
        crew_unit(2, 0, crew, Point { x: 19.5, y: 31.3 }, Some(1), vec![]),
        UnitPlacement {
            doctrine: DoctrineOverrides {
                mission: Some(Mission::Hold),
                ..Default::default()
            },
            loadout: Some(UnitLoadout::Inline { entries: vec![] }),
            ..crew_unit(10, 1, "fr-infantry-1914", target, None, vec![])
        },
    ];
    let groups = vec![GroupDefinition {
        id: 1,
        name: "MG team".into(),
        faction: 0,
        parent: None,
        leader: Some(1),
        doctrine: DoctrineOverrides {
            mission: Some(Mission::Hold),
            ..Default::default()
        },
        standing_plan: None,
    }];
    let mounts = vec![EmplacedWeaponPlacement {
        id: 1,
        definition_id: gun.into(),
        position: Point { x: 20.5, y: 30.5 },
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds,
        assigned_group: Some(1),
        ranged_in: Some(true),
    }];
    let sc = mg_scenario(ArenaMap::flat(200, 60), 11, units, groups, mounts, None);
    Battle::new(sc).expect("mg scenario starts")
}

/// Steps once with everyone unhurt and steady, returning how many rounds the gun fired.
fn step_steady(battle: &mut Battle) -> u32 {
    step_steady_but(battle, None)
}

/// As `step_steady`, leaving unit index `fallen` as he is.
fn step_steady_but(battle: &mut Battle, fallen: Option<usize>) -> u32 {
    let fired = battle.mounts_for_test()[0].shots_fired;
    for (i, u) in battle.units_mut_for_test().iter_mut().enumerate() {
        if Some(i) == fallen {
            continue;
        }
        u.vitals.wounds = None;
        (u.vitals.hp, u.vitals.max_hp) = (10_000.0, 10_000.0);
        if let Some(m) = u.morale.as_mut() {
            (m.morale, m.suppression) = (100.0, 0.0);
        }
    }
    battle.step();
    battle.mounts_for_test()[0].shots_fired - fired
}

/// Ticks at which each round fired, and how many bursts began, over `ticks` steady ticks.
fn round_ticks(battle: &mut Battle, ticks: u32) -> (Vec<u32>, u32) {
    let (mut rounds, mut bursts) = (Vec::new(), 0);
    for _ in 0..ticks {
        let was_bursting = battle.mounts_for_test()[0].burst.is_some();
        let fired = step_steady(battle);
        assert!(fired <= 1, "one round per tick at most, got {fired}");
        if fired == 1 {
            rounds.push(battle.tick());
        }
        if !was_bursting && (battle.mounts_for_test()[0].burst.is_some() || fired > 0) {
            bursts += 1;
        }
    }
    (rounds, bursts)
}

/// The cadence law: round `k` after the first fires on the first tick its share of the cyclic
/// rate has accrued, `ceil(k × TICKS_PER_MINUTE / rpm)` ticks after the first round.
fn cadence_offset(k: u64, rpm: u64) -> u32 {
    (k * TICKS_PER_MINUTE).div_ceil(rpm) as u32
}

#[test]
fn ticks_per_minute_matches_the_simulation_step() {
    assert_eq!(TICKS_PER_MINUTE, (60.0 / STEP).round() as u64);
}

#[test]
fn an_mg_08_fires_back_to_back_bursts_at_exactly_480_rpm() {
    let mut battle = gun_battle("mg-08", "de-mg-crew-1914", 500);
    // 200 ticks of fire after the crew identifies the man at 150 m (`recognition.rs`).
    let (rounds, bursts) = round_ticks(&mut battle, 260);
    // Its 0.70 s burst cycle is shorter than a 6-round burst at 480 rpm, so the cyclic rate
    // alone paces the gun: 61 rounds over 10+ bursts land exactly on the cadence law.
    assert!(rounds.len() > 60, "{rounds:?}");
    assert!(bursts >= 10, "{bursts} bursts");
    for (k, &t) in rounds.iter().enumerate().take(61) {
        assert_eq!(
            t - rounds[0],
            cadence_offset(k as u64, MG_08_RPM),
            "round {k}: {rounds:?}"
        );
    }
    // 60 intervals of 2.5 ticks: exactly 480 rounds a minute.
    assert_eq!(rounds[60] - rounds[0], 150);
}

#[test]
fn a_st_etienne_fires_each_burst_at_400_rpm_and_bursts_on_its_cycle() {
    let mut battle = gun_battle("st-etienne-1907", "fr-mg-crew-1914", 600);
    let (rounds, _) = round_ticks(&mut battle, 400);
    // Rounds more than 3 ticks apart belong to different bursts (the 0.80 s cycle leaves a gap).
    let mut bursts: Vec<Vec<u32>> = Vec::new();
    for &t in &rounds {
        match bursts.last_mut() {
            Some(b) if t - b.last().unwrap() <= 3 => b.push(t),
            _ => bursts.push(vec![t]),
        }
    }
    assert!(bursts.len() >= 10, "{bursts:?}");
    for b in &bursts {
        assert!(b.len() <= 5, "a burst is at most its 5 rounds: {bursts:?}");
        for (k, &t) in b.iter().enumerate() {
            // 3 ticks a round: exactly 400 rounds a minute within the burst.
            assert_eq!(
                t - b[0],
                cadence_offset(k as u64, ST_ETIENNE_RPM),
                "{bursts:?}"
            );
        }
    }
    for pair in bursts.windows(2) {
        assert!(pair[1][0] - pair[0][0] >= 16, "0.80 s cycle: {bursts:?}");
    }
}

/// Steps until the gun is part-way through a burst, with `rounds` of it fired.
fn into_a_burst(battle: &mut Battle, rounds: u32) {
    let mut in_burst = 0;
    for _ in 0..200 {
        let fired = step_steady(battle);
        if battle.mounts_for_test()[0].burst.is_some() {
            in_burst += fired;
            if in_burst >= rounds {
                return;
            }
        } else {
            in_burst = 0;
        }
    }
    panic!("the gun never got {rounds} rounds into a burst");
}

#[test]
fn a_jam_halts_the_burst_until_the_trained_gunner_clears_it() {
    let mut battle = gun_battle("mg-08", "de-mg-crew-1914", 500);
    into_a_burst(&mut battle, 2);
    battle.mounts_mut_for_test()[0].jammed = true;
    let jammed_at = battle.tick();
    assert_eq!(step_steady(&mut battle), 0, "no round leaves a jammed gun");
    assert!(battle.mounts_for_test()[0].burst.is_none());
    let mut next_round = None;
    for _ in 0..200 {
        if step_steady(&mut battle) > 0 {
            next_round = Some(battle.tick());
            break;
        }
    }
    let waited = next_round.expect("the gun fires again once cleared") - jammed_at;
    // The MG 08 takes 3.5 s (70 ticks) to clear.
    assert!(waited >= 70, "fired again after {waited} ticks");
}

#[test]
fn an_emptied_feed_ends_the_burst_and_the_crew_reloads_from_its_belts() {
    // 8 rounds: a full 6-round burst, then a burst that empties the feed after 2.
    let mut battle = gun_battle("mg-08", "de-mg-crew-1914", 8);
    // 60 ticks of fire after the crew identifies the man at 150 m (`recognition.rs`).
    let (rounds, _) = round_ticks(&mut battle, 120);
    assert_eq!(rounds.len(), 8, "{rounds:?}");
    let mount = &battle.mounts_for_test()[0];
    assert!(mount.burst.is_none());
    assert_eq!(mount.loaded_rounds, 0);
    // The ammunition the crew carries refills the gun after the 4.5 s reload with a loader.
    let (more, _) = round_ticks(&mut battle, 200);
    let gap = more.first().expect("the gun fires again after reloading") - rounds[7];
    assert!(gap >= 90, "reloaded after {gap} ticks");
}

#[test]
fn losing_the_gunner_mid_burst_ends_it_until_the_loader_takes_over() {
    let mut battle = gun_battle("mg-08", "de-mg-crew-1914", 500);
    into_a_burst(&mut battle, 2);
    let gunner = battle.mounts_for_test()[0].gunner.expect("crewed");
    let g = &mut battle.units_mut_for_test()[gunner];
    g.vitals.hp = 0.0;
    g.combat.behavior = Behavior::Dead;
    let fell_at = battle.tick();
    assert_eq!(step_steady_but(&mut battle, Some(gunner)), 0);
    let mount = &battle.mounts_for_test()[0];
    assert!(mount.burst.is_none(), "the burst ends with its gunner");
    assert_ne!(mount.gunner, Some(gunner));
    let mut next_round = None;
    for _ in 0..200 {
        if step_steady_but(&mut battle, Some(gunner)) > 0 {
            next_round = Some(battle.tick());
            break;
        }
    }
    let waited = next_round.expect("the loader takes the gun and fires") - fell_at;
    // 1.5 s takeover, then a fresh lay on the target.
    assert!(waited >= 30, "fired again after {waited} ticks");
}
