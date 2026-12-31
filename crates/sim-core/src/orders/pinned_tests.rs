//! A pinned man who is also Shaken refuses every charge order (ADR 0014 and ADR 0024 §4, 30
//! December 2026). The one roll per order of other pinned men is tested in `v2_tests.rs`.

use super::v2_tests::{
    advance, charge, has_event, order_group_10, p, rattled_squad_battle_with, run_pinned, unit_snap,
};
use crate::{battle::Battle, morale::Band, types::*};

#[test]
fn a_pinned_man_who_is_shaken_refuses_every_charge_but_may_still_advance() {
    let start = p(60.5, 20.5);
    let shaken = |seed, wall, leader_near, payload, ticks| {
        run_pinned(seed, wall, leader_near, Band::Shaken, payload, 60.0, ticks)
    };
    let (mut rolled_to_obey, mut advanced) = (0, 0);
    for seed in 1..=8 {
        // A leader beside him does not talk him into it either; his orders take longer to come.
        for (leader_near, ticks) in [(false, 300), (true, 600)] {
            let (b, obeys) = shaken(seed, true, leader_near, charge(), ticks);
            rolled_to_obey += u32::from(obeys);
            let snap = b.snapshot();
            let man = unit_snap(&snap, 3);
            assert!(
                man.behavior != Behavior::Charging && man.position.distance(start) < 1.0,
                "seed {seed}: {:?} at {:?}",
                man.behavior,
                man.position
            );
            assert!(has_event(&b, 3, ComplianceEventKind::BalkedCharge));
        }
        // Caught in the open he crawls to cover instead.
        let (b, _) = shaken(seed, false, false, charge(), 300);
        assert_ne!(unit_snap(&b.snapshot(), 3).behavior, Behavior::Charging);
        assert!(has_event(&b, 3, ComplianceEventKind::UnauthorizedFallback));

        let (b, _) = shaken(seed, true, false, advance(), 300);
        advanced += u32::from(unit_snap(&b.snapshot(), 3).position.distance(start) > 2.0);
    }
    assert!(rolled_to_obey > 0, "his roll alone would have sent him in");
    assert!(advanced > 0, "the roll still decides an advance");
}

/// Soldier 3 (index 2) pinned down at `suppression` 60, his morale held at `morale`; his band is
/// left to the morale system unless `band` is given.
fn hold_down(b: &mut Battle, morale: f64, band: Option<Band>) {
    let m = b.units_mut_for_test()[2].morale.as_mut().unwrap();
    (m.morale, m.pinned, m.suppression) = (morale, true, 60.0);
    if let Some(band) = band {
        m.band = band;
    }
}

#[test]
fn a_pinned_man_already_charging_stops_as_soon_as_he_is_shaken() {
    let mut charged = 0;
    for seed in 1..=8 {
        for wall in [true, false] {
            let mut b = rattled_squad_battle_with(seed, wall, false);
            order_group_10(&mut b, charge());
            // Steady while the order comes and his roll sends him in, if it does.
            let set_off = (0..600).any(|_| {
                hold_down(&mut b, 90.0, Some(Band::Steady));
                b.step();
                unit_snap(&b.snapshot(), 3).behavior == Behavior::Charging
            });
            if !set_off {
                continue;
            }
            charged += 1;
            // Then his nerve goes, between two of his scheduled decisions.
            let mut shaken = None;
            for tick in 0..40 {
                let before = unit_snap(&b.snapshot(), 3).position;
                hold_down(&mut b, 35.0, None);
                b.step();
                let band = b.units_mut_for_test()[2].morale.as_ref().unwrap().band;
                if band != Band::Shaken {
                    assert!(shaken.is_none(), "seed {seed}: no longer Shaken at {tick}");
                    continue;
                }
                shaken.get_or_insert(tick);
                let snap = b.snapshot();
                let man = unit_snap(&snap, 3);
                assert_ne!(
                    man.behavior,
                    Behavior::Charging,
                    "seed {seed}, wall {wall}: still charging {tick} ticks on"
                );
                if wall {
                    // Behind the wall he refuses where he is.
                    assert!(
                        man.position.distance(before) < 1e-9,
                        "seed {seed}: moved on"
                    );
                }
            }
            assert!(
                shaken.is_some(),
                "seed {seed}: his band never fell to Shaken"
            );
            let kind = if wall {
                ComplianceEventKind::BalkedCharge
            } else {
                ComplianceEventKind::UnauthorizedFallback
            };
            assert!(
                has_event(&b, 3, kind),
                "seed {seed}, wall {wall}: no {kind:?}"
            );
        }
    }
    assert!(charged > 0, "no seed sent him in while Steady");
}
