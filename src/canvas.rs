use crate::color::Color;
use crate::curve::project;
use glam::{Vec2, vec2};

pub const FRAME: usize = 1080;
pub const DENSITY: usize = 2;
const SPAN: usize = FRAME * DENSITY;
const SEGMENT: f32 = 6.0;

pub struct Strand {
    pub root: Vec2,
    pub bend: Vec2,
    pub tip: Vec2,
    pub width: f32,
    pub taper: f32,
    pub shades: (Color, Color),
    pub depth: f32,
}

pub struct Canvas {
    pixels: Vec<Color>,
}

impl Canvas {
    pub fn new() -> Self {
        Canvas { pixels: vec![Color::BLACK; SPAN * SPAN] }
    }

    pub fn draw(&mut self, strand: &Strand) {
        let scale = DENSITY as f32;
        let (root, bend, tip) = (strand.root * scale, strand.bend * scale, strand.tip * scale);
        let steps = (root.distance(tip) / SEGMENT).ceil().clamp(1.0, 16.0) as usize;
        let at = |step: usize| {
            let t = step as f32 / steps as f32;
            root.lerp(bend, t).lerp(bend.lerp(tip, t), t)
        };
        for step in 0..steps {
            self.segment(strand, (at(step), at(step + 1)), (step as f32 / steps as f32, 1.0 / steps as f32));
        }
    }

    fn segment(&mut self, strand: &Strand, (from, to): (Vec2, Vec2), (start, share): (f32, f32)) {
        let half = strand.width * DENSITY as f32 * 0.5;
        let limit = Vec2::splat(SPAN as f32 - 1.0);
        let low = (from.min(to) - half - 1.0).clamp(Vec2::ZERO, limit).as_usizevec2();
        let high = (from.max(to) + half + 1.0).clamp(Vec2::ZERO, limit).as_usizevec2();
        for y in low.y..=high.y {
            for x in low.x..=high.x {
                let point = vec2(x as f32, y as f32) + 0.5;
                let along = project(point, from, to);
                let t = start + along * share;
                let radius = half * (1.0 - strand.taper * t);
                let cover = (radius - point.distance(from.lerp(to, along)) + 0.5).clamp(0.0, 1.0) * (2.0 * radius).min(1.0);
                if cover > 0.0 {
                    let pixel = &mut self.pixels[y * SPAN + x];
                    *pixel = pixel.mix(strand.shades.0.mix(strand.shades.1, t), cover);
                }
            }
        }
    }

    pub fn shrink(&self) -> Vec<Color> {
        let share = 1.0 / (DENSITY * DENSITY) as f32;
        (0..FRAME * FRAME)
            .map(|index| {
                let corner = index / FRAME * DENSITY * SPAN + index % FRAME * DENSITY;
                (0..DENSITY * DENSITY).fold(Color::BLACK, |sum, sub| sum + self.pixels[corner + sub / DENSITY * SPAN + sub % DENSITY]) * share
            })
            .collect()
    }
}
