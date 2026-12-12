//! Heavy machine gun lay and ranged-in sectors (ADR 0026 §4, §4a): the gun lays on a new target
//! inside its arc in `MG_LAY_NEW_SECONDS`, takes pivot plus a full lay outside it, fires centred
//! on ranged-in ground, carries a closing ranging error elsewhere, and ranges an idle facing.

use super::super::tests::{crew_unit, mg_scenario};
use super::*;
use crate::{aim::timing::seconds_to_ticks, types::*, Battle};

const RANGE: f64 = 150.0;
const HALF_ARC: f64 = 0.436; // 25°, the MG 08's
const TARGET: AimKey = AimKey::Unit(10);

fn rng() -> u64 {
    0x5eed
}

#[test]
fn a_ranged_in_gun_fires_centred_inside_its_arc() {
    let mut lay = GunLay::new(Point { x: 0.0, y: 0.0 }, 0.0, true);
    let mut r = rng();
    assert_eq!(
        lay.ranging_offset(TARGET, 0.3, RANGE, HALF_ARC, &mut r),
        0.0
    );
    assert_eq!(r, rng(), "no ranging draw on ranged-in ground");
    assert!(lay.error.is_none());
}

#[test]
fn outside_ranged_ground_the_first_burst_is_off_and_seen_bursts_close_in() {
    let mut lay = GunLay::new(Point { x: 0.0, y: 0.0 }, 0.0, false);
    let mut r = rng();
    let first = lay.ranging_offset(TARGET, 0.0, 400.0, HALF_ARC, &mut r);
    assert!(first != 0.0);
    // The same target keeps the same error until a burst is seen; an unseen strike corrects nothing.
    assert_eq!(
        lay.ranging_offset(TARGET, 0.0, 400.0, HALF_ARC, &mut r),
        first
    );
    lay.after_burst(false, 0.0, 10);
    assert_eq!(lay.error, Some((TARGET, first)));
    let mut offset = first;
    let mut bursts = 0;
    while lay.error.is_some() {
        lay.after_burst(true, 0.0, 20 + bursts);
        bursts += 1;
        offset *= 0.5;
        if let Some((_, now)) = lay.error {
            assert_eq!(now, offset, "each seen burst halves the error");
        }
        assert!(bursts < 20);
    }
    // Inside the beaten-zone depth the facing is ranged in, and the next burst is centred.
    assert!(offset.abs() < RANGED_IN_DEPTH_M);
    assert_eq!(lay.ranged_facings(), &[0.0]);
    assert_eq!(
        lay.ranging_offset(TARGET, 0.2, 400.0, HALF_ARC, &mut r),
        0.0
    );
}

#[test]
fn an_idle_gun_ranges_its_facing_and_moving_it_clears_the_ranged_ground() {
    let at = Point { x: 5.0, y: 5.0 };
    let mut lay = GunLay::new(at, 1.0, false);
    let ranging = seconds_to_ticks(RANGING_TIME_SECONDS);
    lay.settle(at, 1.0, 0);
    lay.settle(at, 1.0, ranging - 1);
    assert!(lay.ranged_facings().is_empty());
    // A burst restarts the idle clock.
    lay.after_burst(true, 1.0, ranging - 1);
    lay.settle(at, 1.0, ranging + 10);
    assert!(lay.ranged_facings().is_empty());
    lay.settle(at, 1.0, 2 * ranging - 1);
    assert_eq!(lay.ranged_facings(), &[1.0]);
    // Turning restarts the clock for the new facing; ranged facings are kept, oldest replaced.
    for (k, facing) in [2.0, 3.0, -2.0, -1.0].into_iter().enumerate() {
        let start = (3 + 2 * k as u32) * ranging;
        lay.settle(at, facing, start);
        lay.settle(at, facing, start + ranging);
    }
    assert_eq!(lay.ranged_facings(), &[-1.0, 2.0, 3.0, -2.0]);
    lay.settle(Point { x: 9.0, y: 5.0 }, -1.0, 20 * ranging);
    assert!(lay.ranged_facings().is_empty());
}

/// An MG 08 team at (20.5, 30.5) facing east and one unhurt, unarmed rifleman at `target`.
/// Returns the battle after 20 s, with the first tick the mount was `Pivoting`, the tick it started
/// laying on the rifleman, the tick of its first burst, and each burst's ranging offset (metres
/// along the line of fire).
fn gun_against(
    target: Point,
    ranged_in: Option<bool>,
) -> (Battle, Option<u32>, u32, u32, Vec<f64>) {
    let units = vec![
        crew_unit(
            1,
            0,
            "de-mg-crew-1914",
            Point { x: 20.5, y: 30.5 },
            Some(1),
            vec![],
        ),
        crew_unit(
            2,
            0,
            "de-mg-crew-1914",
            Point { x: 19.5, y: 31.3 },
            Some(1),
            vec![],
        ),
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
        name: "MG 08 Team".into(),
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
        definition_id: "mg-08".into(),
        position: Point { x: 20.5, y: 30.5 },
        facing_rad: 0.0,
        initial_state: MountStateKind::Emplaced,
        initial_faction: Some(0),
        ammo_rounds: 500,
        assigned_group: Some(1),
        ranged_in,
    }];
    let sc = mg_scenario(ArenaMap::flat(200, 60), 11, units, groups, mounts, None);
    let mut battle = Battle::new(sc).expect("mg scenario starts");
    let (mut pivoting, mut laying, mut burst) = (None, None, None);
    let mut offsets = Vec::new();
    for _ in 0..400 {
        let fired = battle.mounts_for_test()[0].shots_fired;
        // One offset per burst: a burst fires its rounds over several ticks (ADR 0029).
        let was_bursting = battle.mounts_for_test()[0].burst.is_some();
        for u in battle.units_mut_for_test() {
            u.vitals.wounds = None;
            (u.vitals.hp, u.vitals.max_hp) = (10_000.0, 10_000.0);
            if let Some(m) = u.morale.as_mut() {
                (m.morale, m.suppression) = (100.0, 0.0);
            }
        }
        battle.step();
        let t = battle.tick();
        let mount = &battle.mounts_for_test()[0];
        if mount.state.kind() == MountStateKind::Pivoting {
            pivoting.get_or_insert(t);
        }
        if mount.lay.target == Some(TARGET) {
            laying.get_or_insert(t);
        }
        if mount.shots_fired > 0 {
            burst.get_or_insert(t);
        }
        // A burst begins when laid and may wait a tick for its first round at the cyclic rate.
        if !was_bursting && (mount.burst.is_some() || mount.shots_fired > fired) {
            offsets.push(mount.lay.last_offset);
        }
    }
    let (laying, burst) = (laying.expect("laid on"), burst.expect("fired"));
    (battle, pivoting, laying, burst, offsets)
}

#[test]
fn inside_its_arc_the_gun_lays_on_a_new_target_before_its_first_burst() {
    let (battle, pivoting, laying, burst, offsets) = gun_against(Point { x: 170.5, y: 30.5 }, None);
    assert_eq!(pivoting, None);
    assert_eq!(burst - laying, seconds_to_ticks(MG_LAY_NEW_SECONDS));
    // Emplaced guns start ranged in on their arc: every burst is centred, no error drawn.
    assert!(offsets.iter().all(|&o| o == 0.0), "{offsets:?}");
    let mount = &battle.mounts_for_test()[0];
    assert!(mount.lay.error.is_none());
    assert_eq!(mount.lay.ranged_facings(), &[0.0]);
}

#[test]
fn outside_its_arc_the_gun_pivots_then_takes_a_full_lay() {
    // 49 m away at 35° off the gun's facing, outside the MG 08's 25° half-arc.
    let (_, pivoting, laying, burst, _) = gun_against(Point { x: 60.5, y: 58.5 }, None);
    let pivoting = pivoting.expect("the gun pivots");
    let pivot = seconds_to_ticks(4.0);
    assert!(laying >= pivoting + pivot, "pivot {pivoting}, lay {laying}");
    assert_eq!(burst - laying, seconds_to_ticks(MG_LAY_FULL_SECONDS));
}

#[test]
fn a_gun_placed_without_ranging_closes_in_from_an_offset_first_burst() {
    let (battle, _, laying, burst, offsets) = gun_against(Point { x: 170.5, y: 30.5 }, Some(false));
    assert_eq!(burst - laying, seconds_to_ticks(MG_LAY_NEW_SECONDS));
    // The first burst is off along the line of fire; each seen burst halves the error until the
    // bursts are centred and the arc is ranged in.
    assert!(offsets[0] != 0.0, "{offsets:?}");
    for pair in offsets.windows(2) {
        assert!(pair[1] == 0.0 || pair[1] == 0.5 * pair[0], "{offsets:?}");
    }
    assert_eq!(*offsets.last().unwrap(), 0.0, "{offsets:?}");
    let mount = &battle.mounts_for_test()[0];
    assert!(mount.lay.error.is_none());
    assert_eq!(mount.lay.ranged_facings(), &[0.0]);
}
