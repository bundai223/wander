//! Draws the table, ball, flippers and HUD into the engine's UI layer.
//!
//! The picture is built from `Ui` rectangles: the table is drawn in its own units through
//! `View`, so it stays centred and whole at any picture size. Nothing here affects physics.

use crate::game::{Game, State};
use crate::table::{self, View, BALL_R, FLIP_R, H, LANE_X, W, WALL_R};
use susuki::ui::{self, Ui, DIM, GOLD, WHITE};

const ROOM: [u8; 4] = [10, 12, 20, 255];
const TABLE: [u8; 4] = [24, 28, 42, 255];
const TABLE_EDGE: [u8; 4] = [46, 52, 74, 255];
const RAIL: [u8; 4] = [196, 200, 218, 255];
const RAIL_DARK: [u8; 4] = [110, 116, 138, 255];
const BUMPER_BASE: [u8; 4] = [48, 96, 156, 255];
const BUMPER_RIM: [u8; 4] = [96, 178, 236, 255];
const BUMPER_CORE: [u8; 4] = [18, 32, 54, 255];
const FLASH: [u8; 4] = [255, 250, 214, 255];
const BALL: [u8; 4] = [236, 240, 248, 255];
const BALL_EDGE: [u8; 4] = [128, 138, 160, 255];
const BALL_SHINE: [u8; 4] = [255, 255, 255, 255];
const FLIPPER: [u8; 4] = [238, 132, 74, 255];
const FLIPPER_EDGE: [u8; 4] = [160, 70, 38, 255];
const PLUNGER: [u8; 4] = [214, 178, 96, 255];

pub fn draw(ui: &mut Ui, game: &Game) {
    let v = View::new(ui.size);
    ui.rect(0.0, 0.0, ui.size[0], ui.size[1], ROOM);

    let corner = v.p([0.0, 0.0]);
    ui.rect(corner[0] - 2.0, corner[1] - 2.0, v.r(W) + 4.0, v.r(H) + 4.0, TABLE_EDGE);
    ui.rect(corner[0], corner[1], v.r(W), v.r(H), TABLE);

    // a faint centre line, so the descending ball has something to read against
    let mid = v.p([LANE_X * 0.5, H * 0.5]);
    ui.rect(mid[0] - 0.5, corner[1], 1.0, v.r(H), [30, 36, 54, 255]);

    draw_lane(ui, &v);
    for wall in &game.walls {
        table::stroke(ui, v.p(wall.a), v.p(wall.b), v.r(wall.r), RAIL_DARK);
    }
    for wall in &game.walls {
        table::stroke(ui, v.p(wall.a), v.p(wall.b), v.r(wall.r * 0.6), RAIL);
    }

    for b in &game.bumpers {
        let c = v.p(b.pos);
        let r = v.r(b.r);
        let rim = if b.flash > 0.0 { FLASH } else { BUMPER_RIM };
        table::disc(ui, c, r, BUMPER_BASE);
        table::disc(ui, c, r * 0.82, rim);
        table::disc(ui, c, r * 0.56, BUMPER_BASE);
        table::disc(ui, c, r * 0.34, if b.flash > 0.0 { FLASH } else { BUMPER_CORE });
    }

    for f in &game.flippers {
        let pivot = v.p(f.pivot);
        let tip = v.p(f.tip());
        table::stroke(ui, pivot, tip, v.r(FLIP_R), FLIPPER_EDGE);
        table::stroke(ui, pivot, tip, v.r(FLIP_R * 0.62), FLIPPER);
        table::disc(ui, pivot, v.r(FLIP_R * 1.05), FLIPPER_EDGE);
        table::disc(ui, pivot, v.r(FLIP_R * 0.45), RAIL);
    }

    draw_plunger(ui, &v, game);

    let ball = v.p(game.ball.pos);
    table::disc(ui, ball, v.r(BALL_R), BALL_EDGE);
    table::disc(ui, ball, v.r(BALL_R) * 0.84, BALL);
    table::disc(ui, [ball[0] - v.r(BALL_R) * 0.28, ball[1] - v.r(BALL_R) * 0.3], v.r(BALL_R) * 0.28, BALL_SHINE);

    hud(ui, game);

    match game.state {
        State::Ready => {
            let text = "SPACE OR R TO LAUNCH";
            ui.centred(ui.size[1] - v.oy * 0.5 - 30.0, 1.0, GOLD, text);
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

fn draw_lane(ui: &mut Ui, v: &View) {
    let a = v.p([LANE_X + WALL_R, table::LANE_TOP]);
    let b = v.p([W - WALL_R, table::LANE_TOP]);
    ui.rect(a[0], a[1], b[0] - a[0], 2.0, [40, 48, 70, 255]);
}

fn draw_plunger(ui: &mut Ui, v: &View, game: &Game) {
    let lane_centre = (LANE_X + WALL_R + W - WALL_R) * 0.5;
    let base = v.p([lane_centre, H - WALL_R - 2.0]);
    let width = v.r(22.0);
    let height = v.r(if game.state == State::Ready { 8.0 } else { 16.0 });
    ui.rect(base[0] - width * 0.5, base[1] - height, width, height, PLUNGER);
    ui.rect(base[0] - width * 0.5, base[1] - height, width, 2.0, RAIL);
}

fn hud(ui: &mut Ui, game: &Game) {
    let score = format!("SCORE {:06}", game.score);
    ui.label(12.0, 12.0, 2.0, WHITE, &score);
    let balls = format!("BALL {} / 3", 4 - game.lives.clamp(0, 3));
    let w = ui::width(&balls, 2.0);
    ui.label(ui.size[0] - w - 12.0, 12.0, 2.0, DIM, &balls);
}
