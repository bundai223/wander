//! The rules and physics of the pinball prototype.
//!
//! State is integrated in small steps, so a fast ball cannot pass through a rail between two
//! frames. Every contact is a capsule or a circle: the ball is pushed out and its velocity is
//! reflected about the contact normal. Flippers add the velocity of their own swing, which is
//! what throws a resting ball back up the table.

use crate::table::{self, Wall, BALL_R, FLIP_LEN, FLIP_R, GRAVITY, H, LAUNCH_SPEED, W};

const WALL_E: f32 = 0.32;
const BUMPER_E: f32 = 0.55;
const BUMPER_KICK: f32 = 240.0;
const FLIP_E: f32 = 0.20;
const FLIP_UP: f32 = 24.0;
const FLIP_DOWN: f32 = 15.0;
const MAX_SPEED: f32 = 2400.0;
const SCORE_BUMPER: u32 = 100;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub launch: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Ready,
    Playing,
    GameOver,
}

#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub pos: [f32; 2],
    pub vel: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Flipper {
    pub pivot: [f32; 2],
    pub rest: f32,
    pub active: f32,
    pub angle: f32,
    pub omega: f32,
}

impl Flipper {
    pub fn tip(&self) -> [f32; 2] {
        let (s, c) = self.angle.sin_cos();
        [self.pivot[0] + c * FLIP_LEN, self.pivot[1] + s * FLIP_LEN]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Bumper {
    pub pos: [f32; 2],
    pub r: f32,
    pub flash: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Stats {
    pub launched: bool,
    pub bumper_hits: u32,
    pub flipper_bounces: u32,
    pub wall_bounces: u32,
    pub drains: u32,
    pub nudges: u32,
    pub escaped: u32,
    pub highest_y: f32,
    pub frames: u32,
}

impl Default for Stats {
    fn default() -> Stats {
        Stats {
            launched: false,
            bumper_hits: 0,
            flipper_bounces: 0,
            wall_bounces: 0,
            drains: 0,
            nudges: 0,
            escaped: 0,
            highest_y: H,
            frames: 0,
        }
    }
}

pub struct Game {
    pub ball: Ball,
    pub flippers: [Flipper; 2],
    pub bumpers: [Bumper; 3],
    pub walls: Vec<Wall>,
    pub score: u32,
    pub lives: u32,
    pub state: State,
    pub time: f32,
    pub stats: Stats,
    flipper_cd: f32,
    bumper_cd: [f32; 3],
    slow_time: f32,
    nudge_side: f32,
}

fn len(v: [f32; 2]) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

fn unit(v: [f32; 2]) -> [f32; 2] {
    let l = len(v);
    if l > 1e-6 {
        [v[0] / l, v[1] / l]
    } else {
        [0.0, -1.0]
    }
}

impl Game {
    pub fn new() -> Game {
        let bumpers = table::bumpers();
        Game {
            ball: Ball { pos: table::START, vel: [0.0, 0.0] },
            flippers: [
                Flipper { pivot: table::LEFT_PIVOT, rest: table::LEFT_REST.to_radians(), active: table::LEFT_ACTIVE.to_radians(), angle: table::LEFT_REST.to_radians(), omega: 0.0 },
                Flipper { pivot: table::RIGHT_PIVOT, rest: table::RIGHT_REST.to_radians(), active: table::RIGHT_ACTIVE.to_radians(), angle: table::RIGHT_REST.to_radians(), omega: 0.0 },
            ],
            bumpers: bumpers.map(|b| Bumper { pos: b.pos, r: b.r, flash: 0.0 }),
            walls: table::walls(),
            score: 0,
            lives: 3,
            state: State::Ready,
            time: 0.0,
            stats: Stats::default(),
            flipper_cd: 0.0,
            bumper_cd: [0.0; 3],
            slow_time: 0.0,
            nudge_side: 1.0,
        }
    }

    pub fn step(&mut self, input: Input, dt: f32) {
        let dt = dt.clamp(0.0, 1.0 / 30.0);
        self.time += dt;
        self.stats.frames = self.stats.frames.saturating_add(1);
        self.flipper_cd = (self.flipper_cd - dt).max(0.0);
        for (n, b) in self.bumpers.iter_mut().enumerate() {
            b.flash = (b.flash - dt).max(0.0);
            self.bumper_cd[n] = (self.bumper_cd[n] - dt).max(0.0);
        }
        match self.state {
            State::Ready => {
                self.move_flippers(input, dt, true);
                if input.launch {
                    self.launch();
                }
            }
            State::Playing => self.simulate(input, dt),
            State::GameOver => {
                self.move_flippers(input, dt, true);
                if input.launch {
                    *self = Game::new();
                }
            }
        }
    }

    fn launch(&mut self) {
        self.ball.pos = table::START;
        self.ball.vel = [0.0, -LAUNCH_SPEED];
        self.state = State::Playing;
        self.stats.launched = true;
        self.slow_time = 0.0;
    }

    fn simulate(&mut self, input: Input, dt: f32) {
        let speed = len(self.ball.vel);
        let steps = ((speed * dt / (BALL_R * 0.28)).ceil() as usize).clamp(1, 64);
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.move_flippers(input, h, false);
            self.ball.vel[1] += GRAVITY * h;
            self.ball.pos = [self.ball.pos[0] + self.ball.vel[0] * h, self.ball.pos[1] + self.ball.vel[1] * h];
            self.resolve();
            self.ball.vel[0] *= 0.9995;
            self.ball.vel[1] *= 0.9995;
            let cap = len(self.ball.vel);
            if cap > MAX_SPEED {
                self.ball.vel = [self.ball.vel[0] * MAX_SPEED / cap, self.ball.vel[1] * MAX_SPEED / cap];
            }
            self.stats.highest_y = self.stats.highest_y.min(self.ball.pos[1]);
            if !self.on_table() {
                self.stats.escaped += 1;
            }
            if self.drained() {
                self.drain();
                return;
            }
        }
        self.antistick(dt);
    }

    fn on_table(&self) -> bool {
        let p = self.ball.pos;
        let inside = p[0] > -BALL_R && p[0] < W + BALL_R && p[1] > -BALL_R;
        // below the bottom, only the drain gap is legal
        let gap = p[0] > 140.0 && p[0] < 225.0;
        inside && (p[1] < H + BALL_R || gap)
    }

    fn drained(&self) -> bool {
        let p = self.ball.pos;
        p[1] > H + BALL_R || (p[1] > H - BALL_R && p[0] > 152.0 && p[0] < 213.0)
    }

    fn drain(&mut self) {
        self.stats.drains += 1;
        self.lives = self.lives.saturating_sub(1);
        self.ball.pos = table::START;
        self.ball.vel = [0.0, 0.0];
        self.slow_time = 0.0;
        self.state = if self.lives == 0 { State::GameOver } else { State::Ready };
    }

    /// A ball that has been nearly still for too long on a rail gets a small nudge.
    fn antistick(&mut self, dt: f32) {
        if len(self.ball.vel) < 12.0 {
            self.slow_time += dt;
        } else {
            self.slow_time = 0.0;
        }
        if self.slow_time > 1.5 {
            self.slow_time = 0.0;
            self.nudge_side = -self.nudge_side;
            self.ball.vel = [120.0 * self.nudge_side, -260.0];
            self.stats.nudges += 1;
        }
    }

    fn move_flippers(&mut self, input: Input, dt: f32, idle: bool) {
        let wants = [input.left, input.right];
        for (n, f) in self.flippers.iter_mut().enumerate() {
            let target = if wants[n] && !idle { f.active } else { f.rest };
            let at_rest = (f.angle - f.rest).abs() < 1e-3;
            let speed = if wants[n] { FLIP_UP } else if !at_rest { FLIP_DOWN } else { 0.0 };
            let delta = (target - f.angle).clamp(-speed * dt, speed * dt);
            f.angle += delta;
            f.omega = if dt > 0.0 { delta / dt } else { 0.0 };
        }
    }

    fn resolve(&mut self) {
        for _ in 0..3 {
            self.hit_walls();
            self.hit_bumpers();
            self.hit_flippers();
        }
    }

    fn hit_walls(&mut self) {
        for wall in &self.walls {
            let (c, dist, _) = table::closest(wall.a, wall.b, self.ball.pos);
            let rr = BALL_R + wall.r;
            if dist >= rr {
                continue;
            }
            let n = unit([self.ball.pos[0] - c[0], self.ball.pos[1] - c[1]]);
            self.ball.pos = [self.ball.pos[0] + n[0] * (rr - dist), self.ball.pos[1] + n[1] * (rr - dist)];
            let vn = dot(self.ball.vel, n);
            if vn < 0.0 {
                self.ball.vel = [self.ball.vel[0] - n[0] * (1.0 + WALL_E) * vn, self.ball.vel[1] - n[1] * (1.0 + WALL_E) * vn];
                if vn < -40.0 {
                    self.stats.wall_bounces += 1;
                }
            }
        }
    }

    fn hit_bumpers(&mut self) {
        for i in 0..self.bumpers.len() {
            let b = self.bumpers[i];
            let d = [self.ball.pos[0] - b.pos[0], self.ball.pos[1] - b.pos[1]];
            let dist = len(d);
            let rr = BALL_R + b.r;
            if dist >= rr {
                continue;
            }
            let n = unit(d);
            self.ball.pos = [self.ball.pos[0] + n[0] * (rr - dist), self.ball.pos[1] + n[1] * (rr - dist)];
            let vn = dot(self.ball.vel, n);
            if vn < 0.0 {
                self.ball.vel = [self.ball.vel[0] - n[0] * (1.0 + BUMPER_E) * vn, self.ball.vel[1] - n[1] * (1.0 + BUMPER_E) * vn];
                self.ball.vel = [self.ball.vel[0] + n[0] * BUMPER_KICK, self.ball.vel[1] + n[1] * BUMPER_KICK];
            }
            if self.bumper_cd[i] <= 0.0 {
                self.bumper_cd[i] = 0.15;
                self.bumpers[i].flash = 0.35;
                self.score += SCORE_BUMPER;
                self.stats.bumper_hits += 1;
            }
        }
    }

    fn hit_flippers(&mut self) {
        for i in 0..self.flippers.len() {
            let f = self.flippers[i];
            let tip = f.tip();
            let (c, dist, _) = table::closest(f.pivot, tip, self.ball.pos);
            let rr = BALL_R + FLIP_R;
            if dist >= rr {
                continue;
            }
            let n = unit([self.ball.pos[0] - c[0], self.ball.pos[1] - c[1]]);
            self.ball.pos = [self.ball.pos[0] + n[0] * (rr - dist), self.ball.pos[1] + n[1] * (rr - dist)];
            let arm = [c[0] - f.pivot[0], c[1] - f.pivot[1]];
            let surface = [-arm[1] * f.omega, arm[0] * f.omega];
            let rel = [self.ball.vel[0] - surface[0], self.ball.vel[1] - surface[1]];
            let vn = dot(rel, n);
            if vn < 0.0 {
                let k = (1.0 + FLIP_E) * vn;
                self.ball.vel = [surface[0] + rel[0] - n[0] * k, surface[1] + rel[1] - n[1] * k];
                if f.omega.abs() > 2.0 && vn < -60.0 && self.flipper_cd <= 0.0 {
                    self.flipper_cd = 0.25;
                    self.stats.flipper_bounces += 1;
                }
            }
        }
    }

    /// A short line for the window title.
    pub fn status(&self) -> String {
        format!("score {} | ball {} of 3", self.score, 4 - self.lives.min(3))
    }

    /// A short line for the `--bench` report.
    pub fn summary(&self) -> String {
        format!(
            "score {}, {} bumper hits, {} flipper bounces, {} drain(s), {} nudge(s)",
            self.score, self.stats.bumper_hits, self.stats.flipper_bounces, self.stats.drains, self.stats.nudges
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::WALL_R;

    fn play(game: &mut Game, input: Input, frames: usize) {
        for _ in 0..frames {
            game.step(input, 1.0 / 60.0);
        }
    }

    #[test]
    fn the_plunger_sends_the_ball_up_the_lane() {
        let mut game = Game::new();
        assert_eq!(game.state, State::Ready);
        let start = game.ball.pos;
        game.step(Input { launch: true, ..Input::default() }, 1.0 / 60.0);
        assert_eq!(game.state, State::Playing);
        assert!(game.ball.vel[1] < 0.0, "the launch pushes the ball up");
        play(&mut game, Input::default(), 20);
        assert!(game.ball.pos[1] < start[1] - 100.0, "the ball climbs the lane");
    }

    #[test]
    fn gravity_pulls_a_flying_ball_down() {
        let mut game = Game::new();
        game.state = State::Playing;
        game.ball.pos = [180.0, 200.0];
        game.ball.vel = [0.0, 0.0];
        let before = game.ball.pos[1];
        play(&mut game, Input::default(), 10);
        assert!(game.ball.pos[1] > before, "the ball falls");
        assert!(game.ball.vel[1] > 0.0);
    }

    #[test]
    fn the_ball_bounces_off_a_wall() {
        let mut game = Game::new();
        game.state = State::Playing;
        game.ball.pos = [WALL_R + BALL_R + 10.0, 400.0];
        game.ball.vel = [-500.0, 0.0];
        play(&mut game, Input::default(), 10);
        assert!(game.ball.vel[0] > 0.0, "the left wall sends it back");
        assert!(game.ball.pos[0] >= WALL_R + BALL_R - 0.5, "it does not enter the wall");
    }

    #[test]
    fn a_fast_ball_cannot_tunnel_through_a_wall() {
        let mut game = Game::new();
        game.state = State::Playing;
        game.ball.pos = [W * 0.5, 400.0];
        game.ball.vel = [-MAX_SPEED, 0.0];
        for _ in 0..30 {
            game.step(Input::default(), 1.0 / 60.0);
            assert!(game.ball.pos[0] > WALL_R + BALL_R - 1.0, "the ball stayed on this side of the left wall");
        }
    }

    #[test]
    fn a_bumper_scores_and_kicks_the_ball_away() {
        let mut game = Game::new();
        game.state = State::Playing;
        let b = game.bumpers[0];
        game.ball.pos = [b.pos[0] + b.r + BALL_R - 2.0, b.pos[1]];
        game.ball.vel = [-300.0, 0.0];
        play(&mut game, Input::default(), 3);
        assert!(game.score >= SCORE_BUMPER, "the bumper scored");
        assert!(game.stats.bumper_hits >= 1);
        assert!(game.bumpers[0].flash > 0.0, "the bumper lights up");
        assert!(game.ball.vel[0] > 0.0, "the ball is thrown back out");
    }

    #[test]
    fn a_flipper_throws_a_falling_ball_back_up() {
        let mut game = Game::new();
        game.state = State::Playing;
        // just above the left flipper's resting arm, falling onto it
        let f = game.flippers[0];
        let tip = f.tip();
        game.ball.pos = [(f.pivot[0] + tip[0]) * 0.5, (f.pivot[1] + tip[1]) * 0.5 - BALL_R - FLIP_R - 2.0];
        game.ball.vel = [0.0, 260.0];
        play(&mut game, Input { left: true, ..Input::default() }, 8);
        assert!(game.stats.flipper_bounces >= 1, "the moving flipper counts as a bounce");
        assert!(game.ball.vel[1] < 0.0, "the ball is thrown upward");
    }

    #[test]
    fn a_drain_loses_a_ball_and_serves_another_until_game_over() {
        let mut game = Game::new();
        for ball in (1..=3).rev() {
            game.state = State::Playing;
            game.ball.pos = [180.0, H + BALL_R + 5.0];
            game.ball.vel = [0.0, 200.0];
            game.step(Input::default(), 1.0 / 60.0);
            assert_eq!(game.lives, ball - 1);
            let expected = if ball == 1 { State::GameOver } else { State::Ready };
            assert_eq!(game.state, expected);
            assert_eq!(game.stats.drains, 4 - ball);
        }
        // a fresh press starts a fresh game
        game.step(Input { launch: true, ..Input::default() }, 1.0 / 60.0);
        assert_eq!(game.state, State::Ready);
        assert_eq!(game.lives, 3);
        assert_eq!(game.score, 0);
    }
}
