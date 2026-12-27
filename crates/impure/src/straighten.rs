//! Pixels that were drawn aslant or squashed lie on a face as slivers and diamonds, each of another form. One sees that something is wrong
//! without knowing what. So, if asked, a finished texture is laid out anew in a raster of its own: square texels, all alike, and about as many
//! as there are pixels in the art. It is looked at much finer first, and each new texel then takes what is most of it, or a mixture.
//!
//! What is square on the face is not square on a screen that shows it aslant. So the raster may also be that of a screen, at an `angle` to the
//! face and with an `eye` before it: then the texture stays as fine as it was looked at, and all of it that falls into one pixel of that
//! screen gets one colour.
//!
//! That a pixel is lost here and there, and another one there twice, cannot be helped: both, every pixel and all of one form, cannot be had.

use crate::geometry::Face;
use crate::image::Rgba;
use crate::remap::{Source, Texel, Texture};
use glam::{Vec2, vec2};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Straighten {
    /// So many times as fine as the art the face is looked at first, across and down.
    pub fine: usize,
    /// And so many times as large as the art the texture is in the end. So each texel is made of `fine / size` places, across and down. With an
    /// `eye` the pixels of the screen are so many times as small, and each has `fine` texels.
    pub size: f32,
    /// The colours of all it covers mixed, instead of one of them.
    pub mix: bool,
    /// A texel is so many times as high as wide on the face, instead of the model's `tall`.
    pub tall: Option<f32>,
    /// Each pixel of the art gets one texel, as far as there are as many: the texels are dealt out, and nothing is decided by what colour it has.
    pub each: bool,
    /// Between the face and the screen its pixels are to be square on, in degrees: 0 seen straight on, 60 as isometric art has the ground, 90 a
    /// floor before somebody who looks level. The upper edge of the texture is the far one; below 0 the lower one is, as on a ceiling.
    pub angle: f32,
    /// How far the eye is above the near edge of the face, square to the way it looks, and how far before it. Without it there is no
    /// perspective.
    pub eye: Option<[f32; 2]>,
    /// How far to the right of the middle of the face the eye is.
    pub aside: f32,
    /// How many pixels wide something of width 1 is at distance 1, as the art was drawn. Only with an `eye`.
    pub focal: Option<f32>,
    pub off: bool,
}

/// One of the places in the view of somebody who stands on a square: see [`Straighten::places`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// How many squares ahead: 0 is the one that one stands on.
    pub ahead: usize,
    /// How many to the right, or below 0 to the left.
    pub side: i32,
    /// For a square that is seen there.
    pub how: Straighten,
}

impl Straighten {
    /// The same for all places in the view, with squares of size 1: the one that one stands on and so many `ahead`, and so many to each `side`.
    /// This one is for the square right ahead.
    pub fn places(self, ahead: usize, side: usize) -> Vec<Place> {
        let side = side as i32;
        let one = |a: usize, s: i32| Place {
            ahead: a,
            side: s,
            how: Straighten { eye: self.eye.map(|[high, before]| [high, before + a as f32 - 1.0]), aside: self.aside - s as f32, ..self },
        };
        (0..=ahead).flat_map(|a| (-side..=side).map(move |s| one(a, s))).collect()
    }

    /// What of it cannot be.
    pub(crate) fn check(&self) -> Result<(), String> {
        if !(1..=32).contains(&self.fine) {
            return Err("fine must be from 1 to 32".into());
        }
        if !(0.1..=16.0).contains(&self.size) {
            return Err("size must be from 0.1 to 16".into());
        }
        let positive = |v: Option<f32>| v.is_none_or(|v| v > 0.0 && v.is_finite());
        if !positive(self.tall) {
            return Err("tall must be more than 0".into());
        }
        let Some([high, before]) = self.eye else {
            if self.focal.is_some() || self.aside != 0.0 {
                return Err("focal and aside need an eye".into());
            }
            // Edge on there is nothing to be seen.
            return if self.angle.abs() <= 85.0 { Ok(()) } else { Err("without an eye the angle must be from -85 to 85".into()) };
        };
        if !(self.angle.abs() <= 90.0 && high.is_finite() && self.aside.is_finite() && before.is_finite()) {
            return Err("an eye needs an angle from -90 to 90".into());
        }
        if self.focal.is_none() || !positive(self.focal) {
            return Err("an eye needs a focal: how many pixels wide something of width 1 is at distance 1".into());
        }
        if self.each { Err("each is of no use with an eye".into()) } else { Ok(()) }
    }
}

impl Default for Straighten {
    fn default() -> Straighten {
        Straighten { fine: 4, size: 1.0, mix: false, tall: None, each: false, angle: 0.0, eye: None, aside: 0.0, focal: None, off: false }
    }
}

/// How a texture is to be made: as large as this in the end, and each texel out of so many before.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Raster {
    pub size: [usize; 2],
    pub parts: [usize; 2],
    /// How many texels there are before, if that does not follow from these.
    look: Option<Vec2>,
    /// How many times as high as wide a pixel is.
    tall: f32,
    how: Straighten,
}

impl Raster {
    /// How many texels there are before, across and down.
    pub fn before(&self) -> Vec2 {
        self.look.unwrap_or(vec2((self.size[0] * self.parts[0]) as f32, (self.size[1] * self.parts[1]) as f32))
    }
}

/// `t`: with a texel for every pixel at least. As many square ones as there are pixels, or `density` to a unit. None if it is like that already.
pub(crate) fn raster(how: Straighten, t: &Texture, face: &Face, tall: f32, density: Option<f32>, most: usize) -> Option<Raster> {
    // What is seen aslant is pressed together on the screen, so it has to be the higher on the face.
    let tall = how.tall.unwrap_or(tall) / if how.eye.is_none() { how.angle.to_radians().cos() } else { 1.0 };
    // Texels that an edge only touches are there as well. Where none is to be cut they would make it one too many.
    let counts = |i: usize| !face.overhang || face.has(t.middle(face, i), Vec2::ZERO);
    let of = |(i, x): (usize, &Texel)| if let Source::Picture(k) = x.source { counts(i).then_some((k, x.pixel)) } else { None };
    let there = || t.px.iter().enumerate().filter_map(of);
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
            if how.eye.is_none() && pixels > 0.9 * known && (texel.y / texel.x / tall).ln().abs() < 0.2 {
                return None;
            }
            (pixels * tall / (known * texel.element_product())).sqrt()
        }
    };
    if let (Some(eye), Some(focal)) = (how.eye, how.focal) {
        // The same for all places, so that it is looked at only once. Finer than what comes out, or each pixel would get the colour of a
        // single place and thin lines would fall to pieces.
        let rate = rate * if density.is_some() { 1.0 } else { how.fine.max(4) as f32 * how.size };
        let whole = |v: Vec2| v.round().clamp(Vec2::ONE, Vec2::splat(most as f32));
        let look = whole(face.size * vec2(rate, rate / tall));
        // But only as large as it takes there: most of what is far away nobody could see.
        let size = whole(face.size * pixels_there(how.angle, eye, focal * how.size, tall, face.size.y) * how.fine as f32);
        return Some(Raster { size: [size.x as usize, size.y as usize], parts: [1, 1], look: Some(look), tall, how });
    }
    let rate = rate * how.size;
    let size = (face.size * vec2(rate, rate / tall)).round().clamp(Vec2::ONE, Vec2::splat(most as f32));
    let parts = |new: f32| ((how.fine as f32 / how.size).round() as usize).min((most as f32 / new) as usize).max(1);
    Some(Raster { size: [size.x as usize, size.y as usize], parts: [parts(size.x), parts(size.y)], look: None, tall, how })
}

/// With such a part of a texel something is still kept that would be gone everywhere else: a joint that is thinner than a texel.
const THIN: f32 = 0.25;
/// Colours that are no further apart, in each of red, green and blue, are as good as the same.
const ALIKE: u8 = 40;

fn alike(a: Rgba, b: Rgba) -> bool {
    (0..3).all(|i| a[i].abs_diff(b[i]) <= ALIKE)
}

/// Out of the fine texture the one that is wanted. What was filled or painted comes later.
pub(crate) fn straighten(fine: &Texture, face: &Face, r: Raster, nothing: Texel, keep: &[f32]) -> Vec<Texel> {
    if let (Some(eye), Some(focal)) = (r.how.eye, r.how.focal) {
        return projected(fine, face, &r, eye, focal * r.how.size, keep);
    }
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
    let step = face.size / vec2(w as f32, h as f32);
    // What is there instead, if no picture is.
    let gap = |i: usize| {
        let (x, y) = (i % w, i / w);
        let count = |s: Source| of(i).filter(|&k| fine.px[k].source == s).count();
        let (there, open, empty) = (of(i).filter(known).count(), count(Source::Open), count(Source::Empty));
        if there + open + empty == 0 {
            return Some(Source::Outside);
        }
        // One place says for all of the texel whose it is, always the same one: where the art of neighbours fits together, no texel is then
        // of both or of none. Only well within the face there is no neighbour, and what is missing there is a hole.
        let whose = fine.px[(y * down + down / 2) * fine.w + x * across + across / 2].source;
        let own = face.overhang && matches!(whose, Source::Picture(_));
        if face.overhang && !own && !face.well_within((vec2(x as f32, y as f32) + 0.5) * step, step) {
            return Some(Source::Outside);
        }
        if there < open + empty && !own {
            return Some(if empty >= open { Source::Empty } else { Source::Open });
        }
        None
    };
    let gaps: Vec<Option<Source>> = (0..w * h).map(gap).collect();
    let dealt = if r.how.each { dealt(fine, &gaps, of) } else { HashMap::new() };
    let one = |i: usize| {
        if let Some(source) = gaps[i] {
            return Texel { source, ..nothing };
        }
        let there = of(i).filter(known).count();
        let own = &colors[i];
        let thin = || own.iter().skip(1).find(|c| c.1 as f32 >= THIN * there as f32 && !stays(i, c.0));
        let best = dealt.get(&i).copied().unwrap_or_else(|| thin().unwrap_or(&own[0]).2);
        let x = &fine.px[best];
        // What moves has another colour in each frame, so that is only ever chosen.
        let color = if r.how.mix && x.on.is_none() { mixed(own) } else { x.color };
        Texel { color, density: x.density * across.min(down) as f32, on: x.on.map(|_| fine.middle(face, best)), ..*x }
    };
    (0..w * h).map(one).collect()
}

/// A colour that has more than this of a pixel, and more than any other, is what one sees there. So a joint stays open far away, where the
/// mean of it and the stone beside it is nearer to the stone. With less than this the stone gets restless, and slanted joints fall to pieces.
const MOST: f32 = 1.0 / 3.0;

/// How many pixels of the screen there are to a unit of a face so deep, across and down, where one sees it nearest. Of what one stands on that
/// is its middle: what is nearer is below the screen.
fn pixels_there(angle: f32, [high, before]: [f32; 2], focal: f32, tall: f32, deep: f32) -> Vec2 {
    let (sin, cos) = (angle.to_radians().abs().sin(), angle.to_radians().cos());
    let up = if before < deep * sin { deep / 2.0 } else { 0.0 };
    let away = (before + up * sin).max(0.05);
    let down = (cos * away + (high - up * cos) * sin).abs() / (tall * away * away);
    vec2(1.0 / away, down) * focal
}

/// The pixel of the screen a place on the face falls into, counted from the point the eye looks at. None if it is not before the eye.
fn screen(face: &Face, on: Vec2, r: &Raster, [high, before]: [f32; 2], focal: f32) -> Option<[i32; 2]> {
    let angle = r.how.angle.to_radians();
    let up = if angle < 0.0 { on.y } else { face.size.y - on.y };
    let away = before + up * angle.abs().sin();
    let at = vec2(on.x - face.size.x / 2.0 - r.how.aside, (high - up * angle.cos()) / r.tall) * focal / away;
    // The near edge may be below the eye, or behind it.
    (away > 1e-4).then(|| at.floor().as_ivec2().to_array())
}

/// Less than this of a pixel is only where the edge of something kept happens to touch it.
const TOUCHED: f32 = 0.02;

/// All that falls into one pixel of the screen in one colour: that there is most of, if it is a good [part](MOST) of it, or else the one which
/// is nearest to the mean; or the mean itself. `keep`: for each picture, how much of its colour is left at least where it is thinner than that.
fn projected(fine: &Texture, face: &Face, r: &Raster, eye: [f32; 2], focal: f32, keep: &[f32]) -> Vec<Texel> {
    let mut all: HashMap<[i32; 2], Vec<usize>> = HashMap::new();
    for i in (0..fine.px.len()).filter(|&i| matches!(fine.px[i].source, Source::Picture(_))) {
        if let Some(at) = screen(face, fine.middle(face, i), r, eye, focal) {
            all.entry(at).or_default().push(i);
        }
    }
    let kept = |i: usize| if let Source::Picture(k) = fine.px[i].source { keep.get(k).copied().unwrap_or(0.0) } else { 0.0 };
    let one = |of: &Vec<usize>| {
        let (thin, rest): (Vec<usize>, Vec<usize>) = of.iter().partition(|&&i| kept(i) > 0.0);
        let (best, mut color) = one_color(fine, if rest.is_empty() { &thin } else { &rest }, r.how.mix)?;
        let part = thin.len() as f32 / of.len() as f32;
        if !rest.is_empty()
            && part > TOUCHED
            && let Some((_, line)) = one_color(fine, &thin, true)
        {
            // Fainter the thinner it is, but less so than it would be, and never gone.
            let least = thin.iter().map(|&i| kept(i)).fold(0.0, f32::max);
            let much = if part > MOST && !r.how.mix { 1.0 } else { part.sqrt().max(least).min(1.0) };
            (0..3).for_each(|k| color[k] = (f32::from(color[k]) + (f32::from(line[k]) - f32::from(color[k])) * much).round() as u8);
        }
        let x = &fine.px[best];
        // What moves has another colour in each frame, so that is only ever chosen.
        let color = if x.on.is_none() { color } else { x.color };
        Some(Texel { color, on: x.on.map(|_| fine.middle(face, best)), ..*x })
    };
    let pixels: HashMap<[i32; 2], Texel> = all.iter().filter_map(|(at, of)| Some((*at, one(of)?))).collect();
    let [w, h] = r.size;
    let texel = |i: usize| {
        let on = (vec2((i % w) as f32, (i / w) as f32) + 0.5) / vec2(w as f32, h as f32) * face.size;
        let there = fine.px[fine.texel(face, on)];
        // Where a pixel is so small that nothing was looked at within it, it is what lies there.
        let pixel = || screen(face, on, r, eye, focal).and_then(|at| pixels.get(&at).copied());
        if matches!(there.source, Source::Picture(_)) { pixel().unwrap_or(there) } else { there }
    };
    (0..w * h).map(texel).collect()
}

/// One colour for all of these texels, and one of them that has it, or nearly so.
fn one_color(fine: &Texture, of: &[usize], mix: bool) -> Option<(usize, Rgba)> {
    let mut colors: Vec<(Rgba, usize, usize)> = Vec::new();
    for &i in of {
        let c = fine.px[i].color;
        match colors.iter_mut().find(|o| o.0 == c) {
            Some(o) => o.1 += 1,
            None => colors.push((c, 1, i)),
        }
    }
    let mean = mixed(&colors);
    let apart = |c: Rgba| (0..3).map(|k| u32::from(c[k].abs_diff(mean[k])).pow(2)).sum::<u32>();
    let most = colors.iter().max_by_key(|c| (c.1, std::cmp::Reverse(c.2))).filter(|c| c.1 as f32 > MOST * of.len() as f32);
    let best = most.or_else(|| colors.iter().min_by_key(|c| (apart(c.0), c.2)))?;
    Some((best.2, if mix { mean } else { best.0 }))
}

/// Of which picture, and where in it.
type Pixel = (usize, [usize; 2]);

/// Which pixel of the art each texel gets, as the place it is seen at, so that none is there twice while another one has nothing. Those that
/// have most of a texel come first. Of several that have as much it is the one that comes first in the texel, and the next texel is for the
/// next one: so on a tile turned by a quarter, where two pixels share two texels, the upper one goes to the left and the lower one to the
/// right, everywhere alike. For what is left over, texels or pixels, there is nothing here.
fn dealt<I: Iterator<Item = usize>>(fine: &Texture, gaps: &[Option<Source>], of: impl Fn(usize) -> I) -> HashMap<usize, usize> {
    // How much of a texel, which one, the first place there, and the pixel.
    let mut all: Vec<(usize, usize, usize, Pixel)> = Vec::new();
    for i in (0..gaps.len()).filter(|&i| gaps[i].is_none()) {
        let from = all.len();
        for k in of(i) {
            let Source::Picture(picture) = fine.px[k].source else { continue };
            let pixel = (picture, fine.px[k].pixel);
            match all[from..].iter_mut().find(|a| a.3 == pixel) {
                Some(a) => a.0 += 1,
                None => all.push((1, i, k, pixel)),
            }
        }
    }
    all.sort_by_key(|a| (std::cmp::Reverse(a.0), a.1, a.2));
    let (mut out, mut gone) = (HashMap::new(), HashSet::new());
    for (_, i, k, pixel) in all {
        if !out.contains_key(&i) && gone.insert(pixel) {
            out.insert(i, k);
        }
    }
    out
}

/// As light adds up, and not the numbers.
fn mixed(colors: &[(Rgba, usize, usize)]) -> Rgba {
    let all = colors.iter().map(|c| c.1).sum::<usize>().max(1) as f32;
    let one = |i: usize| (colors.iter().map(|c| (f32::from(c.0[i]) / 255.0).powf(2.2) * c.1 as f32).sum::<f32>() / all).powf(1.0 / 2.2);
    let [r, g, b] = [0, 1, 2].map(|i| (one(i) * 255.0).round() as u8);
    [r, g, b, 255]
}
