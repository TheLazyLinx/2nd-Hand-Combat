//! A pinned man who is also Shaken refuses every charge order (ADR 0014 and ADR 0024 §4, 30
//! December 2026). The one roll per order of other pinned men is tested in `v2_tests.rs`.

use super::v2_tests::{advance, charge, has_event, p, run_pinned, unit_snap};
use crate::{morale::Band, types::*};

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
