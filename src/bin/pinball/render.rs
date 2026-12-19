//! Draws the table, ball, flippers and HUD into the engine's UI layer.
//!
//! The picture is pixel art made of `Ui` rectangles on the table's own 360 x 640 grid,
//! through `View`, so it stays centred and whole at any picture size. The theme is a night
//! shrine meadow, echoing Wander's art: a stone-edged table on a wooden cabinet, a painted
//! torii and banners on the ground, grass and fallen leaves, stone-lantern bumpers that glow
//! when hit, wooden flipper planks and a pearl ball. Nothing here affects physics: `game`
//! owns the rules and this file only reads them (plus a short ball trail kept for the eye).

use crate::game::{Game, State};
use crate::table::{self, View, BALL_R, FLIP_R, H, LANE_TOP, LANE_X, W, WALL_R};
use std::cell::RefCell;
use susuki::ui::{self, Ui, GOLD, WHITE};

// --- palette: night sky, wood, stone, warm lantern light ---------------------------

const ROOM_TOP: [u8; 4] = [5, 8, 27, 255];
const ROOM_BOT: [u8; 4] = [31, 43, 47, 255];
const WOOD_DARK: [u8; 4] = [52, 34, 22, 255];
const WOOD: [u8; 4] = [84, 56, 34, 255];
const WOOD_LIGHT: [u8; 4] = [122, 84, 50, 255];
const WOOD_GRAIN: [u8; 4] = [64, 42, 26, 255];
const BRASS: [u8; 4] = [206, 164, 84, 255];

const GROUND_TOP: [u8; 4] = [26, 44, 38, 255];
const GROUND_BOT: [u8; 4] = [18, 32, 30, 255];
const TILE_A: [u8; 4] = [30, 50, 42, 255];
const TILE_B: [u8; 4] = [24, 42, 36, 255];
const PATH_STONE: [u8; 4] = [76, 80, 74, 255];
const PATH_STONE_D: [u8; 4] = [56, 60, 55, 255];
const SPECK_1: [u8; 4] = [38, 60, 48, 255];
const SPECK_2: [u8; 4] = [20, 40, 34, 255];
const LANE_GROUND: [u8; 4] = [34, 52, 44, 255];

const STONE_DARK: [u8; 4] = [52, 56, 64, 255];
const STONE: [u8; 4] = [96, 102, 112, 255];
const STONE_LIGHT: [u8; 4] = [156, 162, 172, 255];
const STONE_JOINT: [u8; 4] = [62, 66, 76, 255];

const PAINT_RED: [u8; 4] = [168, 62, 44, 255];
const PAINT_RED_D: [u8; 4] = [132, 46, 34, 255];
const BANNER_CLOTH: [u8; 4] = [226, 220, 200, 255];

const GRASS: [u8; 4] = [74, 128, 70, 255];
const GRASS_D: [u8; 4] = [48, 92, 52, 255];
const PAMPAS: [u8; 4] = [214, 196, 150, 255];
const LEAF_RED: [u8; 4] = [178, 72, 48, 255];
const LEAF_GOLD: [u8; 4] = [206, 150, 62, 255];

const LANTERN_STONE: [u8; 4] = [110, 114, 122, 255];
const LANTERN_STONE_D: [u8; 4] = [70, 74, 84, 255];
const LANTERN_CAP: [u8; 4] = [58, 62, 72, 255];
const GLOW: [u8; 4] = [255, 186, 84, 255];
const GLOW_CORE: [u8; 4] = [255, 228, 150, 255];
const FLASH: [u8; 4] = [255, 244, 190, 255];

const PEARL: [u8; 4] = [244, 238, 228, 255];
const PEARL_SHADE: [u8; 4] = [196, 180, 176, 255];
const PEARL_EDGE: [u8; 4] = [140, 128, 124, 255];

const PIT: [u8; 4] = [10, 12, 16, 255];

// --- small helpers ------------------------------------------------------------------

/// Deterministic 0..1 hash of a pair of integers, for stable decoration placement.
fn hash(a: i32, b: i32) -> f32 {
    let mut x = (a as u32).wrapping_mul(0x9E37_79B9) ^ (b as u32).wrapping_mul(0x85EB_CA6B);
    x ^= x >> 13;
    x = x.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    x as f32 / u32::MAX as f32
}

/// A rectangle in table units.
fn px(ui: &mut Ui, v: &View, x: f32, y: f32, w: f32, h: f32, c: [u8; 4]) {
    let a = v.p([x, y]);
    ui.rect(a[0], a[1], v.r(w).max(1.0), v.r(h).max(1.0), c);
}

/// A filled ellipse in table units, one `Ui` rectangle per picture row.
fn ellipse(ui: &mut Ui, v: &View, centre: [f32; 2], rx: f32, ry: f32, c: [u8; 4]) {
    let p = v.p(centre);
    let (rw, rh) = (v.r(rx).max(1.0), v.r(ry).max(1.0));
    let rows = (rh * 2.0).ceil() as i32;
    for i in 0..rows {
        let dy = i as f32 + 0.5 - rh;
        let half = rw * (1.0 - (dy / rh).powi(2)).max(0.0).sqrt();
        if half > 0.0 {
            ui.rect(p[0] - half, p[1] + dy, half * 2.0, 1.0, c);
        }
    }
}

fn disc_t(ui: &mut Ui, v: &View, centre: [f32; 2], r: f32, c: [u8; 4]) {
    table::disc(ui, v.p(centre), v.r(r), c);
}

/// A plus-shaped sparkle centred at `p`, `s` px across.
fn sparkle(ui: &mut Ui, p: [f32; 2], s: f32, c: [u8; 4]) {
    let s = s.max(2.0);
    ui.rect(p[0] - s * 0.5, p[1] - 0.5, s, 1.0, c);
    ui.rect(p[0] - 0.5, p[1] - s * 0.5, 1.0, s, c);
}

// --- the whole picture ---------------------------------------------------------------

thread_local! {
    /// Recent ball positions (table units), newest last. Render-only: the pearl's trail.
    static TRAIL: RefCell<Vec<[f32; 2]>> = RefCell::new(Vec::new());
}

pub fn draw(ui: &mut Ui, game: &Game) {
    let v = View::new(ui.size);
    draw_room(ui, game);
    draw_cabinet(ui, &v);
    draw_ground(ui, &v, game);
    draw_paintings(ui, &v);
    draw_lane(ui, &v);
    draw_drain(ui, &v);
    for wall in &game.walls {
        stone_wall(ui, &v, wall.a, wall.b, wall.r);
    }
    for b in &game.bumpers {
        draw_lantern(ui, &v, game, b.pos, b.r, b.flash);
    }
    for f in &game.flippers {
        draw_flipper(ui, &v, f.pivot, f.tip());
    }
    draw_plunger(ui, &v, game);
    draw_ball(ui, &v, game);
    hud(ui, game);
    draw_overlays(ui, &v, game);
}

fn draw_room(ui: &mut Ui, game: &Game) {
    // night gradient, a crescent moon and stars in whatever margin the picture leaves
    let (w, h) = (ui.size[0], ui.size[1]);
    let bands = 24;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let lerp = |a: u8, b: u8| a.wrapping_add(((b as i32 - a as i32) as f32 * t).round() as u8);
        let c = [lerp(ROOM_TOP[0], ROOM_BOT[0]), lerp(ROOM_TOP[1], ROOM_BOT[1]), lerp(ROOM_TOP[2], ROOM_BOT[2]), 255];
        ui.rect(0.0, h * i as f32 / bands as f32, w, h / bands as f32 + 1.0, c);
    }
    for i in 0..90 {
        let x = hash(i, 7) * w;
        let y = hash(i, 13) * h * 0.7;
        let tw = 1.0 + hash(i, 21) * 1.5;
        let c = if hash(i, 31) > 0.85 { GOLD } else { WHITE };
        ui.alpha = 0.35 + 0.65 * hash(i, 41);
        ui.rect(x, y, tw, tw, c);
        ui.alpha = 1.0;
    }
    // crescent moon, top right
    let m = [w - 26.0, 30.0];
    table::disc(ui, m, 11.0, [232, 226, 198, 255]);
    table::disc(ui, [m[0] + 5.0, m[1] - 3.0], 9.0, ROOM_TOP);
    // drifting fireflies over the room (and, later, the table's edges)
    for i in 0..10 {
        let fx = hash(i, 51) * w + (game.time * (6.0 + hash(i, 53) * 8.0) + i as f32 * 37.0).sin() * 6.0;
        let fy = hash(i, 57) * h + (game.time * 9.0 + i as f32 * 61.0).cos() * 5.0;
        let on = 0.5 + 0.5 * (game.time * 2.0 + i as f32 * 1.7).sin();
        ui.alpha = 0.25 + 0.6 * on;
        ui.rect(fx, fy, 2.0, 2.0, GLOW);
        ui.alpha = 1.0;
    }
}

fn draw_cabinet(ui: &mut Ui, v: &View) {
    // wooden cabinet: planks, grain, corner posts and brass nails around the playfield
    let c0 = v.p([-14.0, -14.0]);
    let (cw, ch) = (v.r(W + 28.0), v.r(H + 28.0));
    ui.rect(c0[0], c0[1], cw, ch, WOOD_DARK);
    ui.rect(c0[0] + 2.0, c0[1] + 2.0, cw - 4.0, ch - 4.0, WOOD);
    // plank seams and grain on the frame band
    let band = 14.0f32;
    let seams = |ui: &mut Ui, x: f32, y: f32, w: f32, h: f32| {
        px(ui, v, x, y, w, h, WOOD_GRAIN);
    };
    let _ = seams; // (kept simple below)
    let fx = |ui: &mut Ui, x0: f32, y0: f32, w0: f32, h0: f32, c: [u8; 4]| px(ui, v, x0, y0, w0, h0, c);
    // top and bottom frame planks
    fx(ui, -14.0, -14.0, W + 28.0, 3.0, WOOD_LIGHT);
    fx(ui, -14.0, -3.0, W + 28.0, 1.5, WOOD_GRAIN);
    fx(ui, -14.0, H + 11.0, W + 28.0, 3.0, WOOD_LIGHT);
    fx(ui, -14.0, H + band - 1.5, W + 28.0, 1.5, WOOD_GRAIN);
    fx(ui, -3.0, -14.0, 1.5, H + 28.0, WOOD_GRAIN);
    fx(ui, W + 11.0, -14.0, 1.5, H + 28.0, WOOD_GRAIN);
    // vertical plank joints on the top/bottom rails
    let mut x = 24.0;
    while x < W {
        fx(ui, x, -14.0, 1.5, band, WOOD_GRAIN);
        fx(ui, x + 40.0, H, 1.5, band, WOOD_GRAIN);
        x += 72.0;
    }
    // grain squiggles
    for i in 0..26 {
        let gx = hash(i, 61) * W;
        let top = hash(i, 67) > 0.5;
        let gy = if top { -10.0 + hash(i, 71) * 8.0 } else { H + 2.0 + hash(i, 71) * 8.0 };
        fx(ui, gx, gy, 6.0 + hash(i, 73) * 10.0, 1.0, WOOD_GRAIN);
    }
    // corner posts with brass nails
    for [cx, cy] in [[-14.0, -14.0], [W - 4.0, -14.0], [-14.0, H - 4.0], [W - 4.0, H - 4.0]] {
        fx(ui, cx, cy, 18.0, 18.0, WOOD_DARK);
        fx(ui, cx, cy, 18.0, 3.0, WOOD_LIGHT);
        disc_t(ui, v, [cx + 9.0, cy + 9.0], 2.6, BRASS);
        disc_t(ui, v, [cx + 8.4, cy + 8.4], 1.1, [240, 210, 140, 255]);
    }
    // a brass name plate on the bottom rail
    let plate_w = 150.0;
    px(ui, v, W * 0.5 - plate_w * 0.5, H + 4.0, plate_w, 7.0, BRASS);
    px(ui, v, W * 0.5 - plate_w * 0.5, H + 4.0, plate_w, 1.5, [240, 210, 140, 255]);
}

fn draw_ground(ui: &mut Ui, v: &View, game: &Game) {
    // meadow ground: a soft vertical fall, faint stone tiles, gravel speckle
    let bands = 16;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let lerp = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        let c = [lerp(GROUND_TOP[0], GROUND_BOT[0]), lerp(GROUND_TOP[1], GROUND_BOT[1]), lerp(GROUND_TOP[2], GROUND_BOT[2]), 255];
        px(ui, v, 0.0, H * i as f32 / bands as f32, W, H / bands as f32 + 1.0, c);
    }
    // checker of large stone slabs, very faint
    let tile = 45.0;
    let mut ty = 0;
    while ty as f32 * tile < H {
        let mut tx = 0;
        while tx as f32 * tile < W {
            if (tx + ty) % 2 == 0 {
                px(ui, v, tx as f32 * tile, ty as f32 * tile, tile, tile, if (tx + ty) % 4 == 0 { TILE_A } else { TILE_B });
            }
            tx += 1;
        }
        ty += 1;
    }
    // gravel speckle
    for i in 0..420 {
        let x = hash(i, 101) * W;
        let y = hash(i, 103) * H;
        let c = if hash(i, 107) > 0.5 { SPECK_1 } else { SPECK_2 };
        px(ui, v, x, y, 2.0, 2.0, c);
    }
    // a winding stone path down the middle, toward the drain
    for i in 0..13 {
        let t = i as f32 / 12.0;
        let y = 96.0 + t * (H - 190.0);
        let x = LANE_X * 0.48 + ((t * 5.0).sin() * 26.0);
        let rx = 13.0 + hash(i, 109) * 5.0;
        ellipse(ui, v, [x, y], rx, rx * 0.55, PATH_STONE_D);
        ellipse(ui, v, [x - 1.0, y - 1.5], rx - 2.0, rx * 0.5, PATH_STONE);
    }
    // grass tufts and pampas, kept clear of the lanterns and the flippers
    for i in 0..120 {
        let x = 14.0 + hash(i, 113) * (LANE_X - 28.0);
        let y = 70.0 + hash(i, 127) * (H - 150.0);
        if game.bumpers.iter().any(|b| (b.pos[0] - x).powi(2) + (b.pos[1] - y).powi(2) < (b.r + 12.0).powi(2)) {
            continue;
        }
        if y > 470.0 && x > 80.0 && x < 280.0 {
            continue; // keep the flipper area readable
        }
        draw_tuft(ui, v, [x, y], i, hash(i, 131) > 0.78);
    }
    // fallen maple leaves drifting by the walls
    for i in 0..26 {
        let x = hash(i, 137) * W;
        let y = hash(i, 139) * H;
        let c = if hash(i, 149) > 0.45 { LEAF_RED } else { LEAF_GOLD };
        px(ui, v, x, y, 3.0, 2.0, c);
        px(ui, v, x + 1.0, y - 1.0, 1.0, 1.0, c);
    }
}

fn draw_tuft(ui: &mut Ui, v: &View, at: [f32; 2], seed: i32, pampas: bool) {
    let sway = ((seed * 37 % 5) as f32 - 2.0) * 0.6;
    for k in -1..=1i32 {
        let lean = k as f32 * 1.6 + sway;
        let hgt = 6.0 + hash(seed, 151 + k) * 4.0;
        let c = if k == 0 { GRASS } else { GRASS_D };
        px(ui, v, at[0] + lean * 0.5, at[1] - hgt, 1.6, hgt, c);
        px(ui, v, at[0] + lean, at[1] - hgt - 1.5, 1.6, 2.0, c);
    }
    if pampas {
        // a cream plume above the tuft
        px(ui, v, at[0] - 1.0, at[1] - 15.0, 3.0, 8.0, PAMPAS);
        px(ui, v, at[0] - 2.0, at[1] - 13.0, 1.5, 5.0, PAMPAS);
        px(ui, v, at[0] + 1.5, at[1] - 13.0, 1.5, 5.0, PAMPAS);
    }
}

fn draw_paintings(ui: &mut Ui, v: &View) {
    // floor paintings, dim so the ball reads against them: a torii up top, banners at the sides
    torii(ui, v, [LANE_X * 0.5, 26.0]);
    banner(ui, v, [34.0, 118.0]);
    banner(ui, v, [LANE_X - 52.0, 118.0]);
    // faint ring painted around the centre lantern's ground
    let c = v.p([180.0, 300.0]);
    for k in 0..12 {
        let a = k as f32 / 12.0 * std::f32::consts::TAU;
        let p = [180.0 + a.cos() * 44.0, 300.0 + a.sin() * 44.0];
        let q = v.p(p);
        ui.rect(q[0] - 2.0, q[1] - 1.0, 4.0, 2.0, PATH_STONE);
        let _ = c;
    }
}

fn torii(ui: &mut Ui, v: &View, top: [f32; 2]) {
    let (x, y) = (top[0], top[1]);
    let red = PAINT_RED;
    let dark = PAINT_RED_D;
    // top beam, slightly upturned ends
    px(ui, v, x - 52.0, y, 104.0, 3.0, dark);
    px(ui, v, x - 48.0, y + 2.0, 96.0, 5.0, red);
    px(ui, v, x - 52.0, y - 2.0, 10.0, 2.5, red);
    px(ui, v, x + 42.0, y - 2.0, 10.0, 2.5, red);
    // second beam and centre plaque
    px(ui, v, x - 38.0, y + 14.0, 76.0, 4.0, red);
    px(ui, v, x - 3.0, y + 7.0, 6.0, 8.0, dark);
    // pillars, leaning slightly out, with bases
    for s in [-1.0f32, 1.0] {
        px(ui, v, x + s * 30.0 - 3.0, y + 8.0, 6.0, 34.0, red);
        px(ui, v, x + s * 30.0 - 3.0, y + 8.0, 2.0, 34.0, dark);
        px(ui, v, x + s * 31.0 - 5.0, y + 40.0, 10.0, 3.0, dark);
    }
    // worn paint: a few ground-coloured flecks
    for i in 0..10 {
        let fx = x - 48.0 + hash(i, 157) * 96.0;
        let fy = y + hash(i, 159) * 40.0;
        px(ui, v, fx, fy, 2.0, 1.5, GROUND_TOP);
    }
}

fn banner(ui: &mut Ui, v: &View, top: [f32; 2]) {
    let (x, y) = (top[0], top[1]);
    // pole and hanging cloth with a red sun disc
    px(ui, v, x, y, 2.0, 44.0, WOOD_DARK);
    px(ui, v, x + 2.0, y + 2.0, 20.0, 30.0, BANNER_CLOTH);
    px(ui, v, x + 2.0, y + 2.0, 20.0, 2.0, PAINT_RED);
    px(ui, v, x + 2.0, y + 30.0, 20.0, 2.0, PAINT_RED);
    disc_t(ui, v, [x + 12.0, y + 17.0], 6.0, PAINT_RED);
    for i in 0..4 {
        px(ui, v, x + 4.0 + i as f32 * 5.0, y + 32.0, 2.0, 3.0, BANNER_CLOTH);
    }
}

fn draw_lane(ui: &mut Ui, v: &View) {
    // the launch lane: lighter gravel, chevrons pointing up, a worn groove down the middle
    px(ui, v, LANE_X + WALL_R, LANE_TOP, W - LANE_X - 2.0 * WALL_R, H - LANE_TOP, LANE_GROUND);
    for i in 0..160 {
        let x = LANE_X + WALL_R + hash(i, 163) * (W - LANE_X - 2.0 * WALL_R - 2.0);
        let y = LANE_TOP + hash(i, 167) * (H - LANE_TOP - 2.0);
        px(ui, v, x, y, 2.0, 2.0, if hash(i, 179) > 0.5 { SPECK_1 } else { TILE_A });
    }
    let cx = (LANE_X + W) * 0.5;
    let mut y = LANE_TOP + 26.0;
    while y < H - 90.0 {
        // chevron: two short strokes meeting up
        px(ui, v, cx - 10.0, y, 9.0, 2.5, PATH_STONE);
        px(ui, v, cx + 1.0, y - 4.0, 9.0, 2.5, PATH_STONE);
        px(ui, v, cx - 10.0, y - 3.0, 9.0, 2.0, PATH_STONE_D);
        px(ui, v, cx + 1.0, y - 6.0, 9.0, 2.0, PATH_STONE_D);
        y += 52.0;
    }
    // the lane's top rail of stacked stones where the ball turns in
    px(ui, v, LANE_X + WALL_R, LANE_TOP - 2.0, W - LANE_X - 2.0 * WALL_R, 2.0, STONE_LIGHT);
}

fn draw_drain(ui: &mut Ui, v: &View) {
    // the pit between the funnels: dark mouth, wooden slats, a hint of red below
    px(ui, v, 150.0, H - 10.0, 65.0, 10.0, PIT);
    for i in 0..5 {
        let x = 154.0 + i as f32 * 12.0;
        px(ui, v, x, H - 9.0, 5.0, 8.0, WOOD_DARK);
        px(ui, v, x, H - 9.0, 5.0, 1.5, WOOD_LIGHT);
    }
    px(ui, v, 150.0, H - 2.0, 65.0, 2.0, [120, 40, 34, 255]);
}

fn stone_wall(ui: &mut Ui, v: &View, a: [f32; 2], b: [f32; 2], r: f32) {
    // stacked side: two dark steps to the south give the curb its height, then body and top edge
    for s in [3.0f32, 1.6] {
        table::stroke(ui, v.p([a[0], a[1] + s]), v.p([b[0], b[1] + s]), v.r(r + 1.5 - s * 0.3), [34, 38, 46, 255]);
    }
    table::stroke(ui, v.p(a), v.p(b), v.r(r + 1.5), STONE_DARK);
    table::stroke(ui, v.p(a), v.p(b), v.r(r), STONE);
    let off = [-r * 0.32, -r * 0.32];
    table::stroke(ui, v.p([a[0] + off[0], a[1] + off[1]]), v.p([b[0] + off[0], b[1] + off[1]]), v.r(r * 0.45), STONE_LIGHT);
    // block joints along the run
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1.0);
    let n = [d[0] / len, d[1] / len];
    let perp = [-n[1], n[0]];
    let steps = (len / 17.0).floor() as i32;
    for i in 1..=steps {
        let t = i as f32 / (steps + 1) as f32;
        let c = [a[0] + d[0] * t, a[1] + d[1] * t];
        table::stroke(
            ui,
            v.p([c[0] - perp[0] * r * 0.8, c[1] - perp[1] * r * 0.8]),
            v.p([c[0] + perp[0] * r * 0.8, c[1] + perp[1] * r * 0.8]),
            v.r(0.9),
            STONE_JOINT,
        );
    }
    // round cap stones at the ends
    disc_t(ui, v, a, r, STONE);
    disc_t(ui, v, b, r, STONE);
    disc_t(ui, v, [a[0] - r * 0.3, a[1] - r * 0.3], r * 0.45, STONE_LIGHT);
    disc_t(ui, v, [b[0] - r * 0.3, b[1] - r * 0.3], r * 0.45, STONE_LIGHT);
}

fn draw_lantern(ui: &mut Ui, v: &View, game: &Game, pos: [f32; 2], r: f32, flash: f32) {
    let idx = (pos[0] * 3.0 + pos[1]) as i32;
    let flicker = 0.82 + 0.18 * (game.time * 7.0 + idx as f32 * 2.1).sin();
    let lit = flash > 0.0;
    let glow_c = if lit { FLASH } else { GLOW };
    let core_c = if lit { FLASH } else { GLOW_CORE };

    // ground shadow and a halo of spilled light
    ellipse(ui, v, [pos[0] + r * 0.18, pos[1] + r * 0.22], r * 1.3, r * 1.18, [12, 20, 18, 255]);
    ui.alpha = (0.08 + 0.14 * flicker) * if lit { 1.7 } else { 1.0 };
    disc_t(ui, v, pos, r * (1.3 + if lit { 0.3 } else { 0.0 }), glow_c);
    ui.alpha = 1.0;

    // dithered light pool on the ground: stepped checker rings, Susuki's dither pattern
    for gy in -6i32..=6 {
        for gx in -6i32..=6 {
            let p = [pos[0] + gx as f32 * r * 0.42, pos[1] + gy as f32 * r * 0.42];
            let d = ((p[0] - pos[0]).powi(2) + (p[1] - pos[1]).powi(2)).sqrt() / (r * 2.6);
            if d < 1.0 && (gx + gy).rem_euclid(2) == 0 {
                ui.alpha = (0.22 * (1.0 - d) * flicker) * if lit { 1.6 } else { 1.0 };
                let q = v.p(p);
                let s = v.r(3.0);
                ui.rect(q[0] - s * 0.5, q[1] - s * 0.5, s, s, glow_c);
            }
        }
    }
    ui.alpha = 1.0;
    // stacked slices: the lantern's side, five steps south, darkening downwards
    for s in (1..=5i32).rev() {
        let c = [LANTERN_STONE_D[0] - (5 - s) as u8 * 4, LANTERN_STONE_D[1] - (5 - s) as u8 * 4, LANTERN_STONE_D[2] - (5 - s) as u8 * 3, 255];
        disc_t(ui, v, [pos[0], pos[1] + s as f32 * 1.3], r * (0.9 + s as f32 * 0.018), c);
    }
    // stone base ring, then the cap
    disc_t(ui, v, pos, r, LANTERN_STONE_D);
    disc_t(ui, v, pos, r * 0.92, LANTERN_STONE);
    disc_t(ui, v, [pos[0] - r * 0.3, pos[1] - r * 0.34], r * 0.5, STONE_LIGHT);
    disc_t(ui, v, pos, r * 0.78, LANTERN_CAP);

    // the light chamber: a bright window with a lattice cross, warm even when idle
    disc_t(ui, v, pos, r * 0.6, glow_c);
    disc_t(ui, v, pos, r * 0.46, core_c);
    px(ui, v, pos[0] - r * 0.46, pos[1] - 1.0, r * 0.92, 2.0, LANTERN_STONE_D);
    px(ui, v, pos[0] - 1.0, pos[1] - r * 0.46, 2.0, r * 0.92, LANTERN_STONE_D);
    disc_t(ui, v, pos, r * 0.2, if lit { FLASH } else { core_c });

    // cap knob
    disc_t(ui, v, [pos[0], pos[1] - r * 0.08], r * 0.18, LANTERN_STONE_D);
    disc_t(ui, v, [pos[0] - r * 0.05, pos[1] - r * 0.14], r * 0.07, STONE_LIGHT);

    if lit {
        // hit feedback: an expanding ring, radiating sparks, and floating motes upward
        let grown = 1.0 - (flash / 0.35).clamp(0.0, 1.0);
        ui.alpha = 0.85 * (1.0 - grown * 0.6);
        for k in 0..16 {
            let a = k as f32 / 16.0 * std::f32::consts::TAU;
            let rr = r * (1.15 + grown * 0.9);
            let p = [pos[0] + a.cos() * rr, pos[1] + a.sin() * rr];
            let q = v.p(p);
            let s = v.r(3.0) * (1.0 - grown * 0.5);
            ui.rect(q[0] - s * 0.5, q[1] - s * 0.5, s.max(1.0), s.max(1.0), FLASH);
        }
        ui.alpha = 1.0;
        for k in 0..6 {
            let a = k as f32 / 6.0 * std::f32::consts::TAU + 0.4;
            let rr = r * (1.3 + grown * 1.5);
            let p = v.p([pos[0] + a.cos() * rr, pos[1] + a.sin() * rr]);
            sparkle(ui, p, v.r(7.0) * (1.0 - grown * 0.4), FLASH);
        }
        for k in 0..5 {
            let rise = grown * 26.0 + k as f32 * 3.0;
            let p = v.p([pos[0] + (hash(idx, 181 + k) - 0.5) * r, pos[1] - r * 0.5 - rise]);
            sparkle(ui, p, v.r(4.0), GLOW_CORE);
        }
    }
}

fn draw_flipper(ui: &mut Ui, v: &View, pivot: [f32; 2], tip: [f32; 2]) {
    // a wooden plank: stacked dark side steps, warm body, pale top edge, grain ticks and a rubber tip
    for s in [3.2f32, 1.7] {
        table::stroke(ui, v.p([pivot[0], pivot[1] + s]), v.p([tip[0], tip[1] + s]), v.r(FLIP_R + 1.2 - s * 0.35), [30, 20, 14, 255]);
    }
    table::stroke(ui, v.p(pivot), v.p(tip), v.r(FLIP_R + 1.2), WOOD_DARK);
    table::stroke(ui, v.p(pivot), v.p(tip), v.r(FLIP_R), WOOD);
    let d = [tip[0] - pivot[0], tip[1] - pivot[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1.0);
    let n = [-d[1] / len, d[0] / len];
    let up = if n[1] > 0.0 { [-n[0], -n[1]] } else { n };
    let off = [up[0] * FLIP_R * 0.45, up[1] * FLIP_R * 0.45];
    let a = [pivot[0] + off[0], pivot[1] + off[1]];
    let b = [tip[0] + off[0], tip[1] + off[1]];
    table::stroke(ui, v.p(a), v.p(b), v.r(FLIP_R * 0.4), WOOD_LIGHT);
    // grain ticks along the plank
    for k in 1..5 {
        let t = k as f32 / 5.0;
        let c = [pivot[0] + d[0] * t, pivot[1] + d[1] * t];
        disc_t(ui, v, c, 1.1, WOOD_GRAIN);
    }
    // red rubber band near the tip
    let rt = [pivot[0] + d[0] * 0.86, pivot[1] + d[1] * 0.86];
    disc_t(ui, v, rt, FLIP_R * 0.95, PAINT_RED);
    disc_t(ui, v, tip, FLIP_R * 0.8, PAINT_RED_D);
    disc_t(ui, v, [tip[0] - FLIP_R * 0.25, tip[1] - FLIP_R * 0.3], FLIP_R * 0.3, [220, 110, 84, 255]);
    // pivot shadow, brass bolt and its slot
    ellipse(ui, v, [pivot[0] + 2.0, pivot[1] + 3.0], FLIP_R * 1.15, FLIP_R * 1.0, [10, 16, 14, 255]);
    disc_t(ui, v, pivot, FLIP_R * 1.02, WOOD_DARK);
    disc_t(ui, v, pivot, FLIP_R * 0.72, BRASS);
    disc_t(ui, v, [pivot[0] - FLIP_R * 0.22, pivot[1] - FLIP_R * 0.26], FLIP_R * 0.28, [240, 210, 140, 255]);
    px(ui, v, pivot[0] - FLIP_R * 0.5, pivot[1] - 0.8, FLIP_R, 1.6, WOOD_DARK);
}

fn draw_plunger(ui: &mut Ui, v: &View, game: &Game) {
    // a wooden knob on a spring in the launch lane, pulled down while a ball waits
    let cx = (LANE_X + W) * 0.5;
    let floor = H - WALL_R - 2.0;
    let ready = game.state == State::Ready;
    let top = floor - if ready { 26.0 } else { 12.0 };
    // housing block
    px(ui, v, cx - 13.0, floor - 5.0, 26.0, 5.0, WOOD_DARK);
    px(ui, v, cx - 13.0, floor - 5.0, 26.0, 1.5, WOOD_LIGHT);
    // spring: zig-zag ticks between housing and knob
    let spring_top = top + 7.0;
    let spring_bot = floor - 5.0;
    let coils = ((spring_bot - spring_top) / 5.0).floor().max(1.0) as i32;
    for i in 0..coils {
        let y = spring_top + i as f32 * 5.0;
        let xo = if i % 2 == 0 { -5.0 } else { 5.0 };
        px(ui, v, cx + xo - 4.0, y, 8.0, 1.6, BRASS);
    }
    // knob: round wooden head with a pale top
    disc_t(ui, v, [cx, top + 4.0], 8.5, WOOD_DARK);
    disc_t(ui, v, [cx, top + 3.0], 7.0, PAINT_RED);
    disc_t(ui, v, [cx - 2.2, top + 0.6], 2.6, [230, 140, 110, 255]);
    px(ui, v, cx - 7.0, top + 4.0, 14.0, 1.6, WOOD_DARK);
    if ready {
        // pulsing hint ring around the knob
        let pulse = 0.5 + 0.5 * (game.time * 4.0).sin();
        ui.alpha = 0.35 + 0.4 * pulse;
        table::stroke(ui, v.p([cx - 13.0, top + 3.0]), v.p([cx + 13.0, top + 3.0]), v.r(1.4), GOLD);
        ui.alpha = 1.0;
    }
}

fn draw_ball(ui: &mut Ui, v: &View, game: &Game) {
    // trail of fading pearls behind a fast ball
    TRAIL.with(|t| {
        let mut trail = t.borrow_mut();
        let pos = game.ball.pos;
        let moved = trail.last().map(|p| (p[0] - pos[0]).powi(2) + (p[1] - pos[1]).powi(2)).unwrap_or(1e9);
        if moved > 36.0 * 36.0 || game.state == State::Ready {
            trail.clear();
        }
        if game.state == State::Playing && moved > 4.0 {
            trail.push(pos);
            if trail.len() > 12 {
                trail.remove(0);
            }
        }
        let speed = (game.ball.vel[0].powi(2) + game.ball.vel[1].powi(2)).sqrt();
        if game.state == State::Playing && speed > 140.0 {
            let n = trail.len();
            for (i, p) in trail.iter().enumerate() {
                let f = (i + 1) as f32 / (n + 1) as f32;
                ui.alpha = 0.28 * f;
                disc_t(ui, v, *p, BALL_R * (0.35 + 0.45 * f), [220, 214, 200, 255]);
            }
        }
        ui.alpha = 1.0;
    });

    let pos = game.ball.pos;
    // soft shadow, then the pearl: rim, body, rosy shade, shine and a tiny sparkle
    ellipse(ui, v, [pos[0] + 2.5, pos[1] + 3.5], BALL_R * 1.05, BALL_R * 0.9, [8, 12, 12, 255]);
    disc_t(ui, v, pos, BALL_R, PEARL_EDGE);
    disc_t(ui, v, pos, BALL_R * 0.86, PEARL);
    ellipse(ui, v, [pos[0] + BALL_R * 0.25, pos[1] + BALL_R * 0.45], BALL_R * 0.55, BALL_R * 0.4, PEARL_SHADE);
    // rim crescent on the dark side: the lowest stacked slice's shade
    ellipse(ui, v, [pos[0] + BALL_R * 0.15, pos[1] + BALL_R * 0.78], BALL_R * 0.62, BALL_R * 0.22, PEARL_EDGE);
    disc_t(ui, v, [pos[0] - BALL_R * 0.3, pos[1] - BALL_R * 0.34], BALL_R * 0.34, WHITE);
    disc_t(ui, v, [pos[0] - BALL_R * 0.42, pos[1] - BALL_R * 0.46], BALL_R * 0.14, WHITE);
    let sp = v.p([pos[0] + BALL_R * 0.55, pos[1] - BALL_R * 0.55]);
    sparkle(ui, sp, v.r(4.0), WHITE);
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

fn draw_overlays(ui: &mut Ui, v: &View, game: &Game) {
    match game.state {
        State::Ready => {
            let text = "SPACE OR R TO LAUNCH";
            let tw = ui::width(text, 1.0);
            let x = (ui.size[0] - tw) * 0.5;
            let y = ui.size[1] - v.oy * 0.5 - 34.0;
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

    fn draw_at(size: [f32; 2], game: &Game) -> Ui {
        let mut ui = Ui::default();
        ui.clear(size);
        draw(&mut ui, game);
        ui
    }

    #[test]
    fn the_picture_is_rich_and_survives_small_sizes() {
        TRAIL.with(|t| t.borrow_mut().clear());
        let mut game = Game::new();
        game.state = State::Playing;
        game.ball.pos = [160.0, 250.0];
        game.ball.vel = [300.0, -200.0];
        game.bumpers[1].flash = 0.3;
        let ui = draw_at([540.0, 900.0], &game);
        assert!(ui.quads.len() > 1500, "only {} quads: the picture is too plain", ui.quads.len());
        let mut colours = std::collections::HashSet::new();
        for q in &ui.quads {
            colours.insert(q.colour);
        }
        assert!(colours.len() > 60, "only {} distinct colours", colours.len());
        // small picture: nothing panics and the frame still fills in
        let small = draw_at([180.0, 320.0], &game);
        assert!(!small.quads.is_empty());
        let game_over = { let mut g = Game::new(); g.state = State::GameOver; g };
        assert!(!draw_at([540.0, 900.0], &game_over).quads.is_empty());
    }
}
