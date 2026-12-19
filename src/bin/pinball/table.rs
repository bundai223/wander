//! The pinball table in its own units: a fixed 360 x 640 playfield with an outer wall, a
//! right-hand launch lane, three bumpers and two flippers.
//!
//! Everything is plain data. `game` does the physics and `render` draws it. Keeping the
//! numbers here means the tests and the picture cannot drift apart.

use susuki::ui::Ui;

/// The playfield, in table units. One unit is roughly one picture px at the default size.
pub const W: f32 = 360.0;
pub const H: f32 = 640.0;

pub const BALL_R: f32 = 8.0;
pub const WALL_R: f32 = 6.0;
pub const FLIP_R: f32 = 7.0;
pub const FLIP_LEN: f32 = 72.0;

/// The launch lane's inner wall, measured from the table's left edge.
pub const LANE_X: f32 = W - 70.0;
/// The lane is open above this y, so the ball can leave it at the top.
pub const LANE_TOP: f32 = 120.0;
/// Where a new ball waits on the plunger.
pub const START: [f32; 2] = [W - 39.0, H - 20.0];

pub const GRAVITY: f32 = 900.0;
/// Fast enough to climb the lane and reach the deflector at the top.
pub const LAUNCH_SPEED: f32 = 1250.0;

/// Left and right flipper pivots, and the angles their arms rest at and swing to, in degrees.
pub const LEFT_PIVOT: [f32; 2] = [108.0, 516.0];
pub const RIGHT_PIVOT: [f32; 2] = [W - 108.0, 516.0];
pub const LEFT_REST: f32 = 30.0;
pub const LEFT_ACTIVE: f32 = -38.0;
pub const RIGHT_REST: f32 = 150.0;
pub const RIGHT_ACTIVE: f32 = 218.0;

/// A thick line segment the ball cannot pass. `r` is half its thickness.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub r: f32,
}

pub fn wall(a: [f32; 2], b: [f32; 2]) -> Wall {
    Wall { a, b, r: WALL_R }
}

/// The walls of the table, as capsules. Capsules and circles leave no seams for a ball to slip through.
pub fn walls() -> Vec<Wall> {
    vec![
        // outer box: left side, top and the launch lane's outer side
        wall([WALL_R, WALL_R], [WALL_R, H - 130.0]),
        wall([WALL_R, WALL_R], [W - WALL_R, WALL_R]),
        wall([W - WALL_R, WALL_R], [W - WALL_R, H - WALL_R]),
        // the divider between the lane and the playfield
        wall([LANE_X, LANE_TOP], [LANE_X, H - WALL_R]),
        // the floor of the launch lane
        wall([LANE_X, H - WALL_R], [W - WALL_R, H - WALL_R]),
        // a deflector that turns a launched ball out of the lane and into the playfield
        wall([W - 8.0, 120.0], [LANE_X + 2.0, 44.0]),
        // inner guides that carry a ball rolling down the left side back toward the middle
        wall([WALL_R, 210.0], [130.0, 270.0]),
        wall([WALL_R, 380.0], [95.0, 440.0]),
        // funnels down to the drain gap between them
        wall([WALL_R, H - 130.0], [150.0, H - 8.0]),
        wall([LANE_X, H - 130.0], [215.0, H - 8.0]),
    ]
}

#[derive(Clone, Copy, Debug)]
pub struct BumperSpec {
    pub pos: [f32; 2],
    pub r: f32,
}

pub fn bumpers() -> [BumperSpec; 3] {
    [BumperSpec { pos: [110.0, 175.0], r: 20.0 }, BumperSpec { pos: [250.0, 175.0], r: 20.0 }, BumperSpec { pos: [180.0, 300.0], r: 22.0 }]
}

/// Maps table units onto the picture, keeping the whole table in view and centred.
pub struct View {
    pub scale: f32,
    pub ox: f32,
    pub oy: f32,
}

impl View {
    pub fn new(size: [f32; 2]) -> View {
        let margin = 10.0;
        let scale = ((size[1] - 2.0 * margin) / H).min((size[0] - 2.0 * margin) / W).max(0.15);
        View { scale, ox: (size[0] - W * scale) * 0.5, oy: (size[1] - H * scale) * 0.5 }
    }

    pub fn p(&self, at: [f32; 2]) -> [f32; 2] {
        [self.ox + at[0] * self.scale, self.oy + at[1] * self.scale]
    }

    pub fn r(&self, v: f32) -> f32 {
        v * self.scale
    }
}

/// The nearest point on segment `a..b` to `p`, the distance to it, and how far along it lies (0..1).
pub fn closest(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> ([f32; 2], f32, f32) {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [p[0] - a[0], p[1] - a[1]];
    let den = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if den > 1e-9 { ((ap[0] * ab[0] + ap[1] * ab[1]) / den).clamp(0.0, 1.0) } else { 0.0 };
    let c = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    let d = [p[0] - c[0], p[1] - c[1]];
    ((c), (d[0] * d[0] + d[1] * d[1]).sqrt(), t)
}

/// Draw a filled circle with one `Ui` rectangle per picture row.
pub fn disc(ui: &mut Ui, centre: [f32; 2], radius: f32, colour: [u8; 4]) {
    let r = radius.max(0.5);
    let rows = (r * 2.0).ceil() as i32;
    for i in 0..rows {
        let dy = i as f32 + 0.5 - r;
        let half = (r * r - dy * dy).max(0.0).sqrt();
        if half > 0.0 {
            ui.rect(centre[0] - half, centre[1] + dy, half * 2.0, 1.0, colour);
        }
    }
}

/// Draw a thick segment with square stamps; enough for a pixel-art rail.
pub fn stroke(ui: &mut Ui, a: [f32; 2], b: [f32; 2], radius: f32, colour: [u8; 4]) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
    let r = radius.max(0.5);
    let steps = ((len / (r * 0.55)).ceil() as i32).max(1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        ui.rect(a[0] + d[0] * t - r, a[1] + d[1] * t - r, r * 2.0, r * 2.0, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lane_fits_a_ball_and_opens_at_the_top() {
        let lane_floor = H - WALL_R - BALL_R;
        assert!(START[1] <= lane_floor + 0.01, "the ball starts on the lane floor");
        let inner = LANE_X + WALL_R + BALL_R;
        let outer = (W - WALL_R) - WALL_R - BALL_R;
        assert!(inner < START[0] && START[0] < outer, "the start sits between the lane walls");
        assert!(LANE_TOP > BALL_R && LANE_TOP < H, "the lane opens below the top wall");
    }

    #[test]
    fn the_closest_point_is_on_the_segment() {
        let (c, d, t) = closest([0.0, 0.0], [10.0, 0.0], [5.0, 3.0]);
        assert_eq!(c, [5.0, 0.0]);
        assert!((d - 3.0).abs() < 1e-6);
        assert!((t - 0.5).abs() < 1e-6);
        let (c, _, t) = closest([0.0, 0.0], [10.0, 0.0], [-4.0, 0.0]);
        assert_eq!(c, [0.0, 0.0]);
        assert_eq!(t, 0.0);
    }
}
