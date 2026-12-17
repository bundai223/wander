//! The stand-in player for `--bench`: it walks the same keys a person does and checks what happened.

use crate::game::{Game, BODY, RADIUS, REACH};
use crate::world::dist;
use susuki::app::Keys;
use susuki::scene::Scene;

pub struct Pilot {
    frame: usize,
    /// The frame each place was found in, and its name.
    log: Vec<(usize, &'static str)>,
    seen: Vec<bool>,
    /// Where the camera is pointed at the start and how far it got from there.
    start: [f32; 2],
    travel: f32,
    path: f32,
    last: [f32; 2],
    /// The deepest the walker ever was in something solid, in px.
    deepest: f32,
    /// Seconds without getting nearer to a place, and the nearest it got.
    stuck: f32,
    best: f32,
}

impl Pilot {
    pub fn new(start: [f32; 2], sites: usize) -> Pilot {
        Pilot { frame: 0, log: Vec::new(), seen: vec![false; sites], start, travel: 0.0, path: 0.0, last: start, deepest: 0.0, stuck: 0.0, best: f32::MAX }
    }

    fn keys(&mut self, game: &Game, dt: f32) -> Keys {
        let mut keys = Keys::default();
        let Some(n) = game.nearest() else { return keys };
        let at = game.sites[n].pos;
        let d = dist(at, game.pos);
        if d < REACH - 6.0 {
            (self.stuck, self.best) = (0.0, f32::MAX);
            return keys;
        }
        self.stuck = if d < self.best - 0.2 { 0.0 } else { self.stuck + dt };
        self.best = self.best.min(d);
        let to = [(at[0] - game.pos[0]) / d, (at[1] - game.pos[1]) / d];
        keys.mv = if self.stuck > 0.3 { [to[0] * 0.4 - to[1], to[1] * 0.4 + to[0]] } else { to };
        if self.stuck > 1.1 {
            (self.stuck, self.best) = (0.0, d);
        }
        keys
    }

    pub fn step(&mut self, game: &mut Game, scene: &mut Scene, cam_angle: f32, dt: f32) {
        self.frame += 1;
        let before = game.found;
        let keys = self.keys(game, dt);
        game.update(scene, &keys, cam_angle, dt);
        if game.found > before {
            if let Some(n) = (0..game.sites.len()).find(|&n| game.sites[n].found && !self.seen[n]) {
                self.seen[n] = true;
                self.log.push((self.frame, game.sites[n].name));
            }
        }
        self.deepest = self.deepest.max(game.world.depth(game.pos, RADIUS, BODY));
        self.travel = self.travel.max(dist(self.start, game.pos));
        self.path += dist(self.last, game.pos);
        self.last = game.pos;
    }

    pub fn done(&self, game: &Game) -> bool {
        game.finished()
    }

    /// Prints what happened; false when a check fails. `--frames` cuts the run short and is not judged on its end.
    pub fn report(&self, game: &Game, cut: bool) -> bool {
        for (f, name) in &self.log {
            println!("frame {f}: found {name}");
        }
        println!("camera target: {:.0} px from the start, {:.0} px walked", self.travel, self.path);
        let mut ok = true;
        let mut check = |name: &str, pass: bool, detail: String| {
            println!("{}  {name}: {detail}", if pass { "PASS" } else { "FAIL" });
            ok &= pass;
        };
        check("the walker is never inside anything solid", self.deepest < 0.05, format!("deepest {:.4} px", self.deepest));
        check("the camera target follows the walker", self.travel > 400.0, format!("{:.0} px from the start", self.travel));
        check("every place was found once", self.log.len() == game.sites.len(), format!("{} of {} found", self.log.len(), game.sites.len()));
        if !cut {
            check("the walk finishes after the last place", game.finished(), format!("{:.1} s since the last find", game.after));
        }
        ok
    }
}
