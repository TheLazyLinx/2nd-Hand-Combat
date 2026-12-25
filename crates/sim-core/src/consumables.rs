//! Consumable item tuning, catalog properties, and grenade blast execution.

use crate::{
    aim::FireContext,
    ballistics::{self, Blast},
    definitions::{REVEAL_TICKS, STEP, TUNING},
    dispersion,
    inventory::ItemId,
    morale,
    spatial::SpatialGrid,
    terrain::Terrain,
    types::*,
    unit::Unit,
};
use std::collections::BTreeMap;
pub(crate) const BLAST_RADIUS: f64 = TUNING.blast_radius;
pub(crate) const BLAST_HEIGHT: f64 = TUNING.grenade_blast_height;
pub(crate) const GRENADE_DAMAGE: f64 = TUNING.grenade_damage;
pub(crate) const GRENADE_COOLDOWN_SECONDS: f64 = TUNING.grenade_cooldown_seconds;
pub(crate) const GRENADE_THROW_DISPERSION_MOA: f64 = TUNING.grenade_throw_dispersion_moa;
pub(crate) const MEDICAL_HEAL: f64 = TUNING.medical_heal;
pub(crate) const NEED_USE_THRESHOLD: f64 = TUNING.need_use_threshold;
pub(crate) const NEED_RESTORE: f64 = TUNING.need_restore;

/// Healing for a medical item: the field dressing heals less than the legacy kit (ADR 0016 §5).
pub(crate) fn heal_amount(item: crate::inventory::ItemId) -> f64 {
    if item == crate::definitions::ww1::ITEM_FIELD_DRESSING {
        crate::definitions::ww1::FIELD_DRESSING_HEAL
    } else {
        MEDICAL_HEAL
    }
}
pub(crate) fn catalog() -> BTreeMap<String, ItemUseProperties> {
    let mut result = BTreeMap::new();
    result.insert(
        "frag-grenade".into(),
        ItemUseProperties {
            blast_radius: Some(BLAST_RADIUS),
            damage: Some(GRENADE_DAMAGE),
            cooldown_seconds: Some(GRENADE_COOLDOWN_SECONDS),
            throw_dispersion_moa: Some(GRENADE_THROW_DISPERSION_MOA),
            ..ItemUseProperties::new(ItemUseKind::Grenade)
        },
    );
    result.insert(
        "medical-supply".into(),
        ItemUseProperties {
            heal_amount: Some(MEDICAL_HEAL),
            ..ItemUseProperties::new(ItemUseKind::Medical)
        },
    );
    result.insert(
        "field-dressing".into(),
        ItemUseProperties {
            heal_amount: Some(crate::definitions::ww1::FIELD_DRESSING_HEAL),
            ..ItemUseProperties::new(ItemUseKind::Medical)
        },
    );
    for (id, kind) in [
        ("ration", ItemUseKind::Ration),
        ("water", ItemUseKind::Water),
    ] {
        result.insert(
            id.into(),
            ItemUseProperties {
                restore_amount: Some(NEED_RESTORE),
                use_threshold: Some(NEED_USE_THRESHOLD),
                ..ItemUseProperties::new(kind)
            },
        );
    }
    result
}

/// Selects a grenade target index and item when the unit's `GrenadeDoctrine` allows throwing
/// safely without endangering any ally within `BLAST_RADIUS + safety_margin`.
pub(crate) fn select_grenade_target(
    u: &Unit,
    units: &[Unit],
    spatial: &SpatialGrid,
    terrain: Terrain<'_>,
    observed: &[crate::perception::Sighting],
) -> Option<(ItemId, usize)> {
    let grenade = &u.doctrine.grenades;
    if grenade.policy == GrenadePolicy::Never
        || (grenade.policy == GrenadePolicy::EmptyRifleOnly && u.has_weapon_ammo())
    {
        return None;
    }
    let item = u.inventory.find_usable_category(ItemCategory::Grenade)?;
    let safe_radius = BLAST_RADIUS + grenade.safety_margin;
    for &s in observed {
        if !s.fresh {
            continue;
        }
        let j = s.index;
        let target = units[j].nav.position;
        if u.nav.position.distance(target) > grenade.max_distance
            || !crate::map::clear_t(terrain, u.nav.position, target, u.body(), units[j].body())
            || spatial.any_ally_in_radius(target, safe_radius, u.placement.faction, |ally| {
                !is_hostile(ally.faction, u.placement.faction)
                    && ally.position.distance(target) <= safe_radius
            })
        {
            continue;
        }
        let affected = observed
            .iter()
            .filter(|k| {
                k.fresh
                    && units[k.index].nav.position.distance(target) <= BLAST_RADIUS
                    && Blast::grenade(target).reaches(
                        terrain,
                        units[k.index].nav.position,
                        units[k.index].body(),
                    )
            })
            .count();
        if grenade.policy != GrenadePolicy::Clusters || affected >= grenade.min_enemies as usize {
            return Some((item, j));
        }
    }
    None
}

/// Executes a thrown grenade: consumes the item, applies cooldown & reveal, samples dispersed
/// landing, accumulates blast damage and suppression, and records a `Blast` impact event.
pub(crate) fn execute_grenade(
    ctx: &mut FireContext<'_>,
    shooter_idx: usize,
    item: ItemId,
    target_idx: usize,
    moving_multiplier: f64,
) {
    let units = &mut *ctx.units;
    let (spatial, terrain, tick, pads) = (ctx.spatial, ctx.terrain, ctx.tick, ctx.pads);
    let rng = &mut *ctx.rng;
    let suppression_scratch = &mut *ctx.suppression_scratch;
    let hits = &mut *ctx.hits;
    let impacts = &mut *ctx.impacts;
    let aim_pos = units[target_idx].nav.position;
    let shooter_pos = units[shooter_idx].nav.position;
    let shooter_id = units[shooter_idx].placement.id;
    let shooter_faction = units[shooter_idx].placement.faction;
    let marksmanship = units[shooter_idx].def.marksmanship_moa;
    let applied = units[shooter_idx].inventory.use_item_by_id(item);
    debug_assert!(
        applied.is_ok(),
        "selected grenade item should remain usable: {applied:?}"
    );
    if applied.is_err() {
        return;
    }
    units[shooter_idx]
        .combat
        .set_attack_cooldown((GRENADE_COOLDOWN_SECONDS / STEP) as u32);
    units[shooter_idx].combat.revealed_until = tick + REVEAL_TICKS;
    let sigma_ang = dispersion::total_sigma_rad(
        GRENADE_THROW_DISPERSION_MOA,
        marksmanship,
        morale::shooter_modifiers(&units[shooter_idx], moving_multiplier, tick),
    );
    let landing = ballistics::grenade_landing(
        terrain,
        aim_pos,
        shooter_pos.distance(aim_pos),
        sigma_ang,
        rng,
    );
    let blast = Blast::grenade(landing);
    let mut friendly_blast_victims = Vec::new();
    spatial.query_radius(landing, BLAST_RADIUS, |victim| {
        let v_idx = victim.index();
        if victim.position.distance(landing) <= BLAST_RADIUS
            && blast.reaches(terrain, victim.position, units[v_idx].body())
        {
            hits.push(crate::wounds::IncomingHit {
                target_idx: v_idx,
                damage: GRENADE_DAMAGE,
                source: crate::wounds::HitSource::Blast,
                hit_height_above_ground: None,
            });
            if !is_hostile(shooter_faction, victim.faction) {
                friendly_blast_victims.push(v_idx);
            }
        }
    });
    if pads.blast > 0.0 {
        morale::events::record_blast(
            units,
            spatial,
            terrain,
            blast,
            pads.blast,
            suppression_scratch,
        );
    }
    morale::noise::record_blast(units, spatial, landing, suppression_scratch);
    impacts.push(ImpactEvent {
        tick,
        shooter_id,
        source: ImpactSource::Blast,
        origin: Some(shooter_pos),
        impact: landing,
        kind: ImpactKind::Blast,
        hit_unit_id: None,
        friendly_fire: !friendly_blast_victims.is_empty(),
        blast_radius: Some(BLAST_RADIUS),
        friendly_blast_victims,
    });
}
