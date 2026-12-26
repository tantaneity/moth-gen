use crate::canvas::Strand;
use crate::curve::{closed_curve, open_curve, polygon_distance, project};
use crate::noise;
use crate::pattern::{Grain, Ground, Layer, Mark, layer_seed, paint, paint_all, rim};
use glam::{Vec2, Vec3, ivec2, vec2};
use rayon::prelude::*;

pub const AXIS: f32 = 540.0;
pub const LIGHT: Vec3 = Vec3::new(-0.32, -0.52, 0.79);
const AMBIENT: f32 = 0.34;
const KEY: f32 = 0.84;
const BODY_WARP: [(f32, f32); 2] = [(0.005, 7.0), (0.03, 1.4)];
const OVERLAP: f32 = 3.2;
const LONGEST_CELL: f32 = 1.7;
const DOWN_CELL: f32 = 2.4;
const DOWN_WIDTH: f32 = 4.2;
const DOWN_MARGIN: f32 = 2.2;
const DOWN_SHADE: f32 = 0.74;
const FAN_SPAN: f32 = 200.0;
const HAIR_LENGTH: f32 = 12.0;
const HAIR_SPREAD: f32 = 0.6;
const CURL: f32 = 0.3;
const LENGTH_VARY: f32 = 0.6;
const HAIR_SHADES: (f32, f32) = (0.6, 1.22);
const SCALE_CONTRAST: (f32, f32) = (0.95, 0.5);
const ROW_GAP: f32 = 2.5;
const ROW_FREQUENCY: f32 = 0.02;
const ROW_WANDER: f32 = 5.0;
const ROW_SCATTER: f32 = 0.7;
const SCALE_SPREAD: f32 = 0.13;
const SCALE_LENGTH_VARY: f32 = 0.3;
const SCALE_SHUFFLE: f32 = 0.3;
const HAIR_VARY: f32 = 1.6;
const SCALE_VARY: f32 = 0.9;
const DARKEST_STRAND: f32 = 0.12;
const RING_CREASE: f32 = 0.62;
const RING_GLEAM: f32 = 0.16;
const RING_REAR: f32 = 0.72;
const RING_BOW: f32 = 0.004;
const SPARKLE_CHANCE: f32 = 0.09;
const SPARKLE: f32 = 0.55;
const RIDGE: f32 = 0.3;
const RIDGE_REACH: f32 = 2.6;
const RIDGE_STEP: f32 = 1.5;
const STREAKS: Vec2 = Vec2::new(0.022, 0.42);
const STREAK_SHARE: f32 = 0.2;
const CLUMP_FREQUENCY: f32 = 0.055;
const CLUMP_TURN: f32 = 1.1;
const CLUMP_SHADE: f32 = 1.0;
const UNDULATION: Vec2 = Vec2::new(0.012, 0.028);
const UNDULATION_SHARE: f32 = 0.24;
const SHADE_REACH: f32 = 7.0;
const SHADE_OFFSET: Vec2 = Vec2::new(-1.5, -4.0);
const SHADE_DEPTH: f32 = 0.62;
const OVERHANG: f32 = 0.6;
const CELL_SPREAD: f32 = 0.16;
pub const SPECIMEN_SHIFT: u32 = 16;
const DEPTH_SHUFFLE: f32 = 0.7;

#[derive(Clone)]
pub enum Flow {
    Fan(Vec2),
    Comb(Vec<(Vec2, Vec2)>),
}

#[derive(Clone)]
struct Tuft {
    marks: Vec<Mark>,
    length: f32,
    soft: f32,
}

#[derive(Clone)]
pub struct Pelt {
    outline: Vec<Vec2>,
    pub is_paired: bool,
    flow: Flow,
    veins: Vec<Vec<Vec2>>,
    pub layers: Vec<Layer>,
    tufts: Vec<Tuft>,
    length: f32,
    width: f32,
    vary: f32,
    bulge: f32,
    rings: Option<Rings>,
}

#[derive(Clone)]
struct Rings {
    from: f32,
    to: f32,
    count: f32,
}

impl Rings {
    fn light(&self, point: Vec2) -> f32 {
        let along = (point.y + point.x * point.x * RING_BOW - self.from) / (self.to - self.from) * self.count;
        if !(0.0..=self.count).contains(&along) {
            return 1.0;
        }
        let rear = ((along.fract() - RING_REAR) / (1.0 - RING_REAR)).max(0.0);
        1.0 + RING_GLEAM - (RING_CREASE + RING_GLEAM) * rear
    }
}

pub struct Fan {
    pub cell: (f32, f32),
    pub apex: (f32, f32),
    pub tornus: (f32, f32),
    pub count: usize,
}

pub fn wing(root: (f32, f32), outline: &[(f32, f32)]) -> Pelt {
    Pelt {
        outline: closed_curve(&corners(outline)),
        is_paired: true,
        flow: Flow::Fan(Vec2::from(root)),
        veins: Vec::new(),
        layers: Vec::new(),
        tufts: Vec::new(),
        length: 2.8,
        width: 0.95,
        vary: 0.58,
        bulge: 0.0,
        rings: None,
    }
}

pub fn coat(outline: &[(f32, f32)]) -> Pelt {
    let half = corners(outline);
    let mirrored = half.iter().rev().filter(|corner| corner.x > 0.0).map(|corner| corner * vec2(-1.0, 1.0));
    let whole: Vec<Vec2> = half.iter().copied().chain(mirrored).collect();
    Pelt {
        outline: closed_curve(&whole),
        is_paired: false,
        flow: Flow::Comb(vec![(vec2(0.0, 540.0), vec2(0.0, 1.0)), (vec2(60.0, 540.0), vec2(0.35, 1.0))]),
        length: 11.0,
        width: 0.62,
        vary: 0.5,
        bulge: 34.0,
        ..wing((0.0, 0.0), outline)
    }
}

fn corners(points: &[(f32, f32)]) -> Vec<Vec2> {
    points.iter().map(|&(x, y)| vec2(x, y)).collect()
}

impl Pelt {
    pub fn base(mut self, hex: u32) -> Self {
        self.layers = vec![paint(hex, vec![rim(-100.0, 2000.0)])];
        self
    }

    pub fn layers(mut self, layers: Vec<Layer>) -> Self {
        self.layers.extend(layers);
        self
    }

    pub fn comb(mut self, guides: &[(f32, f32, f32, f32)]) -> Self {
        self.flow = Flow::Comb(guides.iter().map(|&(x, y, right, down)| (vec2(x, y), vec2(right, down).normalize_or_zero())).collect());
        self
    }

    pub fn tuft(mut self, length: f32, soft: f32, marks: Vec<Mark>) -> Self {
        self.tufts.push(Tuft { marks, length, soft });
        self
    }

    pub fn strands(mut self, length: f32, width: f32, vary: f32) -> Self {
        (self.length, self.width, self.vary) = (length, width, vary);
        self
    }

    pub fn bulge(mut self, radius: f32) -> Self {
        self.bulge = radius;
        self
    }

    pub fn rings(mut self, from: f32, to: f32, count: usize) -> Self {
        self.rings = Some(Rings { from, to, count: count as f32 });
        self
    }

    pub fn fan(mut self, fan: Fan) -> Self {
        let Flow::Fan(root) = self.flow else { return self };
        let (cell, count) = (Vec2::from(fan.cell), fan.count);
        let margin = self.margin(root, fan.apex.into(), fan.tornus.into());
        let spread = (cell - root).perp() * CELL_SPREAD;
        self.veins = (0..count)
            .map(|index| {
                let share = (index as f32 + 0.5) / count as f32;
                let end = margin[(share * (margin.len() - 1) as f32) as usize];
                let fork = cell + spread * (share - 0.5) * 2.0;
                let is_trunk = index == 0 || index + 1 == count || index == count / 2;
                let start = if is_trunk { root } else { fork.lerp(root, 0.08) };
                open_curve(&[start, start.lerp(fork, 0.55), fork.lerp(end, 0.12), end])
            })
            .collect();
        self
    }

    pub fn vein(mut self, path: &[(f32, f32)]) -> Self {
        self.veins.push(open_curve(&corners(path)));
        self
    }

    fn margin(&self, root: Vec2, apex: Vec2, tornus: Vec2) -> Vec<Vec2> {
        let count = self.outline.len();
        let closest = |target: Vec2| {
            let order = |a: &usize, b: &usize| self.outline[*a].distance_squared(target).total_cmp(&self.outline[*b].distance_squared(target));
            (0..count).min_by(order).unwrap_or(0)
        };
        let (from, to) = (closest(apex), closest(tornus));
        let walk = |from: usize, to: usize| -> Vec<Vec2> { (0..=(to + count - from) % count).map(|step| self.outline[(from + step) % count]).collect() };
        let (forward, mut backward) = (walk(from, to), walk(to, from));
        backward.reverse();
        let nearness = |path: &[Vec2]| path.iter().map(|point| point.distance(root)).fold(f32::MAX, f32::min);
        if nearness(&forward) > nearness(&backward) { forward } else { backward }
    }

    pub fn edge(&self, point: Vec2) -> f32 {
        polygon_distance(&self.outline, point)
    }

    fn vein_distance(&self, point: Vec2) -> f32 {
        let along = |pair: &[Vec2]| point.distance_squared(pair[0].lerp(pair[1], project(point, pair[0], pair[1])));
        self.veins.iter().flat_map(|vein| vein.windows(2)).map(along).fold(f32::MAX, f32::min).sqrt()
    }

    pub fn ground(&self, point: Vec2) -> Ground {
        Ground { edge: self.edge(point), vein: self.vein_distance(point) }
    }

    pub fn weights(&self, point: Vec2) -> Vec<f32> {
        let ground = self.ground(point);
        let mut weights = vec![0.0; self.layers.len()];
        for (index, layer) in self.layers.iter().enumerate() {
            let amount = layer.amount(point, &ground, layer_seed(0, index));
            weights.iter_mut().for_each(|weight| *weight *= 1.0 - amount);
            weights[index] = amount;
        }
        weights
    }

    fn direction(&self, point: Vec2) -> Vec2 {
        match &self.flow {
            Flow::Fan(root) => (point - *root).normalize_or(Vec2::X),
            Flow::Comb(guides) => {
                let pull = |guide: &(Vec2, Vec2)| guide.1 / (point.distance_squared(guide.0) + 1.0);
                guides.iter().map(pull).sum::<Vec2>().normalize_or(Vec2::Y)
            }
        }
    }

    fn combed(&self, point: Vec2, direction: Vec2) -> Vec2 {
        match &self.flow {
            Flow::Fan(root) => vec2(point.distance(*root), direction.to_angle() * FAN_SPAN),
            Flow::Comb(_) => vec2(point.y, point.x),
        }
    }

    fn shagginess(&self) -> f32 {
        ((self.length - HAIR_LENGTH) / HAIR_LENGTH).clamp(0.0, 1.0)
    }

    fn depth(&self, point: Vec2, direction: Vec2) -> f32 {
        match &self.flow {
            Flow::Fan(root) => point.distance(*root),
            Flow::Comb(_) => point.y * direction.y.signum(),
        }
    }

    fn hair_length(&self, point: Vec2, ground: &Ground) -> f32 {
        self.tufts.iter().fold(self.length, |length, tuft| {
            let distance = tuft.marks.iter().map(|mark| mark.distance(point, ground)).fold(f32::MAX, f32::min);
            length + (tuft.length - length) * (0.5 - distance / (2.0 * tuft.soft)).clamp(0.0, 1.0)
        })
    }

    pub fn grow(&self, above: &[Pelt], seed: u32) -> Vec<Strand> {
        let sides: &[f32] = if self.is_paired { &[1.0, -1.0] } else { &[1.0] };
        let mut strands: Vec<Strand> = Vec::new();
        for &side in sides {
            let seed = if side > 0.0 { seed } else { seed ^ 0x5A5A };
            let low = self.outline.iter().copied().fold(Vec2::MAX, Vec2::min);
            let high = self.outline.iter().copied().fold(Vec2::MIN, Vec2::max);
            let plant = Plant { pelt: self, above, side, seed };
            let sow = |cell: f32, is_down: bool| {
                let counts = ((high - low) / cell).ceil().as_ivec2();
                let plant = &plant;
                (0..counts.x * counts.y).into_par_iter().filter_map(move |index| {
                    let slot = ivec2(index % counts.x, index / counts.x);
                    let scatter = vec2(noise::random(slot, seed ^ 0x91), noise::random(slot, seed ^ 0x92));
                    let home = low + (slot.as_vec2() + scatter) * cell;
                    if is_down { plant.down(home, index) } else { plant.strand(home, index) }
                })
            };
            strands.par_extend(sow(DOWN_CELL, true));
            strands.par_extend(sow((self.length * self.width / OVERLAP).sqrt().min(LONGEST_CELL), false));
        }
        strands.par_sort_by(|a, b| b.depth.total_cmp(&a.depth));
        strands
    }

    fn relief(&self, point: Vec2, ground: &Ground) -> f32 {
        if self.bulge > 0.0 {
            let slope = vec2(self.edge(point + Vec2::X) - ground.edge, self.edge(point + Vec2::Y) - ground.edge);
            let lean = slope * (1.0 + ground.edge / self.bulge).clamp(0.0, 0.96);
            let normal = lean.extend((1.0 - lean.length_squared()).max(0.0).sqrt());
            let ring = self.rings.as_ref().map_or(1.0, |rings| rings.light(point));
            return (AMBIENT + KEY * normal.dot(LIGHT).max(0.0) / LIGHT.z) * ring;
        }
        let toward = self.vein_distance(point + vec2(LIGHT.x, LIGHT.y).normalize() * RIDGE_STEP);
        1.0 + RIDGE * (toward - ground.vein) / RIDGE_STEP * (-ground.vein / RIDGE_REACH).exp()
    }
}

struct Plant<'a> {
    pelt: &'a Pelt,
    above: &'a [Pelt],
    side: f32,
    seed: u32,
}

impl Plant<'_> {
    fn row(&self, home: Vec2, scatter: f32) -> Vec2 {
        let Flow::Fan(root) = self.pelt.flow else { return home };
        let reach = home.distance(root) + noise::fractal(home * ROW_FREQUENCY, 2, self.seed ^ 0x44) * ROW_WANDER;
        let shift = (reach / ROW_GAP).round() * ROW_GAP - reach + (scatter - 0.5) * ROW_SCATTER;
        home + (home - root).normalize_or_zero() * shift
    }

    fn strand(&self, home: Vec2, index: i32) -> Option<Strand> {
        let pelt = self.pelt;
        if pelt.edge(home) > 0.0 {
            return None;
        }
        let home = self.row(home, noise::random(ivec2(index, 11), self.seed ^ 0x13));
        let edge = pelt.edge(home);
        let folded = vec2(home.x.abs(), home.y);
        let design = if pelt.is_paired { home } else { folded };
        let ground = Ground { edge, vein: pelt.vein_distance(design) };
        let dice = |salt: i32| noise::random(ivec2(index, salt), self.seed ^ 0x13);
        let length = pelt.hair_length(design, &ground);
        let hairiness = ((length - pelt.length) / HAIR_LENGTH).clamp(0.0, 1.0);
        if dice(8) > (pelt.length / length).powf(OVERHANG) {
            return None;
        }
        let vary_reach = if pelt.is_paired { SCALE_VARY } else { HAIR_VARY };
        let light = self.light(home, design, &ground);
        let grain = Grain { id: index, seed: self.seed };
        let mut color = paint_all(&pelt.layers, design, &ground, &grain) * (light * (1.0 + pelt.vary * (dice(2) + dice(3) - 1.0) * vary_reach).max(DARKEST_STRAND));
        if dice(4) < SPARKLE_CHANCE {
            color = color * (1.0 + SPARKLE * 2.0 * dice(5));
        }
        let mut direction = pelt.direction(design);
        if design.x != home.x {
            direction.x = -direction.x;
        }
        let fur = if pelt.is_paired { hairiness } else { 1.0 };
        let between = |scale: f32, hair: f32| scale + (hair - scale) * fur;
        let depth = pelt.depth(design, direction) - between(SCALE_SHUFFLE, DEPTH_SHUFFLE) * length * dice(9);
        let spread = SCALE_SPREAD + (HAIR_SPREAD - SCALE_SPREAD) * hairiness.max(pelt.shagginess());
        let clump = noise::drift(home * CLUMP_FREQUENCY, 3, self.seed ^ 0x42) * hairiness.max(pelt.shagginess());
        let turned = Vec2::from_angle((dice(0) + dice(6) - 1.0) * spread + clump.x * CLUMP_TURN).rotate(direction);
        color = color * (1.0 + clump.y * CLUMP_SHADE);
        let reach = length * (1.0 - between(SCALE_LENGTH_VARY, LENGTH_VARY) * dice(1));
        let tip = home + turned * reach;
        let bend = home + turned * reach * 0.5 + turned.perp() * reach * CURL * (dice(7) * 2.0 - 1.0);
        Some(Strand {
            root: self.place(home),
            bend: self.place(bend),
            tip: self.place(tip),
            width: pelt.width * (0.75 + 0.5 * dice(10)),
            taper: between(0.1, 0.55),
            shades: (color * between(1.0 - pelt.vary * SCALE_CONTRAST.0, HAIR_SHADES.0), color * between(1.0 + pelt.vary * SCALE_CONTRAST.1, HAIR_SHADES.1)),
            depth,
        })
    }

    fn down(&self, home: Vec2, index: i32) -> Option<Strand> {
        let design = vec2(home.x.abs(), home.y);
        let ground = Ground { edge: self.pelt.edge(home), vein: self.pelt.vein_distance(design) };
        if ground.edge > -DOWN_MARGIN {
            return None;
        }
        let color = paint_all(&self.pelt.layers, design, &ground, &Grain { id: index, seed: self.seed }) * (self.light(home, design, &ground) * DOWN_SHADE);
        let root = self.place(home);
        let tip = self.place(home + self.pelt.direction(design) * DOWN_WIDTH);
        Some(Strand { root, bend: root.lerp(tip, 0.5), tip, width: DOWN_WIDTH, taper: 0.0, shades: (color, color), depth: f32::MAX })
    }

    fn light(&self, home: Vec2, design: Vec2, ground: &Ground) -> f32 {
        let shade = self.above.iter().fold(1.0, |light, pelt| {
            let caster = home + SHADE_OFFSET * vec2(self.side, 1.0);
            let caster = if pelt.is_paired { vec2(caster.x.abs(), caster.y) } else { caster };
            let distance = pelt.edge(caster).max(0.0);
            light * (1.0 - SHADE_DEPTH * (-distance / SHADE_REACH).exp())
        });
        let direction = self.pelt.direction(design);
        let combed = self.pelt.combed(design, direction);
        let wave = 1.0 + UNDULATION_SHARE * 2.0 * noise::fractal(combed * UNDULATION, 3, self.seed ^ 0x41);
        let streak = 1.0 + STREAK_SHARE * 2.0 * noise::fractal(combed * STREAKS, 2, self.seed ^ 0x43);
        self.pelt.relief(home, ground).max(0.0) * shade * wave * streak
    }

    fn place(&self, point: Vec2) -> Vec2 {
        settle(vec2(point.x * self.side, point.y), self.seed)
    }
}

pub fn settle(point: Vec2, seed: u32) -> Vec2 {
    let laid = vec2(AXIS + point.x, point.y);
    let bent = seed >> SPECIMEN_SHIFT;
    BODY_WARP.iter().fold(laid, |warped, &(frequency, reach)| warped + noise::drift(laid * frequency, 2, bent ^ 0x3) * reach)
}
