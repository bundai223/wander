//! What is drawn over the picture: how many places were found, a mark toward the next one, and the menus.

use crate::game::Game;
use susuki::app::Ask;
use susuki::ui::{self, Did, Menu, Ui, UiInput, DIM, GOLD, INK, WHITE};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen {
    Title,
    Playing,
    Paused,
}

const MARK: [&str; 5] = ["..#..", ".###.", "#####", ".###.", "..#.."];

pub struct Hud {
    pub screen: Screen,
    menu: Menu,
}

fn menu(screen: Screen) -> Menu {
    match screen {
        Screen::Title => Menu::list("WANDER", &["Begin", "Quit"]),
        Screen::Playing => Menu::list("", &[]),
        Screen::Paused => Menu::list("PAUSED", &["Resume", "Start again", "Quit"]),
    }
}

impl Hud {
    pub fn new(screen: Screen) -> Hud {
        Hud { screen, menu: menu(screen) }
    }

    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.menu = menu(screen);
    }

    pub fn draw(&mut self, ui: &mut Ui, input: &UiInput, game: &Game) -> Ask {
        let was = self.screen;
        match (self.screen, input.back) {
            (Screen::Playing, true) => self.go(Screen::Paused),
            (Screen::Paused, true) => self.go(Screen::Playing),
            _ => {}
        }
        if self.screen == Screen::Playing {
            self.state(ui, game);
            return Ask::Nothing;
        }

        let h = ui.size[1];
        ui.dim(if self.screen == Screen::Title { 0.3 } else { 0.5 });
        let input = if was == self.screen { *input } else { UiInput { dt: input.dt, ..UiInput::default() } };
        let did = self.menu.step(&input, ui.size);
        self.menu.draw(ui);
        let line = match self.screen {
            Screen::Title => "Wander the meadow and find its four places.",
            Screen::Paused => "Take your time; there is no clock here.",
            Screen::Playing => "",
        };
        ui.centred((h * 0.64).round(), 1.0, WHITE, line);
        if self.screen != Screen::Playing {
            self.keys(ui, h - 34.0);
        }
        match did {
            Some(Did::Took(n)) => match self.menu.name(n) {
                "Quit" => Ask::Quit,
                "Begin" | "Resume" => {
                    self.go(Screen::Playing);
                    Ask::Nothing
                }
                _ => Ask::Restart,
            },
            _ => Ask::Nothing,
        }
    }

    fn keys(&self, ui: &mut Ui, y: f32) {
        let set: [(&[&str], &str); 2] = [(&["W", "A", "S", "D"], "walk"), (&["Esc"], "pause")];
        let wide = |p: &(&[&str], &str)| p.0.iter().map(|k| ui::key_width(k) + 1.0).sum::<f32>() + 3.0 + ui::width(p.1, 1.0);
        let mut x = ((ui.size[0] - set.iter().map(wide).sum::<f32>() - 28.0) * 0.5).floor();
        for part in &set {
            let end = x + wide(part);
            for k in part.0 {
                x += ui.key(x, y, k) + 1.0;
            }
            ui.label(x + 3.0, y + 2.0, 1.0, DIM, part.1);
            x = end + 14.0;
        }
    }

    fn state(&mut self, ui: &mut Ui, game: &Game) {
        let n = game.sites.len();
        ui.rect(5.0, 5.0, n as f32 * 10.0 + 58.0, 13.0, [12, 12, 18, 150]);
        for (i, site) in game.sites.iter().enumerate() {
            let x = 7.0 + i as f32 * 10.0;
            ui.icon(x, 7.0, if site.found { WHITE } else { [112, 110, 116, 255] }, &MARK);
        }
        ui.label(7.0 + n as f32 * 10.0 + 4.0, 8.0, 1.0, WHITE, &format!("places {}/{}", game.found, n));

        if game.found == n {
            let text = "All four places found. Keep wandering.";
            let x = (ui.size[0] - ui::width(text, 1.0)) * 0.5;
            ui.label(x, 10.0, 1.0, GOLD, text);
            return;
        }
        let Some(next) = game.nearest() else { return };
        let p = ui.over(game.sites[next].pos, 12.0);
        let at = [p[0].clamp(14.0, ui.size[0] - 14.0), p[1].clamp(26.0, ui.size[1] - 14.0)];
        if at != p {
            for (d, colour) in [(1.0, INK), (0.0, GOLD)] {
                ui.icon(at[0] - 2.0 + d, at[1] - 2.0 + d, colour, &MARK);
            }
        }
    }
}
