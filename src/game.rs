//! The rules of Wander: walk the meadow, find its four places, and let the camera keep up.

use crate::world::{self, dist, START};
use susuki::app::Keys;
use susuki::assets::Assets;
use susuki::collide::World;
use susuki::effects::Burst;
use susuki::scene::{facing, screen_to_world, Light, Motion, Object, Pusher, Scene};

/// How near a place is before it counts as found, in px.
pub const REACH: f32 = 62.0;
const SPEED: f32 = 80.0;
pub const RADIUS: f32 = 6.0;
pub const BODY: [f32; 2] = [0.0, 30.0];
const DAY: f32 = 0.72;
const AFTER: f32 = 1.5;

pub struct Site {
    pub pos: [f32; 2],
    pub name: &'static str,
    object: usize,
    found_paint: usize,
    pub found: bool,
}

pub struct Game {
    pub world: World,
    pub pos: [f32; 2],
    facing: [f32; 2],
    pub walking: bool,
    pub sites: Vec<Site>,
    pub found: usize,
    pub clock: f32,
    /// Seconds since the last place was found.
    pub after: f32,
    hold_day: Option<f32>,
    body: usize,
    looks: [usize; 2],
    spark: Option<usize>,
}

impl Game {
    pub fn new(assets: &Assets, hold_day: Option<f32>) -> Result<(Game, Scene), String> {
        let (mut scene, world, objects) = world::build(assets, 11)?;
        let find = |id: &str| assets.def(id).ok_or_else(|| format!("no object called {id} in the assets"));
        let looks = [find("lamplighter-idle")?, find("lamplighter-run")?];
        let pos = world.push_out(START, RADIUS, BODY);
        let body = scene.objects.len();
        scene.objects.push(Object { def: looks[0], paint: 0, pos, turn: 0.0, alt: 0.0, phase: 0.0, motion: Motion::Free, sway: None, flash: 0.0, solid: None, scale: 1.0 });
        let sites = world::SITES.iter().zip(objects).map(|(&(at, name, _, _, found_paint), object)| Site { pos: at, name, object, found_paint, found: false }).collect();
        let spark = assets.sprites.sheet("spark");
        let game = Game { world, pos, facing: [0.0, -1.0], walking: false, sites, found: 0, clock: 0.0, after: 0.0, hold_day, body, looks, spark };
        game.show(&mut scene);
        scene.update(0.0);
        Ok((game, scene))
    }

    /// The nearest place that has not been found yet.
    pub fn nearest(&self) -> Option<usize> {
        let far = |n: &usize| dist(self.sites[*n].pos, self.pos);
        (0..self.sites.len()).filter(|&n| !self.sites[n].found).min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// A short while after the last place is found, the stand-in player is through.
    pub fn finished(&self) -> bool {
        self.found == self.sites.len() && self.after > AFTER
    }

    pub fn update(&mut self, scene: &mut Scene, keys: &Keys, cam_angle: f32, dt: f32) {
        self.clock += dt;
        if self.found == self.sites.len() {
            self.after += dt;
        }
        self.walking = false;
        let long = (keys.mv[0].powi(2) + keys.mv[1].powi(2)).sqrt();
        if long > 0.1 {
            let d = screen_to_world([keys.mv[0] / long, keys.mv[1] / long], cam_angle);
            let step = SPEED * long.min(1.0) * dt;
            self.pos = self.world.move_circle(self.pos, [d[0] * step, d[1] * step], RADIUS, BODY).pos;
            self.facing = d;
            self.walking = true;
        }
        for site in &mut self.sites {
            if site.found || dist(site.pos, self.pos) > REACH {
                continue;
            }
            site.found = true;
            self.found += 1;
            let d = dist(site.pos, self.pos).max(0.01);
            self.facing = [(site.pos[0] - self.pos[0]) / d, (site.pos[1] - self.pos[1]) / d];
            if let Some(spark) = self.spark {
                let shape = Burst { speed: [4.0, 22.0], up: [14.0, 46.0], gravity: 12.0, life: [0.6, 1.3], scatter: 4.0, ..scene.effects.preset(spark) };
                scene.effects.burst_with(spark, site.pos, 26.0, 14, &shape);
            }
        }
        self.show(scene);
    }

    fn show(&self, scene: &mut Scene) {
        // Setting the day every frame also keeps a restarted game out of the old scene's time of day.
        scene.day = Some(self.hold_day.unwrap_or(DAY));
        scene.day_secs = 0.0;
        let dark = scene.sky().map_or(1.0, |s| s.dark).max(0.2);

        let body = &mut scene.objects[self.body];
        body.def = self.looks[self.walking as usize];
        body.pos = self.pos;
        body.turn = facing(self.facing);
        scene.pushers.clear();
        scene.pushers.push(Pusher { pos: self.pos, radius: 26.0, strength: 1.2 });

        scene.lights.clear();
        scene.lights.push(Light { pos: self.pos, radius: 58.0, colour: [1.0, 0.84, 0.62], strength: 0.5 / dark });
        for site in &self.sites {
            if !site.found {
                continue;
            }
            scene.objects[site.object].paint = site.found_paint;
            scene.lights.push(Light { pos: site.pos, radius: 160.0, colour: [1.25, 1.0, 0.7], strength: 1.0 / dark });
        }
    }
}
