use glam::{IVec2, Vec2, ivec2, vec2};

const LATTICE_X: u32 = 0x9E37_79B1;
const LATTICE_Y: u32 = 0x85EB_CA77;
const LATTICE_SEED: u32 = 0xC2B2_AE3D;
const OCTAVE_SCALE: f32 = 2.03;

fn hash(cell: IVec2, seed: u32) -> u32 {
    let mut state = (cell.x as u32).wrapping_mul(LATTICE_X)
        ^ (cell.y as u32).wrapping_mul(LATTICE_Y)
        ^ seed.wrapping_mul(LATTICE_SEED);
    state = (state ^ (state >> 15)).wrapping_mul(0x2C1B_3C6D);
    state = (state ^ (state >> 12)).wrapping_mul(0x297A_2D39);
    state ^ (state >> 15)
}

pub fn random(cell: IVec2, seed: u32) -> f32 {
    hash(cell, seed) as f32 / u32::MAX as f32
}

pub fn value(point: Vec2, seed: u32) -> f32 {
    let cell = point.floor();
    let fraction = point - cell;
    let blend = fraction * fraction * (3.0 - 2.0 * fraction);
    let cell = cell.as_ivec2();
    let corner = |x, y| random(cell + ivec2(x, y), seed);
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * blend.x;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * blend.x;
    (top + (bottom - top) * blend.y) * 2.0 - 1.0
}

pub fn fractal(point: Vec2, octaves: u32, seed: u32) -> f32 {
    let mut total = 0.0;
    let mut amplitude = 0.5;
    let mut position = point;
    for octave in 0..octaves {
        total += value(position, seed.wrapping_add(octave)) * amplitude;
        position *= OCTAVE_SCALE;
        amplitude *= 0.5;
    }
    total
}

pub fn drift(point: Vec2, octaves: u32, seed: u32) -> Vec2 {
    vec2(fractal(point, octaves, seed), fractal(point, octaves, seed ^ 0xD1F7))
}
