//! Who leads a squad, and how far his voice covers it (ADR 0018 §5, ADR 0021 §2).
//!
//! The command area keeps the size of the voice circle but takes the shape of the unit: where men
//! stand beyond the circle, as in a long line, it stretches along them into an oval of the same
//! area. It never grows so narrow that it loses men beside the leader. Only men who hold together
//! with him shape it, not one who has strayed. Around a unit that all stands within the circle, and
//! around a man who leads nobody, it stays a circle.
//!
//! Invariants:
//! - Reads friendly positions only. No RNG.
//! - Only a leader's call is shaped this way; talk between two men keeps the plain voice range.

use crate::{
    morale::noise::effective_voice_range,
    types::{GroupDefinition, Point, Scenario},
    unit::Unit,
};

/// Longest oval: this many times the voice range along the unit, and that much less across it.
const MAX_STRETCH: f64 = 2.0;
/// The oval reaches this much past the farthest man, who seldom stands exactly on its axis.
const END_MARGIN: f64 = 1.05;
/// Men no farther than this from the next man hold together; a wider gap ends the line. It leaves
/// room for the interval between squads.
const GAP_M: f64 = 15.0;

/// Sort key for who leads: the lowest goes first. A man whose wound sends him back leads only when
/// nobody else is left; then the listed leader comes before the rest, who follow by ID.
pub(crate) fn lead_order(u: &Unit, listed: bool) -> (bool, bool, u32) {
    (u.is_low_hp(), !listed, u.placement.id)
}

/// The lie of a leader's men about him: how far they stand along `axis` and across it. All zero
/// for a man who leads nobody.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct CommandArea {
    axis: (f64, f64),
    long: f64,
    wide: f64,
}

impl CommandArea {
    /// The area of a leader at `at` whose men stand at `men`.
    fn over(at: Point, men: &[Point]) -> Self {
        let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
        for p in men {
            let (x, y) = (p.x - at.x, p.y - at.y);
            xx += x * x;
            yy += y * y;
            xy += x * y;
        }
        // The direction in which they are spread most: the main axis of their second moments.
        let half = (xx - yy) / 2.0;
        let root = (half * half + xy * xy).sqrt();
        let (x, y) = if half >= 0.0 {
            (half + root, xy)
        } else {
            (xy, root - half)
        };
        let length = (x * x + y * y).sqrt();
        if length <= 1e-9 {
            return Self::default();
        }
        let axis = (x / length, y / length);
        let (mut long, mut wide) = (0.0f64, 0.0f64);
        for &p in men {
            let (along, across) = split(axis, at, p);
            long = long.max(along.abs());
            wide = wide.max(across.abs());
        }
        Self { axis, long, wide }
    }

    /// How many times `voice` the oval reaches along its axis; across, it reaches `voice` divided
    /// by this. `1.0` is a circle.
    pub(crate) fn stretch(&self, voice: f64) -> f64 {
        let to_the_ends = self.long * END_MARGIN / voice.max(1e-6);
        let keeping_the_sides = voice / self.wide.max(1e-6);
        to_the_ends.min(keeping_the_sides).clamp(1.0, MAX_STRETCH)
    }

    pub(crate) fn axis(&self) -> Point {
        Point {
            x: self.axis.0,
            y: self.axis.1,
        }
    }

    /// The distance from `from` to `to` as a call that carries `voice` metres covers it: inside
    /// the oval when no more than `voice`. The plain distance while the area is a circle.
    pub(crate) fn distance(&self, from: Point, to: Point, voice: f64) -> f64 {
        let stretch = self.stretch(voice);
        if stretch <= 1.0 {
            return from.distance(to);
        }
        let (along, across) = split(self.axis, from, to);
        ((along / stretch).powi(2) + (across * stretch).powi(2)).sqrt()
    }
}

/// `to` as seen from `from`: metres along `axis` and across it.
fn split(axis: (f64, f64), from: Point, to: Point) -> (f64, f64) {
    let (x, y) = (to.x - from.x, to.y - from.y);
    (x * axis.0 + y * axis.1, y * axis.0 - x * axis.1)
}

/// Whether `listener` is inside `leader`'s command area.
pub(crate) fn hears(listener: &Unit, leader: &Unit) -> bool {
    let voice = effective_voice_range(listener, leader);
    let (from, to) = (leader.nav.position, listener.nav.position);
    leader.combat.command_area.distance(from, to, voice) <= voice + 1e-9
}

#[derive(Clone, Debug)]
struct Command {
    listed: Option<u32>,
    /// Indices of the men one of whom leads.
    own: Vec<usize>,
    /// Indices of the men he leads: his squad, or every squad under a command group.
    men: Vec<usize>,
}

/// Keeps every acting leader's command area up to date.
pub(crate) struct CommandAreas {
    commands: Vec<Command>,
    shaped: Vec<usize>,
    apart: Vec<Point>,
    together: Vec<Point>,
}

impl CommandAreas {
    pub(crate) fn new(scenario: &Scenario, units: &[Unit]) -> Self {
        let command = |g: &GroupDefinition| {
            let indices = |of: &dyn Fn(u32) -> bool| -> Vec<usize> {
                (0..units.len())
                    .filter(|&i| units[i].placement.group.is_some_and(of))
                    .collect()
            };
            let own = indices(&|id| id == g.id);
            let men = if crate::groups::is_command_group(scenario, g.id) {
                let under = crate::groups::group_subtree_ids(&scenario.groups, g.id);
                indices(&|id| under.contains(&id))
            } else {
                own.clone()
            };
            Command {
                listed: g.leader,
                own,
                men,
            }
        };
        Self {
            commands: scenario.groups.iter().map(command).collect(),
            shaped: Vec::new(),
            apart: Vec::new(),
            together: Vec::new(),
        }
    }

    /// Fits each leader's area to where the men who hold together with him stand now, as far as his
    /// voice carries at full stretch.
    pub(crate) fn refresh(&mut self, units: &mut [Unit]) {
        for i in self.shaped.drain(..) {
            units[i].combat.command_area = CommandArea::default();
        }
        for c in &self.commands {
            let leader = c
                .own
                .iter()
                .copied()
                .filter(|&i| units[i].is_combat_effective())
                .min_by_key(|&i| lead_order(&units[i], Some(units[i].placement.id) == c.listed));
            let Some(leader) = leader else {
                continue;
            };
            let at = units[leader].nav.position;
            let reach = units[leader].def.voice_range * MAX_STRETCH;
            self.apart.clear();
            self.apart.extend(
                c.men
                    .iter()
                    .filter(|&&i| i != leader && units[i].is_combat_effective())
                    .map(|&i| units[i].nav.position)
                    .filter(|p| p.distance(at) <= reach),
            );
            gather(at, &mut self.apart, &mut self.together);
            units[leader].combat.command_area = CommandArea::over(at, &self.together);
            self.shaped.push(leader);
        }
    }
}

/// Moves from `apart` to `together` everyone a chain of men no more than `GAP_M` from the next
/// joins to the man at `at`.
fn gather(at: Point, apart: &mut Vec<Point>, together: &mut Vec<Point>) {
    together.clear();
    let mut from = at;
    let mut next = 0;
    loop {
        apart.retain(|&p| {
            let near = p.distance(from) <= GAP_M;
            if near {
                together.push(p);
            }
            !near
        });
        let Some(&p) = together.get(next) else {
            return;
        };
        from = p;
        next += 1;
    }
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
