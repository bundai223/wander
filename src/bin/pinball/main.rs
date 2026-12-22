//! Pinball: a minimal Susuki game. A fixed camera looks down at a tilted table in a night
//! meadow; launch the ball, hit the lantern bumpers and keep it off the drain with the flippers.
//!
//!   cargo run --release --bin pinball                                 play it
//!   cargo run --release --bin pinball -- --bench                      the stand-in player, off-screen
//!   cargo run --release --bin pinball -- --bench --size 800x450 --shot out/pinball.png
//!   cargo test --release                                              the physics and the table
//!
//! The table, its physics, the stand-in player and the scene live in `table.rs`, `game.rs`,
//! `autoplay.rs` and `render.rs`. The picture is a Susuki sprite-stack scene in a night-shrine
//! meadow theme matching Wander's art: stacked stone walls, glowing lantern bumpers, wooden
//! flippers and a pearl ball, lit by the lanterns. It is render-only; physics is unchanged.

mod autoplay;
mod game;
mod render;
#[allow(dead_code)]
mod table;

use autoplay::Auto;
use game::{Game, Input};
use susuki::app::{self, Args, Ask, Keys, Play, Setup};
use susuki::assets::Assets;
use susuki::scene::Scene;
use susuki::ui::{Ui, UiInput};

const ASSETS: &str = "assets";
const HELP: &str = "\
pinball [options]

  (no mode)         open a window: A/D or Left/Right work the flippers, Space or R launches, Esc quits
  --bench           a stand-in player launches, hits a bumper, flips and drains, then prints PASS/FAIL
";

struct Pinball {
    game: Game,
    auto: Auto,
    rig: render::Rig,
}

impl Play for Pinball {
    fn update(&mut self, scene: &mut Scene, _assets: &Assets, keys: &Keys, _cam_angle: f32, dt: f32) {
        let input = Input { left: keys.mv[0] < -0.25, right: keys.mv[0] > 0.25, launch: keys.secondary };
        self.game.step(input, dt);
        render::sync(scene, &self.game, &self.rig);
    }

    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        self.auto.step(&mut self.game, dt);
        render::sync(scene, &self.game, &self.rig);
    }

    fn done(&self) -> bool {
        self.auto.done(&self.game)
    }

    fn report(&self, cut: bool) -> bool {
        self.auto.report(&self.game, cut)
    }

    fn focus(&self) -> [f32; 2] {
        render::CENTER
    }

    fn camera(&self) -> Option<([f32; 2], f32)> {
        Some((render::CENTER, 0.0))
    }

    fn fixed_camera(&self) -> bool {
        true
    }

    fn ui(&mut self, ui: &mut Ui, _input: &UiInput) -> Ask {
        render::draw_ui(ui, &self.game);
        Ask::Nothing
    }

    fn status(&self) -> String {
        self.game.status()
    }

    fn stats(&self) -> String {
        self.game.summary()
    }
}

fn make(args: &Args, assets: &Assets) -> Result<Setup, String> {
    if matches!(args.scene.as_deref(), Some(name) if name != "table") {
        return Err("unknown scene: there is only table".to_string());
    }
    let (scene, rig) = render::build_scene(assets)?;
    let play = Pinball { game: Game::new(), auto: Auto::new(), rig };
    Ok(Setup { play: Some(Box::new(play)), keep_in: true, scale: 2.0, tilt: render::TILT, ..Setup::new(scene) })
}

fn main() {
    app::main_in(ASSETS, "Pinball", &format!("{HELP}{}", app::OPTIONS), &|_| false, &make);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::State;
    use std::path::Path;

    #[test]
    fn a_game_can_be_built_in_a_fixed_camera_scene() {
        let args = app::parse(vec!["--bench".to_string()].into_iter(), "").unwrap();
        let assets = susuki::assets::load(Path::new(ASSETS), Some(Path::new("assets/sprites"))).unwrap();
        let setup = make(&args, &assets).unwrap();
        let play = setup.play.expect("pinball has a game");
        assert!(play.fixed_camera());
        assert_eq!(play.focus(), render::CENTER);
        assert_eq!(play.camera(), Some((render::CENTER, 0.0)));
        assert_eq!(setup.scene.world, render::WORLD);
        assert_eq!(setup.tilt, render::TILT);
        assert!(!play.done());
    }

    #[test]
    fn the_state_starts_ready_and_launches_with_the_plunger() {
        let mut game = Game::new();
        assert_eq!(game.state, State::Ready);
        game.step(Input { launch: true, ..Input::default() }, 1.0 / 60.0);
        assert_eq!(game.state, State::Playing);
    }
}
