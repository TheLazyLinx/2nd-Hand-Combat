//! What the hour between two linked battles gives the men, and what it does not.

use super::*;
use crate::{
    battle::{platoon_scene::*, Battle},
    definitions::ww1::ITEM_8MM_LEBEL,
    types::InjuryState,
    unit::Unit,
};

/// All his rounds for the rifle, loaded or not.
fn rounds(man: &SoldierRecord) -> u32 {
    let loaded = man.weapons.iter().map(|w| w.loaded).sum::<u32>();
    man.inventory.count_item(ITEM_8MM_LEBEL) + loaded
}

/// A man with three rounds in his rifle, none in his pouches, thirsty, out of breath and bleeding.
#[test]
fn a_spent_man_is_rearmed_fed_and_dressed_but_not_healed() {
    let mut b = finished(platoon());
    let fresh = SoldierRecord::of(&place_units(&platoon()).unwrap()[1], 0);
    let id = fresh.placement.id;
    edit(&mut b, id, |u: &mut Unit| {
        while u.inventory.consume_item(ITEM_8MM_LEBEL).is_ok() {}
        u.combat.weapons[0].loaded = 3;
        u.sustainment.hydration = 5.0;
        u.morale.as_mut().unwrap().exertion = 0.9;
        injure(u, InjuryState::LightlyWounded);
        u.vitals.wounds.as_mut().unwrap().bleeding_rate = 0.5;
        u.vitals.hp = 50.0;
    });
    let record = b.engagement_record().unwrap();
    let spent = record.man(id).unwrap();
    assert_eq!(rounds(spent), 3);

    let rested = record.refitted(&platoon()).unwrap();
    let man = rested.man(id).unwrap();
    assert_eq!(rounds(man), rounds(&fresh));
    assert_eq!(
        format!("{:?}", man.inventory),
        format!("{:?}", fresh.inventory)
    );
    assert_eq!(man.weapons, fresh.weapons);
    assert_eq!(man.sustainment.hydration, fresh.sustainment.hydration);
    let (now, was) = (man.morale.unwrap(), spent.morale.unwrap());
    assert_eq!(now.exertion, fresh.morale.unwrap().exertion);
    assert_eq!((now.morale, now.band), (was.morale, was.band));
    assert!(man.lightly_wounded() && man.vitals.hp == 50.0);
    assert_eq!(man.vitals.wounds.unwrap().bleeding_rate, 0.0);
    // The first battle's own account of him does not change.
    assert_eq!(rounds(record.man(id).unwrap()), 3);

    let next = Battle::resume(record.muster(FR, second()).unwrap(), &rested, FR).unwrap();
    let unit = next.units_for_test().iter().find(|u| u.placement.id == id);
    assert_eq!(
        crate::magazine::rounds_available(unit.unwrap()),
        rounds(&fresh)
    );
}

#[test]
fn the_dead_stay_dead_and_their_squads_losses_count() {
    let mut b = finished(platoon());
    for id in 11..=14 {
        edit(&mut b, id, kill);
    }
    let record = b.engagement_record().unwrap();
    let rested = record.refitted(&platoon()).unwrap();
    assert_eq!(rested.squads(), record.squads());
    assert_eq!(rested.man(11).unwrap().fate, Fate::Killed);
}
