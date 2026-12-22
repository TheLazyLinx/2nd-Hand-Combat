//! Melee strike resolution (ADR 0015 §4), called from combat's per-unit action loop.
//!
//! Invariant: one battle-RNG draw per strike in unit-index order; landed damage is only queued
//! into combat's simultaneous damage pass, never applied here.

use crate::{aim::FireContext, dispersion, types::*};

/// Resolves one melee strike (ADR 0015 §4): one battle-RNG draw in the per-unit action loop;
/// landed damage joins the simultaneous damage pass.
pub(crate) fn resolve_strike(ctx: &mut FireContext<'_>, i: usize, target_idx: usize, free: bool) {
    let units = &mut *ctx.units;
    let rng = &mut *ctx.rng;
    let tick = ctx.tick;
    let hits = &mut *ctx.hits;
    let impacts = &mut *ctx.impacts;
    let Some(spec) = super::melee_spec(&units[i], tick) else {
        return;
    };
    let defenders = if free {
        1
    } else {
        super::attackers_on(units, units[target_idx].placement.id)
    };
    let p = super::strike_probability(&units[i], &units[target_idx], defenders, tick);
    let hit = dispersion::next_uniform(rng) < p;
    if hit {
        hits.push(crate::wounds::IncomingHit {
            target_idx,
            damage: spec.damage,
            source: crate::wounds::HitSource::Melee,
            hit_height_above_ground: None,
        });
    }
    let attacker = &mut units[i];
    attacker.melee.strike_cooldown =
        (spec.strike_seconds / crate::definitions::STEP).round() as u32;
    attacker.melee.charge_bonus = false;
    attacker.combat.revealed_until = tick + crate::definitions::REVEAL_TICKS;
    let origin = attacker.nav.position;
    let shooter_id = attacker.placement.id;
    let target = &units[target_idx];
    impacts.push(ImpactEvent {
        tick,
        shooter_id,
        source: ImpactSource::Melee,
        origin: Some(origin),
        impact: target.nav.position,
        kind: if hit {
            ImpactKind::Soldier
        } else {
            ImpactKind::Parried
        },
        hit_unit_id: hit.then_some(target.placement.id),
        friendly_fire: false,
        blast_radius: None,
        friendly_blast_victims: Vec::new(),
    });
}
