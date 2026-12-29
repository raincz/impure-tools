//! What is done to a picture before it is used. Filters work one after the other, each on what the one before made. The file is never
//! changed, and nothing is drawn anew in between: for a place in the finished picture the chain says which pixel of the file it is, so
//! pixels are taken only once, however many filters there are.

use crate::Result;
use crate::flood::{Colors, Side, Start, flood};
use crate::image::{Image, Rgba};
use crate::mask::Mask;
use glam::{DVec2, Vec2, vec2};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// As it is written in a model.
#[derive(Debug, Clone, Deserialize)]
#[serde(try_from = "toml::Table")]
pub struct FilterSpec {
    pub kind: Filter,
    pub off: bool,
    /// Only for these faces; names may end in `*`.
    pub faces: Option<Vec<String>>,
}

impl TryFrom<toml::Table> for FilterSpec {
    type Error = String;

    fn try_from(mut t: toml::Table) -> std::result::Result<FilterSpec, String> {
        let off = t.remove("off").map(|v| v.as_bool().ok_or("off: true or false")).transpose()?.unwrap_or(false);
        let faces = t.remove("faces").map(|v| v.try_into()).transpose().map_err(|e| format!("faces: {e}"))?;
        let kind = t.try_into::<Filter>().map_err(|e| e.message().to_string())?;
        kind.check()?;
        if matches!(kind, Filter::Flood { .. }) && faces.is_some() {
            return Err("a flood fills the file itself, before anything is known of faces".into());
        }
        Ok(FilterSpec { kind, off, faces })
    }
}

/// Places are in pixels of the picture as it is at this point of the chain.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Filter {
    /// Left, top, right, bottom of what there is of it. Beyond, nothing is known.
    Crop {
        rect: [f32; 4],
    },
    /// The same the other way round: this part is not to be used.
    Cut {
        rect: [f32; 4],
    },
    /// A line with as many corners as one likes, going on straight beyond its ends. What is to the right hand of who goes along it is not to
    /// be used: what is right of it, if it goes up.
    Trim {
        line: Vec<[f32; 2]>,
    },
    /// Only what a [mask](crate::mask) leaves of it. Either a picture as large as its own, or written out in `rows`.
    Mask {
        file: Option<PathBuf>,
        rows: Option<Vec<Vec<u32>>>,
        /// Made of these when the model is put together.
        #[serde(skip)]
        made: Option<Arc<Mask>>,
    },
    /// Turned over, left and right.
    Mirror {},
    Stretch(Stretch),
    /// Brings what the picture's anchors tie together to the same place, all at once, and what lies between evenly with it, like a sheet that is
    /// held there. `reach`: only so many pixels around the anchors, and fading over as many again; 0 is the whole picture.
    Anchors {
        #[serde(default)]
        reach: f32,
        /// Known when the model is put together.
        #[serde(skip)]
        pulls: Vec<Pull>,
        #[serde(skip)]
        sheet: Sheet,
    },
    /// Red, green and blue times this.
    Gain {
        color: [f32; 3],
    },
    /// Above 1 brighter in the middle, below 1 darker; black and white stay.
    Gamma {
        value: f32,
    },
    /// Brightness times something that changes evenly from one place to another, and stays as it is there beyond them.
    /// `curve`: 1 evenly, above it most of the change comes near the second place, below it near the first.
    Gradient {
        from: [f32; 2],
        to: [f32; 2],
        gain: [f32; 2],
        #[serde(default = "even")]
        curve: f32,
    },
    /// See-through where it is of this colour, or at most so far from it in each of red, green and blue.
    Key {
        color: [f32; 3],
        #[serde(default)]
        near: f32,
    },
    /// See-through where it is of this colour, or one of these, and hangs together with where the filling begins: see [`flood`](crate::flood).
    /// It is done to the file's own pixels, before all else and for all faces.
    Flood {
        color: Colors,
        #[serde(default)]
        near: f32,
        #[serde(default = "outside")]
        from: Start,
        /// So many pixels beside anything of another colour stay.
        #[serde(default)]
        outline: usize,
        /// And what is no higher than so many pixels, between two that stay.
        #[serde(default)]
        bridge: usize,
    },
    /// See-through where another picture has the same, or at most so far from it in each of red, green and blue: what is left is only in this
    /// one. Both are compared as they are in their files, pixel for pixel, whatever other filters do.
    Minus {
        file: PathBuf,
        #[serde(default)]
        near: f32,
        /// Read when the model is put together.
        #[serde(skip)]
        other: Option<Arc<Image>>,
    },
}

/// A line with two ends is moved square to itself, and what is beside it gives way.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stretch {
    pub line: [[f32; 2]; 2],
    /// So many pixels, to the right hand of who goes along the line: down, if it goes from left to right.
    pub by: f32,
    /// How far the picture gives way, against that direction and along it. Far: much is stretched a little. Near: little, and much.
    pub reach: [f32; 2],
    /// Beyond its ends it comes to nothing within so many pixels.
    #[serde(default = "fade")]
    pub fade: f32,
    /// Most beside the line and hardly any at the end of its reach, instead of evenly.
    #[serde(default)]
    pub soft: bool,
}

/// A point, or a line by places all along it: where it is in the picture before the filter, and where it is to be after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pull {
    pub from: Vec<Vec2>,
    pub to: Vec<Vec2>,
}

impl Pull {
    /// How far away it is, after the filter.
    fn far(&self, p: Vec2) -> f32 {
        let piece = |i: usize| {
            let (a, b) = (self.to[i], self.to[(i + 1).min(self.to.len() - 1)]);
            let along = b - a;
            let t = if along == Vec2::ZERO { 0.0 } else { ((p - a).dot(along) / along.length_squared()).clamp(0.0, 1.0) };
            p.distance(a + along * t)
        };
        (0..self.to.len().max(2) - 1).map(piece).fold(f32::MAX, f32::min)
    }
}

/// Places all along a line and the ones they are tied to: four to each piece of it, or fewer if that is short.
fn along(from: &[Vec2], to: &[Vec2]) -> Vec<(Vec2, Vec2)> {
    let mut out: Vec<(Vec2, Vec2)> = from.iter().copied().zip(to.iter().copied()).take(1).collect();
    for (f, t) in from.windows(2).zip(to.windows(2)) {
        let steps = (t[0].distance(t[1]) / 2.0).ceil().clamp(1.0, 4.0) as usize;
        out.extend((1..=steps).map(|i| i as f32 / steps as f32).map(|part| (f[0].lerp(f[1], part), t[0].lerp(t[1], part))));
    }
    out
}

/// A thin sheet that is held at some places and bends as little as it can between them: for a place after the filter the way back to where it
/// was before. One anchor moves all of it alike, two or more in a line stretch it along that, three turn and shear it; only more bend it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    /// Where it is held, and how strongly each place bends it.
    held: Vec<(DVec2, DVec2)>,
    /// Around this place, and along up to two directions: how the whole of it moves.
    middle: DVec2,
    ways: Vec<DVec2>,
    even: Vec<DVec2>,
}

impl Sheet {
    fn new(pulls: &[Pull]) -> Sheet {
        let mut held: Vec<(DVec2, DVec2)> = Vec::new();
        for (from, to) in pulls.iter().flat_map(|l| l.from.iter().zip(&l.to)) {
            let (from, to) = (from.as_dvec2(), to.as_dvec2());
            // Two at the same place cannot both be right; the first one is.
            if held.iter().all(|h| h.0.distance(to) > 0.05) {
                held.push((to, from - to));
            }
        }
        if held.is_empty() {
            return Sheet::default();
        }
        let n = held.len();
        let middle = held.iter().map(|h| h.0).sum::<DVec2>() / n as f64;
        // The direction in which they lie furthest apart, and the one across it, if they do not lie in one line.
        let far = held.iter().map(|h| h.0 - middle).max_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap_or_default();
        let mut ways = Vec::new();
        if far.length() > 0.5 {
            let along = far.normalize();
            ways.push(along);
            let across = held.iter().map(|h| (h.0 - middle).perp_dot(along).abs()).fold(0.0, f64::max);
            if across > 0.02 * far.length() && across > 0.5 {
                ways.push(along.perp());
            }
        }
        let k = ways.len() + 1;
        let row = |p: DVec2| std::iter::once(1.0).chain(ways.iter().map(move |w| (p - middle).dot(*w)));
        let mut m = vec![vec![0.0; n + k]; n + k];
        for i in 0..n {
            for j in 0..n {
                m[i][j] = bend(held[i].0.distance_squared(held[j].0));
            }
            for (j, v) in row(held[i].0).enumerate() {
                (m[i][n + j], m[n + j][i]) = (v, v);
            }
        }
        let [x, y] = [|v: DVec2| v.x, |v: DVec2| v.y].map(|part| {
            let v = held.iter().map(|h| part(h.1)).chain(std::iter::repeat_n(0.0, k)).collect();
            crate::fit::solve(m.clone(), v)
        });
        let at = |i: usize| DVec2::new(x[i], y[i]);
        let strong = (0..n).map(|i| (held[i].0, at(i))).collect();
        Sheet { held: strong, middle, even: (n..n + k).map(at).collect(), ways }
    }

    fn way(&self, p: Vec2) -> Vec2 {
        let p = p.as_dvec2();
        let bent = self.held.iter().map(|(at, strong)| *strong * bend(p.distance_squared(*at))).sum::<DVec2>();
        let ways = std::iter::once(1.0).chain(self.ways.iter().map(|w| (p - self.middle).dot(*w)));
        let even = self.even.iter().zip(ways).map(|(e, v)| *e * v).sum::<DVec2>();
        (bent + even).as_vec2()
    }
}

/// What a thin sheet does at this distance (squared) from where one pushes it.
fn bend(far: f64) -> f64 {
    if far < 1e-12 { 0.0 } else { far * far.ln() }
}

/// Where a place after the filter was before it.
fn pulled(pulls: &[Pull], sheet: &Sheet, reach: f32, p: Vec2) -> Vec2 {
    if pulls.is_empty() {
        return p;
    }
    let left = if reach > 0.0 {
        let far = pulls.iter().map(|l| l.far(p)).fold(f32::MAX, f32::min);
        let t = (2.0 - far / reach).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    } else {
        1.0
    };
    if left == 0.0 { p } else { p + sheet.way(p) * left }
}

fn outside() -> Start {
    Start::From(Side::Outside)
}

fn even() -> f32 {
    1.0
}

fn fade() -> f32 {
    8.0
}

impl Stretch {
    /// How much of its reach a line may be moved at most, or the picture would be folded over.
    pub fn most(&self) -> f32 {
        if self.soft { 0.6 } else { 0.9 }
    }

    /// Along the line, and to its right hand; and how long it is.
    pub fn axes(&self) -> (Vec2, Vec2, f32) {
        let [a, b] = self.line.map(Vec2::from);
        let along = (b - a).normalize_or(Vec2::X);
        (along, along.perp(), a.distance(b))
    }

    /// Of a place: along the line, beside it, and how much the line is moved there.
    fn seen(&self, p: Vec2) -> (f32, f32, f32) {
        let (along, right, long) = self.axes();
        let from = p - Vec2::from(self.line[0]);
        let t = from.dot(along);
        let beyond = (-t).max(t - long).max(0.0);
        let left = if beyond == 0.0 { 1.0 } else { (1.0 - beyond / self.fade.max(1e-6)).max(0.0) };
        (t, from.dot(right), self.by * left)
    }

    /// How much of the move there is so far beside the line.
    fn part(&self, d: f32) -> f32 {
        let far = (1.0 - d.abs() / if d < 0.0 { self.reach[0] } else { self.reach[1] }).max(0.0);
        if self.soft { far * far * (3.0 - 2.0 * far) } else { far }
    }

    pub fn forth(&self, p: Vec2) -> Vec2 {
        let (_, d, by) = self.seen(p);
        p + self.axes().1 * (by * self.part(d))
    }

    /// Exactly the other way round: a move beside the line does not change where along it one is.
    pub fn back(&self, p: Vec2) -> Vec2 {
        let (_, to, by) = self.seen(p);
        let [before, after] = self.reach;
        if by == 0.0 || to <= -before || to >= after {
            return p;
        }
        let d = if self.soft {
            let (mut low, mut high) = (-before, after);
            for _ in 0..40 {
                let middle = (low + high) / 2.0;
                if middle + by * self.part(middle) < to { low = middle } else { high = middle }
            }
            (low + high) / 2.0
        } else if to < by {
            (to - by) / (1.0 + by / before)
        } else {
            (to - by) / (1.0 - by / after)
        };
        p + self.axes().1 * (d - to)
    }
}

impl Filter {
    fn check(&self) -> std::result::Result<(), String> {
        let positive = |v: &[f32], what: &str| {
            if v.iter().all(|v| *v > 0.0 && v.is_finite()) { Ok(()) } else { Err(format!("{what} must be more than 0")) }
        };
        match self {
            Filter::Stretch(s) => {
                positive(&s.reach, "reach")?;
                let [a, b] = s.line.map(Vec2::from);
                if a.distance(b) < 1e-3 {
                    return Err("the line of a stretch has no length".into());
                }
                let room = if s.by < 0.0 { s.reach[0] } else { s.reach[1] };
                if s.by.abs() > s.most() * room + 1e-3 || !s.by.is_finite() {
                    return Err(format!("a stretch by {} needs a reach of {:.1} or more there", s.by, s.by.abs() / s.most()));
                }
                if s.fade < 0.0 {
                    return Err("fade cannot be less than 0".into());
                }
                Ok(())
            }
            Filter::Trim { line } if line.len() < 2 || line.first() == line.last() => Err("the line of a trim needs two ends".into()),
            Filter::Mask { file: None, rows: Some(rows), .. } => Mask::check(rows),
            Filter::Mask { file: Some(_), rows: None, .. } => Ok(()),
            Filter::Mask { .. } => Err("a mask needs either a file or rows".into()),
            Filter::Anchors { reach, .. } if *reach < 0.0 || !reach.is_finite() => Err("reach cannot be less than 0".into()),
            Filter::Key { near, .. } | Filter::Minus { near, .. } | Filter::Flood { near, .. } if near.is_nan() || *near < 0.0 => {
                Err("near cannot be less than 0".into())
            }
            Filter::Gain { color } => positive(color, "gain"),
            Filter::Gamma { value } => positive(&[*value], "gamma"),
            Filter::Gradient { gain, curve, .. } => positive(gain, "gain").and(positive(&[*curve], "curve")),
            _ => Ok(()),
        }
    }
}

/// Without what some of these filters fill.
pub(crate) fn flooded(filters: &[FilterSpec], mut image: Image) -> Image {
    for f in filters.iter().filter(|f| !f.off) {
        if let Filter::Flood { color, near, from, outline, bridge } = &f.kind {
            let found = flood(&image, |c| color.has(c, *near), from, *outline, *bridge);
            image.px.iter_mut().zip(found).filter(|(_, s)| *s).for_each(|(c, _)| *c = [0; 4]);
        }
    }
    image
}

/// Ready to be used on one picture.
#[derive(Debug, Clone, Default)]
pub struct Chain {
    /// With the numbers of the faces it is for, if not for all.
    pub(crate) filters: Vec<(Filter, Option<Vec<usize>>)>,
}

impl Chain {
    pub fn new(specs: &[FilterSpec], named: impl Fn(&str) -> Result<Vec<usize>>) -> Result<Chain> {
        // The first one brings everything to its place. A second one could only do the same again.
        if specs.iter().filter(|f| matches!(f.kind, Filter::Anchors { .. })).count() > 1 {
            return Err("there can be only one filter for the anchors".into());
        }
        let one = |f: &FilterSpec| -> Result<_> {
            let faces = f.faces.as_ref().map(|of| of.iter().map(|n| named(n)).collect::<Result<Vec<_>>>()).transpose()?;
            Ok((f.kind.clone(), faces.map(|f| f.concat())))
        };
        Ok(Chain { filters: specs.iter().filter(|f| !f.off).map(one).collect::<Result<_>>()? })
    }

    /// Read the pictures some filters compare with or are cut out by, which have to be as large as their own.
    pub(crate) fn read(&mut self, size: [usize; 2], mut picture: impl FnMut(&Path) -> Result<Image>) -> Result<()> {
        for (f, _) in &mut self.filters {
            if let Filter::Mask { file, rows, made } = f {
                let mask = match (file, rows) {
                    (Some(f), _) => Mask::of(&picture(f)?).sized(size).map_err(|e| format!("mask {}: {e}", f.display()))?,
                    (_, rows) => Mask::from_rows(rows.as_deref().unwrap_or_default(), size[0], size[1]),
                };
                *made = Some(Arc::new(mask));
            }
            if let Filter::Minus { file, other, .. } = f {
                let image = picture(file)?;
                if [image.w, image.h] != size {
                    let [w, h] = size;
                    return Err(format!("minus {}: that is {} x {}, and not {w} x {h}", file.display(), image.w, image.h).into());
                }
                *other = Some(Arc::new(image));
            }
        }
        Ok(())
    }

    /// The files other than its own that a picture needs.
    pub fn files(&self) -> impl Iterator<Item = &PathBuf> {
        self.filters.iter().filter_map(|(f, _)| match f {
            Filter::Minus { file, .. } | Filter::Mask { file: Some(file), .. } => Some(file),
            _ => None,
        })
    }

    /// Whether the same is done for two faces.
    pub(crate) fn same(&self, a: usize, b: usize) -> bool {
        self.of(Some(a)).eq(self.of(Some(b)))
    }

    /// What is done for one face, now for all; then `more`, and last of all it is turned over.
    pub(crate) fn folded(&self, face: usize, more: Chain) -> Chain {
        let own = self.of(Some(face)).cloned().map(|f| (f, None));
        Chain { filters: own.chain(more.filters).chain([(Filter::Mirror {}, None)]).collect() }
    }

    /// Those for a face, or for what is no face at all.
    fn of(&self, face: Option<usize>) -> impl DoubleEndedIterator<Item = &Filter> {
        let is = move |of: &Option<Vec<usize>>| of.as_ref().is_none_or(|of| face.is_some_and(|f| of.contains(&f)));
        self.filters.iter().filter(move |f| is(&f.1)).map(|f| &f.0)
    }

    /// Where in the file a place of the finished picture is from. `wide`: how wide the picture is.
    pub fn back(&self, face: Option<usize>, p: Vec2, wide: f32) -> Vec2 {
        self.of(face).rev().fold(p, |p, f| step_back(f, p, wide))
    }

    /// Where a place of the file ends up.
    pub fn forth(&self, face: Option<usize>, p: Vec2, wide: f32) -> Vec2 {
        self.of(face).fold(p, |p, f| step_forth(f, p, wide))
    }

    /// How many are in use.
    #[allow(clippy::len_without_is_empty)] // nobody asks
    pub fn len(&self) -> usize {
        self.filters.len()
    }

    /// Its mask, if it is one.
    pub fn mask(&self, n: usize) -> Option<&Mask> {
        if let Filter::Mask { made, .. } = &self.filters.get(n)?.0 { made.as_deref() } else { None }
    }

    /// The faces it is for, by their numbers, if not for all.
    pub fn is_for(&self, n: usize) -> Option<&[usize]> {
        self.filters.get(n)?.1.as_deref()
    }

    /// All but one of them.
    pub fn without(&self, n: usize) -> Chain {
        Chain { filters: self.filters.iter().enumerate().filter(|(k, _)| *k != n).map(|(_, f)| f.clone()).collect() }
    }

    /// What is done after that one.
    pub fn after(&self, n: usize) -> Chain {
        Chain { filters: self.filters.get(n + 1..).unwrap_or_default().to_vec() }
    }

    /// Without what the anchors do: to see how well they fit without help.
    pub fn without_anchors(&self) -> Chain {
        Chain { filters: self.filters.iter().filter(|f| !matches!(f.0, Filter::Anchors { .. })).cloned().collect() }
    }

    /// Say what the anchors tie together: places in the file, and where they are to be in the finished picture.
    pub(crate) fn anchor(&mut self, anchors: &[(Vec<Vec2>, Vec<Vec2>)], wide: f32) {
        for n in 0..self.filters.len() {
            if !matches!(self.filters[n].0, Filter::Anchors { .. }) {
                continue;
            }
            let of = |r: std::ops::Range<usize>| Chain { filters: self.filters[r].to_vec() };
            let (before, after) = (of(0..n), of(n + 1..self.filters.len()));
            // Between its ends as well: the filters beside this one may bend a line.
            let new = anchors.iter().map(|(from, to)| {
                let all = along(from, to).into_iter().map(|(f, t)| (before.forth(None, f, wide), after.back(None, t, wide)));
                let (from, to) = all.unzip();
                Pull { from, to }
            });
            let new = new.collect();
            if let Filter::Anchors { pulls, sheet, .. } = &mut self.filters[n].0 {
                *pulls = new;
                *sheet = Sheet::new(pulls);
            }
        }
    }

    /// The pixel of the file for a place of the finished picture, and its colour there. None where nothing is known.
    pub fn look(&self, image: &Image, face: Option<usize>, p: Vec2) -> Option<([usize; 2], Rgba)> {
        self.look_first(&[image], face, p)
    }

    /// The same for several images of one size: from the first that has something there.
    pub fn look_first(&self, images: &[&Image], face: Option<usize>, p: Vec2) -> Option<([usize; 2], Rgba)> {
        let image = images.first()?;
        let wide = image.w as f32;
        let mut at = p;
        // Where it was after each filter, for those whose light depends on the place.
        let mut places = Vec::new();
        // Where none does anything to colours there is nothing to be kept.
        let lit = self.of(face).any(|f| {
            use Filter::{Gain, Gamma, Gradient, Key, Minus};
            matches!(f, Gain { .. } | Gamma { .. } | Gradient { .. } | Key { .. } | Minus { .. })
        });
        for f in self.of(face).rev() {
            if lit {
                places.push(at);
            }
            at = step_back(f, at, wide);
            let within = |r: &[f32; 4]| at.x >= r[0] && at.x < r[2] && at.y >= r[1] && at.y < r[3];
            match f {
                Filter::Crop { rect } if !within(rect) => return None,
                Filter::Cut { rect } if within(rect) => return None,
                Filter::Trim { line } if beyond(line, at) => return None,
                Filter::Mask { made: Some(mask), .. } if !mask.has(at) => return None,
                _ => {}
            }
        }
        if at.x < 0.0 || at.y < 0.0 || at.x >= wide || at.y >= image.h as f32 {
            return None;
        }
        let pixel = [at.x as usize, at.y as usize];
        let mut colors = images.iter().map(|i| self.light(face, &places, pixel, i.get(pixel[0], pixel[1])));
        Some((pixel, colors.find(|c| c[3] > 0).unwrap_or_default()))
    }

    /// What the filters make of a colour. `places`: where it is after each of them, the last one first; `pixel`: where in the file.
    fn light(&self, face: Option<usize>, places: &[Vec2], pixel: [usize; 2], mut c: Rgba) -> Rgba {
        if c[3] == 0 {
            return c;
        }
        let first = c;
        // Forth again, as light may depend on the place.
        for (f, &at) in self.of(face).zip(places.iter().rev()) {
            let times = |c: Rgba, by: [f32; 3]| {
                let one = |i: usize| (f32::from(c[i]) * by[i]).round().clamp(0.0, 255.0) as u8;
                [one(0), one(1), one(2), c[3]]
            };
            match f {
                Filter::Gain { color } => c = times(c, *color),
                Filter::Gamma { value } => {
                    let one = |v: u8| ((f32::from(v) / 255.0).powf(1.0 / value) * 255.0).round() as u8;
                    c = [one(c[0]), one(c[1]), one(c[2]), c[3]];
                }
                Filter::Gradient { from, to, gain, curve } => {
                    let (a, way) = (Vec2::from(*from), Vec2::from(*to) - Vec2::from(*from));
                    let t = ((at - a).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0).powf(*curve);
                    c = times(c, [gain[0] + (gain[1] - gain[0]) * t; 3]);
                }
                Filter::Key { color, near } if (0..3).all(|i| (f32::from(c[i]) - color[i]).abs() <= *near) => {
                    return [0; 4];
                }
                Filter::Minus { near, other: Some(other), .. } => {
                    let o = other.get(pixel[0], pixel[1]);
                    if o[3] > 0 && (0..3).all(|i| f32::from(first[i].abs_diff(o[i])) <= *near) {
                        return [0; 4];
                    }
                }
                _ => {}
            }
        }
        c
    }
}

/// Whether a place is to the right hand of who goes along a line.
pub(crate) fn beyond(line: &[[f32; 2]], p: Vec2) -> bool {
    // Far further than any picture is large.
    const FAR: f32 = 1e5;
    let at = |i: usize| Vec2::from(line[i]);
    let n = line.len();
    let (first, last) = (at(0) - (at(1) - at(0)).normalize_or_zero() * FAR, at(n - 1) + (at(n - 1) - at(n - 2)).normalize_or_zero() * FAR);
    let all = || std::iter::once(first).chain((0..n).map(at)).chain([last]);
    // From there to a place that is surely to its right, one crosses it an even number of times or an odd one.
    let sure = (at(0) + at(n - 1)) / 2.0 + (at(n - 1) - at(0)).perp().normalize_or_zero() * FAR * 0.9;
    let side = |a: Vec2, b: Vec2, c: Vec2| (b - a).as_dvec2().perp_dot((c - a).as_dvec2()) > 0.0;
    let crossed = all().zip(all().skip(1)).filter(|&(a, b)| side(p, sure, a) != side(p, sure, b) && side(a, b, p) != side(a, b, sure));
    crossed.count() % 2 == 0
}

fn step_back(f: &Filter, p: Vec2, wide: f32) -> Vec2 {
    match f {
        Filter::Mirror {} => vec2(wide - p.x, p.y),
        Filter::Stretch(s) => s.back(p),
        Filter::Anchors { reach, pulls, sheet } => pulled(pulls, sheet, *reach, p),
        _ => p,
    }
}

fn step_forth(f: &Filter, p: Vec2, wide: f32) -> Vec2 {
    match f {
        Filter::Mirror {} => vec2(wide - p.x, p.y),
        Filter::Stretch(s) => s.forth(p),
        // There is no formula for this way round: look for the place that comes from here, along the slopes.
        Filter::Anchors { reach, pulls, sheet } => {
            let from = |q: Vec2| pulled(pulls, sheet, *reach, q);
            let mut to = p;
            for _ in 0..40 {
                let off = p - from(to);
                if off.length_squared() < 1e-7 {
                    break;
                }
                let (x, y) = (from(to + Vec2::X * 0.5) - from(to - Vec2::X * 0.5), from(to + Vec2::Y * 0.5) - from(to - Vec2::Y * 0.5));
                let area = x.perp_dot(y);
                let step = if area.abs() > 1e-3 { vec2(off.perp_dot(y), x.perp_dot(off)) / area } else { off };
                // Not further than it can be right.
                let step = step.clamp_length_max(4.0 * off.length().max(1.0));
                let mut part = 1.0;
                while part > 0.05 && (p - from(to + step * part)).length_squared() >= off.length_squared() {
                    part *= 0.5;
                }
                to += step * part;
            }
            to
        }
        _ => p,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filters(text: &str) -> std::result::Result<Vec<FilterSpec>, toml::de::Error> {
        #[derive(Deserialize)]
        struct All {
            filters: Vec<FilterSpec>,
        }
        toml::from_str::<All>(&format!("filters = [{text}]")).map(|a| a.filters)
    }

    fn chain(text: &str) -> Chain {
        Chain::new(&filters(text).unwrap(), |n| Ok(vec![n.parse()?])).unwrap()
    }

    #[test]
    fn a_stretch_moves_its_line_and_leaves_what_is_beyond_its_reach() {
        for soft in [false, true] {
            // From left to right, so by 4 is down.
            let c = chain(&format!(r#"{{ kind = "stretch", line = [[10, 50], [90, 50]], by = 4, reach = [20, 10], soft = {soft} }}"#));
            let to = |x: f32, y: f32| c.forth(None, vec2(x, y), 100.0);
            assert_eq!(to(40.0, 50.0), vec2(40.0, 54.0));
            assert_eq!((to(40.0, 30.0), to(40.0, 60.0)), (vec2(40.0, 30.0), vec2(40.0, 60.0)));
            assert!((to(40.0, 40.0).y - 42.0).abs() < 1e-4, "half way, half as much");
            assert!((to(94.0, 50.0).y - 52.0).abs() < 1e-4, "it fades beyond its ends");
            assert_eq!(to(99.0, 50.0), vec2(99.0, 50.0));
            for (x, y) in (0..100).step_by(7).flat_map(|x| (20..70).map(move |y| (x as f32, y as f32))) {
                let p = vec2(x, y);
                assert!(c.back(None, c.forth(None, p, 100.0), 100.0).distance(p) < 1e-3, "{p}");
            }
        }
    }

    #[test]
    fn a_slanted_line_moves_square_to_itself() {
        let c = chain(r#"{ kind = "stretch", line = [[0, 0], [30, 40]], by = -5, reach = [20, 20] }"#);
        assert!(c.forth(None, vec2(15.0, 20.0), 100.0).distance(vec2(19.0, 17.0)) < 1e-4);
    }

    #[test]
    fn filters_work_one_after_the_other() {
        let image = Image::from_fn(10, 4, |x, y| [x as u8 * 10, y as u8 * 10, 100, 255]);
        let look = |c: &Chain, x: f32, y: f32| c.look(&image, None, vec2(x, y));
        // Cropped before it is turned over, and after.
        let before = chain(r#"{ kind = "crop", rect = [0, 0, 3, 4] }, { kind = "mirror" }"#);
        assert_eq!(look(&before, 9.5, 1.5), Some(([0, 1], [0, 10, 100, 255])));
        assert_eq!(look(&before, 0.5, 1.5), None);
        let after = chain(r#"{ kind = "mirror" }, { kind = "crop", rect = [0, 0, 3, 4] }"#);
        assert_eq!(look(&after, 0.5, 1.5), Some(([9, 1], [90, 10, 100, 255])));
        let light = chain(r#"{ kind = "gain", color = [1, 1, 2] }, { kind = "gradient", from = [0, 0], to = [0, 4], gain = [1, 0.5] }"#);
        assert_eq!(look(&light, 0.5, 2.0).unwrap().1, [0, 15, 150, 255]);
        let key = chain(r#"{ kind = "key", color = [50, 10, 100], near = 5 }"#);
        assert_eq!((look(&key, 5.5, 1.5).unwrap().1[3], look(&key, 6.5, 1.5).unwrap().1[3]), (0, 255));
        let gamma = chain(r#"{ kind = "gamma", value = 2 }"#);
        assert_eq!(look(&gamma, 0.5, 0.5).unwrap().1, [0, 0, 160, 255]);
    }

    #[test]
    fn a_trim_takes_away_what_is_right_of_its_line() {
        // Up, with a bay to the right half way.
        let c = chain(r#"{ kind = "trim", line = [[4, 8], [4, 6], [7, 5], [4, 4], [4, 2]] }"#);
        let image = Image::new(10, 10, [9, 9, 9, 255]);
        let there = |x: f32, y: f32| c.look(&image, None, vec2(x, y)).is_some();
        assert!(there(3.5, 9.5) && !there(4.5, 9.5), "below its end it goes on");
        assert!(there(3.5, 0.5) && !there(4.5, 0.5), "and above");
        assert!(there(5.5, 5.0) && !there(7.5, 5.0) && !there(5.5, 7.0) && !there(5.5, 3.0), "in the bay");
        // The other way round it takes the other side.
        let c = chain(r#"{ kind = "trim", line = [[4, 2], [4, 8]] }"#);
        assert!(c.look(&image, None, vec2(3.5, 5.0)).is_none() && c.look(&image, None, vec2(4.5, 5.0)).is_some());
    }

    #[test]
    fn anchors_meet_exactly_and_let_go_far_away() {
        let mut c = chain(r#"{ kind = "anchors", reach = 15 }, { kind = "mirror" }"#);
        // Two level lines that move by different ways, and a point; as they are to be after the mirror.
        let anchors = [
            (vec![vec2(20.0, 30.0), vec2(60.0, 30.0)], vec![vec2(80.0, 34.0), vec2(40.0, 34.0)]),
            (vec![vec2(20.0, 50.0), vec2(60.0, 50.0)], vec![vec2(80.0, 49.0), vec2(40.0, 49.0)]),
            (vec![vec2(70.0, 90.0)], vec![vec2(27.0, 88.0)]),
        ];
        c.anchor(&anchors, 100.0);
        for (from, to) in &anchors {
            for (f, t) in from.iter().zip(to) {
                assert!(c.back(None, *t, 100.0).distance(*f) < 0.01 && c.forth(None, *f, 100.0).distance(*t) < 0.05, "{f} {t}");
            }
        }
        let middle = c.back(None, vec2(60.0, 34.0), 100.0);
        assert!(middle.distance(vec2(40.0, 30.0)) < 0.01, "along the line as well: {middle}");
        let far = c.back(None, vec2(1000.0, 1000.0), 100.0);
        assert!(far.distance(vec2(-900.0, 1000.0)) < 0.1, "{far}");
    }

    #[test]
    fn a_line_with_corners_is_held_all_along_it() {
        let mut c = chain(r#"{ kind = "anchors", reach = 10 }"#);
        let from = [vec2(20.0, 20.0), vec2(60.0, 20.0), vec2(60.0, 60.0), vec2(63.0, 62.0)];
        let to = [vec2(20.0, 23.0), vec2(64.0, 23.0), vec2(61.0, 60.0), vec2(64.0, 62.0)];
        c.anchor(&[(from.to_vec(), to.to_vec())], 100.0);
        for (f, t) in from.windows(2).zip(to.windows(2)) {
            for part in [0.0, 0.25, 0.4, 0.5, 0.9, 1.0] {
                let (f, t) = (f[0].lerp(f[1], part), t[0].lerp(t[1], part));
                assert!(c.back(None, t, 100.0).distance(f) < 0.1, "{t}: {} and not {f}", c.back(None, t, 100.0));
            }
        }
        // Not between its two ends, which are far from any piece of it.
        assert_eq!(c.back(None, vec2(35.0, 50.0), 100.0), vec2(35.0, 50.0));
    }

    #[test]
    fn a_guard_holds_against_the_other_anchors_and_against_filters_before_and_after() {
        let guard = vec![vec2(10.0, 30.0), vec2(50.0, 30.0), vec2(90.0, 40.0)];
        let stretch = r#"{ kind = "stretch", line = [[0, 36], [100, 36]], by = 5, reach = [20, 20] }"#;
        let anchors = r#"{ kind = "anchors" }"#;
        for text in [anchors.to_string(), format!("{anchors}, {stretch}"), format!("{stretch}, {anchors}")] {
            let mut c = chain(&text);
            c.anchor(&[(guard.clone(), guard.clone()), (vec![vec2(50.0, 80.0)], vec![vec2(56.0, 86.0)])], 100.0);
            for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
                for p in guard.windows(2).map(|g| g[0].lerp(g[1], t)) {
                    assert!(c.back(None, p, 100.0).distance(p) < 0.6, "{text}: {p} is from {}", c.back(None, p, 100.0));
                }
            }
            assert!(c.back(None, vec2(56.0, 86.0), 100.0).distance(vec2(50.0, 80.0)) < 0.05, "{text}");
        }
    }

    #[test]
    fn what_is_held_at_its_corners_is_even_between_them() {
        let mut c = chain(r#"{ kind = "anchors" }"#);
        // Four corners of something 40 x 30 brought to those of a square of 52: all of it is only stretched.
        let from = [vec2(5.0, 5.0), vec2(45.0, 5.0), vec2(45.0, 35.0), vec2(5.0, 35.0)];
        let to = [vec2(0.0, 0.0), vec2(52.0, 0.0), vec2(52.0, 52.0), vec2(0.0, 52.0)];
        let anchors: Vec<_> = from.iter().zip(to).map(|(f, t)| (vec![*f], vec![t])).collect();
        c.anchor(&anchors, 60.0);
        for (x, y) in [(26.0, 0.0), (26.0, 26.0), (13.0, 39.0), (52.0, 20.0), (60.0, 60.0)] {
            let right = vec2(5.0 + x / 52.0 * 40.0, 5.0 + y / 52.0 * 30.0);
            assert!(c.back(None, vec2(x, y), 60.0).distance(right) < 0.01, "{x} {y}: {}", c.back(None, vec2(x, y), 60.0));
            assert!(c.forth(None, right, 60.0).distance(vec2(x, y)) < 0.02, "and back: {}", c.forth(None, right, 60.0));
        }
        // One moves all alike, and two stretch along the way between them.
        c.anchor(&anchors[..1], 60.0);
        assert!(c.back(None, vec2(30.0, 40.0), 60.0).distance(vec2(35.0, 45.0)) < 1e-3);
        c.anchor(&anchors[..2], 60.0);
        assert!(c.back(None, vec2(26.0, 40.0), 60.0).distance(vec2(25.0, 45.0)) < 0.01, "{}", c.back(None, vec2(26.0, 40.0), 60.0));
        c.anchor(&[], 60.0);
        assert_eq!(c.back(None, vec2(7.0, 8.0), 60.0), vec2(7.0, 8.0));
    }

    #[test]
    fn a_picture_is_brought_to_its_anchors_only_once() {
        let two =
            |more: &str| Chain::new(&filters(&format!(r#"{{ kind = "anchors" }}, {{ kind = "mirror" }}{more}"#)).unwrap(), |_| Ok(vec![]));
        assert!(two("").is_ok() && two(r#", { kind = "anchors", off = true }"#).is_err());
    }

    #[test]
    fn a_filter_may_be_off_or_for_some_faces_only() {
        let c = chain(r#"{ kind = "mirror", off = true }, { kind = "mirror", faces = ["2"] }"#);
        assert_eq!(c.forth(Some(1), vec2(1.0, 0.0), 10.0).x, 1.0);
        assert_eq!(c.forth(Some(2), vec2(1.0, 0.0), 10.0).x, 9.0);
        assert_eq!(c.forth(None, vec2(1.0, 0.0), 10.0).x, 1.0);
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for wrong in [
            r#"{ kind = "stretch", line = [[0, 0], [9, 0]], by = 9.5, reach = [20, 10] }"#,
            r#"{ kind = "stretch", line = [[0, 0], [0, 0]], by = 1, reach = [20, 10] }"#,
            r#"{ kind = "gain", color = [1, 0, 1] }"#,
            r#"{ kind = "mirror", size = 2 }"#,
            r#"{ kind = "blur" }"#,
        ] {
            assert!(filters(wrong).is_err(), "{wrong}");
        }
        assert!(filters(r#"{ kind = "stretch", line = [[0, 0], [9, 0]], by = -9.5, reach = [20, 10] }"#).is_ok());
    }
}
