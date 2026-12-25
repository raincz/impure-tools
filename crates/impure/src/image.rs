//! Pictures in full colour, and PNG files.

use crate::Result;
use std::io::{BufReader, BufWriter};
use std::path::Path;

pub type Rgba = [u8; 4];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    /// Line by line from the top, each from the left.
    pub px: Vec<Rgba>,
}

impl Image {
    pub fn new(w: usize, h: usize, fill: Rgba) -> Image {
        Image { w, h, px: vec![fill; w * h] }
    }

    pub fn from_fn(w: usize, h: usize, mut f: impl FnMut(usize, usize) -> Rgba) -> Image {
        Image { w, h, px: (0..w * h).map(|i| f(i % w, i / w)).collect() }
    }

    pub fn get(&self, x: usize, y: usize) -> Rgba {
        self.px[y * self.w + x]
    }

    pub fn load(path: &Path) -> Result<Image> {
        let read = || -> Result<Image> {
            let mut d = png::Decoder::new(BufReader::new(std::fs::File::open(path)?));
            d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
            let mut r = d.read_info()?;
            let mut data = vec![0; r.output_buffer_size().ok_or("too large")?];
            let info = r.next_frame(&mut data)?;
            let data = &data[..info.buffer_size()];
            let px = match info.color_type {
                png::ColorType::Rgba => data.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect(),
                png::ColorType::GrayscaleAlpha => data.chunks_exact(2).map(|c| [c[0], c[0], c[0], c[1]]).collect(),
                other => return Err(format!("unexpected kind of picture: {other:?}").into()),
            };
            Ok(Image { w: info.width as usize, h: info.height as usize, px })
        };
        read().map_err(|e| format!("{}: {e}", path.display()).into())
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        write(path, self.w, self.h, png::ColorType::Rgba, png::BitDepth::Eight, self.px.as_flattened())
    }
}

/// A picture of plain numbers, one byte each.
pub fn save_numbers(path: &Path, w: usize, h: usize, px: &[u8]) -> Result<()> {
    write(path, w, h, png::ColorType::Grayscale, png::BitDepth::Eight, px)
}

fn write(path: &Path, w: usize, h: usize, color: png::ColorType, depth: png::BitDepth, data: &[u8]) -> Result<()> {
    let save = || -> Result<()> {
        let mut e = png::Encoder::new(BufWriter::new(std::fs::File::create(path)?), w as u32, h as u32);
        e.set_color(color);
        e.set_depth(depth);
        let mut out = e.write_header()?;
        out.write_image_data(data)?;
        Ok(out.finish()?)
    };
    save().map_err(|e| format!("{}: {e}", path.display()).into())
}
