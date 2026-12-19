//! Pinball: a minimal Susuki game. A fixed camera looks straight down at a table; launch the
//! ball, hit the bumpers and keep it off the drain with the flippers.
//!
//!   cargo run --release --bin pinball                                 play it
//!   cargo run --release --bin pinball -- --bench                      the stand-in player, off-screen
//!   cargo run --release --bin pinball -- --bench --size 540x900 --shot out/pinball.png
//!   cargo test --release                                              the physics and the table
//!
//! The table, its physics, the stand-in player and the picture live in `table.rs`, `game.rs`,
//! `autoplay.rs` and `render.rs`. The picture is pixel art drawn from `Ui` rectangles in a
//! night-shrine meadow theme matching Wander's art: stone curbs, glowing lantern bumpers,
//! wooden flipper planks and a pearl ball. It is render-only; physics is unchanged.

mod autoplay;
mod game;
mod render;
mod table;

use autoplay::Auto;
use game::{Game, Input};
use susuki::app::{self, Args, Ask, Keys, Play, Setup};
use susuki::assets::Assets;
use susuki::effects::Effects;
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
}

impl Play for Pinball {
    fn update(&mut self, _scene: &mut Scene, _assets: &Assets, keys: &Keys, _cam_angle: f32, dt: f32) {
        let input = Input { left: keys.mv[0] < -0.25, right: keys.mv[0] > 0.25, launch: keys.secondary };
        self.game.step(input, dt);
    }

    fn auto(&mut self, _scene: &mut Scene, _assets: &Assets, _cam_angle: f32, dt: f32) {
        self.auto.step(&mut self.game, dt);
    }

    fn done(&self) -> bool {
        self.auto.done(&self.game)
    }

    fn report(&self, cut: bool) -> bool {
        self.auto.report(&self.game, cut)
    }

    fn focus(&self) -> [f32; 2] {
        [table::W * 0.5, table::H * 0.5]
    }

    fn camera(&self) -> Option<([f32; 2], f32)> {
        Some(([table::W * 0.5, table::H * 0.5], 0.0))
    }

    fn fixed_camera(&self) -> bool {
        true
    }

    fn ui(&mut self, ui: &mut Ui, _input: &UiInput) -> Ask {
        render::draw(ui, &self.game);
        Ask::Nothing
    }

    fn status(&self) -> String {
        self.game.status()
    }

    fn stats(&self) -> String {
        self.game.summary()
    }
}

fn make(args: &Args, _assets: &Assets) -> Result<Setup, String> {
    if matches!(args.scene.as_deref(), Some(name) if name != "table") {
        return Err("unknown scene: there is only table".to_string());
    }
    let mut scene = Scene::new(Vec::new(), [table::W, table::H], None, Effects::default());
    scene.focus = [table::W * 0.5, table::H * 0.5];
    let play = Pinball { game: Game::new(), auto: Auto::new() };
    Ok(Setup { play: Some(Box::new(play)), keep_in: true, scale: 2.0, tilt: 90.0, ..Setup::new(scene) })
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
        assert_eq!(play.focus(), [table::W * 0.5, table::H * 0.5]);
        assert_eq!(play.camera(), Some(([table::W * 0.5, table::H * 0.5], 0.0)));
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
