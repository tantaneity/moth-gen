use crate::canvas::{Canvas, FRAME};
use crate::color::Color;
use crate::moth::Moth;
use crate::noise;
use crate::pelt::{AXIS, SPECIMEN_SHIFT};
use glam::{ivec2, vec2};
use rayon::prelude::*;

const CLARITY: [(f32, f32); 2] = [(1.0, 0.6), (6.0, 0.26)];
const CLARITY_FLOOR: f32 = 0.14;
const FILM_GRAIN: f32 = 0.04;
pub const WEIGHT_STEP: usize = 2;

pub struct Image {
    pub pixels: Vec<Color>,
}

pub struct Shot<'a> {
    pub moth: &'a Moth,
    pub seed: u32,
}

impl Shot<'_> {
    pub fn render(&self) -> Image {
        let mut canvas = Canvas::new();
        let salt = |index: usize| (self.seed + 1) << SPECIMEN_SHIFT | index as u32;
        let pelts = &self.moth.pelts;
        let first_coat = pelts.iter().position(|pelt| !pelt.is_paired).unwrap_or(pelts.len());
        for (index, pelt) in pelts.iter().enumerate() {
            if index == first_coat {
                self.moth.limbs.iter().enumerate().for_each(|(limb, part)| part.grow(salt(limb + 100)).iter().for_each(|strand| canvas.draw(strand)));
            }
            pelt.grow(&pelts[index + 1..], salt(index)).iter().for_each(|strand| canvas.draw(strand));
        }
        self.moth.beads.iter().enumerate().for_each(|(bead, part)| part.grow(salt(bead + 200)).iter().for_each(|strand| canvas.draw(strand)));
        self.develop(canvas.shrink())
    }

    fn develop(&self, pixels: Vec<Color>) -> Image {
        let glow: Vec<f32> = pixels.iter().map(|pixel| pixel.luminance().sqrt()).collect();
        let blurred = CLARITY.map(|(radius, amount)| (blur(&glow, radius), amount));
        let pixels = pixels
            .into_par_iter()
            .enumerate()
            .map(|(index, pixel)| {
                let cell = ivec2((index % FRAME) as i32, (index / FRAME) as i32);
                let grain = (noise::random(cell, self.seed ^ 0x6) - 0.5) * FILM_GRAIN;
                let detail: f32 =
                    blurred.iter().map(|(soft, amount)| amount * 2.0 * (glow[index] - soft[index]) / glow[index].max(CLARITY_FLOOR)).sum();
                pixel * (1.0 + detail.max(-0.9) + grain)
            })
            .collect();
        Image { pixels }
    }
}

pub fn layer_weights(moth: &Moth) -> Vec<f32> {
    let span = FRAME / WEIGHT_STEP;
    let total: usize = moth.pelts.iter().map(|pelt| pelt.layers.len()).sum();
    (0..span * span)
        .into_par_iter()
        .flat_map_iter(|index| {
            let point = vec2((index % span) as f32 + 0.5, (index / span) as f32 + 0.5) * WEIGHT_STEP as f32;
            let folded = vec2((point.x - AXIS).abs(), point.y);
            let mut weights = vec![0.0; total];
            let mut start = total;
            for pelt in moth.pelts.iter().rev() {
                start -= pelt.layers.len();
                if pelt.edge(folded) < 0.0 {
                    weights[start..start + pelt.layers.len()].copy_from_slice(&pelt.weights(folded));
                    break;
                }
            }
            weights
        })
        .collect()
}

fn blur(field: &[f32], sigma: f32) -> Vec<f32> {
    let reach = (sigma * 2.5).ceil() as i32;
    let weights: Vec<f32> = (-reach..=reach).map(|step| (-(step * step) as f32 / (2.0 * sigma * sigma)).exp()).collect();
    let total: f32 = weights.iter().sum();
    let pass = |source: &[f32], stride: usize| -> Vec<f32> {
        (0..FRAME * FRAME)
            .into_par_iter()
            .map(|index| {
                let along = (index / stride % FRAME) as i32;
                let start = index - along as usize * stride;
                let sum: f32 = weights
                    .iter()
                    .zip(-reach..=reach)
                    .map(|(weight, step)| source[start + (along + step).clamp(0, FRAME as i32 - 1) as usize * stride] * weight)
                    .sum();
                sum / total
            })
            .collect()
    };
    pass(&pass(field, 1), FRAME)
}
