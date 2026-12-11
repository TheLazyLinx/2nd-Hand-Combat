//! The squad's volley target as its leader sees it (ADR 0026 §6): a beaten zone ordered on the
//! squad, else the man last commanded while the squad still sees him, else the nearest hostile.
//! Also gives the aim the squad's fire tempo needs on it, which paces the leader's orders.
//!
//! Read-only over units and sightings; no RNG.

use crate::{
    aim::{
        self,
        timing::{self, AimKey},
    },
    perception::Sighting,
    types::*,
    unit::Unit,
};

/// The squad's target as the leader sees it: a beaten zone his men are ordered onto, else the
/// target he last commanded while he or his men in voice still see it, else the nearest hostile
/// he sees, else the nearest one they see. Returns its key and the aim the squad's tempo gives it
/// (`None` with nothing to fire at).
pub(super) fn leader_target(
    lidx: usize,
    in_voice: &[usize],
    units: &[Unit],
    observations: &[Vec<Sighting>],
    current: Option<AimKey>,
) -> Option<(AimKey, f64)> {
    let leader = &units[lidx];
    // The squad's aim: the leader's skill and rifle, or the first aim-skilled man's; none for
    // soldiers on the legacy fire model.
    let aimer = std::iter::once(lidx)
        .chain(in_voice.iter().copied())
        .map(|i| &units[i])
        .find_map(|u| Some((u.def.aim?, u.inventory.held_weapon_spec()?)));
    let zone = std::iter::once(lidx)
        .chain(in_voice.iter().copied())
        .find_map(|i| units[i].combat.beaten_zone_order);
    if let Some((center, radius)) = zone {
        let target = aim::AimTarget::BeatenZone {
            center,
            radius,
            source: aim::BeatenZoneSource::Order,
        };
        let aim = aimer.map_or(0.0, |_| timing::RAPID_AIM_SECONDS);
        return Some((timing::key_of(target, units), aim));
    }
    let seen_by_squad = || std::iter::once(lidx).chain(in_voice.iter().copied());
    let kept = match current {
        Some(AimKey::Unit(id)) => seen_by_squad().find_map(|i| {
            observations[i]
                .iter()
                .find(|s| units[s.index].placement.id == id && units[s.index].is_present())
        }),
        _ => None,
    };
    // A stale sighting of a man already down is no target for the squad.
    let first_present = |i: usize| observations[i].iter().find(|s| units[s.index].is_present());
    let sighting = kept.or_else(|| first_present(lidx)).or_else(|| {
        in_voice
            .iter()
            .filter_map(|&i| first_present(i))
            .min_by(|a, b| {
                let da = leader.nav.position.distance(a.position);
                let db = leader.nav.position.distance(b.position);
                da.total_cmp(&db).then(a.index.cmp(&b.index))
            })
    })?;
    let target = &units[sighting.index];
    let distance = leader.nav.position.distance(sighting.position);
    let aim = aimer.map_or(0.0, |(skill, weapon)| {
        timing::doctrine_aim_seconds(
            leader,
            skill,
            weapon,
            distance,
            target.body().body_height(),
            target.combat.behavior == Behavior::Charging,
        )
    });
    Some((AimKey::Unit(target.placement.id), aim))
}
