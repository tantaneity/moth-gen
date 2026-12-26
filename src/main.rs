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
