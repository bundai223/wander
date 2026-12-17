//! The world for Wander: a meadow with four places to find. Everything is placed by rule from a seed.

use std::f32::consts::TAU;
use susuki::assets::Assets;
use susuki::collide::{Collider, Shape, World};
use susuki::effects::Effects;
use susuki::scene::{vnoise, Meadow, Motion, Object, Rng, Scene, Wind};

pub const WORLD: f32 = 1500.0;
const BORDER: f32 = 96.0;
const YARD: [f32; 2] = [750.0, 420.0];
pub const START: [f32; 2] = [750.0, 1180.0];

/// Place, name, object id, its ordinary paint and the paint once it has been found.
pub const SITES: [([f32; 2], &str, &str, usize, usize); 4] = [
    ([700.0, 1075.0], "south gate", "torii@2", 0, 1),
    ([1225.0, 900.0], "east shrine", "shrine@2", 0, 2),
    ([430.0, 330.0], "north gate", "torii@2", 2, 0),
    ([320.0, 690.0], "west banner", "banner@1.5", 0, 2),
];

pub fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// The scene, what is solid in it, and the object index of each place.
pub fn build(assets: &Assets, seed: u64) -> Result<(Scene, World, Vec<usize>), String> {
    let find = |id: &str| assets.def(id).ok_or_else(|| format!("no object called {id} in the assets"));
    let (grass, pampas, maple, pine, rock) = (find("grass")?, find("pampas")?, find("maple")?, find("pine")?, find("rock")?);
    let fence = find("fence")?;
    let mut rng = Rng(seed.max(1));
    let meadow = Meadow { yard: YARD, yard_r: 95.0, swing: 70.0, swing_len: 800.0, half: 12.0, stream: None };
    let thing = |def: usize, paint: usize, pos: [f32; 2], turn: f32, size: f32| Object {
        def: assets.sized(def, size),
        paint: paint % assets.defs[def].paints.len(),
        pos,
        turn,
        alt: 0.0,
        phase: 0.0,
        motion: Motion::Still,
        sway: None,
        flash: 0.0,
        solid: None,
        scale: 1.0,
    };
    let near_site = |at: [f32; 2], r: f32| SITES.iter().any(|s| dist(s.0, at) < r);
    let mut objects: Vec<Object> = SITES.iter().map(|&(at, _, id, paint, _)| thing(find(id).unwrap(), paint, at, 0.0, 1.0)).collect();
    let sites = (0..SITES.len()).collect();

    let plant = |objects: &mut Vec<Object>, rng: &mut Rng, at: [f32; 2], green: bool| {
        let sway = Some(0.07 + rng.f() * 0.04);
        let (pick, turn, size) = (rng.f(), rng.f() * TAU, 1.7 + rng.f() * 0.6);
        let (def, paint) = if pick < 0.7 { (pine, (pick * 10.0) as usize % 2) } else { (maple, if green { 2 } else { (pick * 100.0) as usize % 3 }) };
        objects.push(Object { sway, ..thing(def, paint, at, turn, size) });
    };
    for side in 0..4 {
        for row in 0..2 {
            for k in 0..((WORLD - 40.0) / 36.0) as usize {
                let along = 20.0 + (k as f32 + row as f32 * 0.5 + rng.f() * 0.5) * 36.0;
                let deep = 22.0 + row as f32 * 38.0 + rng.f() * 22.0;
                let at = [[along, deep], [along, WORLD - deep], [deep, along], [WORLD - deep, along]][side];
                plant(&mut objects, &mut rng, at, true);
            }
        }
    }
    let hides = |at: [f32; 2]| SITES.iter().any(|s| (at[0] - s.0[0]).abs() < 55.0 && at[1] > s.0[1] && at[1] < s.0[1] + 190.0);
    let mut trees: Vec<[f32; 2]> = Vec::new();
    for _ in 0..2000 {
        let at = [150.0 + rng.f() * (WORLD - 300.0), 150.0 + rng.f() * (WORLD - 300.0)];
        if trees.len() < 26 && meadow.off_path(at) > 45.0 && !near_site(at, 115.0) && !hides(at) && dist(at, START) > 110.0 && !trees.iter().any(|&t| dist(t, at) < 90.0) {
            trees.push(at);
            plant(&mut objects, &mut rng, at, false);
        }
    }
    let mut rocks = 0;
    while rocks < 30 {
        let at = [110.0 + rng.f() * (WORLD - 220.0), 110.0 + rng.f() * (WORLD - 220.0)];
        if meadow.off_path(at) < 18.0 || near_site(at, 70.0) || dist(at, START) < 60.0 || trees.iter().any(|&t| dist(t, at) < 30.0) {
            continue;
        }
        rocks += 1;
        objects.push(thing(rock, rng.below(3), at, rng.f() * TAU, 0.9 + rng.f() * 1.1));
    }
    let south = WORLD - BORDER;
    for k in -1..=1 {
        objects.push(thing(fence, 0, [meadow.path_x(south) + k as f32 * 48.0, south + 8.0], 0.0, 1.5));
    }
    for _ in 0..34 {
        let at = [120.0 + rng.f() * (WORLD - 240.0), 120.0 + rng.f() * (WORLD - 240.0)];
        let paint = rng.below(3);
        for _ in 0..4 + rng.below(6) {
            let (a, r) = (rng.f() * TAU, rng.f().sqrt() * 17.0);
            let p = [at[0] + a.cos() * r, at[1] + a.sin() * r];
            if meadow.off_path(p) > 10.0 && !near_site(p, 40.0) {
                objects.push(Object { sway: Some(0.6), ..thing(pampas, paint, p, rng.f() * TAU, 1.2 + rng.f() * 0.5) });
            }
        }
    }
    let n = (WORLD / 8.0) as usize;
    for j in 0..n {
        for i in 0..n {
            let at = [(i as f32 + 0.1 + rng.f() * 0.8) * 8.0, (j as f32 + 0.1 + rng.f() * 0.8) * 8.0];
            let (luck, size, turn) = (rng.f(), rng.f(), rng.f() * TAU);
            let drift = vnoise([at[0] + 777.0, at[1] + 131.0], 130.0) * 0.7 + vnoise([at[0] + 39.0, at[1] + 555.0], 37.0) * 0.3;
            let thick = 0.05 + 0.8 * ((drift - 0.38) / 0.22).clamp(0.0, 1.0);
            if meadow.off_path(at) < 5.0 + luck * 6.0 || Meadow::bare(at) > 0.61 || luck > thick || near_site(at, 20.0) {
                continue;
            }
            let tone = vnoise([at[0] + 1234.0, at[1] + 4321.0], 230.0) + (size - 0.5) * 0.2;
            let paint = if tone > 0.63 { 1 } else if tone < 0.3 { 2 } else { 0 };
            objects.push(thing(grass, paint, at, turn, 0.9 + size * 0.5 + drift * 0.3));
        }
    }

    let mut scene = Scene::new(objects, [WORLD, WORLD], None, Effects::new(&assets.sprites));
    scene.wind = Wind { dir: [1.0, 0.3], strength: 0.4, gust_len: 340.0, gust_speed: 90.0 };
    scene.meadow = Some(meadow);
    scene.focus = START;

    let mut solid = World::from_scene(assets, &scene, 1.0).colliders;
    let wall = |pos: [f32; 2], half: [f32; 2]| Collider { pos, shape: Shape::Box { half, rot: [1.0, 0.0] }, z: [0.0, 1000.0], tag: usize::MAX };
    let h = WORLD * 0.5;
    solid.push(wall([h, BORDER - 100.0], [h + 200.0, 100.0]));
    solid.push(wall([h, WORLD - BORDER + 100.0], [h + 200.0, 100.0]));
    solid.push(wall([BORDER - 100.0, h], [100.0, h]));
    solid.push(wall([WORLD - BORDER + 100.0, h], [100.0, h]));
    Ok((scene, World::new(solid), sites))
}
