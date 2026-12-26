use glam::Vec3;
use std::ops::{Add, Mul};

const LUMINANCE: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
const SHOULDER_START: f32 = 0.75;

#[derive(Clone, Copy)]
pub struct Color(pub Vec3);

impl Color {
    pub const BLACK: Color = Color(Vec3::ZERO);

    pub fn hex(code: u32) -> Self {
        let channel = |shift: u32| decode(((code >> shift) & 0xFF) as f32 / 255.0);
        Color(Vec3::new(channel(16), channel(8), channel(0)))
    }

    pub fn mix(self, other: Color, amount: f32) -> Self {
        Color(self.0.lerp(other.0, amount.clamp(0.0, 1.0)))
    }

    pub fn luminance(self) -> f32 {
        self.0.dot(LUMINANCE)
    }

    pub fn to_bytes(self) -> [u8; 3] {
        [self.0.x, self.0.y, self.0.z].map(|channel| (encode(shoulder(channel)) * 255.0 + 0.5) as u8)
    }
}

impl Mul<f32> for Color {
    type Output = Color;
    fn mul(self, amount: f32) -> Color {
        Color(self.0 * amount)
    }
}

impl Add for Color {
    type Output = Color;
    fn add(self, other: Color) -> Color {
        Color(self.0 + other.0)
    }
}

fn decode(channel: f32) -> f32 {
    if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
}

fn encode(channel: f32) -> f32 {
    if channel <= 0.003_130_8 { channel * 12.92 } else { 1.055 * channel.powf(1.0 / 2.4) - 0.055 }
}

fn shoulder(channel: f32) -> f32 {
    if channel <= SHOULDER_START {
        return channel.max(0.0);
    }
    let room = 1.0 - SHOULDER_START;
    SHOULDER_START + room * (1.0 - (-(channel - SHOULDER_START) / room).exp())
}
