//! Surface definitions, the built-in 128 x 80 map presets, and editor rules.

use super::*;

pub fn surface_definition(id: Surface) -> &'static SurfaceDefinition {
    static DEFS: std::sync::OnceLock<Vec<SurfaceDefinition>> = std::sync::OnceLock::new();
    let defs = DEFS.get_or_init(|| {
        [
            Surface::Open,
            Surface::Road,
            Surface::Mud,
            Surface::Brush,
            Surface::Woodland,
        ]
        .into_iter()
        .map(|id| {
            let (
                name,
                movement_multiplier,
                spotting_multiplier,
                vegetation_height,
                vegetation_stop_per_metre,
                color,
            ) = match id {
                Surface::Open => ("Open", 1.0, 1.0, 0.0, 0.0, 0x91a873),
                Surface::Road => ("Road", 1.15, 1.0, 0.0, 0.0, 0xc0ac83),
                Surface::Mud => ("Mud", 0.6, 1.0, 0.0, 0.0, 0x796b51),
                // A round meets a trunk every 50 m or so in a dense wood, and brush barely stops a
                // rifle bullet (ADR 0012, amendment of 23 December 2026).
                Surface::Brush => ("Brush", 0.8, 2.0, 1.8, 0.01, 0x71894e),
                Surface::Woodland => ("Woodland", 0.7, 3.0, 3.0, 0.02, 0x3e6845),
            };
            SurfaceDefinition {
                id,
                name: name.into(),
                movement_multiplier,
                spotting_multiplier,
                vegetation_height,
                vegetation_stop_per_metre,
                color,
            }
        })
        .collect()
    });
    &defs[match id {
        Surface::Open => 0,
        Surface::Road => 1,
        Surface::Mud => 2,
        Surface::Brush => 3,
        Surface::Woodland => 4,
    }]
}

pub(super) const PRESET_WIDTH: u32 = 128;
pub(super) const PRESET_HEIGHT: u32 = 80;

pub(super) fn base() -> ArenaMap {
    let mut map = ArenaMap::flat(PRESET_WIDTH, PRESET_HEIGHT);
    map.patrol = vec![
        Point { x: 22.5, y: 22.5 },
        Point { x: 50.5, y: 22.5 },
        Point { x: 78.5, y: 58.5 },
        Point { x: 106.5, y: 58.5 },
    ];
    map
}

pub(super) fn paint(m: &mut ArenaMap, x0: usize, y0: usize, x1: usize, y1: usize, s: Surface) {
    let w = m.width as usize;
    for y in y0..y1 {
        for x in x0..x1 {
            m.surfaces[y * w + x] = s;
        }
    }
}

pub(super) fn obstacle_rect(
    m: &mut ArenaMap,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    height_metres: f64,
) {
    m.obstacles.push(Obstacle {
        x,
        y,
        width,
        height,
        height_metres,
    });
}

pub(super) fn presets() -> Vec<MapPreset> {
    let mut training = base();
    paint(&mut training, 0, 36, 128, 44, Surface::Road);
    // Central full-height wall split by the road opening at y = 36..44.
    obstacle_rect(&mut training, 62, 16, 2, 20, FULL_OBSTACLE_HEIGHT);
    obstacle_rect(&mut training, 62, 44, 2, 20, FULL_OBSTACLE_HEIGHT);
    for (x, y) in [(38, 22), (38, 52), (88, 22), (88, 52)] {
        obstacle_rect(&mut training, x, y, 2, 6, LOW_OBSTACLE_HEIGHT);
    }

    let mut ridge = base();
    let stride = (PRESET_WIDTH + 1) as usize;
    for y in 0..=PRESET_HEIGHT as usize {
        for x in 0..=PRESET_WIDTH as usize {
            let ridge_height = (1.0 - ((x as f64 - 64.0).abs() / 32.0)).max(0.0) * 6.0;
            let hollow = (1.0
                - (((x as f64 - 28.0).powi(2) + (y as f64 - 52.0).powi(2)).sqrt() / 20.0))
                .max(0.0)
                * 4.5;
            ridge.elevations[y * stride + x] = ridge_height - hollow;
        }
    }
    paint(&mut ridge, 0, 36, 128, 44, Surface::Road);
    paint(&mut ridge, 72, 12, 100, 28, Surface::Brush);
    for (x, y) in [(46, 22), (80, 54)] {
        obstacle_rect(&mut ridge, x, y, 2, 6, LOW_OBSTACLE_HEIGHT);
    }

    let mut woodland = base();
    paint(&mut woodland, 20, 8, 52, 36, Surface::Woodland);
    paint(&mut woodland, 76, 44, 108, 72, Surface::Woodland);
    paint(&mut woodland, 28, 48, 56, 68, Surface::Brush);
    paint(&mut woodland, 72, 12, 100, 32, Surface::Brush);
    paint(&mut woodland, 0, 36, 128, 44, Surface::Road);
    paint(&mut woodland, 56, 0, 72, 36, Surface::Mud);
    paint(&mut woodland, 56, 44, 72, 80, Surface::Mud);
    for (x, y) in [(44, 22), (82, 52)] {
        obstacle_rect(&mut woodland, x, y, 2, 6, LOW_OBSTACLE_HEIGHT);
    }
    vec![
        MapPreset {
            id: "training".into(),
            name: "Training Ground".into(),
            description: "A 128 × 80 m field with a central road, dividing stone wall, and low earthworks.".into(),
            map: training,
        },
        MapPreset {
            id: "ridge".into(),
            name: "Ridge and Hollow".into(),
            description: "A 128 × 80 m rolling ridge and hollow where elevation opens sightlines and shapes travel.".into(),
            map: ridge,
        },
        MapPreset {
            id: "woodland".into(),
            name: "Woodland Crossing".into(),
            description: "A 128 × 80 m crossing flanked by woodland groves, brush, and muddy ground.".into(),
            map: woodland,
        },
    ]
}

pub fn editor_rules() -> EditorRules {
    EditorRules {
        min_dimension: 1,
        // 384 m × 256 m for the 1914 scale (ADR 0016 §6); gated on the scale benchmarks.
        max_width: 384,
        max_height: 256,
        min_elevation: -100.0,
        max_elevation: 100.0,
        max_obstacle_height: 100.0,
    }
}
