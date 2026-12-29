//! Pictures to work by, for who has no window: enlarged, with numbers to read places off, and with what is tied together drawn in.

use crate::Result;
use crate::geometry::Face;
use crate::image::{Image, Rgba};
use crate::model::Model;
use crate::object::{Impure, Movement, Show, Way, angles, mixed, ways};
use crate::projection::{Projection, View};
use crate::raster::{Hit, Hits};
use crate::remap::{Remap, Texture, seen};
use crate::stand::{self, Eye, Ground};
use glam::{Vec2, Vec3, vec2, vec3};

/// Room for the numbers.
const EDGE: usize = 44;
const BACK: Rgba = [40, 40, 48, 255];
const OUTLINE: Rgba = [0, 255, 255, 255];
const OFF: Rgba = [255, 60, 60, 255];
const WHITE: Rgba = [255; 4];

/// Three by five each, line by line from the top.
const LETTERS: &str = "0123456789abcdefghijklmnopqrstuvwxyz.-_*";
const FORMS: [u16; 40] = [
    0b111_101_101_101_111,
    0b010_110_010_010_111,
    0b111_001_111_100_111,
    0b111_001_111_001_111,
    0b101_101_111_001_001,
    0b111_100_111_001_111,
    0b111_100_111_101_111,
    0b111_001_001_010_010,
    0b111_101_111_101_111,
    0b111_101_111_001_111,
    0b010_101_111_101_101,
    0b110_101_110_101_110,
    0b011_100_100_100_011,
    0b110_101_101_101_110,
    0b111_100_110_100_111,
    0b111_100_110_100_100,
    0b011_100_101_101_011,
    0b101_101_111_101_101,
    0b111_010_010_010_111,
    0b001_001_001_101_010,
    0b101_101_110_101_101,
    0b100_100_100_100_111,
    0b101_111_111_101_101,
    0b110_101_101_101_101,
    0b010_101_101_101_010,
    0b110_101_110_100_100,
    0b010_101_101_111_011,
    0b110_101_110_101_101,
    0b011_100_010_001_110,
    0b111_010_010_010_010,
    0b101_101_101_101_111,
    0b101_101_101_101_010,
    0b101_101_111_111_101,
    0b101_101_010_101_101,
    0b101_101_010_010_010,
    0b111_001_010_100_111,
    0b000_000_000_000_010,
    0b000_000_111_000_000,
    0b000_000_000_000_111,
    0b101_010_101_000_000,
];

impl Image {
    fn blend(&mut self, x: i32, y: i32, c: Rgba, much: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let p = &mut self.px[y as usize * self.w + x as usize];
        for i in 0..3 {
            p[i] = (f32::from(p[i]) * (1.0 - much) + f32::from(c[i]) * much).round() as u8;
        }
        p[3] = 255;
    }

    fn line(&mut self, a: Vec2, b: Vec2, wide: i32, c: Rgba) {
        // Nothing far outside takes any time.
        let far = 4.0 * (self.w + self.h) as f32;
        if !(a.is_finite() && b.is_finite()) || a.abs().max_element() > far || b.abs().max_element() > far {
            return;
        }
        let steps = (b - a).abs().max_element().ceil().max(1.0);
        for i in 0..=steps as usize {
            let p = a.lerp(b, i as f32 / steps);
            for (x, y) in (0..wide).flat_map(|x| (0..wide).map(move |y| (x, y))) {
                self.blend(p.x.floor() as i32 + x - wide / 2, p.y.floor() as i32 + y - wide / 2, c, 1.0);
            }
        }
    }

    fn ring(&mut self, at: Vec2, c: Rgba) {
        for (y, x) in (-7..=7).flat_map(|y| (-7..=7).map(move |x| (y, x))) {
            let far = ((x * x + y * y) as f32).sqrt();
            let c = if (4.0..6.0).contains(&far) || far < 1.0 { c } else { [0, 0, 0, 255] };
            if (3.0..7.0).contains(&far) || far < 1.0 {
                self.blend(at.x.floor() as i32 + x, at.y.floor() as i32 + y, c, 1.0);
            }
        }
    }

    /// `at`: its upper left corner. What has no form is a space.
    fn text(&mut self, at: Vec2, text: &str, c: Rgba) {
        for (around, c) in [(true, [0, 0, 0, 255]), (false, c)] {
            for (n, l) in text.chars().enumerate() {
                let Some(form) = LETTERS.find(l.to_ascii_lowercase()).map(|k| FORMS[k]) else { continue };
                for (i, (x, y)) in (0..15).map(|i| (i, (i % 3, i / 3))).filter(|(i, _)| form >> (14 - i) & 1 == 1) {
                    debug_assert!(i < 15);
                    let p = at + vec2((n * 8 + x * 2) as f32, (y * 2) as f32);
                    let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
                    let range = if around { -1..3 } else { 0..2 };
                    range.clone().flat_map(|a| range.clone().map(move |b| (a, b))).for_each(|(a, b)| self.blend(x + a, y + b, c, 1.0));
                }
            }
        }
    }
}

/// A colour for each number, far apart for neighbours.
fn color_of(n: usize) -> Rgba {
    let hue = (0.08 + n as f32 * 0.618_034).fract() * 6.0;
    let one = |shift: f32| {
        let k = (shift + hue).rem_euclid(6.0);
        ((0.95 - 0.95 * 0.7 * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0) as u8
    };
    [one(5.0), one(3.0), one(1.0), 255]
}

/// Whether one sees the outside of a face, or of a part of a bent one.
pub fn looks_here(view: &View, faces: &[Face], n: usize) -> bool {
    let f = &faces[n];
    let place = |on: Vec2| view.place(f.at(on), n, on).map(|p| p.truncate());
    f.triangles.iter().filter_map(|&[a, b, c]| Some([place(a)?, place(b)?, place(c)?])).any(|[a, b, c]| (c - a).perp_dot(b - a) > 1e-6)
}

/// The edge of a face as short lines, on its texture: a projection may bend it.
fn edge(f: &Face) -> impl Iterator<Item = [Vec2; 2]> {
    const PARTS: usize = 6;
    let o = f.outline();
    let ends = (0..o.len()).map(move |i| (o[i], o[(i + 1) % o.len()]));
    ends.flat_map(|(a, b)| (0..PARTS).map(move |k| [k, k + 1].map(|k| a.lerp(b, k as f32 / PARTS as f32))))
}

/// The smallest of these steps that is so wide.
fn step(scale: f32, least: f32, steps: &[f32]) -> f32 {
    steps.iter().copied().find(|s| s * scale >= least).unwrap_or(steps[steps.len() - 1])
}

/// A picture enlarged, with a grid and its numbers around it.
struct Sheet {
    image: Image,
    from: Vec2,
    scale: Vec2,
}

impl Sheet {
    /// `from`, `to`: what of it is shown, in its own measure. `look`: its colours.
    fn new(from: Vec2, to: Vec2, scale: Vec2, steps: &[f32], look: impl Fn(Vec2) -> Option<Rgba>) -> Sheet {
        let size = ((to - from) * scale).ceil();
        let (w, h) = (size.x as usize + EDGE, size.y as usize + EDGE);
        let image = Image::from_fn(w, h, |x, y| {
            if x < EDGE || y < EDGE {
                return [20, 20, 24, 255];
            }
            let p = from + (vec2((x - EDGE) as f32, (y - EDGE) as f32) + 0.5) / scale;
            look(p).filter(|c| c[3] > 0).map_or(BACK, |c| [c[0], c[1], c[2], 255])
        });
        let mut s = Sheet { image, from, scale };
        for along in [Vec2::X, Vec2::Y] {
            let (scale, a, b) = (scale.dot(along), from.dot(along), to.dot(along));
            let (fine, wide) = (step(scale, 9.0, steps), step(scale, 44.0, steps));
            for (step, much) in [(fine, 0.13), (wide, 0.3)] {
                for k in (a / step).ceil() as i32..=(b / step).floor() as i32 {
                    let at = EDGE as i32 + ((k as f32 * step - a) * scale).round() as i32;
                    for i in EDGE as i32..if along.x > 0.0 { h } else { w } as i32 {
                        let (x, y) = if along.x > 0.0 { (at, i) } else { (i, at) };
                        if x < w as i32 && y < h as i32 {
                            let p = s.image.get(x as usize, y as usize);
                            let light = p[..3].iter().map(|&v| u32::from(v)).sum::<u32>() > 380;
                            s.image.blend(x, y, if light { [0, 0, 0, 255] } else { WHITE }, much);
                        }
                    }
                    if step == wide {
                        let text = format!("{}", (k as f32 * step * 100.0).round() / 100.0);
                        let long = text.len() as f32 * 8.0;
                        let place = if along.x > 0.0 { vec2(at as f32 - long / 2.0, 26.0) } else { vec2(38.0 - long, at as f32 - 5.0) };
                        s.image.text(place, &text, WHITE);
                    }
                }
            }
        }
        s
    }

    fn at(&self, p: Vec2) -> Vec2 {
        (p - self.from) * self.scale + EDGE as f32
    }

    fn line(&mut self, a: Vec2, b: Vec2, wide: i32, c: Rgba) {
        self.image.line(self.at(a), self.at(b), wide, c);
    }

    fn cross(&mut self, p: Vec2, c: Rgba) {
        let p = self.at(p);
        for d in [vec2(5.0, 5.0), vec2(5.0, -5.0)] {
            self.image.line(p - d, p + d, 2, c);
        }
    }

    /// The places of an anchor, all joined, and its number at the first one.
    fn anchor(&mut self, n: usize, places: &[Vec2]) {
        places.windows(2).for_each(|p| self.line(p[0], p[1], 2, color_of(n)));
        for (e, &p) in places.iter().enumerate() {
            let at = self.at(p);
            self.image.ring(at, color_of(n));
            if e == 0 {
                self.image.text(at + vec2(8.0, -14.0), &(n + 1).to_string(), color_of(n));
            }
        }
    }
}

/// How the picture of a [`picture`] or a [`face`] is to be.
#[derive(Debug, Clone, Copy, Default)]
pub struct Look {
    /// Left, top, right, bottom of what is wanted; all if None. In pixels, or of a face from 0 to 1.
    pub part: Option<[f32; 4]>,
    /// Only the grid: what is drawn over it may hide what one looks for.
    pub plain: bool,
    /// Which one of a picture that has several, the first being 0. A [`face`] is as it is in what it is given.
    pub frame: usize,
}

/// How large the longer sides may become.
const LARGE: Vec2 = Vec2::new(1300.0, 950.0);

/// A picture's file, whatever its filters do, with its own pixels as numbers, as `at` of an anchor wants them. Drawn over it: in cyan the edges
/// of the faces it is laid on, where they are taken from the file; the anchors as rings with their numbers; and for each a cross where the
/// model has that place without the help of the anchors, with a red line to it.
pub fn picture(m: &Model, n: usize, look: Look) -> Image {
    let p = &m.pictures[n];
    let size = vec2(p.image.w as f32, p.image.h as f32);
    // A little around it, as the model may be there.
    let [l, t, r, b] = look.part.unwrap_or([-3.0, -3.0, size.x + 3.0, size.y + 3.0]);
    let (from, to) = (vec2(l, t), vec2(r.max(l + 1.0), b.max(t + 1.0)));
    let scale = (LARGE / (to - from)).min_element().min(40.0);
    let scale = if scale > 1.0 { scale.floor() } else { scale };
    let color = |q: Vec2| {
        let within = q.min_element() >= 0.0 && q.x < size.x && q.y < size.y;
        p.sheet(look.frame).filter(|_| within).map(|i| i.get(q.x as usize, q.y as usize))
    };
    let mut s = Sheet::new(from, to, Vec2::splat(scale), &[1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0], color);
    if look.plain {
        return s.image;
    }
    let faces: Vec<usize> = shown(m, n).collect();
    for &f in &faces {
        let place = |on: Vec2| taken(m, n, f, on);
        for [a, b] in edge(&m.faces[f]) {
            if let (Some(a), Some(b)) = (place(a), place(b)) {
                s.line(a, b, 1, OUTLINE);
            }
        }
    }
    let plain = p.filters.without_anchors();
    for (i, anchor) in p.anchors.iter().enumerate() {
        for (&at, &on) in anchor.at.iter().zip(&anchor.on) {
            if let Some(q) = p.place(&m.faces, anchor.face, on) {
                let q = plain.back(None, q.truncate(), size.x);
                s.line(at, q, 1, OFF);
                s.cross(q, color_of(i));
            }
        }
        s.anchor(i, &anchor.at);
    }
    for &f in &faces {
        let all: Vec<Vec2> = m.faces[f].outline().iter().filter_map(|&on| taken(m, n, f, on)).collect();
        let at = s.at(all.iter().sum::<Vec2>() / all.len().max(1) as f32);
        s.image.text(at - vec2(m.faces[f].name.len() as f32 * 4.0, 5.0), &m.faces[f].name, OUTLINE);
    }
    s.image
}

/// The faces a picture may give something to, as far as they look towards it.
pub fn shown(m: &Model, picture: usize) -> impl Iterator<Item = usize> {
    let p = &m.pictures[picture];
    (0..m.faces.len()).filter(|f| p.shows.as_ref().is_none_or(|s| s.contains(f)) && looks_here(&p.view, &m.faces, *f))
}

/// Where in a picture's file a place on a face is taken from, with all that its filters do. `on` is measured in space.
pub fn taken(m: &Model, picture: usize, face: usize, on: Vec2) -> Option<Vec2> {
    let p = &m.pictures[picture];
    Some(p.back(face, p.place(&m.faces, face, on)?.truncate()))
}

/// The texture of a face as it is now, from 0 to 1 each way, as `on` of an anchor wants it, with its edge in cyan and the anchors of a picture.
pub fn face(m: &Model, r: &Remap, n: usize, picture: Option<usize>, look: Look) -> Image {
    let (f, t) = (&m.faces[n], &r.textures[n]);
    let [l, top, right, b] = look.part.unwrap_or([-0.03, -0.03, 1.03, 1.03]);
    let (from, to) = (vec2(l, top), vec2(right.max(l + 0.01), b.max(top + 0.01)));
    // In its true proportions, unless it is very long.
    let size = f.size * (to - from);
    let scale = (LARGE / size).min_element();
    let scale = (f.size * scale).max(vec2(150.0, 150.0) / (to - from));
    let color = |q: Vec2| (q.min_element() >= 0.0 && q.max_element() < 1.0).then(|| t.px[t.texel(f, q * f.size)].color);
    let mut s = Sheet::new(from, to, scale, &[0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1.0], color);
    if !look.plain {
        edge(f).for_each(|[a, b]| s.line(a / f.size, b / f.size, 1, OUTLINE));
        let anchors = picture.iter().flat_map(|&p| m.pictures[p].anchors.iter().enumerate()).filter(|(_, l)| l.face == n);
        for (i, l) in anchors {
            s.anchor(i, &l.on.iter().map(|&on| on / f.size).collect::<Vec<_>>());
        }
    }
    s.image
}

/// Which of the tiles beside and below each other are turned over, left and right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mirrored {
    None,
    Columns,
    Rows,
    Checker,
}

/// The texture of a face laid out again and again, `across` times `down`: do its edges meet? The first one, in the upper left, is as it is.
pub fn tiles(m: &Model, r: &Remap, n: usize, [across, down]: [usize; 2], mirrored: Mirrored) -> Image {
    let (f, t) = (&m.faces[n], &r.textures[n]);
    let size = f.size * vec2(across as f32, down as f32);
    let [w, h] = (size * (LARGE / size).min_element()).ceil().max(Vec2::ONE).to_array().map(|v| v as usize);
    Image::from_fn(w, h, |x, y| {
        let q = vec2(x as f32 + 0.5, y as f32 + 0.5) / vec2(w as f32, h as f32) * vec2(across as f32, down as f32);
        let (tile, q) = (q.floor(), q.fract());
        let odd = match mirrored {
            Mirrored::None => 0.0,
            Mirrored::Columns => tile.x,
            Mirrored::Rows => tile.y,
            Mirrored::Checker => tile.x + tile.y,
        };
        let q = if odd % 2.0 == 1.0 { vec2(1.0 - q.x, q.y) } else { q };
        t.px[t.texel(f, q * f.size)].color
    })
}

/// Something to be looked at from outside.
struct Thing<'a> {
    faces: &'a [Face],
    /// Which of them are there at all.
    there: Vec<bool>,
    /// Whether it has a say in from how far away all of it is seen.
    counts: Vec<bool>,
    /// What is written on each. Those that follow each other with the same name have it once.
    names: Vec<String>,
}

/// The model from outside. `yaw`: around it in degrees, 0 from the front, 90 from the right; `pitch`: from above, 90 straight down.
/// With the edges and names of its faces, unless `plain`.
pub fn model(m: &Model, r: &Remap, yaw: f32, pitch: f32, plain: bool) -> Result<Image> {
    let color = |h: Hit| r.textures[h.face].px[r.textures[h.face].texel(&m.faces[h.face], h.on)].color;
    let all = vec![true; m.faces.len()];
    let thing = Thing { faces: &m.faces, there: all.clone(), counts: all, names: m.faces.iter().map(|f| f.name.clone()).collect() };
    outside(&thing, yaw, pitch, plain, |view, w, h| vec![(1.0, seen(m, &r.textures, view, w, h))], color)
}

/// A whole object, as one sees it from there, with the names of the models that are shown. `r`: for each of its models.
pub fn object(o: &Impure, r: &[Remap], yaw: f32, pitch: f32, plain: bool) -> Result<Image> {
    object_during(o, r, yaw, pitch, plain, None)
}

/// The same while somebody moves on. It is seen from the same place all the time.
pub fn object_during(o: &Impure, r: &[Remap], yaw: f32, pitch: f32, plain: bool, step: Option<Movement>) -> Result<Image> {
    let scene = o.scene();
    let textures: Vec<&[Texture]> = r.iter().map(|r| r.textures.as_slice()).collect();
    let color = |h: Hit| {
        let p = scene.of[h.face];
        let t = &textures[p.model][p.face];
        t.px[t.texel(&scene.faces[h.face], h.on)].color
    };
    // Where it lies for another movement says nothing about how large it is.
    let mut counts: Vec<bool> =
        scene.of.iter().map(|p| o.shows[p.show].step.as_deref()).map(|s| s.is_none() || s == step.map(|s| s.word)).collect();
    if !counts.contains(&true) {
        counts.fill(true);
    }
    let thing = Thing {
        faces: &scene.faces,
        there: scene.much_during([yaw, pitch], step).into_iter().map(|m| m > 0.0).collect(),
        counts,
        names: scene.of.iter().map(|p| o.models[p.model].name.clone()).collect(),
    };
    outside(&thing, yaw, pitch, plain, |view, w, h| scene.blend_during(&textures, view, [yaw, pitch], step, true, w, h), color)
}

/// What [`from_eye`] is to show, beside the object.
#[derive(Debug, Clone, Copy)]
pub struct Stand<'a> {
    pub step: Option<Movement<'a>>,
    /// All of it is turned over on this spot. Then the word is for the other side.
    pub over: bool,
    /// How much one sees from the upper edge of the picture to the lower one, in degrees.
    pub angle: f32,
    pub size: [usize; 2],
    /// Where the eye is, instead of where the file says or one would stand.
    pub eye: Option<Vec3>,
    /// For a model of a single square of size 1, which a game lays all over: so many of them ahead, beside the one it is, and to each side.
    pub repeat: Option<[usize; 2]>,
}

impl Default for Stand<'_> {
    /// As *Walk* in the editor shows it.
    fn default() -> Self {
        Stand { step: None, over: false, angle: 2.0 * (0.5f32 / 1.4).atan().to_degrees(), size: [1000, 750], eye: None, repeat: None }
    }
}

/// What one sees who stands in it, from the [`Eye`] its textures are made for, with whatever goes on beyond its edge as far as one sees: a picture
/// to be laid beside the one of the game. It is evenly bright, and each pixel is what lies at its middle. `r`: for each of its models that is
/// shown.
pub fn from_eye(o: &Impure, r: &[Remap], stand: Stand) -> (Image, Eye, stand::Look) {
    /// So many steps each way.
    const FAR: usize = 16;
    let Stand { step, over, angle, size: [w, h], .. } = stand;
    // Before it begins one stands.
    let step = step.filter(|s| s.part > 0.0);
    let mut eye = Eye::of(&o.shows, &o.scene(), |n| o.models[n].straighten);
    if let Some(at) = stand.eye {
        eye = Eye { at, yaw: 0.0, said: true };
    }
    let shows: Vec<Show> = o.shows.iter().map(|s| if over { s.mirrored() } else { s.clone() }).collect();
    let way = step.and_then(|s| ways(&shows, s.word).first().map(|w| w.1)).unwrap_or(Way::HERE);
    let look = eye.during(over, way, step.map_or(0.0, |s| s.part), Vec3::ZERO);
    let scene = match stand.repeat {
        // One entry after the other, each for all squares: so what is on top of its own square is so on all of them.
        Some([ahead, side]) => {
            let side = side as i32;
            let places: Vec<Vec3> = (0..=ahead).flat_map(|a| (-side..=side).map(move |s| vec3(s as f32, 0.0, -(a as f32)))).collect();
            let laid = shows.iter().flat_map(|s| places.iter().map(|&p| Show { at: s.at + p, ..s.clone() }));
            o.scene_with(&laid.collect::<Vec<_>>())
        }
        None => o.scene_with(&shows).endless(FAR),
    };
    let pictures = scene.pictures(angles(look.eye), step);
    let focal = h as f32 / 2.0 / (angle.to_radians() / 2.0).tan();
    let ground = Ground { faces: &scene.faces, pictures: &pictures, look, focal, size: [w, h], far: f32::MAX };
    let color = |n: usize, on: Vec2| {
        let t = &r[scene.of[n].model].textures[scene.of[n].face];
        t.px[t.texel(&scene.faces[n], on)].color
    };
    let px = ground.draw(
        |n, on| color(n, on)[3] > 0,
        |n| scene.of[n].show,
        |n, on| {
            let [r, g, b, _] = color(n, on);
            [r, g, b, 255]
        },
    );
    (Image { w, h, px: px.into_iter().map(on_back).collect() }, eye, look)
}

/// Before the background, as much as is there.
fn on_back(c: Rgba) -> Rgba {
    let over = |k: usize| ((u32::from(c[k]) * u32::from(c[3]) + u32::from(BACK[k]) * (255 - u32::from(c[3])) + 127) / 255) as u8;
    [over(0), over(1), over(2), 255]
}

fn outside(
    t: &Thing,
    yaw: f32,
    pitch: f32,
    plain: bool,
    seen: impl Fn(&View, usize, usize) -> Vec<(f32, Hits)>,
    color: impl Fn(Hit) -> Rgba,
) -> Result<Image> {
    let [w, h] = [1000, 750];
    let all = || t.faces.iter().zip(&t.counts).filter(|(_, counts)| **counts).flat_map(|(f, _)| f.corners.iter().copied());
    let (least, most) = (all().fold(Vec3::INFINITY, Vec3::min), all().fold(Vec3::NEG_INFINITY, Vec3::max));
    let middle = (least + most) / 2.0;
    let (yaw, pitch) = (yaw.to_radians(), pitch.clamp(-89.0, 89.0).to_radians());
    let way = vec3(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
    let eye = middle + way * least.distance(most) * 1.6;
    let camera =
        Projection::Camera { eye: eye.to_array(), to: middle.to_array(), focal: h as f32 * 1.4, middle: [w as f32 / 2.0, h as f32 / 2.0] };
    let view = View::new(&camera, 0.0, [0.0; 3], 1.0, |_| None)?;
    let hits = seen(&view, w, h);
    let px = mixed(&hits, |h| Some(color(*h)).filter(|c| c[3] > 0).map(|c| [c[0], c[1], c[2], 255]));
    let mut out = Image::from_fn(w, h, |x, y| on_back(px[y * w + x]));
    if !plain {
        let place = |f: usize, on: Vec2| view.place(t.faces[f].at(on), f, on).map(|p| p.truncate());
        let faces: Vec<usize> = (0..t.faces.len()).filter(|&f| t.there[f] && looks_here(&view, t.faces, f)).collect();
        for &f in &faces {
            for [a, b] in edge(&t.faces[f]) {
                if let (Some(a), Some(b)) = (place(f, a), place(f, b)) {
                    out.line(a, b, 1, OUTLINE);
                }
            }
        }
        for of in faces.chunk_by(|&a, &b| t.names[a] == t.names[b]) {
            // In the middle of what one sees of it.
            let (sum, count) = hits
                .iter()
                .flat_map(|(_, h)| h.px.iter().enumerate())
                .filter(|(_, h)| h.is_some_and(|h| of.contains(&h.face)))
                .fold((Vec2::ZERO, 0), |(s, n), (i, _)| (s + vec2((i % w) as f32, (i / w) as f32), n + 1));
            if count > 0 {
                let name = &t.names[of[0]];
                out.text(sum / count as f32 - vec2(name.len() as f32 * 4.0, 5.0), name, OUTLINE);
            }
        }
    }
    Ok(out)
}

/// Which place of which face a pixel of a picture's file is laid on, from 0 to 1. The nearest to it if none is right there, but not further
/// than a pixel.
pub fn laid(m: &Model, picture: usize, at: Vec2) -> Option<(usize, Vec2)> {
    let p = &m.pictures[picture];
    let hits = crate::raster::hits(&m.faces, &p.view, p.image.w, p.image.h, 4);
    let near = |(i, h): (usize, &Option<crate::raster::Hit>)| {
        let h = h.as_ref()?;
        let place = vec2((i % hits.w) as f32 + 0.5, (i / hits.w) as f32 + 0.5) / 4.0;
        let far = p.back(h.face, place).distance(at);
        (far < 1.0 && p.shows.as_ref().is_none_or(|s| s.contains(&h.face))).then(|| (far, h.face, h.on / m.faces[h.face].size))
    };
    hits.px.iter().enumerate().filter_map(near).min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| (h.1, h.2))
}

/// So many times as large.
pub fn enlarged(image: &Image, times: usize) -> Image {
    Image::from_fn(image.w * times, image.h * times, |x, y| image.get(x / times, y / times))
}
