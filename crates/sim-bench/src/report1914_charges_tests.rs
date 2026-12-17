//! The charge tracker (`report1914_charges`) sorts each charge by how it ended and measures it
//! against the true nearest enemy, from compact unit records written step by step.

use crate::report1914_charges::{ChargeEnds, ChargeTracker};
use sim_core::*;

const FRANCE: u32 = 0;
const GERMANY: u32 = 1;

/// One compact unit record, laid out as `Battle::write_compact_units` writes it.
fn rec(
    id: u32,
    faction: u32,
    x: f64,
    hp: f64,
    behavior: Behavior,
    morale: MoraleStateKind,
) -> Vec<u8> {
    let mut r = vec![0u8; COMPACT_UNIT_BYTES];
    r[COMPACT_OFFSET_X..COMPACT_OFFSET_X + 8].copy_from_slice(&x.to_le_bytes());
    r[COMPACT_OFFSET_Y..COMPACT_OFFSET_Y + 8].copy_from_slice(&0.0f64.to_le_bytes());
    r[COMPACT_OFFSET_HP..COMPACT_OFFSET_HP + 8].copy_from_slice(&hp.to_le_bytes());
    r[COMPACT_OFFSET_ID..COMPACT_OFFSET_ID + 4].copy_from_slice(&id.to_le_bytes());
    r[COMPACT_OFFSET_FACTION..COMPACT_OFFSET_FACTION + 4].copy_from_slice(&faction.to_le_bytes());
    r[COMPACT_OFFSET_BEHAVIOR] = encode_behavior(&behavior);
    let code = MORALE_STATE_CODES
        .iter()
        .position(|k| *k == morale)
        .unwrap() as u8
        + 1;
    r[COMPACT_OFFSET_MORALE] = code & COMPACT_MORALE_STATE_MASK;
    r
}

/// A German defender at x = 0 and the given French soldiers, as one step's buffer.
fn step(french: &[Vec<u8>]) -> Vec<u8> {
    let mut buf = rec(
        100,
        GERMANY,
        0.0,
        100.0,
        Behavior::Defending,
        MoraleStateKind::Steady,
    );
    for r in french {
        buf.extend_from_slice(r);
    }
    buf
}

fn charger(id: u32, x: f64) -> Vec<u8> {
    rec(
        id,
        FRANCE,
        x,
        100.0,
        Behavior::Charging,
        MoraleStateKind::Steady,
    )
}

fn french_ends(tracker: ChargeTracker) -> ChargeEnds {
    tracker
        .finish()
        .remove(&FRANCE)
        .expect("French charges recorded")
}

#[test]
fn a_charge_that_reaches_the_enemy_counts_as_contact_with_its_distances() {
    let mut t = ChargeTracker::default();
    t.observe(&step(&[charger(1, 30.0)]));
    t.observe(&step(&[charger(1, 20.0)]));
    t.observe(&step(&[charger(1, 2.0)]));
    t.observe(&step(&[rec(
        1,
        FRANCE,
        1.5,
        100.0,
        Behavior::Melee,
        MoraleStateKind::Steady,
    )]));
    let ends = french_ends(t);
    assert_eq!((ends.contact, ends.total()), (1, 1));
    assert_eq!((ends.start_m, ends.closest_m), (30.0, 2.0));
    assert!(
        (ends.seconds - 0.15).abs() < 1e-9,
        "three charging steps: {}",
        ends.seconds
    );
}

#[test]
fn each_way_a_charge_can_end_is_counted_once() {
    let mut t = ChargeTracker::default();
    t.observe(&step(&[
        charger(1, 40.0),
        charger(2, 40.0),
        charger(3, 40.0),
        charger(4, 40.0),
        charger(5, 40.0),
    ]));
    t.observe(&step(&[
        rec(
            1,
            FRANCE,
            38.0,
            0.0,
            Behavior::Dead,
            MoraleStateKind::Steady,
        ),
        rec(
            2,
            FRANCE,
            38.0,
            60.0,
            Behavior::Routing,
            MoraleStateKind::Broken,
        ),
        rec(
            3,
            FRANCE,
            38.0,
            100.0,
            Behavior::Pinned,
            MoraleStateKind::Pinned,
        ),
        rec(
            4,
            FRANCE,
            36.0,
            100.0,
            Behavior::Engaging,
            MoraleStateKind::Steady,
        ),
        charger(5, 38.0),
    ]));
    let ends = french_ends(t);
    assert_eq!(
        (
            ends.contact,
            ends.hit,
            ends.broke,
            ends.pinned,
            ends.unfinished
        ),
        (0, 1, 1, 1, 1)
    );
    assert_eq!(ends.dropped.get("Engaging"), Some(&1));
    assert_eq!(
        ends.dropped_at_m, 36.0,
        "a dropped charge records where it stopped"
    );
    assert_eq!(ends.total(), 5);
}

#[test]
fn soldiers_who_never_charge_record_nothing() {
    let mut t = ChargeTracker::default();
    let walker = rec(
        1,
        FRANCE,
        30.0,
        100.0,
        Behavior::Advancing,
        MoraleStateKind::Steady,
    );
    t.observe(&step(std::slice::from_ref(&walker)));
    t.observe(&step(&[walker]));
    assert!(t.finish().is_empty());
}
