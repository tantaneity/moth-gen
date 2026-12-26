mod canvas;
mod color;
mod curve;
mod limb;
mod moth;
mod noise;
mod pattern;
mod pelt;
mod render;
mod species;

use canvas::FRAME;
use moth::Moth;
use rayon::prelude::*;
use render::{Shot, layer_weights};
use std::error::Error;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

type Outcome = Result<(), Box<dyn Error + Send + Sync>>;

const REEL_ORDER: [usize; 100] = [
    3, 5, 14, 15, 10, 9, 11, 16, 13, 17, 6, 4, 2, 8, 0, 22, 19, 12, 1, 18, 21, 20, 7, 22, 12, 2, 13, 10, 16, 15, 0, 6, 8, 3,
    4, 19, 5, 14, 18, 11, 21, 17, 1, 9, 20, 7, 3, 15, 21, 8, 18, 11, 10, 7, 14, 5, 19, 16, 6, 12, 2, 22, 20, 13, 0, 1, 9, 17,
    4, 16, 7, 14, 19, 21, 11, 20, 18, 6, 3, 8, 0, 13, 5, 17, 4, 22, 15, 2, 12, 1, 9, 10, 19, 4, 3, 7, 17, 22, 2, 20,
];
const REEL_HEIGHT: usize = 1920;
const FIRST_TOP: f32 = 680.0;
const RISE_PER_SLOT: f32 = 3.34;
const USAGE: &str = "usage: moth-gen stills <directory> [name,name]\n       moth-gen weights <directory> [name,name]\n       moth-gen reel <directory>";

fn main() -> Outcome {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (Some(command), Some(directory)) = (arguments.first(), arguments.get(1)) else {
        return Err(USAGE.into());
    };
    let directory = Path::new(directory);
    fs::create_dir_all(directory)?;
    let is_wanted = |moth: &Moth| arguments.get(2).is_none_or(|names| names.split(',').any(|name| name == moth.name));
    let moths: Vec<Moth> = species::all().into_iter().filter(is_wanted).collect();
    match command.as_str() {
        "stills" => write_stills(&moths, directory),
        "reel" => write_reel(&species::all(), directory),
        "weights" => write_weights(&moths, directory),
        _ => Err(USAGE.into()),
    }
}

fn write_stills(moths: &[Moth], directory: &Path) -> Outcome {
    moths.par_iter().try_for_each(|moth| {
        let image = Shot { moth, seed: 0 }.render();
        let bytes: Vec<u8> = image.pixels.iter().flat_map(|pixel| pixel.to_bytes()).collect();
        save(&bytes, FRAME, &directory.join(format!("{}.png", moth.name)))
    })
}

fn write_reel(moths: &[Moth], directory: &Path) -> Outcome {
    REEL_ORDER.par_iter().enumerate().try_for_each(|(slot, &index)| {
        let image = Shot { moth: &moths[index], seed: slot as u32 }.render();
        let top = (FIRST_TOP - RISE_PER_SLOT * slot as f32).round() as usize;
        let mut bytes = vec![0; FRAME * REEL_HEIGHT * 3];
        for (target, pixel) in bytes[top * FRAME * 3..].chunks_exact_mut(3).zip(&image.pixels) {
            target.copy_from_slice(&pixel.to_bytes());
        }
        save(&bytes, REEL_HEIGHT, &directory.join(format!("{slot:03}.png")))
    })
}

fn write_weights(moths: &[Moth], directory: &Path) -> Outcome {
    moths.iter().try_for_each(|moth| {
        let bytes: Vec<u8> = layer_weights(moth).into_iter().flat_map(f32::to_le_bytes).collect();
        Ok(fs::write(directory.join(format!("{}.f32", moth.name)), bytes)?)
    })
}

fn save(bytes: &[u8], height: usize, path: &Path) -> Outcome {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), FRAME as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    encoder.write_header()?.write_image_data(bytes)?;
    Ok(())
}
