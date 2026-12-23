//! Builds the pinball scene from Susuki's sprite-stack objects and keeps it in step with `Game`.
//!
//! The table is a stone-paved yard in a night meadow, seen through the engine's tilted camera:
//! a stack of slices for every wall block, bumper lantern, flipper, plunger, paver and grass
//! tuft, lit by the lanterns and three bumper lights. Nothing here affects physics: `game` owns
//! the rules and this file only reads them.

use crate::game::{Game, State};
use crate::table;
use susuki::app::tilted;
use susuki::assets::Assets;
use susuki::effects::Effects;
use susuki::scene::{facing, vnoise, Dither, Light, Meadow, Motion, Object, Pattern, Rng, Scene, Stream, Wind};
use susuki::ui::{self, Ui, GOLD, WHITE};

/// Meadow around the table, in world px.
pub const MARGIN: f32 = 120.0;
pub const WORLD: [f32; 2] = [table::W + 2.0 * MARGIN, table::H + 2.0 * MARGIN];
pub const CENTER: [f32; 2] = [MARGIN + table::W * 0.5, MARGIN + table::H * 0.5];
pub const TILT: f32 = 32.0;

const TAU: f32 = std::f32::consts::TAU;
const BALL_ALT: f32 = 7.0;
const PEARL: [u8; 4] = [244, 238, 228, 255];
const PEARL_EDGE: [u8; 4] = [140, 128, 124, 255];

/// Indices of the objects and lights that move with the game.
pub struct Rig {
    ball: usize,
    flippers: [usize; 2],
    plunger: usize,
    ball_light: usize,
    ball_light_offset: f32,
}

/// Table units to world units.
fn at(p: [f32; 2]) -> [f32; 2] {
    [p[0] + MARGIN, p[1] + MARGIN]
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

fn seg_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let t = if l2 > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, [a[0] + d[0] * t, a[1] + d[1] * t])
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn drift_at(p: [f32; 2]) -> f32 {
    vnoise(p, 420.0) * 0.65 + vnoise([p[0] + 180.0, p[1] + 240.0], 170.0) * 0.35
}

fn in_table(p: [f32; 2], pad: f32) -> bool {
    p[0] > MARGIN - pad && p[0] < MARGIN + table::W + pad && p[1] > MARGIN - pad && p[1] < MARGIN + table::H + pad
}

fn find(assets: &Assets, id: &str) -> Result<usize, String> {
    assets.def(id).ok_or_else(|| format!("pinball needs the object `{id}`: run tools/export.js with art/pinball-objects.html"))
}

fn still(assets: &Assets, def: usize, paint: usize, pos: [f32; 2], turn: f32, size: f32) -> Object {
    let d = assets.sized(def, size);
    let paints = assets.defs[d].paints.len().max(1);
    Object { def: d, paint: paint % paints, pos, turn, alt: 0.0, phase: 0.0, motion: Motion::Still, sway: None, flash: 0.0, solid: None, scale: 1.0 }
}

fn free(assets: &Assets, def: usize, paint: usize, pos: [f32; 2], turn: f32) -> Object {
    let paints = assets.defs[def].paints.len().max(1);
    Object { def, paint: paint % paints, pos, turn, alt: 0.0, phase: 0.0, motion: Motion::Free, sway: None, flash: 0.0, solid: None, scale: 1.0 }
}

fn flipper_pose(pivot: [f32; 2], angle: f32) -> ([f32; 2], f32) {
    let dir = [angle.cos(), angle.sin()];
    ([pivot[0] + dir[0] * table::FLIP_LEN * 0.5, pivot[1] + dir[1] * table::FLIP_LEN * 0.5], angle)
}

/// The still scene and the handles to the objects `sync` moves every frame.
pub fn build_scene(assets: &Assets) -> Result<(Scene, Rig), String> {
    let stone = find(assets, "pin_stone")?;
    let bumper = find(assets, "pin_bumper")?;
    let flipper = find(assets, "pin_flipper")?;
    let ball = find(assets, "pin_ball")?;
    let plunger = find(assets, "pin_plunger")?;
    let paver = find(assets, "pin_paver")?;
    let paver_small = find(assets, "pin_paver_small")?;
    let paver_tall = find(assets, "pin_paver_tall")?;
    let pebble = find(assets, "pin_pebble")?;
    let crack = find(assets, "pin_crack")?;
    let gravel = find(assets, "pin_gravel")?;
    let drain = find(assets, "pin_drain")?;
    let grass = find(assets, "grass")?;
    let pampas = find(assets, "pampas")?;
    let maple = find(assets, "maple")?;
    let pine = find(assets, "pine")?;
    let rock = find(assets, "rock")?;
    let lantern = find(assets, "lantern")?;
    let torii = find(assets, "torii")?;
    let shrine = find(assets, "shrine")?;
    let fence = find(assets, "fence")?;
    let banner = find(assets, "banner")?;

    let stream = Stream { y: WORLD[1] - 58.0, swing: 16.0, swing_len: 260.0, half: 12.0 };
    let meadow = Meadow { yard: CENTER, yard_r: 200.0, swing: 26.0, swing_len: 300.0, half: 16.0, stream: Some(stream) };
    let mut rng = Rng(0x51_7A_11_3);
    let mut objects = Vec::new();
    let mut landmarks: Vec<([f32; 2], f32)> = Vec::new();
    let mut lights: Vec<Light> = Vec::new();

    let thing = |def: usize, paint: usize, pos: [f32; 2], turn: f32, size: f32| still(assets, def, paint, pos, turn, size);

    // --- shrine, torii, banners, lit lanterns and fences in the margins -----------------
    let shrine_pos = [62.0, 330.0];
    objects.push(thing(shrine, 0, shrine_pos, facing([1.0, 0.0]), 2.0));
    landmarks.push((shrine_pos, 64.0));
    lights.push(Light { pos: [shrine_pos[0] + 22.0, shrine_pos[1]], radius: 96.0, colour: [1.0, 0.82, 0.55], strength: 0.9 });

    let torii_pos = [62.0, 540.0];
    objects.push(thing(torii, 0, torii_pos, facing([1.0, 0.0]), 2.0));
    landmarks.push((torii_pos, 56.0));

    for (pos, paint) in [([48.0, 230.0], 0usize), ([48.0, 640.0], 2), ([526.0, 250.0], 1), ([526.0, 640.0], 0)] {
        let mut o = thing(banner, paint, pos, 0.0, 1.5);
        o.sway = Some(0.6);
        objects.push(o);
        landmarks.push((pos, 22.0));
    }

    for (pos, paint) in [([68.0, 165.0], 0usize), ([68.0, 700.0], 1), ([532.0, 165.0], 0), ([532.0, 460.0], 1), ([532.0, 700.0], 2)] {
        objects.push(thing(lantern, paint, pos, 0.0, 1.5));
        landmarks.push((pos, 26.0));
        let colour = match paint { 1 => [1.0, 0.95, 0.72], 2 => [0.62, 0.86, 1.0], _ => [1.0, 0.80, 0.50] };
        lights.push(Light { pos, radius: 74.0, colour, strength: 0.95 });
    }

    let fence_y = WORLD[1] - 94.0;
    for side in [-1.0f32, 1.0] {
        let pos = [meadow.path_x(fence_y) + side * 26.0, fence_y];
        objects.push(thing(fence, 0, pos, std::f32::consts::FRAC_PI_2, 1.5));
        landmarks.push((pos, 24.0));
    }

    // --- trees in the side and north margins ---------------------------------------------
    let mut trees: Vec<[f32; 2]> = Vec::new();
    let mut attempts = 0;
    while trees.len() < 14 && attempts < 900 {
        attempts += 1;
        let side = rng.below(3);
        let pos = match side {
            0 => [40.0 + rng.f() * 28.0, 50.0 + rng.f() * (WORLD[1] - 100.0)],
            1 => [WORLD[0] - 40.0 - rng.f() * 28.0, 50.0 + rng.f() * (WORLD[1] - 100.0)],
            _ => [150.0 + rng.f() * 300.0, 40.0 + rng.f() * 36.0],
        };
        let pick = rng.f();
        let turn = rng.f() * TAU;
        let sz = rng.f();
        let sway = 0.07 + rng.f() * 0.04;
        if landmarks.iter().any(|(q, r)| dist(pos, *q) < 44.0 + *r) {
            continue;
        }
        if trees.iter().any(|q| dist(pos, *q) < 78.0) {
            continue;
        }
        let (def, paint) = if pick < 0.55 { (maple, [0, 0, 1, 2][rng.below(4)]) } else { (pine, [0, 0, 1][rng.below(3)]) };
        let size = if sz < 0.5 { 1.8 } else { 2.2 };
        let mut o = thing(def, paint, pos, turn, size);
        o.sway = Some(sway);
        objects.push(o);
        trees.push(pos);
    }

    // --- rocks outside the table ---------------------------------------------------------
    let mut rocks: Vec<[f32; 2]> = Vec::new();
    attempts = 0;
    while rocks.len() < 50 && attempts < 2500 {
        attempts += 1;
        let pos = [12.0 + rng.f() * (WORLD[0] - 24.0), 12.0 + rng.f() * (WORLD[1] - 24.0)];
        let turn = rng.f() * TAU;
        let sz = rng.f();
        if in_table(pos, 18.0) || meadow.off_path(pos) < 14.0 || stream.off(pos) < 8.0 {
            continue;
        }
        if landmarks.iter().any(|(q, r)| dist(pos, *q) < 16.0 + *r) || trees.iter().any(|q| dist(pos, *q) < 28.0) || rocks.iter().any(|q| dist(pos, *q) < 20.0) {
            continue;
        }
        let paint = [0, 0, 1, 2][rng.below(4)];
        let size = 0.9 + sz * 1.1;
        objects.push(thing(rock, paint, pos, turn, size));
        rocks.push(pos);
    }

    // --- pampas clumps in the margins ----------------------------------------------------
    let mut clumps: Vec<[f32; 2]> = Vec::new();
    attempts = 0;
    while clumps.len() < 26 && attempts < 1600 {
        attempts += 1;
        let side = rng.below(3);
        let pos = match side {
            0 => [20.0 + rng.f() * 86.0, 20.0 + rng.f() * (WORLD[1] - 40.0)],
            1 => [WORLD[0] - 20.0 - rng.f() * 86.0, 20.0 + rng.f() * (WORLD[1] - 40.0)],
            _ => [20.0 + rng.f() * (WORLD[0] - 40.0), 20.0 + rng.f() * 86.0],
        };
        if meadow.off_path(pos) < 14.0 || stream.off(pos) < 8.0 {
            continue;
        }
        if landmarks.iter().any(|(q, r)| dist(pos, *q) < 28.0 + *r)
            || trees.iter().any(|q| dist(pos, *q) < 32.0)
            || rocks.iter().any(|q| dist(pos, *q) < 24.0)
            || clumps.iter().any(|q| dist(pos, *q) < 30.0)
        {
            continue;
        }
        clumps.push(pos);
        let n = 4 + rng.below(4);
        for _ in 0..n {
            let a = rng.f() * TAU;
            let rr = rng.f() * 16.0;
            let q = [pos[0] + a.cos() * rr, pos[1] + a.sin() * rr];
            let paint = [0, 0, 0, 1, 2][rng.below(5)];
            let size = 1.25 + rng.f() * 0.45;
            let turn = rng.f() * TAU;
            if in_table(q, 6.0) || meadow.off_path(q) < 8.0 || stream.off(q) < 5.0 {
                continue;
            }
            let mut o = thing(pampas, paint, q, turn, size);
            o.sway = Some(0.6);
            objects.push(o);
        }
    }

    // --- paving: a dense stacked-stone floor inside the table, and the path outside ------
    // a gravel bed under everything so no bare earth shows through the seams
    let mut ty = MARGIN - 2.0;
    while ty < MARGIN + table::H + 2.0 {
        let mut tx = MARGIN - 2.0;
        while tx < MARGIN + table::W + 2.0 {
            objects.push(thing(gravel, 0, [tx, ty], 0.0, 1.0));
            tx += 20.0;
        }
        ty += 16.0;
    }
    // stacked paving stones, spaced so their lit tops, side faces and shadows read at 32 degrees
    let step_x = 11.5;
    let step_y = 10.0;
    let mut row = 0i32;
    let mut gy = MARGIN - 2.0;
    while gy < MARGIN + table::H + 2.0 {
        let mut gx = MARGIN - 2.0 + if row % 2 == 1 { step_x * 0.5 } else { 0.0 };
        while gx < MARGIN + table::W + 2.0 {
            let pos = [gx + (rng.f() - 0.5) * 3.0, gy + (rng.f() - 0.5) * 3.0];
            let local = [pos[0] - MARGIN, pos[1] - MARGIN];
            let keep_clear = ((local[0] - 182.5).abs() < 34.0 && local[1] > table::H - 14.0)
                || dist(local, [table::START[0], table::H - 8.0]) < 13.0;
            if !keep_clear {
                let pick = rng.f();
                let def = if pick < 0.50 { paver } else if pick < 0.96 { paver_small } else { paver_tall };
                let tone = vnoise([pos[0] + 31.0, pos[1] + 77.0], 54.0) + (rng.f() - 0.5) * 0.36;
                let paint = if tone < 0.28 { 2 } else if tone < 0.44 { 3 } else if tone < 0.60 { 4 } else if tone < 0.78 { 1 } else { 0 };
                let turn = (rng.below(4) as f32) * std::f32::consts::FRAC_PI_2;
                objects.push(thing(def, paint, pos, turn, 1.0));
            }
            gx += step_x;
        }
        gy += step_y;
        row += 1;
    }
    // small stones and cracks in the seams
    for _ in 0..900 {
        let pos = [MARGIN + 2.0 + rng.f() * (table::W - 4.0), MARGIN + 2.0 + rng.f() * (table::H - 4.0)];
        let local = [pos[0] - MARGIN, pos[1] - MARGIN];
        if (local[0] - 182.5).abs() < 34.0 && local[1] > table::H - 18.0 {
            continue;
        }
        if dist(local, [table::START[0], table::H - 8.0]) < 13.0 {
            continue;
        }
        let turn = (rng.below(4) as f32) * std::f32::consts::FRAC_PI_2;
        objects.push(thing(pebble, rng.below(4), pos, turn, 1.0));
    }
    for _ in 0..140 {
        let pos = [MARGIN + 8.0 + rng.f() * (table::W - 16.0), MARGIN + 6.0 + rng.f() * (table::H - 12.0)];
        let local = [pos[0] - MARGIN, pos[1] - MARGIN];
        if (local[0] - 182.5).abs() < 34.0 && local[1] > table::H - 18.0 {
            continue;
        }
        if dist(local, [table::START[0], table::H - 8.0]) < 16.0 {
            continue;
        }
        objects.push(thing(crack, 0, pos, rng.f() * TAU, 1.0));
    }
    // shrine apron and the path south of the table
    for j in 0..8 {
        for i in 0..5 {
            let pos = [74.0 + i as f32 * 10.0 + (rng.f() - 0.5) * 3.0, 296.0 + j as f32 * 10.0 + (rng.f() - 0.5) * 3.0];
            let luck = rng.f();
            let tone = rng.f();
            let turn = rng.f();
            if luck > 0.8 || in_table(pos, 8.0) || dist(pos, shrine_pos) < 30.0 {
                continue;
            }
            let paint = if tone > 0.75 { 1 } else if tone < 0.2 { 2 } else { 0 };
            objects.push(thing(paver, paint, pos, (turn * 4.0).floor() * std::f32::consts::FRAC_PI_2, 1.0));
        }
    }
    let mut y = MARGIN + table::H + 4.0;
    while y < WORLD[1] - 10.0 {
        let cx = meadow.path_x(y);
        for k in -2..=2 {
            let pos = [cx + k as f32 * 11.0 + (rng.f() - 0.5) * 4.0, y + (rng.f() - 0.5) * 4.0];
            let luck = rng.f();
            let tone = rng.f();
            let turn = rng.f();
            if luck > 0.7 || stream.off(pos) < 4.0 {
                continue;
            }
            let paint = if tone > 0.72 { 1 } else if tone < 0.22 { 2 } else { 0 };
            objects.push(thing(paver, paint, pos, (turn * 4.0).floor() * std::f32::consts::FRAC_PI_2, 1.0));
        }
        y += 10.0;
    }

    // --- grass: thick in the meadow, sparse in the table corners and kept clear of play --
    let gx_n = (WORLD[0] / 6.0) as i32;
    let gy_n = (WORLD[1] / 6.0) as i32;
    for j in 0..gy_n {
        for i in 0..gx_n {
            let pos = [(i as f32 + 0.1 + rng.f() * 0.8) * 6.0, (j as f32 + 0.1 + rng.f() * 0.8) * 6.0];
            let luck = rng.f();
            let pick = rng.f();
            let turn = rng.f() * TAU;
            let sz = rng.f();
            if stream.off(pos) < 3.0 + luck * 4.0 {
                continue;
            }
            let off = meadow.off_path(pos);
            if off < 5.0 + luck * 6.0 || Meadow::bare(pos) > 0.63 - 0.025 + luck * 0.03 {
                continue;
            }
            let inside = in_table(pos, 0.0);
            let thick;
            if inside {
                if pos[0] > MARGIN + table::LANE_X - 8.0 && pos[1] > MARGIN + table::LANE_TOP - 24.0 {
                    continue;
                }
                if pos[1] > MARGIN + 450.0 && pos[1] < MARGIN + 628.0 && pos[0] > MARGIN + 40.0 && pos[0] < MARGIN + 320.0 {
                    continue;
                }
                if table::bumpers().iter().any(|b| dist(pos, at(b.pos)) < b.r + 14.0) {
                    continue;
                }
                thick = 0.45;
            } else {
                thick = (0.06 + 0.86 * smooth(0.36, 0.60, drift_at(pos))) * (0.55 + 0.45 * smooth(5.0, 30.0, off));
            }
            if luck > thick {
                continue;
            }
            let drift = drift_at(pos);
            let tone = vnoise([pos[0] + 1234.0, pos[1] + 4321.0], 230.0) + (pick - 0.5) * 0.22;
            let paint = if tone > 0.63 { 1 } else if tone < 0.27 { 2 } else { 0 };
            let size = if inside { 0.8 + 0.2 * drift + sz * 0.12 } else { 0.9 + 0.75 * smooth(0.40, 0.72, drift) * (0.5 + sz * 0.5) + sz * 0.15 };
            objects.push(thing(grass, paint, pos, turn, size));
        }
    }

    // --- dry grass tufts scattered in the paving seams inside the table -----------------
    for j in 0..(table::H as i32 / 10) {
        for i in 0..(table::W as i32 / 10) {
            let pos = [MARGIN + i as f32 * 10.0 + rng.f() * 9.0, MARGIN + j as f32 * 10.0 + rng.f() * 9.0];
            let luck = rng.f();
            let local = [pos[0] - MARGIN, pos[1] - MARGIN];
            if local[0] > table::LANE_X - 8.0 && local[1] > table::LANE_TOP - 24.0 {
                continue;
            }
            if local[1] > 450.0 && local[1] < 628.0 && local[0] > 40.0 && local[0] < 320.0 {
                continue;
            }
            if table::bumpers().iter().any(|b| dist(local, b.pos) < b.r + 13.0) {
                continue;
            }
            if dist(local, table::START) < 16.0 || ((local[0] - 182.5).abs() < 36.0 && local[1] > table::H - 18.0) {
                continue;
            }
            if luck > 0.30 {
                continue;
            }
            let paint = if rng.f() < 0.78 { 1 } else { 2 };
            let size = if rng.f() < 0.55 { 1.0 } else { 1.3 };
            let turn = rng.f() * TAU;
            let mut o = thing(grass, paint, pos, turn, size);
            o.sway = Some(0.35);
            objects.push(o);
        }
    }

    // --- stone walls, laid block by block along every wall segment -----------------------
    for (wi, wall) in table::walls().iter().enumerate() {
        let d = [wall.b[0] - wall.a[0], wall.b[1] - wall.a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        let steps = ((len / 8.5).ceil() as usize).max(1);
        let turn = d[1].atan2(d[0]);
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let pos = at([wall.a[0] + d[0] * t, wall.a[1] + d[1] * t]);
            let paint = [0, 0, 0, 1, 2][(wi * 3 + k) % 5];
            objects.push(thing(stone, paint, pos, turn, 1.0));
        }
    }
    objects.push(thing(drain, 0, at([182.5, table::H + 4.0]), 0.0, 1.0));

    // --- moving pieces ------------------------------------------------------------------
    let ball_i = objects.len();
    let mut ball_obj = free(assets, ball, 0, at(table::START), 0.0);
    ball_obj.alt = BALL_ALT;
    objects.push(ball_obj);

    let mut flippers = [0usize; 2];
    for (i, (pivot, rest)) in [(table::LEFT_PIVOT, table::LEFT_REST), (table::RIGHT_PIVOT, table::RIGHT_REST)].iter().enumerate() {
        let (mid, angle) = flipper_pose(*pivot, rest.to_radians());
        flippers[i] = objects.len();
        objects.push(free(assets, flipper, 0, at(mid), angle));
    }

    for (i, b) in table::bumpers().iter().enumerate() {
        objects.push(Object {
            def: bumper,
            paint: i,
            pos: at(b.pos),
            turn: 0.0,
            alt: 11.0,
            phase: 0.0,
            motion: Motion::Still,
            sway: None,
            flash: 0.0,
            solid: None,
            scale: 1.0,
        });
    }

    let plunger_i = objects.len();
    objects.push(free(assets, plunger, 0, at([table::START[0], table::H - 8.0]), 0.0));

    // --- lights: three bumper lanterns plus the shrine and five lit lanterns -------------
    // Place the flash on the table behind the raised ball's projected centre.
    let (squash, spacing) = tilted(TILT);
    let ball_light_offset = (BALL_ALT + (assets.defs[ball].count - 1) as f32 * spacing * 0.5) / squash;
    let ball_light = lights.len();
    lights.push(Light { pos: at(table::START), radius: 1.5 * table::BALL_R - 1.0, colour: [1.0, 1.0, 1.0], strength: 0.0 });
    for (i, b) in table::bumpers().iter().enumerate() {
        let colour = match i { 1 => [1.0, 0.90, 0.66], 2 => [0.62, 0.86, 1.0], _ => [1.0, 0.78, 0.46] };
        lights.push(Light { pos: at(b.pos), radius: 34.0, colour, strength: 0.14 });
    }

    let mut scene = Scene::new(objects, WORLD, None, Effects::default());
    scene.meadow = Some(meadow);
    scene.day = Some(0.82);
    scene.day_secs = 0.0;
    scene.lights = lights;
    scene.wind = Wind { dir: [1.0, 0.3], strength: 0.55, gust_len: 300.0, gust_speed: 120.0 };
    scene.dither = Dither { pattern: Pattern::Coarse, steps: 5.0 };
    scene.focus = CENTER;
    scene.update(0.0);
    Ok((scene, Rig { ball: ball_i, flippers, plunger: plunger_i, ball_light, ball_light_offset }))
}

/// Copies the game state into the scene objects and lights.
pub fn sync(scene: &mut Scene, game: &Game, rig: &Rig) {
    let hidden = game.state == State::GameOver;
    let b = &mut scene.objects[rig.ball];
    b.pos = if hidden { [-1000.0, -1000.0] } else { at(game.ball.pos) };
    b.turn = 0.0;
    b.flash = 0.0;

    let hit = game.bumpers.iter().map(|bumper| bumper.flash).fold(0.0, f32::max);
    let light = &mut scene.lights[rig.ball_light];
    light.pos = [b.pos[0], b.pos[1] - rig.ball_light_offset];
    light.strength = if game.state == State::Playing { 0.45 * (hit / 0.35).clamp(0.0, 1.0) } else { 0.0 };

    for i in 0..2 {
        let f = &game.flippers[i];
        let (mid, angle) = flipper_pose(f.pivot, f.angle);
        let o = &mut scene.objects[rig.flippers[i]];
        o.pos = at(mid);
        o.turn = angle;
        o.flash = 0.0;
    }

    let p = &mut scene.objects[rig.plunger];
    p.pos = at([table::START[0], table::H - if game.state == State::Ready { 8.0 } else { 6.0 }]);
}

/// The score and ball-count panels, then the ready and game-over overlays.
pub fn draw_ui(ui: &mut Ui, game: &Game) {
    hud(ui, game);
    draw_overlays(ui, game);
}

fn hud(ui: &mut Ui, game: &Game) {
    // dark wooden panels, a brass-framed score, and pearl pips for the balls left
    let score = format!("SCORE {:06}", game.score);
    let sw = ui::width(&score, 2.0) + 20.0;
    ui.panel(10.0, 10.0, sw, 30.0);
    ui.label(20.0, 20.0, 2.0, GOLD, &score);

    let balls = format!("BALL {} / 3", 4 - game.lives.clamp(0, 3));
    let bw = ui::width(&balls, 2.0);
    let left = ui.size[0] - bw - 64.0;
    ui.panel(left - 10.0, 10.0, bw + 74.0, 30.0);
    ui.label(left, 20.0, 2.0, WHITE, &balls);
    // pearl pips: bright for balls remaining, dim for spent ones
    for i in 0..3 {
        let c = [ui.size[0] - 34.0 + i as f32 * 16.0, 25.0];
        if (i as u32) < game.lives.clamp(0, 3) {
            table::disc(ui, c, 5.0, PEARL_EDGE);
            table::disc(ui, c, 4.0, PEARL);
            table::disc(ui, [c[0] - 1.2, c[1] - 1.4], 1.4, WHITE);
        } else {
            table::disc(ui, c, 5.0, [40, 42, 52, 255]);
            table::disc(ui, c, 4.0, [58, 60, 70, 255]);
        }
    }
}

fn draw_overlays(ui: &mut Ui, game: &Game) {
    match game.state {
        State::Ready => {
            let text = "SPACE OR R TO LAUNCH";
            let tw = ui::width(text, 1.0);
            let x = (ui.size[0] - tw) * 0.5;
            let p = ui.over([CENTER[0], MARGIN + table::H + 18.0], 0.0);
            let y = p[1];
            ui.panel(x - 10.0, y - 6.0, tw + 20.0, 24.0);
            ui.centred(y, 1.0, GOLD, text);
            ui.key(x - 30.0, y + 2.0, "SPC");
        }
        State::GameOver => {
            ui.dim(0.62);
            let y = ui.size[1] * 0.5 - 22.0;
            ui.panel(ui.size[0] * 0.5 - 116.0, y - 14.0, 232.0, 62.0);
            ui.centred(y, 2.0, WHITE, "GAME OVER");
            ui.centred(y + 26.0, 1.0, GOLD, "SPACE OR R TO PLAY AGAIN");
        }
        State::Playing => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn assets() -> Assets {
        susuki::assets::load(Path::new("assets"), Some(Path::new("assets/sprites"))).unwrap()
    }

    #[test]
    fn the_scene_is_dense_and_matches_the_art_style() {
        let assets = assets();
        let (scene, _) = build_scene(&assets).unwrap();
        assert!(scene.objects.len() > 2500, "only {} objects", scene.objects.len());
        let count = |id: &str| scene.objects.iter().filter(|o| assets.defs[o.def].of == id).count();
        assert!(count("grass") > 1500, "grass {}", count("grass"));
        assert!(count("pin_paver") > 400, "pavers {}", count("pin_paver"));
        assert!(count("pin_stone") > 150, "wall stones {}", count("pin_stone"));
        assert!((6..=16).contains(&scene.lights.len()), "lights {}", scene.lights.len());
        assert!(scene.day.is_some());
        assert_eq!(scene.dither.pattern, Pattern::Coarse);
        assert!(scene.wind.strength > 0.3);
        assert!(scene.meadow.is_some());
        let ball_def = assets.def("pin_ball").unwrap();
        let ball = scene.objects.iter().find(|o| o.def == ball_def).unwrap();
        assert!(matches!(ball.motion, Motion::Free));
        assert_eq!(scene.world, WORLD);
    }

    #[test]
    fn sync_follows_the_game() {
        let assets = assets();
        let (mut scene, rig) = build_scene(&assets).unwrap();
        let mut game = Game::new();
        game.state = State::Playing;
        game.ball.pos = [160.0, 250.0];
        game.bumpers[1].flash = 0.35;
        sync(&mut scene, &game, &rig);
        assert_eq!(scene.objects[rig.ball].pos, at([160.0, 250.0]));
        assert_eq!(scene.objects[rig.ball].flash, 0.0);
        assert_eq!(scene.lights[rig.ball_light].strength, 0.45);
        assert!(scene.lights[rig.ball_light].radius <= 1.5 * table::BALL_R);
        let (mid, angle) = flipper_pose(game.flippers[0].pivot, game.flippers[0].angle);
        assert_eq!(scene.objects[rig.flippers[0]].pos, at(mid));
        assert_eq!(scene.objects[rig.flippers[0]].turn, angle);

        game.state = State::GameOver;
        sync(&mut scene, &game, &rig);
        assert_eq!(scene.objects[rig.ball].pos, [-1000.0, -1000.0]);
        assert_eq!(scene.lights[rig.ball_light].strength, 0.0);
    }

    #[test]
    fn the_hud_draws_in_ready_and_game_over() {
        let mut ui = Ui::default();
        ui.clear([800.0, 450.0]);
        let game = Game::new();
        draw_ui(&mut ui, &game);
        assert!(!ui.quads.is_empty());
        let mut over = Game::new();
        over.state = State::GameOver;
        ui.clear([800.0, 450.0]);
        draw_ui(&mut ui, &over);
        assert!(ui.quads.len() > 20);
    }
}

