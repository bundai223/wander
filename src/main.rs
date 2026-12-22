//! Wander: a small exploration game. Walk a meadow, find its four places, and watch the camera follow you.
//!
//!   cargo run --release                                      play it
//!   cargo run --release -- --bench                           the stand-in player finds all four, off-screen
//!   cargo run --release -- --bench --shot out/wander.png --shot-scale 2
//!   cargo test --release                                     the walk and the pause menu
//!
//! `world.rs` plants the meadow, `game.rs` has the rules, `hud.rs` the screens, `pilot.rs` the stand-in player.
//! The art is borrowed from Lamplighter. To rebuild the assets, from the repository's root:
//!   node tools/export.js --out assets art/field-objects.html \
//!     art/lantern-out.html art/lamplighter.html art/pinball-objects.html
//!   node tools/make-sprites.js

mod game;
mod hud;
mod pilot;
mod world;

use game::Game;
use hud::{Hud, Screen};
use pilot::Pilot;
use susuki::app::{self, Args, Ask, Keys, Play, Setup};
use susuki::assets::Assets;
use susuki::scene::Scene;
use susuki::ui::{Ui, UiInput};

const ASSETS: &str = "assets";
const HELP: &str = "\
wander [options]

  (no mode)         open a window: WASD or arrows walk, Esc pauses
  --scene NAME      meadow (default): find the four places. With --bench a stand-in player finds them all
  --ui NAME         here: title, pause
";

struct Wander {
    game: Game,
    hud: Hud,
    pilot: Pilot,
}

impl Play for Wander {
    fn update(&mut self, scene: &mut Scene, _assets: &Assets, keys: &Keys, cam_angle: f32, dt: f32) {
        if self.hud.screen != Screen::Title {
            self.game.update(scene, keys, cam_angle, dt);
        }
    }

    fn auto(&mut self, scene: &mut Scene, _assets: &Assets, cam_angle: f32, dt: f32) {
        self.pilot.step(&mut self.game, scene, cam_angle, dt);
    }

    fn done(&self) -> bool {
        self.pilot.done(&self.game)
    }

    fn report(&self, cut: bool) -> bool {
        self.pilot.report(&self.game, cut)
    }

    /// The engine glides the camera after this point every frame.
    fn focus(&self) -> [f32; 2] {
        self.game.pos
    }

    fn ui(&mut self, ui: &mut Ui, input: &UiInput) -> Ask {
        self.hud.draw(ui, input, &self.game)
    }

    fn has_menu(&self) -> bool {
        true
    }

    /// No camera keys: walking turns the player, and the camera follows.
    fn fixed_camera(&self) -> bool {
        true
    }

    fn paused(&self) -> bool {
        self.hud.screen == Screen::Paused
    }

    fn status(&self) -> String {
        format!("places {}/{}", self.game.found, self.game.sites.len())
    }

    fn stats(&self) -> String {
        format!("{} places found, {} solid shapes", self.game.found, self.game.world.colliders.len())
    }
}

fn first_screen(args: &Args) -> Screen {
    static PLAYED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let again = PLAYED.swap(true, std::sync::atomic::Ordering::Relaxed);
    match args.ui.as_deref() {
        _ if again => Screen::Playing,
        Some("title") => Screen::Title,
        Some("pause") => Screen::Paused,
        _ if args.bench || args.script => Screen::Playing,
        _ => Screen::Title,
    }
}

fn play(args: &Args, assets: &Assets) -> Result<(Wander, Scene), String> {
    if args.scene.as_deref().unwrap_or("meadow") != "meadow" {
        return Err("unknown scene: there is only meadow".to_string());
    }
    let (game, scene) = Game::new(assets, args.day)?;
    let pilot = Pilot::new(game.pos, game.sites.len());
    Ok((Wander { game, hud: Hud::new(first_screen(args)), pilot }, scene))
}

fn make(args: &Args, assets: &Assets) -> Result<Setup, String> {
    let (play, scene) = play(args, assets)?;
    Ok(Setup { play: Some(Box::new(play)), keep_in: true, scale: 3.0, tilt: 30.0, ..Setup::new(scene) })
}

fn main() {
    app::main_in(ASSETS, "Wander", &format!("{HELP}{}", app::OPTIONS), &|_| false, &make);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const DT: f32 = 1.0 / 60.0;

    fn start() -> (Wander, Scene, Assets) {
        let args = app::parse(vec!["--bench".to_string()].into_iter(), "").unwrap();
        let assets = susuki::assets::load(Path::new(ASSETS), Some(Path::new("assets/sprites"))).unwrap();
        let (play, scene) = play(&args, &assets).unwrap();
        (play, scene, assets)
    }

    #[test]
    fn the_walk_finds_every_place() {
        let (mut p, mut scene, assets) = start();
        let start = p.game.pos;
        for _ in 0..3000 {
            p.auto(&mut scene, &assets, 0.0, DT);
            if p.done() {
                break;
            }
        }
        let here = p.focus();
        let moved = ((here[0] - start[0]).powi(2) + (here[1] - start[1]).powi(2)).sqrt();
        assert_eq!(p.game.found, p.game.sites.len());
        assert!(p.done());
        assert!(moved > 400.0, "the camera target moved {moved:.0} px");
    }

    #[test]
    fn escape_pauses_and_resumes() {
        let (mut p, mut scene, assets) = start();
        let back = UiInput { back: true, ..UiInput::default() };
        let mut ui = Ui::default();
        ui.clear([533.0, 300.0]);
        p.ui(&mut ui, &back);
        assert!(p.paused());
        let at = p.game.clock;
        for _ in 0..30 {
            if !p.paused() {
                p.update(&mut scene, &assets, &Keys::default(), 0.0, DT);
            }
        }
        assert_eq!(p.game.clock, at);
        p.ui(&mut ui, &back);
        assert!(!p.paused());
    }
}
