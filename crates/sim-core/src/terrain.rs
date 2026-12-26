//! Per-battle terrain cache for O(1) cell lookups and precomputed 8-neighbour movement.
//!
//! Built at `Battle::new` and refreshed after HE terrain changes (and via `without_neighbors` for scenario analysis). Invariant:
//! every query accelerated by `TerrainCache` must match the uncached reference oracles in
//! `oracles.rs` for obstacle occlusion, corner grazing, swept-radius clearance, and travel times.

use crate::{
    definitions::surface_definition, fit_memo::FitMemo, map, sight_memo::SightMemo, types::*,
};

/// 8-connected neighbor directions matching `navigation::Search` expansion order.
pub(crate) const DIRS: [(i32, i32); 8] = [
    (1, 0),
    (0, 1),
    (-1, 0),
    (0, -1),
    (1, 1),
    (-1, 1),
    (-1, -1),
    (1, -1),
];

/// Maximum combined surface and slope speed multiplier (`1.3` cap in `map`).
pub(crate) const MAX_TERRAIN_SPEED_MULTIPLIER: f64 = 1.3;

/// Coarse chunk size (cells per side) for ADR 0012 §4 height/obstacle/vegetation bounds.
pub(crate) const CHUNK_SHIFT: usize = 3;
pub(crate) const CHUNK_SIZE: usize = 1 << CHUNK_SHIFT;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CellSurface {
    pub move_mult: f64,
    pub spot_mult: f64,
    pub veg_height: f64,
    pub veg_stop_per_metre: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct Terrain<'a> {
    pub map: &'a ArenaMap,
    pub cache: &'a TerrainCache,
}

#[derive(Clone)]
pub(crate) struct TerrainCache {
    pub width: usize,
    pub height: usize,
    pub occupied: Vec<bool>,
    pub obstacle_height: Vec<f64>,
    pub cell_surfaces: Vec<CellSurface>,
    pub neighbor_distance: Vec<[f64; 8]>,
    pub dir_offsets: [isize; 8],
    pub has_obstacles: bool,
    pub has_vegetation: bool,
    pub is_flat: bool,
    pub flat_elevation: f64,
    pub max_ground: f64,
    pub max_obstacle_top: f64,
    /// Exact upper bound on combined surface + slope speed multiplier for this map (admissible A* heuristic).
    pub max_speed_multiplier: f64,
    pub chunk_width: usize,
    pub chunk_height: usize,
    pub chunk_has_obstacle: Vec<bool>,
    /// `Some(def)` when every cell in the 8×8 chunk has identical `CellSurface` (enables O(1)
    /// spotting cost accumulation across uniform open, brush, or woodland chunks); `None` if mixed.
    pub chunk_uniform_surface: Vec<Option<CellSurface>>,
    pub chunk_max_ground: Vec<f64>,
    pub chunk_max_obstacle_top: Vec<f64>,
    /// Sight checks and fire postures already worked out on this ground; a rebuilt cache starts
    /// with none.
    pub sight_memo: SightMemo,
    pub fit_memo: FitMemo,
}

impl TerrainCache {
    pub(crate) fn new(map: &ArenaMap) -> Self {
        let mut cache = Self::without_neighbors(map);
        cache.build_neighbor_distances(map, 0..cache.width, 0..cache.height);
        cache
    }

    pub(crate) fn without_neighbors(map: &ArenaMap) -> Self {
        let width = map.width as usize;
        let height = map.height as usize;
        let len = width * height;
        let mut occupied = vec![false; len];
        let mut obstacle_height = vec![0.0_f64; len];
        let mut has_obstacles = false;

        for o in map.obstacles.iter().chain(map.room_walls().iter()) {
            let x_end = o.x.saturating_add(o.width).min(map.width) as usize;
            let y_end = o.y.saturating_add(o.height).min(map.height) as usize;
            let x_start = (o.x as usize).min(width);
            let y_start = (o.y as usize).min(height);
            for y in y_start..y_end {
                let row = y * width;
                for x in x_start..x_end {
                    let idx = row + x;
                    occupied[idx] = true;
                    if o.height_metres > obstacle_height[idx] {
                        obstacle_height[idx] = o.height_metres;
                    }
                    has_obstacles = true;
                }
            }
        }

        let mut max_move_mult = 0.0_f64;
        let cell_surfaces: Vec<CellSurface> = map
            .surfaces
            .iter()
            .map(|&s| {
                let def = surface_definition(s);
                if def.movement_multiplier > max_move_mult {
                    max_move_mult = def.movement_multiplier;
                }
                CellSurface {
                    move_mult: def.movement_multiplier,
                    spot_mult: def.spotting_multiplier,
                    veg_height: def.vegetation_height,
                    veg_stop_per_metre: def.vegetation_stop_per_metre,
                }
            })
            .collect();

        let flat_elevation = map.elevations.first().copied().unwrap_or(0.0);
        let is_flat = map.elevations.iter().all(|&e| e == flat_elevation);
        // Downhill multiplier in `map` peaks at 1.15 (20% descent), capped at 1.30 overall.
        let max_speed_multiplier = if is_flat {
            max_move_mult.clamp(0.01, MAX_TERRAIN_SPEED_MULTIPLIER)
        } else {
            (max_move_mult * 1.15).clamp(0.01, MAX_TERRAIN_SPEED_MULTIPLIER)
        };

        let chunk_width = width.div_ceil(CHUNK_SIZE);
        let chunk_height = height.div_ceil(CHUNK_SIZE);
        let chunk_len = chunk_width * chunk_height;
        let mut chunk_has_obstacle = vec![false; chunk_len];
        let mut chunk_surface_init = vec![false; chunk_len];
        let mut chunk_uniform_surface: Vec<Option<CellSurface>> = vec![None; chunk_len];
        let mut chunk_max_ground = if is_flat {
            vec![flat_elevation; chunk_len]
        } else {
            vec![f64::NEG_INFINITY; chunk_len]
        };
        let mut chunk_max_obstacle_top = vec![f64::NEG_INFINITY; chunk_len];
        let mut has_vegetation = false;
        let mut max_ground = flat_elevation;
        let mut max_obstacle_top = f64::NEG_INFINITY;
        let mut record_surface = |ch: usize, surf: CellSurface| {
            if surf.veg_height > 0.0 {
                has_vegetation = true;
            }
            if !chunk_surface_init[ch] {
                chunk_surface_init[ch] = true;
                chunk_uniform_surface[ch] = Some(surf);
            } else if chunk_uniform_surface[ch] != Some(surf) {
                chunk_uniform_surface[ch] = None;
            }
        };
        if is_flat && !has_obstacles {
            for y in 0..height {
                let ch_row = (y >> CHUNK_SHIFT) * chunk_width;
                let row = y * width;
                for x in 0..width {
                    record_surface(ch_row + (x >> CHUNK_SHIFT), cell_surfaces[row + x]);
                }
            }
        } else {
            let stride = width + 1;
            for y in 0..height {
                let cy = y >> CHUNK_SHIFT;
                let row = y * width;
                let erow0 = y * stride;
                let erow1 = (y + 1) * stride;
                for x in 0..width {
                    let idx = row + x;
                    let ch = cy * chunk_width + (x >> CHUNK_SHIFT);
                    let cell_max_g = if is_flat {
                        flat_elevation
                    } else {
                        map.elevations[erow0 + x]
                            .max(map.elevations[erow0 + x + 1])
                            .max(map.elevations[erow1 + x])
                            .max(map.elevations[erow1 + x + 1])
                    };
                    if cell_max_g > chunk_max_ground[ch] {
                        chunk_max_ground[ch] = cell_max_g;
                    }
                    if cell_max_g > max_ground {
                        max_ground = cell_max_g;
                    }
                    if occupied[idx] {
                        chunk_has_obstacle[ch] = true;
                        let top = cell_max_g + obstacle_height[idx];
                        if top > chunk_max_obstacle_top[ch] {
                            chunk_max_obstacle_top[ch] = top;
                        }
                        if top > max_obstacle_top {
                            max_obstacle_top = top;
                        }
                    }
                    record_surface(ch, cell_surfaces[idx]);
                }
            }
        }

        let w = width as isize;
        let dir_offsets = [1, w, -1, -w, w + 1, w - 1, -w - 1, -w + 1];

        Self {
            width,
            height,
            occupied,
            obstacle_height,
            cell_surfaces,
            neighbor_distance: Vec::new(),
            dir_offsets,
            has_obstacles,
            has_vegetation,
            is_flat,
            flat_elevation,
            max_ground,
            max_obstacle_top,
            max_speed_multiplier,
            chunk_width,
            chunk_height,
            chunk_has_obstacle,
            chunk_uniform_surface,
            chunk_max_ground,
            chunk_max_obstacle_top,
            sight_memo: SightMemo::default(),
            fit_memo: FitMemo::default(),
        }
    }

    /// Update surface and height summaries, reusing links outside the blast footprint.
    /// Walls change within 4 m. Include a two-cell halo for shared vertices and diagonal links.
    pub(crate) fn refresh(&mut self, map: &ArenaMap, shots: &[crate::artillery::Strike]) {
        let mut next = Self::without_neighbors(map);
        next.neighbor_distance = std::mem::take(&mut self.neighbor_distance);
        for shot in shots.iter().filter(|s| s.shell == Shell::He) {
            let x = (shot.at.x as usize).min(self.width - 1);
            let y = (shot.at.y as usize).min(self.height - 1);
            next.build_neighbor_distances(
                map,
                x.saturating_sub(6)..(x + 7).min(self.width),
                y.saturating_sub(6)..(y + 7).min(self.height),
            );
        }
        *self = next;
    }
    fn build_neighbor_distances(
        &mut self,
        map: &ArenaMap,
        xs: std::ops::Range<usize>,
        ys: std::ops::Range<usize>,
    ) {
        let width = self.width;
        let height = self.height;
        let len = width * height;
        let mut neighbor_distance = std::mem::take(&mut self.neighbor_distance);
        neighbor_distance.resize(len, [f64::INFINITY; 8]);
        let terrain = Terrain { map, cache: self };
        for y in ys {
            for x in xs.clone() {
                let from_idx = y * width + x;
                neighbor_distance[from_idx] = [f64::INFINITY; 8];
                if self.occupied[from_idx] {
                    continue;
                }
                let from = Point {
                    x: x as f64 + 0.5,
                    y: y as f64 + 0.5,
                };
                for (dir, &(dx, dy)) in DIRS.iter().enumerate() {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                        continue;
                    }
                    let nxu = nx as usize;
                    let nyu = ny as usize;
                    let to_idx = nyu * width + nxu;
                    if self.occupied[to_idx] {
                        continue;
                    }
                    // Diagonal sweeps pass through the shared corner, requiring both adjacent cells open.
                    if dx != 0
                        && dy != 0
                        && (self.occupied[y * width + nxu] || self.occupied[nyu * width + x])
                    {
                        continue;
                    }
                    let to = Point {
                        x: nxu as f64 + 0.5,
                        y: nyu as f64 + 0.5,
                    };
                    if let Some(dist) = map::segment_terrain_distance(terrain, from, to) {
                        neighbor_distance[from_idx][dir] = dist;
                    }
                }
            }
        }
        self.neighbor_distance = neighbor_distance;
    }

    #[inline]
    pub(crate) fn view<'a>(&'a self, map: &'a ArenaMap) -> Terrain<'a> {
        Terrain { map, cache: self }
    }

    #[inline]
    pub(crate) fn cell_surface(&self, p: Point) -> CellSurface {
        let x = (p.x.floor() as usize).min(self.width - 1);
        let y = (p.y.floor() as usize).min(self.height - 1);
        self.cell_surfaces[y * self.width + x]
    }

    #[inline]
    pub(crate) fn ground_height(&self, map: &ArenaMap, p: Point) -> f64 {
        if self.is_flat {
            return self.flat_elevation;
        }
        map::ground_height(map, p)
    }

    #[inline]
    pub(crate) fn neighbor_distances(&self, index: usize) -> &[f64; 8] {
        &self.neighbor_distance[index]
    }
}
