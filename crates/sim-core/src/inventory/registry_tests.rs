//! Registry tests: every typed item constant names the spec with its string ID, and the
//! test-only items sit after every production item.

use super::test_items::TEST_ITEMS;
use super::*;
use crate::definitions::ww1;

#[test]
fn every_item_constant_resolves_to_its_string_id() {
    let constants = [
        (ITEM_RIFLE, "rifle"),
        (ITEM_RIFLE_AMMO, "rifle-ammo"),
        (ITEM_FRAG_GRENADE, "frag-grenade"),
        (ITEM_ENTRENCHING_TOOL, "entrenching-tool"),
        (ITEM_MEDICAL_SUPPLY, "medical-supply"),
        (ITEM_RATION, "ration"),
        (ITEM_WATER, "water"),
        (ITEM_BAYONET, "bayonet"),
        (ww1::ITEM_LEBEL, "lebel-1886"),
        (ww1::ITEM_8MM_LEBEL, "8mm-lebel"),
        (ww1::ITEM_LEBEL_BAYONET, "lebel-bayonet"),
        (ww1::ITEM_GEWEHR_98, "gewehr-98"),
        (ww1::ITEM_792_MAUSER, "792-mauser"),
        (ww1::ITEM_SG_98_BAYONET, "sg-98-bayonet"),
        (ww1::ITEM_M1892, "m1892-revolver"),
        (ww1::ITEM_8MM_92, "8mm-92"),
        (ww1::ITEM_763_MAUSER, "763-mauser"),
        (ww1::ITEM_P08, "p08-luger"),
        (ww1::ITEM_BINOCULARS, "binoculars-1914"),
        (ww1::ITEM_9MM_PARABELLUM, "9mm-parabellum"),
        (ww1::ITEM_SABRE_1882, "sabre-1882"),
        (ww1::ITEM_DEGEN_1889, "degen-1889"),
        (ww1::ITEM_FIELD_DRESSING, "field-dressing"),
        (ITEM_TEST_CARBINE, "test-carbine"),
        (ITEM_TEST_BAYONET_RIFLE, "test-bayonet-rifle"),
        (ITEM_TEST_BAYONET, "test-bayonet"),
        (ITEM_TEST_RIFLE, "test-rifle"),
    ];
    for (constant, id) in constants {
        assert_eq!(item_spec(constant).id, id);
        assert_eq!(item_id_by_str(id), Ok(constant), "{id}");
    }
    let mut distinct: Vec<ItemId> = constants.iter().map(|(c, _)| *c).collect();
    distinct.sort_by_key(|c| item_spec(*c).id);
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        constants.len(),
        "two constants share an item"
    );
}

#[test]
fn test_items_follow_every_production_item() {
    let production = ITEMS.len() - TEST_ITEMS.len();
    let ids: Vec<&str> = ITEMS.iter().map(|item| item.id).collect();
    let tail: Vec<&str> = TEST_ITEMS.iter().map(|item| item.id).collect();
    assert_eq!(&ids[production..], &tail[..]);
    assert!(ids[..production].iter().all(|id| !id.starts_with("test-")));
    // The 1914 catalog sits in one contiguous run, in its own table order.
    let ww1_ids: Vec<&str> = ww1::ITEMS.iter().map(|item| item.id).collect();
    let start = ids.iter().position(|id| *id == ww1_ids[0]).unwrap();
    assert_eq!(&ids[start..start + ww1_ids.len()], &ww1_ids[..]);
}

#[test]
fn unknown_string_ids_are_rejected() {
    assert_eq!(
        item_id_by_str("no-such-item"),
        Err(InventoryError::UnknownItem)
    );
    assert_eq!(item_id_by_str(""), Err(InventoryError::UnknownItem));
}
