//! Pixels that were drawn aslant or squashed lie on a face as slivers and diamonds, each of another form. One sees that something is wrong
//! without knowing what. So, if asked, a finished texture is laid out anew in a raster of its own: square texels, all alike, and about as many
//! as there are pixels in the art. It is looked at much finer first, and each new texel then takes what is most of it, or a mixture.
//!
//! That a pixel is lost here and there, and another one there twice, cannot be helped: both, every pixel and all of one form, cannot be had.

use crate::geometry::Face;
use crate::image::Rgba;
use crate::remap::{Source, Texel, Texture};
use glam::{Vec2, vec2};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Straighten {
    /// So many times as fine as the art the face is looked at first, across and down.
    pub fine: usize,
    /// And so many times as large as the art the texture is in the end. So each texel is made of `fine / size` places, across and down.
    pub size: f32,
    /// The colours of all it covers mixed, instead of one of them.
    pub mix: bool,
    pub off: bool,
}

impl Default for Straighten {
    fn default() -> Straighten {
        Straighten { fine: 4, size: 1.0, mix: false, off: false }
    }
}

/// How a texture is to be made: as large as this in the end, and each texel out of so many before.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Raster {
    pub size: [usize; 2],
    pub parts: [usize; 2],
    pub mix: bool,
}

/// `t`: with a texel for every pixel at least. As many square ones as there are pixels, or `density` to a unit. None if it is like that already.
pub(crate) fn raster(how: Straighten, t: &Texture, face: &Face, tall: f32, density: Option<f32>, most: usize) -> Option<Raster> {
    let there = || t.px.iter().filter_map(|x| if let Source::Picture(k) = x.source { Some((k, x.pixel)) } else { None });
    let (known, pixels) = (there().count() as f32, there().collect::<HashSet<_>>().len() as f32);
    if known == 0.0 {
        return None;
    }
    let old = vec2(t.w as f32, t.h as f32);
    let rate = match density {
        Some(d) => d,
        None => {
            let texel = face.size / old;
            // Nearly each texel a pixel of its own, and as good as square: there is more to lose than to put straight.
            if pixels > 0.9 * known && (texel.y / texel.x / tall).ln().abs() < 0.2 {
                return None;
            }
            (pixels * tall / (known * texel.element_product())).sqrt()
        }
    };
    let rate = rate * how.size;
    let size = (face.size * vec2(rate, rate / tall)).round().clamp(Vec2::ONE, Vec2::splat(most as f32));
    let parts = |new: f32| ((how.fine as f32 / how.size).round() as usize).min((most as f32 / new) as usize).max(1);
    Some(Raster { size: [size.x as usize, size.y as usize], parts: [parts(size.x), parts(size.y)], mix: how.mix })
}

/// With such a part of a texel something is still kept that would be gone everywhere else: a joint that is thinner than a texel.
const THIN: f32 = 0.25;
/// Colours that are no further apart, in each of red, green and blue, are as good as the same.
const ALIKE: u8 = 40;

fn alike(a: Rgba, b: Rgba) -> bool {
    (0..3).all(|i| a[i].abs_diff(b[i]) <= ALIKE)
}

/// Out of the fine texture the one that is wanted. What was filled or painted comes later.
pub(crate) fn straighten(fine: &Texture, face: &Face, r: Raster, nothing: Texel) -> Vec<Texel> {
    let ([w, h], [across, down]) = (r.size, r.parts);
    let of = |i: usize| {
        let (x, y) = (i % w, i / w);
        (0..across * down).map(move |k| (y * down + k / across) * fine.w + x * across + k % across)
    };
    let known = |i: &usize| matches!(fine.px[*i].source, Source::Picture(_));
    // For each what colours are in it, the one there is most of first, with how much that is and the first place it is at.
    let colors: Vec<Vec<(Rgba, usize, usize)>> = (0..w * h)
        .map(|i| {
            let mut all: Vec<(Rgba, usize, usize)> = Vec::new();
            for k in of(i).filter(known) {
                let c = fine.px[k].color;
                match all.iter_mut().find(|o| o.0 == c) {
                    Some(o) => o.1 += 1,
                    None => all.push((c, 1, k)),
                }
            }
            all.sort_by_key(|c| (std::cmp::Reverse(c.1), c.2));
            all
        })
        .collect();
    // Whether what there is most of around here has such a colour. Beside an edge it has, and the edge stays where it is.
    let stays = |i: usize, c: Rgba| {
        let (x, y) = (i % w, i / w);
        let mut all = (y.saturating_sub(1)..(y + 2).min(h)).flat_map(|v| (x.saturating_sub(1)..(x + 2).min(w)).map(move |u| v * w + u));
        all.any(|k| colors[k].first().is_some_and(|o| alike(o.0, c)))
    };
    let one = |i: usize| {
        let count = |s: Source| of(i).filter(|&k| fine.px[k].source == s).count();
        let (there, open, empty) = (of(i).filter(known).count(), count(Source::Open), count(Source::Empty));
        if there + open + empty == 0 {
            return Texel { source: Source::Outside, ..nothing };
        }
        if there < open + empty {
            return Texel { source: if empty >= open { Source::Empty } else { Source::Open }, ..nothing };
        }
        let own = &colors[i];
        let thin = own.iter().skip(1).find(|c| c.1 as f32 >= THIN * there as f32 && !stays(i, c.0));
        let best = thin.unwrap_or(&own[0]).2;
        let x = &fine.px[best];
        // What moves has another colour in each frame, so that is only ever chosen.
        let color = if r.mix && x.on.is_none() { mixed(own) } else { x.color };
        Texel { color, density: x.density * across.min(down) as f32, on: x.on.map(|_| fine.middle(face, best)), ..*x }
    };
    (0..w * h).map(one).collect()
}

/// As light adds up, and not the numbers.
fn mixed(colors: &[(Rgba, usize, usize)]) -> Rgba {
    let all = colors.iter().map(|c| c.1).sum::<usize>().max(1) as f32;
    let one = |i: usize| (colors.iter().map(|c| (f32::from(c.0[i]) / 255.0).powf(2.2) * c.1 as f32).sum::<f32>() / all).powf(1.0 / 2.2);
    let [r, g, b] = [0, 1, 2].map(|i| (one(i) * 255.0).round() as u8);
    [r, g, b, 255]
}
