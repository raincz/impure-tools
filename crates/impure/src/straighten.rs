//! Pixels that were drawn aslant or squashed lie on a face as slivers and diamonds, each of another form. One sees that something is wrong
//! without knowing what. So, if asked, a finished texture is laid out anew in a raster of its own: square texels, all alike, and about as many
//! as there are pixels in the art. It is looked at much finer first, and each new texel then takes what is most of it, or a mixture.
//!
//! What is square on the face is not square on a screen that shows it aslant. So the raster may also be that of a screen, at an `angle` to the
//! face and with an `eye` before it: then the texture stays as fine as it was looked at, and all of it that falls into one pixel of that
//! screen gets one colour.
//!
//! With one eye for a whole model all its floors and ceilings are seen on the same screen, and a pixel that lies across the edge of two faces
//! has one colour on both.
//!
//! That a pixel is lost here and there, and another one there twice, cannot be helped: both, every pixel and all of one form, cannot be had.

use crate::geometry::Face;
use crate::image::Rgba;
use crate::model::Picture;
use crate::remap::{Source, Texel, Texture, each_mut};
use glam::{Vec2, vec2};
use serde::Deserialize;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(try_from = "Said")]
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
    /// Instead of that one eye for the whole model, at this place in its space, which looks level along -z. Each flat face that lies on a floor or
    /// a ceiling is straightened as seen from there, and any other as if nothing were said of an eye. In a file it is an `eye` with three
    /// numbers.
    pub eye_at: Option<[f32; 3]>,
    /// How far to the right of the middle of the face the eye is.
    pub aside: f32,
    /// How many pixels wide something of width 1 is at distance 1, as the art was drawn. Only with an `eye`.
    pub focal: Option<f32>,
    pub off: bool,
}

/// As it is written in a file, where an `eye` has two numbers or three.
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Said {
    fine: usize,
    size: f32,
    mix: bool,
    tall: Option<f32>,
    each: bool,
    angle: f32,
    eye: Option<Vec<f32>>,
    aside: f32,
    focal: Option<f32>,
    off: bool,
}

impl Default for Said {
    fn default() -> Said {
        let Straighten { fine, size, mix, tall, each, angle, aside, focal, off, .. } = Straighten::default();
        Said { fine, size, mix, tall, each, angle, eye: None, aside, focal, off }
    }
}

impl TryFrom<Said> for Straighten {
    type Error = String;

    fn try_from(s: Said) -> Result<Straighten, String> {
        let (eye, eye_at) = match s.eye.as_deref() {
            None => (None, None),
            Some(&[high, before]) => (Some([high, before]), None),
            Some(&[x, y, z]) => (None, Some([x, y, z])),
            Some(_) => {
                return Err("an eye has two numbers, above and before the near edge of each face, or three, its place in the model".into());
            }
        };
        let Said { fine, size, mix, tall, each, angle, aside, focal, off, .. } = s;
        Ok(Straighten { fine, size, mix, tall, each, angle, eye, eye_at, aside, focal, off })
    }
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
            how: Straighten {
                eye: self.eye.map(|[high, before]| [high, before + a as f32 - 1.0]),
                eye_at: self.eye_at.map(|[x, y, z]| [x - s as f32, y, z + a as f32 - 1.0]),
                aside: if self.eye_at.is_some() { self.aside } else { self.aside - s as f32 },
                ..self
            },
        };
        (0..=ahead).flat_map(|a| (-side..=side).map(move |s| one(a, s))).collect()
    }

    /// Whether all of the model is seen from one eye.
    pub fn one_eye(&self) -> bool {
        self.eye_at.is_some() && !self.off
    }

    /// Whether that face is made for somebody who sees it in perspective.
    pub fn projects(&self, face: &Face) -> bool {
        !self.off && (self.eye.is_some() || self.eye_at.is_some() && face.is_level())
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
        const FOCAL: &str = "an eye needs a focal: how many pixels wide something of width 1 is at distance 1";
        if let Some(at) = self.eye_at {
            let wrong = |why: &str| Err(format!("with an eye that has a place in the model {why}"));
            return if self.eye.is_some() {
                wrong("there is no other one for each face")
            } else if self.aside != 0.0 {
                wrong("aside has no meaning: its first number says how far to the right it is")
            } else if self.angle != 0.0 && self.angle != 90.0 {
                wrong("the angle is always 90, as it looks level at floors and ceilings: leave it out")
            } else if self.each {
                wrong("each is of no use")
            } else if at.iter().any(|v| !v.is_finite()) {
                wrong("that has to be three numbers")
            } else if self.focal.is_none() || !positive(self.focal) {
                Err(FOCAL.into())
            } else {
                Ok(())
            };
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
            return Err(FOCAL.into());
        }
        if self.each { Err("each is of no use with an eye".into()) } else { Ok(()) }
    }
}

impl Default for Straighten {
    fn default() -> Straighten {
        Straighten {
            fine: 4,
            size: 1.0,
            mix: false,
            tall: None,
            each: false,
            angle: 0.0,
            eye: None,
            eye_at: None,
            aside: 0.0,
            focal: None,
            off: false,
        }
    }
}

/// Where a face is before the eye, and how it is turned to it.
#[derive(Debug, Clone, Copy)]
struct Seat {
    /// The eye above the near edge, before it, and to the right of the middle of the face.
    high: f32,
    before: f32,
    aside: f32,
    /// Between the face and the screen, in degrees; only what a ceiling does with the texture is in `ahead` already.
    angle: f32,
    /// On the texture: to the right for who looks, and away from them.
    right: Vec2,
    ahead: Vec2,
    /// The same eye sees other faces as well.
    shared: bool,
}

impl Seat {
    fn new(how: &Straighten, face: &Face) -> Option<Seat> {
        if let Some([x, y, z]) = how.eye_at {
            let [origin, right, down] = face.frame().filter(|_| face.is_level())?;
            let (right, down) = (right / face.size.x, down / face.size.y);
            // Turned by quarters it is exactly that, and a pixel does not change its place by the arithmetic.
            let whole = |v: f32| if (v - v.round()).abs() < 1e-4 { v.round() } else { v };
            let on = |a: f32, b: f32| vec2(whole(a), whole(b));
            let mut s = Seat {
                high: y - origin.y,
                before: 0.0,
                aside: 0.0,
                angle: 90.0,
                right: on(right.x, down.x),
                ahead: on(-right.z, -down.z),
                shared: true,
            };
            s.before = z - origin.z + s.near(face);
            s.aside = x - origin.x - (face.size / 2.0).dot(s.right);
            return Some(s);
        }
        let ahead = vec2(0.0, if how.angle < 0.0 { 1.0 } else { -1.0 });
        how.eye.map(|[high, before]| Seat { high, before, aside: how.aside, angle: how.angle, right: Vec2::X, ahead, shared: false })
    }

    /// Where on the way ahead the texture begins.
    fn near(&self, face: &Face) -> f32 {
        (face.size.x * self.ahead.x).min(0.0) + (face.size.y * self.ahead.y).min(0.0)
    }

    /// How deep the texture is, seen from there.
    fn deep(&self, face: &Face) -> f32 {
        face.size.dot(self.ahead.abs())
    }
}

/// For numbers of pixels and colours, of which there are millions: the usual one is made for keys that somebody may have chosen to do harm, and
/// takes most of the time here.
#[derive(Default)]
pub(crate) struct Quick(u64);

impl Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        for part in bytes.chunks(8) {
            let mut all = [0; 8];
            all[..part.len()].copy_from_slice(part);
            self.write_u64(u64::from_le_bytes(all));
        }
    }

    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_u32(&mut self, v: u32) {
        self.write_u64(v.into());
    }

    fn write_i32(&mut self, v: i32) {
        self.write_u64(u64::from(v.cast_unsigned()));
    }

    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }

    fn finish(&self) -> u64 {
        // The low bits choose the place, and only the high ones depend on all of it.
        self.0.rotate_left(26)
    }
}

type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

/// How much of the art is on a texture with a texel for every pixel at least: the same for all faces that show the same.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Measure {
    /// How many texels show something, and how many pixels that is.
    known: f32,
    pixels: f32,
}

impl Measure {
    pub fn new(t: &Texture, face: &Face, pictures: &[Picture]) -> Measure {
        // Texels that an edge only touches are there as well. Where none is to be cut they would make it one too many.
        let counts = |i: usize| !face.overhang || face.has(t.middle(face, i), Vec2::ZERO);
        // In a cutout what was only made is as fine as whoever made it liked, and says nothing of the art. If there is nothing else it has to do.
        let art = |k: usize, x: &Texel| pictures[k].cutout.is_none() || pictures[k].is_drawn(x.pixel);
        let measure = |all: bool| {
            let (mut known, mut pixels, mut last) = (0usize, HashSet::<_, BuildHasherDefault<Quick>>::default(), None);
            for (i, x) in t.px.iter().enumerate() {
                let Source::Picture(k) = x.source else { continue };
                if counts(i) && (all || art(k, x)) {
                    known += 1;
                    let pixel = (k, pictures[k].drawn_pixel(x.pixel));
                    if last != Some(pixel) {
                        pixels.insert(pixel);
                        last = Some(pixel);
                    }
                }
            }
            Measure { known: known as f32, pixels: pixels.len() as f32 }
        };
        Some(measure(false)).filter(|m| m.known > 0.0).unwrap_or_else(|| measure(true))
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
    /// With an eye: where that is, and its focal for the pixels there are in the end.
    seat: Option<(Seat, f32)>,
}

impl Raster {
    /// Whether it is that of a screen, which takes the [runs](Runs) of the texture before.
    pub fn projects(&self) -> bool {
        self.seat.is_some()
    }

    /// How many texels there are before, across and down.
    pub fn before(&self) -> Vec2 {
        self.look.unwrap_or(vec2((self.size[0] * self.parts[0]) as f32, (self.size[1] * self.parts[1]) as f32))
    }
}

/// `t`: with a texel for every pixel at least, and `measure` of that. As many square ones as there are pixels, or `density` to a unit. None if it
/// is like that already.
pub(crate) fn raster(
    how: Straighten,
    t: &Texture,
    face: &Face,
    measure: Measure,
    tall: f32,
    density: Option<f32>,
    most: usize,
) -> Option<Raster> {
    let seat = Seat::new(&how, face).zip(how.focal.map(|f| f * how.size));
    // A wall is not on the screen of who looks at the floor.
    let angle = if how.eye_at.is_some() { 0.0 } else { how.angle };
    // What is seen aslant is pressed together on the screen, so it has to be the higher on the face.
    let tall = how.tall.unwrap_or(tall) / if seat.is_none() { angle.to_radians().cos() } else { 1.0 };
    let Measure { known, pixels } = measure;
    if known == 0.0 {
        return None;
    }
    let old = vec2(t.w as f32, t.h as f32);
    let texel = face.size / old;
    let art = (pixels * tall / (known * texel.element_product())).sqrt();
    let rate = match density {
        Some(d) => d,
        None => {
            // Nearly each texel a pixel of its own, and as good as square: there is more to lose than to put straight.
            if seat.is_none() && pixels > 0.9 * known && (texel.y / texel.x / tall).ln().abs() < 0.2 {
                return None;
            }
            art
        }
    };
    if let Some((s, focal)) = seat {
        let places = how.fine.max(4) as f32;
        let seen = pixels_there(&s, focal, tall, s.deep(face));
        // The same for all places, so that it is looked at only once. Finer than what comes out, or each pixel would get the colour of a
        // single place and thin lines would fall to pieces.
        let mut rate = rate * if density.is_some() { 1.0 } else { places * how.size };
        if density.is_none() && s.shared && s.before >= 0.0 {
            // The art need not be as fine as the pixels are that one sees nearest. What goes on below the eye is hardly ever in view.
            rate = rate.max(seen.map_or(0.0, |v| v.x.max(v.y * tall)) * places);
        }
        let whole = |v: Vec2| v.round().clamp(Vec2::ONE, Vec2::splat(most as f32));
        let look = whole(face.size * vec2(rate, rate / tall));
        // But only as large as it takes there: most of what is far away nobody could see.
        // The texture may lie another way than one looks.
        let there = |v: Vec2| s.right.abs() * v.x + s.ahead.abs() * v.y * leaning(&s, tall, face);
        // And what is behind the eye only has to be there, about as it was drawn.
        let size = whole(face.size * seen.map_or(vec2(art, art / tall), |v| there(v) * how.fine as f32));
        return Some(Raster { size: [size.x as usize, size.y as usize], parts: [1, 1], look: Some(look), tall, how, seat });
    }
    let rate = rate * how.size;
    let size = (face.size * vec2(rate, rate / tall)).round().clamp(Vec2::ONE, Vec2::splat(most as f32));
    let parts = |new: f32| ((how.fine as f32 / how.size).round() as usize).min((most as f32 / new) as usize).max(1);
    Some(Raster { size: [size.x as usize, size.y as usize], parts: [parts(size.x), parts(size.y)], look: None, tall, how, seat })
}

/// With such a part of a texel something is still kept that would be gone everywhere else: a joint that is thinner than a texel.
const THIN: f32 = 0.25;
/// Colours that are no further apart, in each of red, green and blue, are as good as the same.
const ALIKE: u8 = 40;

fn alike(a: Rgba, b: Rgba) -> bool {
    (0..3).all(|i| a[i].abs_diff(b[i]) <= ALIKE)
}

/// Out of the fine texture the one that is wanted. What was filled or painted comes later. If one eye sees several faces also what they need to
/// be [joined](join).
/// `runs`: of the fine one, if they are known.
pub(crate) fn straighten(
    fine: &Texture,
    runs: Option<&Runs>,
    face: &Face,
    r: Raster,
    nothing: Texel,
    pictures: &[Picture],
) -> (Vec<Texel>, Option<Edge>) {
    if let Some(seat) = r.seat {
        return match runs {
            Some(runs) => projected(fine, runs, face, &r, seat, pictures),
            None => projected(fine, &Runs::new(fine, pictures), face, &r, seat, pictures),
        };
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
    let dealt = if r.how.each { dealt(fine, &gaps, pictures, of) } else { HashMap::new() };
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
        let color = if r.how.mix && x.on.is_none() { mixed(own.iter().map(|c| (c.0, c.1 as f32))) } else { x.color };
        Texel { color, density: x.density * across.min(down) as f32, on: x.on.map(|_| fine.middle(face, best)), ..*x }
    };
    ((0..w * h).map(one).collect(), None)
}

/// A colour that has more than this of a pixel, and more than any other, is what one sees there. So a joint stays open far away, where the
/// mean of it and the stone beside it is nearer to the stone. With less than this the stone gets restless, and slanted joints fall to pieces.
const MOST: f32 = 1.0 / 3.0;

/// How many pixels of the screen there are to a unit of a face so deep, across and down, where one sees it nearest. Of what one stands on that
/// is its middle: what is nearer is below the screen. None if all of it is behind the eye.
fn pixels_there(s: &Seat, focal: f32, tall: f32, deep: f32) -> Option<Vec2> {
    let (sin, cos) = (s.angle.to_radians().abs().sin(), s.angle.to_radians().cos());
    let (high, before) = (s.high, s.before);
    if s.shared && before + deep <= 0.0 {
        return None;
    }
    let up = if s.shared && before < 0.0 {
        // It goes on below the eye and behind it. As if it began there; and nobody looks down so steeply that they see what is nearer than twice
        // the height of the eye.
        (deep / 2.0).max(2.0 * high.abs()) - before
    } else if before < deep * sin {
        deep / 2.0
    } else {
        0.0
    };
    let away = (before + up * sin).max(0.05);
    let down = (cos * away + (high - up * cos) * sin).abs() / (tall * away * away);
    Some(vec2(1.0 / away, down) * focal)
}

/// How many times as many rows a face needs that lies to the side of the eye. There the pixels of the screen lean on it, by so many of their
/// widths for each height, and if one row is shifted too far against the next their edges are teeth. Nobody sees what is more than half as far
/// to the side as it is ahead.
fn leaning(s: &Seat, tall: f32, face: &Face) -> f32 {
    if !s.shared || s.before <= 0.0 {
        return 1.0;
    }
    let side = (s.aside.abs() + face.size.dot(s.right.abs()) / 2.0).min(s.before / 2.0);
    (side * tall / s.high.abs() / 2.0).max(1.0)
}

/// A face as it is on the screen, with all that is the same for each place on it.
struct Screen {
    seat: Seat,
    tall: f32,
    focal: f32,
    near: f32,
    middle: Vec2,
    sin: f32,
    cos: f32,
}

impl Screen {
    fn new(face: &Face, tall: f32, seat: Seat, focal: f32) -> Screen {
        let angle = seat.angle.to_radians();
        Screen { seat, tall, focal, near: seat.near(face), middle: face.size / 2.0, sin: angle.abs().sin(), cos: angle.cos() }
    }

    /// The pixel a place on the face falls into, counted from the point the eye looks at. None if it is not before the eye.
    fn pixel(&self, on: Vec2) -> Option<[i32; 2]> {
        let s = &self.seat;
        let up = on.dot(s.ahead) - self.near;
        let away = s.before + up * self.sin;
        let at = vec2((on - self.middle).dot(s.right) - s.aside, (s.high - up * self.cos) / self.tall) * self.focal / away;
        // The near edge may be below the eye, or behind it.
        (away > 1e-4).then(|| at.floor().as_ivec2().to_array())
    }

    /// The same for all texels of a texture this large.
    fn of(&self, face: &Face, size: [usize; 2]) -> Lines {
        let s = &self.seat;
        let level = s.ahead.x == 0.0 && s.right.y == 0.0;
        let one = |x: usize| ((on_face(face, size, x).x - self.middle.x) * s.right.x - s.aside) * self.focal;
        Lines { size, columns: level.then(|| (0..size[0]).map(one).collect()) }
    }
}

/// Mostly all of a row is as far away, and there is only one number to be divided by that for each texel. Millions of them are asked for.
struct Lines {
    size: [usize; 2],
    /// None if the rows lie another way.
    columns: Option<Vec<f32>>,
}

enum Line<'a> {
    /// How far away it is, and which row of the screen.
    Level(&'a [f32], f32, i32),
    /// Behind the eye.
    Nowhere,
    /// The number of its first texel.
    Aslant(usize),
}

impl Lines {
    fn row(&self, screen: &Screen, face: &Face, y: usize) -> Line<'_> {
        let Some(columns) = &self.columns else { return Line::Aslant(y * self.size[0]) };
        let s = &screen.seat;
        let up = on_face(face, self.size, y * self.size[0]).dot(s.ahead) - screen.near;
        let away = s.before + up * screen.sin;
        let high = (s.high - up * screen.cos) / screen.tall * screen.focal / away;
        if away > 1e-4 { Line::Level(columns, away, high.floor() as i32) } else { Line::Nowhere }
    }

    /// [`Screen::pixel`] of a texel in this row.
    fn pixel(&self, screen: &Screen, face: &Face, line: &Line, x: usize) -> Option<[i32; 2]> {
        match line {
            Line::Level(columns, away, y) => Some([(columns[x] / away).floor() as i32, *y]),
            Line::Nowhere => None,
            Line::Aslant(first) => screen.pixel(on_face(face, self.size, first + x)),
        }
    }
}

/// A number for each pixel of the screen, as they come.
struct Numbers {
    /// Where these are expected, and how many side by side: found at once there.
    from: [i32; 2],
    size: [usize; 2],
    near: Vec<u32>,
    /// All others.
    far: QuickMap<[i32; 2], u32>,
    all: Vec<[i32; 2]>,
}

impl Numbers {
    /// `corners`: of what is seen. `most`: more room than this is not to be taken.
    fn new(corners: &[[i32; 2]], most: usize) -> Numbers {
        let of = |k: usize| (corners.iter().map(|c| c[k]).min().unwrap_or(0), corners.iter().map(|c| c[k]).max().unwrap_or(0));
        let (x, y) = (of(0), of(1));
        let size = [x, y].map(|(from, to)| (i64::from(to) - i64::from(from) + 1) as usize);
        let size = if size[0].saturating_mul(size[1]) <= most { size } else { [0; 2] };
        Numbers { from: [x.0, y.0], size, near: vec![u32::MAX; size[0] * size[1]], far: QuickMap::default(), all: Vec::new() }
    }

    fn place(&self, [x, y]: [i32; 2]) -> Option<usize> {
        let at = |v: i32, k: usize| usize::try_from(i64::from(v) - i64::from(self.from[k])).ok().filter(|&v| v < self.size[k]);
        Some(at(y, 1)? * self.size[0] + at(x, 0)?)
    }

    fn get(&self, at: [i32; 2]) -> Option<usize> {
        let n = match self.place(at) {
            Some(i) => Some(self.near[i]).filter(|&n| n != u32::MAX),
            None => self.far.get(&at).copied(),
        };
        n.map(|n| n as usize)
    }

    fn take(&mut self, at: [i32; 2]) -> u32 {
        let new = self.all.len() as u32;
        let n = match self.place(at) {
            Some(i) => {
                if self.near[i] == u32::MAX {
                    self.near[i] = new;
                }
                self.near[i]
            }
            None => *self.far.entry(at).or_insert(new),
        };
        if n == new {
            self.all.push(at);
        }
        n
    }
}

/// Whether a pixel of the screen goes on beyond a face, which is a rectangle on a floor or a ceiling.
fn crosses(face: &Face, at: [i32; 2], tall: f32, s: &Seat, focal: f32) -> bool {
    let [x, y] = at.map(|v| v as f32);
    let inside = |corner: Vec2| {
        let away = s.high * focal / (tall * corner.y);
        let on =
            s.right * (corner.x * away / focal + s.aside + (face.size / 2.0).dot(s.right)) + s.ahead * (away - s.before + s.near(face));
        // At the horizon it is nowhere.
        away.is_finite() && away > 0.0 && on.cmpge(Vec2::ZERO).all() && on.cmple(face.size).all()
    };
    ![vec2(x, y), vec2(x + 1.0, y), vec2(x, y + 1.0), vec2(x + 1.0, y + 1.0)].into_iter().all(inside)
}

/// Less than this of a pixel is only where the edge of something kept happens to touch it.
const TOUCHED: f32 = 0.02;

/// How much of a pixel of the screen has one colour, and which texel is the first of these.
#[derive(Debug, Clone, Copy)]
struct Share {
    color: Rgba,
    much: f32,
    /// How much of its colour is left at least, if it is thin. What is as any other has 0, and counts by itself.
    keep: f32,
    /// Small, as there are millions of these.
    first: u32,
}

impl Share {
    /// More of the same.
    fn more(&mut self, new: Share) {
        (self.much, self.keep) = (self.much + new.much, self.keep.max(new.keep));
    }

    fn alike(&self, o: &Share) -> bool {
        self.color == o.color && (self.keep > 0.0) == (o.keep > 0.0)
    }
}

/// One more of a colour.
fn add(all: &mut Vec<Share>, new: Share) {
    match all.iter_mut().find(|o| o.alike(&new)) {
        Some(o) => o.more(new),
        None => all.push(new),
    }
}

/// [`add`] for all of these, one after the other. There may be hundreds, each of another colour. `at` is only room for it, to be used again.
fn shares_of(of: &[Share], at: &mut QuickMap<u64, usize>) -> Vec<Share> {
    let mut all: Vec<Share> = Vec::new();
    if of.len() <= 32 {
        of.iter().for_each(|&new| add(&mut all, new));
        return all;
    }
    at.clear();
    for &new in of {
        match at.entry(u64::from(u32::from_le_bytes(new.color)) << 1 | u64::from(new.keep > 0.0)) {
            Entry::Occupied(o) => all[*o.get()].more(new),
            Entry::Vacant(v) => {
                v.insert(all.len());
                all.push(new);
            }
        }
    }
    all
}

/// One texel by itself.
fn share(fine: &Texture, pictures: &[Picture], i: usize) -> Share {
    let x = &fine.px[i];
    let keep = if let Source::Picture(k) = x.source { pictures[k].keeps(x.pixel) } else { 0.0 };
    Share { color: x.color, much: 1.0, keep, first: i as u32 }
}

/// A fine texture in short: where it shows something, in each row the texels side by side that are the same pixel, and where they end. It is
/// looked at so finely that these are several, and it is large; so those faces that share one need not all go through it.
pub(crate) struct Runs(Vec<(Share, usize)>);

impl Runs {
    pub fn new(fine: &Texture, pictures: &[Picture]) -> Runs {
        let mut out: Vec<(Share, usize)> = Vec::new();
        for (y, row) in fine.px.chunks(fine.w).enumerate() {
            let mut from = y * fine.w;
            for of in row.chunk_by(|a, b| (a.pixel, a.source, a.color) == (b.pixel, b.source, b.color)) {
                if matches!(of[0].source, Source::Picture(_)) {
                    out.push((share(fine, pictures, from), from + of.len()));
                }
                from += of.len();
            }
        }
        Runs(out)
    }
}

/// What a face has of the pixels that go on beyond it.
pub(crate) struct Edge {
    pixels: QuickMap<[i32; 2], Vec<(Share, Texel)>>,
    /// How large a texel is that counts as one there.
    texel: f32,
}

/// All that falls into one pixel of the screen in one colour: that there is most of, if it is a good [part](MOST) of it, or else the one which
/// is nearest to the mean; or the mean itself. What a picture [keeps](Picture::keep) is left where it is thinner than that.
fn projected(
    fine: &Texture,
    runs: &Runs,
    face: &Face,
    r: &Raster,
    (seat, focal): (Seat, f32),
    pictures: &[Picture],
) -> (Vec<Texel>, Option<Edge>) {
    let screen = Screen::new(face, r.tall, seat, focal);
    let lines = screen.of(face, [fine.w, fine.h]);
    let corners: Vec<[i32; 2]> = [0, fine.w - 1, (fine.h - 1) * fine.w, fine.h * fine.w - 1]
        .into_iter()
        .filter_map(|i| screen.pixel(fine.middle(face, i)))
        .collect();
    let mut number = Numbers::new(&corners, 4 * fine.px.len());
    // Each pixel gets what falls into it, in that order.
    let mut parts: Vec<(u32, Share)> = Vec::with_capacity(runs.0.len());
    for row in runs.0.chunk_by(|a, b| a.0.first as usize / fine.w == b.0.first as usize / fine.w) {
        let y = row[0].0.first as usize / fine.w;
        let line = lines.row(&screen, face, y);
        let at = |i: usize| lines.pixel(&screen, face, &line, i - y * fine.w);
        for (share, to) in row {
            let mut put = |from: usize, to: usize, pixel: Option<[i32; 2]>| {
                if let Some(pixel) = pixel {
                    parts.push((number.take(pixel), Share { much: (to - from) as f32, first: from as u32, ..*share }));
                }
            };
            let mut from = share.first as usize;
            let mut pixel = at(from);
            // In such a row one gets on only one way: with both ends of a run in one pixel all of it is.
            if lines.columns.is_none() || at(to - 1) != pixel {
                for i in from + 1..*to {
                    let next = at(i);
                    if next != pixel {
                        put(from, i, pixel);
                        (from, pixel) = (i, next);
                    }
                }
            }
            put(from, *to, pixel);
        }
    }
    // Where in a row of all those of one pixel begin.
    let mut begins = vec![0; number.all.len() + 1];
    parts.iter().for_each(|p| begins[p.0 as usize + 1] += 1);
    (1..begins.len()).for_each(|n| begins[n] += begins[n - 1]);
    let mut sorted = vec![Share { color: [0; 4], much: 0.0, keep: 0.0, first: 0 }; parts.len()];
    let mut next = begins.clone();
    for (n, share) in parts {
        sorted[next[n as usize]] = share;
        next[n as usize] += 1;
    }
    // Of any other shape one would have to look closer to see whether a pixel is all on it.
    let whole = face.is_rectangle();
    let beyond = |at: [i32; 2]| seat.shared && (!whole || crosses(face, at, r.tall, &seat, focal));
    let mut edge = Edge { pixels: QuickMap::default(), texel: (face.size / vec2(fine.w as f32, fine.h as f32)).element_product() };
    let mut pixels: Vec<Option<Texel>> = vec![None; number.all.len()];
    let mut room = QuickMap::default();
    for (n, &at) in number.all.iter().enumerate() {
        let shares = shares_of(&sorted[begins[n]..begins[n + 1]], &mut room);
        if let Some((best, color)) = one_of(&shares, r.how.mix) {
            let x = &fine.px[best];
            // What moves has another colour in each frame, so that is only ever chosen.
            let color = if x.on.is_none() { color } else { x.color };
            pixels[n] = Some(Texel { color, on: x.on.map(|_| fine.middle(face, best)), ..*x });
        }
        if beyond(at) {
            edge.pixels.insert(at, shares.into_iter().map(|s| (s, fine.px[s.first as usize])).collect());
        }
    }
    let [w, h] = r.size;
    // Mostly the next one is of the same pixel.
    let mut last: Option<([i32; 2], Option<Texel>)> = None;
    let lines = screen.of(face, r.size);
    let mut texel = |i: usize, line: &Line| {
        let on = on_face(face, r.size, i);
        let k = fine.texel(face, on);
        let there = fine.px[k];
        if !matches!(there.source, Source::Picture(_)) {
            return there;
        }
        let Some(at) = lines.pixel(&screen, face, line, i % w) else { return there };
        let new = last.filter(|l| l.0 == at).map_or_else(|| number.get(at).and_then(|n| pixels[n]), |l| l.1);
        last = Some((at, new));
        // Where a pixel is so small that nothing was looked at within it, it is what lies there.
        new.unwrap_or_else(|| {
            if beyond(at) {
                edge.pixels.entry(at).or_insert_with(|| vec![(share(fine, pictures, k), there)]);
            }
            there
        })
    };
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let line = lines.row(&screen, face, y);
        px.extend((y * w..(y + 1) * w).map(|i| texel(i, &line)));
    }
    (px, seat.shared.then_some(edge))
}

/// The middle of a texel of the texture there is in the end.
fn on_face(face: &Face, [w, h]: [usize; 2], i: usize) -> Vec2 {
    (vec2((i % w) as f32, (i / w) as f32) + 0.5) / vec2(w as f32, h as f32) * face.size
}

/// The colour a pixel gets, and the first texel that has it, or nearly so.
fn one_of(all: &[Share], mix: bool) -> Option<(usize, Rgba)> {
    let (thin, rest): (Vec<Share>, Vec<Share>) = all.iter().partition(|s| s.keep > 0.0);
    let (best, mut color) = one_color(if rest.is_empty() { &thin } else { &rest }, mix)?;
    let much = |of: &[Share]| of.iter().map(|s| s.much).sum::<f32>();
    let part = much(&thin) / much(all);
    if !rest.is_empty()
        && part > TOUCHED
        && let Some((_, line)) = one_color(&thin, true)
    {
        // Fainter the thinner it is, but less so than it would be, and never gone.
        let least = thin.iter().map(|s| s.keep).fold(0.0, f32::max);
        let much = if part > MOST && !mix { 1.0 } else { part.sqrt().max(least).min(1.0) };
        (0..3).for_each(|k| color[k] = (f32::from(color[k]) + (f32::from(line[k]) - f32::from(color[k])) * much).round() as u8);
    }
    Some((best, color))
}

/// One colour for all of these, and the first texel that has it, or nearly so.
fn one_color(of: &[Share], mix: bool) -> Option<(usize, Rgba)> {
    // Mostly there is one colour that has enough, and nobody asks for the mean.
    let mean = std::cell::LazyCell::new(|| mixed(of.iter().map(|s| (s.color, s.much))));
    let apart = |c: Rgba| (0..3).map(|k| u32::from(c[k].abs_diff(mean[k])).pow(2)).sum::<u32>();
    let all: f32 = of.iter().map(|s| s.much).sum();
    let most = of.iter().max_by(|a, b| a.much.total_cmp(&b.much).then(b.first.cmp(&a.first))).filter(|s| s.much > MOST * all);
    let best = most.or_else(|| of.iter().min_by_key(|s| (apart(s.color), s.first)))?;
    Some((best.first as usize, if mix { *mean } else { best.color }))
}

/// A finished texture, and how it came to be.
pub(crate) struct Finished {
    /// None if it is as it was looked at.
    pub raster: Option<Raster>,
    pub texture: Texture,
    /// If one eye sees several faces.
    pub edge: Option<Edge>,
}

/// Faces that one eye sees, each with its raster and texture: a pixel that lies on several of them, in one plane, gets one colour out of all it
/// covers. Not what moves: that is of one face, and has another colour in each frame.
pub(crate) fn join(faces: &[Face], parts: &mut [Finished]) {
    let seat = |r: &Option<Raster>| r.as_ref().and_then(|r| r.seat);
    // The first face in the same plane, seen from the same side, stands for all.
    let alike = |a: usize, b: usize| {
        let high = |n: usize| seat(&parts[n].raster).filter(|s| s.0.shared).map(|s| s.0.high);
        faces[a].normal().dot(faces[b].normal()) > 0.0 && high(a).zip(high(b)).is_some_and(|(a, b)| (a - b).abs() < 1e-4)
    };
    let plane: Vec<usize> = (0..parts.len()).map(|n| (0..n).find(|&k| alike(k, n)).unwrap_or(n)).collect();
    let mut on: QuickMap<(usize, [i32; 2]), Vec<usize>> = QuickMap::default();
    for (n, edge) in parts.iter().enumerate().filter_map(|(n, p)| Some((n, p.edge.as_ref()?))) {
        edge.pixels.keys().for_each(|&at| on.entry((plane[n], at)).or_default().push(n));
    }
    let one = |(key, of): ((usize, [i32; 2]), Vec<usize>)| {
        let (mut shares, mut texels) = (Vec::new(), Vec::new());
        let edges: Vec<&Edge> = of.iter().filter_map(|&n| parts[n].edge.as_ref()).collect();
        for e in &edges {
            for (s, x) in &e.pixels[&key.1] {
                add(&mut shares, Share { much: s.much * (e.texel / edges[0].texel), first: texels.len() as u32, ..*s });
                texels.push(*x);
            }
        }
        let mix = parts[of[0]].raster.is_some_and(|r| r.how.mix);
        let (best, color) = one_of(&shares, mix).filter(|_| texels.iter().all(|x| x.on.is_none()))?;
        Some((key, Texel { color, ..texels[best] }))
    };
    let joined: QuickMap<(usize, [i32; 2]), Texel> = on.into_iter().filter_map(one).collect();
    each_mut(parts, |n, part| {
        let (Some(r), Some(edge)) = (part.raster, &part.edge) else { return };
        let Some((seat, focal)) = r.seat else { return };
        let screen = Screen::new(&faces[n], r.tall, seat, focal);
        for (i, x) in part.texture.px.iter_mut().enumerate().filter(|(_, x)| matches!(x.source, Source::Picture(_))) {
            let at = screen.pixel(on_face(&faces[n], r.size, i)).filter(|at| edge.pixels.contains_key(at));
            if let Some(new) = at.and_then(|at| joined.get(&(plane[n], at))) {
                *x = *new;
            }
        }
    });
}

/// Of which picture, and where in it.
type Pixel = (usize, [usize; 2]);

/// Which pixel of the art each texel gets, as the place it is seen at, so that none is there twice while another one has nothing. Those that
/// have most of a texel come first. Of several that have as much it is the one that comes first in the texel, and the next texel is for the
/// next one: so on a tile turned by a quarter, where two pixels share two texels, the upper one goes to the left and the lower one to the
/// right, everywhere alike. For what is left over, texels or pixels, there is nothing here.
fn dealt<I: Iterator<Item = usize>>(
    fine: &Texture,
    gaps: &[Option<Source>],
    pictures: &[Picture],
    of: impl Fn(usize) -> I,
) -> HashMap<usize, usize> {
    // How much of a texel, which one, the first place there, and the pixel.
    let mut all: Vec<(usize, usize, usize, Pixel)> = Vec::new();
    for i in (0..gaps.len()).filter(|&i| gaps[i].is_none()) {
        let from = all.len();
        for k in of(i) {
            let Source::Picture(picture) = fine.px[k].source else { continue };
            let pixel = (picture, pictures[picture].drawn_pixel(fine.px[k].pixel));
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

/// How much light each number stands for.
static LIGHT: LazyLock<[f32; 256]> = LazyLock::new(|| std::array::from_fn(|v| (v as f32 / 255.0).powf(2.2)));

/// As light adds up, and not the numbers.
fn mixed(colors: impl Iterator<Item = (Rgba, f32)> + Clone) -> Rgba {
    let light = &*LIGHT;
    let all = colors.clone().map(|c| c.1).sum::<f32>().max(1e-6);
    let one = |i: usize| (colors.clone().map(|c| light[usize::from(c.0[i])] * c.1).sum::<f32>() / all).powf(1.0 / 2.2);
    let [r, g, b] = [0, 1, 2].map(|i| (one(i) * 255.0).round() as u8);
    [r, g, b, 255]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Form;
    use glam::vec3;

    #[test]
    fn a_whole_row_at_once_is_the_same_as_each_place_by_itself() {
        // On the floor, a square ahead and one to the right; also with its texture lying another way.
        let corners = [vec3(0.5, 0.0, -1.0), vec3(1.5, 0.0, -1.0), vec3(1.5, 0.0, -2.0), vec3(0.5, 0.0, -2.0)];
        let how = Straighten { eye_at: Some([0.1, 0.39, 1.5]), focal: Some(255.0), ..Straighten::default() };
        for turned in 0..4 {
            let corners = (0..4).map(|k| corners[(k + turned) % 4]).collect();
            let face = Face::new("floor".into(), Form::Flat(corners)).unwrap();
            let screen = Screen::new(&face, 1.2, Seat::new(&how, &face).unwrap(), 510.0);
            let size = [83, 61];
            let lines = screen.of(&face, size);
            for i in 0..size[0] * size[1] {
                let row = lines.row(&screen, &face, i / size[0]);
                assert_eq!(lines.pixel(&screen, &face, &row, i % size[0]), screen.pixel(on_face(&face, size, i)), "{turned}: {i}");
            }
        }
    }

    #[test]
    fn a_pixel_keeps_its_number_wherever_it_is() {
        let mut n = Numbers::new(&[[-2, 3], [4, 5]], 100);
        let all = [[-2, 3], [4, 5], [5, 5], [i32::MAX, i32::MIN], [0, 4]];
        assert_eq!(all.map(|at| n.take(at)), [0, 1, 2, 3, 4]);
        assert_eq!(all.map(|at| n.take(at)), [0, 1, 2, 3, 4]);
        assert!(all.iter().enumerate().all(|(k, &at)| n.get(at) == Some(k) && n.all[k] == at));
        assert_eq!([[0, 3], [9, 9]].map(|at| n.get(at)), [None, None]);
    }
}
