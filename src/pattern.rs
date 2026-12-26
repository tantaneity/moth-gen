use crate::color::Color;
use crate::curve::{closed_curve, coverage, open_curve, polygon_distance, project};
use crate::noise;
use glam::{Vec2, ivec2, vec2};

const WANDER_FREQUENCY: f32 = 0.03;
const WANDER_REACH: f32 = 2.0;
const EDGE_FREQUENCY: f32 = 0.14;
const EDGE_OCTAVES: u32 = 3;
const FAR: f32 = 60.0;
const FLECK_CONTRAST: f32 = 5.0;
const POWDER: f32 = 0.92;
const SCALE_BLEND: f32 = 1.1;

pub struct Ground {
    pub edge: f32,
    pub vein: f32,
}

#[derive(Clone)]
pub enum Mark {
    Spot { center: Vec2, radius: Vec2, axis: Vec2 },
    Blob { polygon: Vec<Vec2>, low: Vec2, high: Vec2 },
    Stroke { path: Vec<(Vec2, f32)>, low: Vec2, high: Vec2 },
    Rim { from: f32, to: f32 },
    Veins { width: f32 },
    Ripples { around: Box<Mark>, spacing: f32, width: f32 },
}

pub fn spot(x: f32, y: f32, radius_x: f32, radius_y: f32) -> Mark {
    Mark::Spot { center: vec2(x, y), radius: vec2(radius_x, radius_y), axis: Vec2::X }
}

pub fn blob(points: &[(f32, f32)]) -> Mark {
    let corners: Vec<Vec2> = points.iter().map(|&(x, y)| vec2(x, y)).collect();
    let polygon = closed_curve(&corners);
    let low = polygon.iter().copied().fold(Vec2::MAX, Vec2::min);
    let high = polygon.iter().copied().fold(Vec2::MIN, Vec2::max);
    Mark::Blob { polygon, low, high }
}

pub fn stroke(path: &[(f32, f32, f32)]) -> Mark {
    let corners: Vec<Vec2> = path.iter().map(|&(x, y, _)| vec2(x, y)).collect();
    let widths: Vec<Vec2> = path.iter().map(|&(_, _, radius)| Vec2::splat(radius)).collect();
    let path: Vec<(Vec2, f32)> = open_curve(&corners).into_iter().zip(open_curve(&widths)).map(|(point, width)| (point, width.x)).collect();
    let low = path.iter().map(|knot| knot.0 - knot.1).fold(Vec2::MAX, Vec2::min);
    let high = path.iter().map(|knot| knot.0 + knot.1).fold(Vec2::MIN, Vec2::max);
    Mark::Stroke { path, low, high }
}

pub fn rim(from: f32, to: f32) -> Mark {
    Mark::Rim { from, to }
}

pub fn veins(width: f32) -> Mark {
    Mark::Veins { width }
}

pub fn ripples(around: Mark, spacing: f32, width: f32) -> Mark {
    Mark::Ripples { around: Box::new(around), spacing, width }
}

fn box_distance(point: Vec2, low: Vec2, high: Vec2) -> f32 {
    (low - point).max(point - high).max_element()
}

impl Mark {
    pub fn turned(self, degrees: f32) -> Mark {
        match self {
            Mark::Spot { center, radius, .. } => Mark::Spot { center, radius, axis: Vec2::from_angle(-degrees.to_radians()) },
            other => other,
        }
    }

    pub fn distance(&self, point: Vec2, ground: &Ground) -> f32 {
        match self {
            Mark::Spot { center, radius, axis } => {
                let local = axis.rotate(point - *center);
                let scaled = (local / *radius).length();
                let slope = (local / (*radius * *radius)).length();
                if slope < f32::EPSILON { -radius.min_element() } else { scaled * (scaled - 1.0) / slope }
            }
            Mark::Blob { polygon, low, high } => {
                let outside = box_distance(point, *low, *high);
                if outside > FAR { outside } else { polygon_distance(polygon, point) }
            }
            Mark::Stroke { path, low, high } => {
                let outside = box_distance(point, *low, *high);
                if outside > FAR {
                    return outside;
                }
                path.windows(2)
                    .map(|pair| {
                        let (from, to) = (pair[0], pair[1]);
                        let along = project(point, from.0, to.0);
                        point.distance(from.0.lerp(to.0, along)) - (from.1 + (to.1 - from.1) * along)
                    })
                    .fold(f32::MAX, f32::min)
            }
            Mark::Rim { from, to } => (-ground.edge - to).max(from + ground.edge),
            Mark::Veins { width } => ground.vein - width,
            Mark::Ripples { around, spacing, width } => {
                let phase = (around.distance(point, ground) / spacing).rem_euclid(1.0) - 0.5;
                phase.abs() * spacing - width
            }
        }
    }
}

#[derive(Clone)]
pub struct Layer {
    pub color: Color,
    marks: Vec<Mark>,
    within: Vec<Mark>,
    ragged: f32,
    soft: f32,
    wander: f32,
    opacity: f32,
    flecks: Option<(Vec2, f32)>,
}

pub fn paint(hex: u32, marks: Vec<Mark>) -> Layer {
    Layer { color: Color::hex(hex), marks, within: Vec::new(), ragged: 2.0, soft: 1.2, wander: 1.0, opacity: 1.0, flecks: None }
}

fn nearest(marks: &[Mark], point: Vec2, ground: &Ground) -> f32 {
    marks.iter().map(|mark| mark.distance(point, ground)).fold(f32::MAX, f32::min)
}

impl Layer {
    pub fn ragged(mut self, amount: f32) -> Self {
        self.ragged = amount;
        self
    }

    pub fn soft(mut self, width: f32) -> Self {
        self.soft = width;
        self
    }

    pub fn wander(mut self, share: f32) -> Self {
        self.wander = share;
        self
    }

    pub fn opacity(mut self, amount: f32) -> Self {
        self.opacity = amount;
        self
    }

    pub fn within(mut self, marks: Vec<Mark>) -> Self {
        self.within = marks;
        self
    }

    pub fn flecks(mut self, width: f32, height: f32, share: f32) -> Self {
        self.flecks = Some((vec2(width, height), share));
        self
    }

    pub fn amount(&self, point: Vec2, ground: &Ground, seed: u32) -> f32 {
        let moved = point + noise::drift(point * WANDER_FREQUENCY, 2, seed ^ 0x25) * self.wander * WANDER_REACH;
        let mut distance = nearest(&self.marks, moved, ground);
        if !self.within.is_empty() {
            distance = distance.max(nearest(&self.within, moved, ground));
        }
        if distance > self.soft + SCALE_BLEND + self.ragged {
            return 0.0;
        }
        let edge = noise::fractal(point * EDGE_FREQUENCY, EDGE_OCTAVES, seed ^ 0x11) * self.ragged;
        let speck = self.flecks.map_or(1.0, |(size, share)| {
            let level = noise::fractal(point / size, 2, seed ^ 0x31) / 0.75 * 0.5 + 0.5;
            ((level - 1.0 + share) * FLECK_CONTRAST + 0.5).clamp(0.0, 1.0)
        });
        coverage(distance + edge, self.soft + SCALE_BLEND) * self.opacity * speck
    }

    pub fn apply(&self, under: Color, amount: f32, chance: f32) -> Color {
        if amount <= 0.0 {
            return under;
        }
        let dithered = if amount > chance { 1.0 } else { 0.0 };
        under.mix(self.color, amount + (dithered - amount) * POWDER)
    }
}

pub struct Grain {
    pub id: i32,
    pub seed: u32,
}

pub fn paint_all(layers: &[Layer], point: Vec2, ground: &Ground, grain: &Grain) -> Color {
    layers.iter().enumerate().fold(Color::BLACK, |color, (index, layer)| {
        let chance = noise::random(ivec2(grain.id, index as i32), grain.seed ^ 0x77);
        layer.apply(color, layer.amount(point, ground, layer_seed(grain.seed, index)), chance)
    })
}

pub fn layer_seed(seed: u32, index: usize) -> u32 {
    seed.wrapping_add(index as u32 * 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEEP: Ground = Ground { edge: -10.0, vein: 3.0 };

    #[test]
    fn should_be_negative_only_inside_when_measuring_any_mark() {
        let marks = [
            spot(100.0, 0.0, 50.0, 30.0).turned(20.0),
            blob(&[(50.0, -50.0), (150.0, -50.0), (150.0, 50.0), (50.0, 50.0)]),
            stroke(&[(50.0, 0.0, 20.0), (150.0, 0.0, 20.0)]),
        ];
        for mark in marks {
            assert!(mark.distance(vec2(100.0, 0.0), &DEEP) < 0.0);
            assert!(mark.distance(vec2(300.0, 0.0), &DEEP) > 0.0);
        }
    }

    #[test]
    fn should_follow_the_outline_when_mark_is_a_rim() {
        assert!(rim(5.0, 15.0).distance(Vec2::ZERO, &DEEP) < 0.0);
        assert!(rim(0.0, 5.0).distance(Vec2::ZERO, &DEEP) > 0.0);
    }
}
