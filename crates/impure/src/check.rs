//! Drawing a finished model through a picture's own projection, to compare the two.
//!
//! What a picture gave itself always fits, also on a wrong shape. So the test of a shape is to leave the picture out, and see whether the
//! others can stand in for it; and whether the shape covers what is drawn, and no more.

use crate::image::{Image, Rgba};
use crate::model::{Model, Picture};
use crate::raster::Hits;
use crate::remap::{Remap, Sight, Source, each, seen};
use glam::vec2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    /// Nothing is known here: beyond the picture's window, or neither has anything.
    Nothing,
    /// Both have a colour, so far apart, from 0 to 1.
    Apart(f32),
    /// The shape is here, but no texture for it.
    Bare,
    /// The picture shows something, but there is no shape for it.
    Missing,
    /// The shape is here, but the picture is see-through.
    Extra,
}

pub struct Check {
    /// The model as the picture would show it.
    pub image: Image,
    /// The picture as its filters leave it, which is what the model is compared with.
    pub picture: Image,
    pub fit: Vec<Fit>,
    pub hits: Hits,
}

impl Check {
    pub fn new(m: &Model, r: &Remap, p: &Picture) -> Check {
        let hits = seen(m, &r.textures, &p.view, p.image.w, p.image.h);
        let mut image = Image::new(p.image.w, p.image.h, [0; 4]);
        let mut picture = image.clone();
        let mut fit = Vec::with_capacity(image.px.len());
        for (i, hit) in hits.px.iter().enumerate() {
            let at = vec2((i % image.w) as f32 + 0.5, (i / image.w) as f32 + 0.5);
            let drawn = p.look(hit.map(|h| h.face), at).map(|l| l.1);
            picture.px[i] = drawn.unwrap_or_default();
            let texel = hit.map(|h| {
                let t = &r.textures[h.face];
                t.px[t.texel(&m.faces[h.face], h.on)]
            });
            if let Some(t) = texel {
                image.px[i] = t.color;
            }
            fit.push(match (drawn, texel) {
                (None, _) | (Some([.., 0]), None) => Fit::Nothing,
                (Some([.., 0]), Some(t)) if t.source == Source::Empty => Fit::Nothing,
                (Some([.., 0]), Some(_)) => Fit::Extra,
                (Some(_), None) if p.scene => Fit::Nothing,
                (Some(_), None) => Fit::Missing,
                (Some(_), Some(t)) if matches!(t.source, Source::Open | Source::Empty | Source::Outside) => Fit::Bare,
                (Some(d), Some(_)) => Fit::Apart(apart(d, image.px[i])),
            });
        }
        Check { image, picture, fit, hits }
    }

    /// As if only the other pictures were there.
    pub fn by_the_others(m: &Model, s: &Sight, picture: usize) -> Check {
        Check::new(m, &s.remap(m, Some(picture)), &m.pictures[picture])
    }

    pub fn sum(&self) -> Sum {
        let mut s = Sum::default();
        for f in &self.fit {
            match f {
                Fit::Nothing => {}
                Fit::Apart(a) => (s.compared, s.apart) = (s.compared + 1, s.apart + a),
                Fit::Bare => s.bare += 1,
                Fit::Missing => s.missing += 1,
                Fit::Extra => s.extra += 1,
            }
        }
        s.apart /= s.compared.max(1) as f32;
        s
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Sum {
    /// How many pixels there were to compare, and how far apart they are on average, from 0 to 1.
    pub compared: usize,
    pub apart: f32,
    pub bare: usize,
    pub missing: usize,
    pub extra: usize,
}

impl Sum {
    /// One number to make as small as possible: pixels that do not fit, in parts of all there are.
    pub fn misfit(&self) -> f32 {
        // Nothing of the shape is in the picture. That is no fit, though nothing speaks against it.
        if self.compared + self.bare + self.extra == 0 {
            return 1.0;
        }
        let known = self.compared + self.missing + self.extra;
        (self.apart * self.compared as f32 + (self.missing + self.extra) as f32) / known.max(1) as f32
    }
}

pub(crate) fn apart(a: Rgba, b: Rgba) -> f32 {
    (0..3).map(|i| f32::from(a[i].abs_diff(b[i]))).sum::<f32>() / 765.0
}

/// How badly a shape fits its pictures, on average: what the others make of each. Bare places do not count, as they are no fault of the shape.
pub fn misfit(m: &Model) -> f32 {
    let on: Vec<usize> = (0..m.pictures.len()).filter(|&p| m.pictures[p].tells()).collect();
    let s = Sight::new(m);
    let one = |p: usize| {
        let sum = Check::by_the_others(m, &s, p).sum();
        // The outline of a scene says nothing, so without anything to compare nothing speaks for the shape.
        if m.pictures[p].scene && sum.compared == 0 { 1.0 } else { sum.misfit() }
    };
    each(&on, |_, &p| one(p)).iter().sum::<f32>() / on.len().max(1) as f32
}
