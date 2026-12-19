//! The stand-in player for `--bench`: launch the ball, time a flipper, then let it drain,
//! checking that the table behaves as it should.

use crate::game::{Game, Input, State};

pub struct Auto {
    frame: usize,
    launch_at: usize,
}

impl Auto {
    pub fn new() -> Auto {
        Auto { frame: 0, launch_at: 4 }
    }

    pub fn step(&mut self, game: &mut Game, dt: f32) {
        self.frame += 1;
        let mut input = Input::default();
        match game.state {
            State::Ready => input.launch = self.frame >= self.launch_at,
            State::GameOver => input.launch = true,
            State::Playing => {
                // Swing both flippers while the ball is falling onto them, until the first
                // bounce has been shown; after that let it drain so the refill is shown too.
                let p = game.ball.pos;
                let falling = game.ball.vel[1] > -40.0;
                let low = p[1] > 470.0 && p[1] < 566.0;
                let in_play = p[0] < 286.0;
                let want = game.stats.flipper_bounces == 0 && in_play && low && falling;
                input.left = want;
                input.right = want;
            }
        }
        game.step(input, dt);
    }

    pub fn done(&self, game: &Game) -> bool {
        let shown = game.stats.launched && game.stats.bumper_hits >= 1 && game.stats.flipper_bounces >= 1 && game.stats.drains >= 1;
        shown || self.frame > 2400
    }

    pub fn report(&self, game: &Game, cut: bool) -> bool {
        let s = &game.stats;
        let mut ok = true;
        let mut check = |name: &str, pass: bool, detail: String| {
            println!("{}  {name}: {detail}", if pass { "PASS" } else { "FAIL" });
            ok &= pass;
        };
        check("the plunger launched the ball up the lane", s.launched && s.highest_y < 170.0, format!("highest point y {:.0}", s.highest_y));
        check("a bumper was hit and scored", s.bumper_hits >= 1 && game.score >= 100, format!("{} hits, score {}", s.bumper_hits, game.score));
        check("a flipper bounced the ball back", s.flipper_bounces >= 1, format!("{} bounce(s)", s.flipper_bounces));
        check("the ball drained and another was served", s.drains >= 1, format!("{} drain(s), {} left", s.drains, game.lives));
        check("the ball never tunnelled off the table", s.escaped == 0, format!("{} escape(s)", s.escaped));
        println!("game: {}", game.summary());
        if !cut {
            check("the run reached the table's checks", self.done(game), format!("{} frames", self.frame));
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stand_in_player_finishes_the_checks() {
        let mut game = Game::new();
        let mut auto = Auto::new();
        let mut frames = 0;
        while !auto.done(&game) && frames < 2600 {
            auto.step(&mut game, 1.0 / 60.0);
            frames += 1;
        }
        assert!(auto.done(&game), "the stand-in player did not reach the checks in {frames} frames");
        assert!(auto.report(&game, false));
    }
}

