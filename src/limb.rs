use crate::canvas::Strand;
use crate::color::Color;
use crate::curve::open_curve;
use crate::noise;
use crate::pelt::{LIGHT, settle};
use glam::{Vec2, ivec2, vec2};

const SCALE_GAP: f32 = 0.7;
const SCALE_LENGTH: f32 = 2.6;
const SCALE_WIDTH: f32 = 1.0;
const ROUND_SHADE: f32 = 0.55;
const VARY: f32 = 0.35;
const RING_GAP: f32 = 3.4;
const RING_DEPTH: f32 = 0.22;
const BARB_GAP: f32 = 2.9;
const BARB_WIDTH: f32 = 1.05;
const BARB_LEAN: f32 = 1.05;
const BARB_CURL: f32 = 0.22;
const GLINT_SHARPNESS: i32 = 26;
const GLINT: f32 = 0.75;

#[derive(Clone)]
enum Kind {
    Rod,
    Plume { reach: f32, barb: Color },
    Bead { radius: Vec2 },
}

#[derive(Clone)]
pub struct Limb {
    path: Vec<(Vec2, f32)>,
    shades: (Color, Color),
    kind: Kind,
}

pub fn rod(path: &[(f32, f32, f32)], root: u32, tip: u32) -> Limb {
    let points: Vec<Vec2> = path.iter().map(|&(x, y, _)| vec2(x, y)).collect();
    let widths: Vec<Vec2> = path.iter().map(|&(_, _, radius)| Vec2::splat(radius)).collect();
    let path = open_curve(&points).into_iter().zip(open_curve(&widths)).map(|(point, width)| (point, width.x)).collect();
    Limb { path, shades: (Color::hex(root), Color::hex(tip)), kind: Kind::Rod }
}

pub fn plume(path: &[(f32, f32, f32)], reach: f32, barb: u32) -> Limb {
    Limb { kind: Kind::Plume { reach, barb: Color::hex(barb) }, ..rod(path, barb, barb) }
}

pub fn bead(x: f32, y: f32, radius: (f32, f32), hex: u32) -> Limb {
    Limb { path: vec![(vec2(x, y), 0.0)], shades: (Color::hex(hex), Color::hex(hex)), kind: Kind::Bead { radius: radius.into() } }
}

impl Limb {
    pub fn grow(&self, seed: u32) -> Vec<Strand> {
        [1.0, -1.0].into_iter().flat_map(|side| self.side(side, if side > 0.0 { seed } else { seed ^ 0x5A5A })).collect()
    }

    fn side(&self, side: f32, seed: u32) -> Vec<Strand> {
        let place = |point: Vec2| settle(vec2(point.x * side, point.y), seed);
        let mut strands = match &self.kind {
            Kind::Bead { radius } => bead_scales(*radius, self.shades.0, seed).map(|(from, to, color)| straight(place(self.path[0].0 + from), place(self.path[0].0 + to), color)).collect(),
            Kind::Plume { reach, barb } => self.barbs(*reach, *barb, seed),
            Kind::Rod => Vec::new(),
        };
        if matches!(self.kind, Kind::Plume { .. }) {
            strands.iter_mut().for_each(|strand| (strand.root, strand.bend, strand.tip) = (place(strand.root), place(strand.bend), place(strand.tip)));
        }
        if !matches!(self.kind, Kind::Bead { .. }) {
            strands.extend(self.scales(seed).map(|(from, to, color)| straight(place(from), place(to), color)));
        }
        strands
    }

    fn walk(&self, gap: f32) -> Vec<(Vec2, Vec2, f32, f32)> {
        let total: f32 = self.path.windows(2).map(|pair| pair[0].0.distance(pair[1].0)).sum();
        let mut stops = Vec::new();
        let (mut walked, mut next) = (0.0, 0.0);
        for pair in self.path.windows(2) {
            let length = pair[0].0.distance(pair[1].0);
            let tangent = (pair[1].0 - pair[0].0).normalize_or_zero();
            while next <= walked + length && length > 0.0 {
                let t = (next - walked) / length;
                stops.push((pair[0].0.lerp(pair[1].0, t), tangent, pair[0].1 + (pair[1].1 - pair[0].1) * t, next / total));
                next += gap;
            }
            walked += length;
        }
        stops
    }

    fn scales(&self, seed: u32) -> impl Iterator<Item = (Vec2, Vec2, Color)> {
        self.walk(SCALE_GAP).into_iter().enumerate().flat_map(move |(index, (point, tangent, radius, share))| {
            let rows = (radius * 2.0 / SCALE_GAP).ceil().max(1.0) as i32;
            let shades = self.shades;
            (0..rows).map(move |row| {
                let dice = |salt: i32| noise::random(ivec2(index as i32 * 64 + row, salt), seed ^ 0x51);
                let across = ((row as f32 + dice(0)) / rows as f32) * 2.0 - 1.0;
                let normal = tangent.perp() * across;
                let round = 1.0 - ROUND_SHADE * across * across + 0.3 * normal.dot(vec2(LIGHT.x, LIGHT.y));
                let ring = 1.0 - RING_DEPTH * (index as f32 * SCALE_GAP / RING_GAP * std::f32::consts::TAU).cos().max(0.0);
                let color = shades.0.mix(shades.1, share) * (round * ring * (1.0 + VARY * (dice(1) - 0.5) * 2.0));
                let from = point + normal * (radius - SCALE_WIDTH * 0.5).max(0.0);
                (from, from + tangent * SCALE_LENGTH, color)
            })
        })
    }

    fn barbs(&self, reach: f32, color: Color, seed: u32) -> Vec<Strand> {
        self.walk(BARB_GAP)
            .into_iter()
            .enumerate()
            .flat_map(|(index, (point, tangent, _, share))| {
                [1.0, -1.0].map(|hand: f32| {
                    let dice = |salt: i32| noise::random(ivec2(index as i32, salt), seed ^ 0x52 ^ hand.to_bits());
                    let profile = (share.powf(0.6) * std::f32::consts::PI).sin().max(0.0).powf(0.55);
                    let direction = Vec2::from_angle(BARB_LEAN * hand + 0.12 * (dice(0) - 0.5)).rotate(tangent);
                    let length = reach * profile * (0.88 + 0.2 * dice(1));
                    let tip = point + direction * length;
                    let shade = color * (0.75 + 0.5 * dice(2));
                    let bend = point.lerp(tip, 0.5) - tangent * length * BARB_CURL;
                    Strand { root: point, bend, tip, width: BARB_WIDTH, taper: 0.5, shades: (shade, shade * 1.15), depth: 0.0 }
                })
            })
            .collect()
    }
}

fn straight(root: Vec2, tip: Vec2, color: Color) -> Strand {
    Strand { root, bend: root.lerp(tip, 0.5), tip, width: SCALE_WIDTH, taper: 0.3, shades: (color, color), depth: 0.0 }
}

fn bead_scales(radius: Vec2, color: Color, seed: u32) -> impl Iterator<Item = (Vec2, Vec2, Color)> {
    let counts = (radius * 2.0 / SCALE_GAP).ceil().as_ivec2();
    (0..counts.x * counts.y).filter_map(move |index| {
        let slot = ivec2(index % counts.x, index / counts.x);
        let lean = (slot.as_vec2() + 0.5) / counts.as_vec2() * 2.0 - 1.0;
        let height = 1.0 - lean.length_squared();
        if height <= 0.0 {
            return None;
        }
        let normal = lean.extend(height.sqrt());
        let halfway = (LIGHT + glam::Vec3::Z).normalize();
        let glint = GLINT * normal.dot(halfway).max(0.0).powi(GLINT_SHARPNESS);
        let grain = 0.85 + 0.3 * noise::random(slot, seed);
        let shade = color * ((0.3 + 0.8 * normal.dot(LIGHT).max(0.0)) * grain) + Color(glam::Vec3::splat(glint));
        Some((lean * radius, lean * radius + Vec2::splat(SCALE_GAP), shade))
    })
}
