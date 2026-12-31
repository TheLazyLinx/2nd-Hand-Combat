//! Morale update and latches with hysteresis (ADR 0014 §5–§6): suppression decay, scaled
//! morale loss and recovery, exertion, Steady/Wary/Shaken/Broken bands, the pinned latch, surrender,
//! flight, stance requests (prone when pinned, otherwise the fitted fire posture of ADR 0025 and
//! ADR 0027, applied as the unit's crouch once settled in it, with ducks between shots), charge
//! shock outcomes, and break/surrender casualty events for the next stage.

use super::{
    inputs::Inputs, rally, shock::Shock, surrender, Casualty, CasualtyKind, MoraleSystem,
    MoraleTick,
};
use crate::{
    definitions::{MELEE, STEP},
    morale::{
        approach::{self, Approach},
        duck,
        posture::{self, Fit},
        posture_def, request_stance, Band, Rallied,
    },
    types::*,
    unit::Unit,
};

/// Deterministic per-unit hesitation in `0..=break_delay` ticks (no RNG).
#[inline]
fn break_delay_ticks(id: u32, seconds: f64) -> u32 {
    crate::morale::id_spread(id, (seconds / STEP).round() as u32)
}

impl MoraleSystem {
    /// Applies morale updates and latches for unit `i`. Returns `true` if the unit fled this tick.
    pub(super) fn apply(
        &mut self,
        i: usize,
        units: &mut [Unit],
        stage: &MoraleTick<'_>,
        inp: &Inputs,
        shock: Shock,
    ) -> bool {
        let (terrain, tick) = (stage.terrain, stage.tick);
        let edge = self.retreat_edge(units[i].placement.faction);
        let id = units[i].placement.id;
        let was_leader = units[i].placement.group.and_then(|g| self.leader_of(g)) == Some(id);
        let share_fallen = self.attrition.share_fallen(units[i].placement.group);
        let u = &mut units[i];
        let load_factor = u.inventory.load_factor().max(0.1);
        let wound_exertion_mult = crate::wounds::exertion_multiplier(u);
        let chronic_morale_drain = crate::wounds::chronic_morale_drain_per_second(u);
        let pos = u.nav.position;
        let charging = u.combat.behavior == Behavior::Charging;
        let in_melee = u.melee.contact;
        let Some(m) = u.morale.as_mut() else {
            return false;
        };
        let spec = m.spec;
        let dt = STEP;
        let prev_kind = m.kind();
        let prev_band = m.band;
        m.in_cover = inp.in_cover;

        let decay_mult = if inp.in_cover || m.stance == Stance::Prone {
            spec.suppression_decay_cover_multiplier
        } else {
            1.0
        };
        m.suppression = (m.suppression + m.pending_suppression
            - spec.suppression_decay_per_second * decay_mult * dt)
            .clamp(0.0, 100.0);

        if m.pending_loss > 0.0 {
            m.last_loss_tick = tick;
        }
        let mut loss = m.pending_loss
            + (spec.suppression_loss_per_second * m.suppression / 100.0 + chronic_morale_drain)
                * dt;
        if inp.flanked {
            let shelter = if inp.indoors {
                spec.flanked_building_multiplier
            } else {
                1.0
            };
            loss += spec.flanked_loss_per_second * shelter * dt;
        }
        if inp.outnumber_ratio > 1.0 {
            loss += spec.outnumbered_loss_per_second * (inp.outnumber_ratio - 1.0).min(2.0) * dt;
        }
        let leader_factor = if inp.leader_present {
            spec.leader_loss_multiplier
        } else {
            1.0
        };
        let cohesion_factor =
            1.0 - (spec.cohesion_per_ally * inp.allies as f64).min(spec.cohesion_cap);
        let cover_factor = if inp.in_cover {
            spec.cover_loss_multiplier
        } else {
            1.0
        };
        m.morale -= loss * spec.discipline * leader_factor * cohesion_factor * cover_factor;
        if m.suppression < spec.recovery_suppression_max
            && inp.quiet
            && (m.band != Band::Broken || inp.leader_present)
        {
            let rate = spec.morale_recovery_per_second
                * if inp.leader_present { 2.0 } else { 1.0 }
                * if inp.shortage { 0.5 } else { 1.0 };
            m.morale = (m.morale + rate * dt).min(spec.base_morale.max(m.morale));
        }
        m.morale = m.morale.clamp(0.0, 100.0);
        let ceiling = rally::ceiling(m, id, share_fallen, inp.leader_present);
        if let Some(most) = ceiling {
            m.morale = m.morale.min(most);
        }
        if m.recent_losses > 0.0 {
            m.recent_losses *= 0.5_f64.powf(dt / spec.casualty_half_life_seconds);
        }

        // Charge shock outcome (ADR 0015 §9), applied before the latches below.
        match shock {
            Shock::Held => m.last_shock_tick = Some(tick),
            Shock::Broke => {
                m.last_shock_tick = Some(tick);
                m.morale = m.morale.min(spec.broken_below - 1.0).max(0.0);
            }
            Shock::GoToGround => m.suppression = m.suppression.max(spec.pinned_above),
            Shock::None => {}
        }
        // Suppression and pinning still tell on the player's officer, but he keeps his nerve.
        if self.player_officer == Some(id) {
            m.morale = m.morale.max(spec.broken_below);
        }
        m.pending_casualty = false;

        if in_melee {
            m.exertion = (m.exertion + MELEE.exertion_melee_per_second * wound_exertion_mult * dt)
                .min(100.0);
        } else if inp.moved && charging {
            m.exertion = (m.exertion
                + MELEE.exertion_charge_per_second * wound_exertion_mult / load_factor * dt)
                .min(100.0);
        } else if inp.moved {
            if m.exertion < spec.exertion_walk_ceiling {
                m.exertion = (m.exertion
                    + spec.exertion_walk_per_second * wound_exertion_mult / load_factor * dt)
                    .min(spec.exertion_walk_ceiling);
            }
        } else {
            let rate = spec.exertion_recovery_per_second * if inp.shortage { 0.5 } else { 1.0 };
            m.exertion = (m.exertion - rate * dt).max(0.0);
        }

        // A soldier below `broken_below` hesitates up to `break_delay_seconds` (spread by ID)
        // before breaking, and recovers if morale climbs back first. Charge shock is immediate.
        let hesitating = m.band != Band::Broken
            && m.morale < spec.broken_below
            && shock != Shock::Broke
            && spec.break_delay_seconds > 0.0;
        if hesitating {
            let at = *m
                .breaking_at
                .get_or_insert(tick + break_delay_ticks(id, spec.break_delay_seconds));
            m.band = if tick >= at {
                Band::Broken
            } else {
                Band::Shaken
            };
        } else {
            m.breaking_at = None;
        }
        m.band = match m.band {
            _ if hesitating => m.band,
            Band::Steady | Band::Wary | Band::Shaken if m.morale < spec.broken_below => {
                Band::Broken
            }
            Band::Steady if m.morale < spec.shaken_below => Band::Shaken,
            Band::Wary | Band::Shaken if m.morale >= spec.shaken_recover => Band::Steady,
            Band::Shaken if rally::calmed(m, ceiling, inp.quiet) => Band::Wary,
            Band::Wary if rally::shaken_again(m, ceiling) => Band::Shaken,
            Band::Broken
                if m.morale >= spec.rally_morale
                    && m.suppression <= spec.rally_suppression_max
                    && inp.leader_present =>
            {
                Band::Shaken
            }
            band => band,
        };
        if m.band == Band::Broken {
            m.breaking_at = None;
            m.broke_once = true;
        }
        if prev_band == Band::Broken && m.band != Band::Broken {
            m.rallied_once = true;
            m.rallied = Some(Rallied { tick, share_fallen });
            self.leader_mourned[i] = false;
        }
        if matches!(m.band, Band::Steady | Band::Wary) {
            m.rallied = None;
        }
        m.heeds_leader = rally::heeds_leader(m, inp);
        if !m.pinned && m.suppression >= spec.pinned_above {
            m.pinned = true;
        } else if m.pinned && m.suppression <= spec.pinned_release {
            m.pinned = false;
        }
        m.pending_suppression = 0.0;
        m.pending_loss = 0.0;

        // Check capture against the same pressure as pinning, after decay and charge shock.
        let broken = m.band == Band::Broken;
        let cornered = broken && surrender::cornered(i, stage.world(units), stage.seen.get(i));
        let u = &mut units[i];
        let m = u.morale.as_mut().expect("morale present above");
        let mut broke = prev_band != Band::Broken && broken;
        if cornered {
            m.surrendered = true;
            broke = true;
        } else if broken && edge.distance(terrain.map, pos) <= spec.flee_edge_distance {
            m.fled = true;
        }
        let surrendered = m.surrendered;
        let fled = m.fled;
        if surrendered || fled {
            m.stance_change = None;
        }
        let pinned_down = m.pinned && !broken;
        let current = Fit {
            stance: m.stance_change.map_or(m.stance, |(s, _)| s),
            ..m.fit
        };
        let (approach_now, suppressed) = (m.approach, m.suppression > 0.0);
        // Pinned shows whatever his band, so his nerve going changes nothing anyone sees; it still
        // ends a charge he was carrying out, before he takes another step (#336).
        let nerve_gone =
            m.pinned && m.band.too_shaken_to_charge() && !prev_band.too_shaken_to_charge();
        let changed = m.kind() != prev_kind || nerve_gone || surrendered || fled;

        if broke {
            self.pending_casualties.push(Casualty {
                idx: i,
                position: pos,
                kind: CasualtyKind::Broke,
                was_leader,
            });
        }
        if surrendered || fled {
            leave_the_fight(u, surrendered);
            return fled;
        }
        let approach = if pinned_down || broken {
            Approach::Upright
        } else {
            approach::choose(u, terrain, tick, approach_now, suppressed)
        };
        if let Some(m) = u.morale.as_mut() {
            m.approach = approach;
        }
        let desired = if pinned_down {
            Fit::upright(Stance::Prone)
        } else if broken {
            Fit::upright(Stance::Standing)
        } else if approach != Approach::Upright {
            Fit::upright(approach::stance(approach, approach::beat_id(u), tick))
        } else {
            posture::fire_fit(u, terrain, tick, current)
        };
        request_stance(u, desired.stance, tick);
        // Crouch, and duck between shots, only once settled in the fitted posture (ADR 0027): a
        // soldier changing posture moves through it upright, but getting lower he never rises
        // first.
        let settled = u.morale.as_mut().is_some_and(|m| {
            m.fit = desired;
            m.stance == desired.stance && m.stance_change.is_none()
        });
        u.crouch = if settled {
            duck::settled_crouch(u, terrain, tick, desired)
        } else {
            duck::stand_down(u);
            let lowering =
                u.morale
                    .as_ref()
                    .and_then(|m| m.stance_change)
                    .is_some_and(|(to, _)| {
                        posture_def(u.standing_def, to).body_height < u.def.body_height
                    });
            if lowering {
                u.crouch
            } else {
                0.0
            }
        };
        if changed {
            u.needs_decision = true;
        }
        false
    }
}

/// A man who has just surrendered, or left the map, stops whatever he was doing.
pub(super) fn leave_the_fight(u: &mut Unit, surrendered: bool) {
    u.combat.behavior = if surrendered {
        Behavior::Surrendered
    } else {
        Behavior::Fled
    };
    u.nav.goal = None;
    u.nav.fallback_goal = None;
    u.nav.route.clear();
    u.perception.target = None;
    u.melee = crate::melee::MeleeState::default();
    u.needs_decision = false;
    u.crouch = 0.0;
    duck::stand_down(u);
}
