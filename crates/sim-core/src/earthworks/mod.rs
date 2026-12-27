//! Hasty rifle-pit scrapes (ADR 0031 §5): a 1914 soldier carrying an entrenching tool who holds
//! on diggable ground (open, brush or mud) scrapes a shallow pit with a low spoil berm thrown up
//! toward the enemy, in 30–45 s of work, as the 1906 German and 1914 French regulations taught
//! on halting. Doctrine `entrenchOnHold` (default on) decides whether he digs at all (ADR 0032 §2).
//!
//! Invariants:
//! - Non-deforming: the map, terrain cache, sight lines and movement are untouched. A finished
//!   scrape is a per-cell record of a berm `BERM_HEIGHT_M` high, `BERM_STANDOFF_M` in front of a
//!   soldier in that cell, which only rounds about to strike him test (`ballistics::hits`).
//! - Digging is slow work, not an action: it advances only on ticks a soldier took no action,
//!   and its progress stays with the cell, so a scrape left half dug is finished later.
//! - A finished scrape that faces away from where a soldier in it expects the enemy is dug again
//!   like any other. The old berm stands until the new one is finished.
//! - Consumes no RNG; dig times come from the soldier's ID. A battle in which nobody carries an
//!   entrenching tool, or whose tool carriers may not entrench, does no work at all.

#[cfg(test)]
mod doctrine_tests;
#[cfg(test)]
mod tests;

use crate::{
    definitions::STEP, inventory::ITEM_ENTRENCHING_TOOL, map, terrain::Terrain, types::*,
    unit::Unit,
};

/// Height of a finished scrape's spoil berm crest above the ground (m).
pub(crate) const BERM_HEIGHT_M: f64 = 0.45;
/// Horizontal distance of the berm crest in front of the soldier's centre (m).
pub(crate) const BERM_STANDOFF_M: f64 = 0.6;
/// A soldier up on his weapon, not ducked, shows head and shoulders this far over the crest (m).
pub(crate) const FIRING_EXPOSURE_M: f64 = 0.15;
/// Seconds one soldier's work takes to finish a scrape (ADR 0031 §5, provisional).
pub(crate) const DIG_SECONDS: (f64, f64) = (30.0, 45.0);

/// The finished scrape a soldier is in, as the ballistics test needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ScrapeCover {
    /// Unit vector the berm faces (toward the enemy when it was dug); `None` = all round.
    pub facing: Option<(f64, f64)>,
}

impl ScrapeCover {
    /// Whether the berm stands between a soldier in the pit at `at` and `from`: not when `from`
    /// lies behind the side it was thrown up on.
    pub(crate) fn shields_from(&self, at: Point, from: Point) -> bool {
        self.facing
            .is_none_or(|(fx, fy)| (from.x - at.x) * fx + (from.y - at.y) * fy > 0.0)
    }

    /// Whether the berm stands on the side of `front`, a direction; `None` is no side in particular.
    fn covers(&self, front: Option<(f64, f64)>) -> bool {
        let here = Point { x: 0.0, y: 0.0 };
        front.is_none_or(|(x, y)| self.shields_from(here, Point { x, y }))
    }
}

/// The work done on one cell, whoever did it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scrape {
    cell: usize,
    /// Work done since the last berm here was finished, if any was.
    dug_seconds: f64,
    /// `Some` once finished.
    cover: Option<ScrapeCover>,
}

impl Scrape {
    /// Its cell, once it is finished.
    pub(crate) fn finished(&self) -> Option<usize> {
        self.cover.map(|_| self.cell)
    }
}

pub(crate) struct EarthworkSystem {
    enabled: bool,
    /// Started scrapes, sorted by cell.
    scrapes: Vec<Scrape>,
    any_finished: bool,
}

/// Seconds of work a soldier needs to finish a scrape: within `DIG_SECONDS`, spread by his ID.
pub(crate) fn dig_seconds(unit_id: u32) -> f64 {
    let frac = (f64::from(unit_id) * 0.618_033_988_749_895).fract();
    DIG_SECONDS.0 + (DIG_SECONDS.1 - DIG_SECONDS.0) * frac
}

/// Open, brush and mud take a spade; road metalling and tree roots do not.
fn diggable(surface: Surface) -> bool {
    matches!(surface, Surface::Open | Surface::Brush | Surface::Mud)
}

/// He holds where he stands with a tool, on diggable ground, free to work.
pub(crate) fn can_dig(u: &Unit, terrain: Terrain<'_>) -> bool {
    // His doctrine lets him dig in when he halts (ADR 0032 §2).
    u.doctrine.entrench_on_hold
        && u.can_act()
        && !u.is_broken()
        && !u.melee.contact
        && u.combat.dressing.is_none()
        // Working the bolt, reloading or fixing a bayonet takes both hands.
        && u.combat.attack_ready()
        // A seated gunner lays his gun (the mount system fires it through him).
        && u.combat.gun_sight.is_none()
        && match u.combat.behavior {
            Behavior::Defending | Behavior::Engaging | Behavior::Pinned => true,
            // Holding his post before the enemy shows.
            Behavior::Searching => u.doctrine.mission == Mission::Hold,
            _ => false,
        }
        && !u.en_route()
        && diggable(map::surface(terrain.map, u.nav.position))
        && u.inventory.count_item(ITEM_ENTRENCHING_TOOL) > 0
}

fn cell_of(terrain: Terrain<'_>, p: Point) -> usize {
    let w = terrain.cache.width;
    let x = (p.x.max(0.0) as usize).min(w - 1);
    let y = (p.y.max(0.0) as usize).min(terrain.cache.height - 1);
    y * w + x
}

impl EarthworkSystem {
    pub(crate) fn new(units: &[Unit]) -> Self {
        Self {
            enabled: units.iter().any(|u| {
                u.doctrine.entrench_on_hold && u.inventory.count_item(ITEM_ENTRENCHING_TOOL) > 0
            }),
            scrapes: Vec::new(),
            any_finished: false,
        }
    }

    /// Every started scrape, sorted by cell.
    pub(crate) fn scrapes(&self) -> &[Scrape] {
        &self.scrapes
    }

    /// Puts the scrapes of an earlier battle over the same ground back, finished or not. `moved`
    /// gives the cell each is in now, or `None` for one no longer on the map.
    pub(crate) fn restore(&mut self, scrapes: &[Scrape], moved: impl Fn(usize) -> Option<usize>) {
        let place = |&s: &Scrape| moved(s.cell).map(|cell| Scrape { cell, ..s });
        self.scrapes = scrapes.iter().filter_map(place).collect();
        self.scrapes.sort_by_key(|s| s.cell);
        self.any_finished = self.scrapes.iter().any(|s| s.cover.is_some());
    }

    fn cover_at(&self, cell: usize) -> Option<ScrapeCover> {
        self.scrapes
            .binary_search_by_key(&cell, |s| s.cell)
            .ok()
            .and_then(|i| self.scrapes[i].cover)
    }

    /// Gives each soldier the cover of the finished scrape in his cell, if any (after movement).
    pub(crate) fn refresh_cover(&self, units: &mut [Unit], terrain: Terrain<'_>) {
        if !self.any_finished {
            return;
        }
        for u in units {
            u.combat.scrape = if u.is_dead() {
                None
            } else {
                self.cover_at(cell_of(terrain, u.nav.position))
            };
        }
    }

    /// Advances the scrape in the cell of every soldier who could dig and took no action this
    /// tick (`idle`), recording his share done in `combat.digging` for the inspector. A scrape
    /// is finished facing `front` of the soldier who completes it.
    pub(crate) fn dig(
        &mut self,
        units: &mut [Unit],
        idle: &[bool],
        terrain: Terrain<'_>,
        front: impl Fn(&Unit) -> Option<(f64, f64)>,
    ) {
        if !self.enabled {
            return;
        }
        for (u, &idle) in units.iter_mut().zip(idle) {
            u.combat.digging = None;
            if !idle || !can_dig(u, terrain) {
                continue;
            }
            let cell = cell_of(terrain, u.nav.position);
            let i = match self.scrapes.binary_search_by_key(&cell, |s| s.cell) {
                Ok(i) => i,
                Err(i) => {
                    self.scrapes.insert(
                        i,
                        Scrape {
                            cell,
                            dug_seconds: 0.0,
                            cover: None,
                        },
                    );
                    i
                }
            };
            let scrape = &mut self.scrapes[i];
            let facing = front(u);
            if scrape.cover.is_some_and(|pit| pit.covers(facing)) {
                continue;
            }
            scrape.dug_seconds += STEP;
            let needed = dig_seconds(u.placement.id);
            u.combat.digging = Some((scrape.dug_seconds / needed).min(1.0));
            if scrape.dug_seconds >= needed - 1e-9 {
                scrape.cover = Some(ScrapeCover { facing });
                scrape.dug_seconds = 0.0;
                self.any_finished = true;
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn finished_cells(&self) -> usize {
        self.scrapes.iter().filter(|s| s.cover.is_some()).count()
    }
}

/// The direction a soldier's scrape faces: toward his primary known threat, else `fallback`
/// (his side's front, away from its retreat edge).
pub(crate) fn facing_toward_threat(u: &Unit, fallback: (f64, f64)) -> Option<(f64, f64)> {
    let toward = u.perception.primary().map(|m| {
        let dx = m.position.x - u.nav.position.x;
        let dy = m.position.y - u.nav.position.y;
        (dx, dy)
    });
    let (dx, dy) = toward.unwrap_or(fallback);
    let len = dx.hypot(dy);
    (len > 1e-9).then(|| (dx / len, dy / len))
}
