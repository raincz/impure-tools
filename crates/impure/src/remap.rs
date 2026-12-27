//! The textures of a model's faces, out of its pictures. One picture per texel; never a blend.

use crate::cutout::Art;
use crate::geometry::Face;
use crate::image::{Image, Rgba};
use crate::model::{Drawn, Fill, Glance, Model, Picture};
use crate::projection::View;
use crate::projection::density;
use crate::raster::{Hits, hits_where};
use crate::seam::{Side, soften};
use crate::straighten::{Edge, Finished, Measure, Raster, Runs, Straighten, join, raster, straighten};
use glam::{Mat2, Vec2, Vec3, Vec3Swizzles, vec2};
use std::collections::{HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Not on the face, only in the rectangle around it.
    Outside,
    /// On the face, but no picture shows it.
    Open,
    /// On the face, and empty as it is meant to be.
    Empty,
    Picture(usize),
    /// Made up from other texels, as the model says.
    Filled,
    /// Painted by hand.
    Patch,
}

#[derive(Debug, Clone, Copy)]
pub struct Texel {
    pub color: Rgba,
    pub source: Source,
    /// The pixel of the picture's file it is from.
    pub pixel: [usize; 2],
    /// Pixels of that picture to a texel, in the worse direction; 0 without a picture. Of a [cutout](crate::cutout) those of the art.
    pub density: f32,
    /// If it moves and does not show what is at its middle: the place on the face that it shows.
    pub on: Option<Vec2>,
    /// If it is filled: the texel it was taken from in the end.
    pub like: Option<usize>,
    /// If it is from a picture with frames: what the best picture that stands still has there, to be seen where a frame has nothing.
    pub below: Rgba,
}

const NOTHING: Texel = Texel { color: [0; 4], source: Source::Open, pixel: [0; 2], density: 0.0, on: None, like: None, below: [0; 4] };

/// What one picture has to give to one face, in parts of the face.
#[derive(Debug, Clone, Copy, Default)]
pub struct Score {
    /// How much of it the picture shows.
    pub shows: f32,
    /// The same, each texel counting by how fine the picture is there, up to 1: as fine as the texture is where it is finest.
    pub worth: f32,
    /// How much of it is taken from this picture.
    pub used: f32,
    /// How many times brighter the face's first picture is, where both show the same; by red, green and blue.
    pub tone: Option<[f32; 3]>,
}

#[derive(Clone)]
pub struct Texture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Texel>,
    /// One for each picture of the model.
    pub scores: Vec<Score>,
    /// The picture it began with.
    pub base: Option<usize>,
    /// The face it was made for, if this one only has it as well.
    pub same: Option<usize>,
    /// Stands for the face, its place in space and the size of its texture. A patch painted for another one does not fit.
    pub made_for: String,
}

impl Texture {
    pub fn image(&self) -> Image {
        Image { w: self.w, h: self.h, px: self.px.iter().map(|t| t.color).collect() }
    }

    /// The texel at a place of the face, measured in space.
    pub fn texel(&self, face: &Face, on: Vec2) -> usize {
        let p = on / face.size * vec2(self.w as f32, self.h as f32);
        (p.y.max(0.0) as usize).min(self.h - 1) * self.w + (p.x.max(0.0) as usize).min(self.w - 1)
    }

    /// The middle of a texel, measured in space.
    pub fn middle(&self, face: &Face, i: usize) -> Vec2 {
        middle(face, self.w, self.h, i)
    }

    /// Whether something of the face is at this texel, be it only a hole nobody meant: one does not look past it there.
    pub fn there(&self, face: &Face, i: usize) -> bool {
        let t = &self.px[i];
        if face.sheet { t.color[3] > 0 } else { !face.overhang || t.source != Source::Outside }
    }

    /// How much of the face is so, from 0 to 1.
    pub fn share(&self, is: impl Fn(&Texel) -> bool) -> f32 {
        let (mut all, mut so) = (0usize, 0usize);
        for t in self.px.iter().filter(|t| t.source != Source::Outside) {
            all += 1;
            so += usize::from(is(t));
        }
        so as f32 / all.max(1) as f32
    }

    /// The same for several kinds of texels at once, as going through a large texture takes its time.
    pub(crate) fn shares<const N: usize>(&self, of: [Source; N]) -> [f32; N] {
        let (mut all, mut so) = (0usize, [0usize; N]);
        for t in self.px.iter().filter(|t| t.source != Source::Outside) {
            all += 1;
            (0..N).for_each(|k| so[k] += usize::from(t.source == of[k]));
        }
        so.map(|n| n as f32 / all.max(1) as f32)
    }

    /// Whether something on it is from a picture with several frames.
    pub fn moves(&self, m: &Model) -> bool {
        self.px.iter().any(|t| matches!(t.source, Source::Picture(k) if !m.pictures[k].frames.is_empty()))
    }

    /// Of what is taken from pictures.
    pub fn mean_density(&self) -> f32 {
        let of: Vec<f32> = self.px.iter().filter(|t| matches!(t.source, Source::Picture(_))).map(|t| t.density).collect();
        // An empty sum is -0.
        (of.iter().sum::<f32>() + 0.0) / of.len().max(1) as f32
    }
}

/// What one sees of the finished model: through sheets where nothing is on them.
pub fn seen(m: &Model, textures: &[Texture], view: &View, w: usize, h: usize) -> Hits {
    let there = |f: usize, on: Vec2| textures[f].there(&m.faces[f], textures[f].texel(&m.faces[f], on));
    hits_where(&m.faces, view, w, h, 1, there)
}

pub struct Remap {
    /// One for each face of the model.
    pub textures: Vec<Texture>,
    /// What one should know, such as patches that do not fit any more.
    /// Each with the face it is about.
    pub warnings: Vec<(usize, String)>,
}

impl Remap {
    /// The same in one step of an animation, the first being 0. Which texel is from which picture does not depend on that, or they would
    /// jump: only the colours do. So `self`, where all frames are together, has a colour wherever one of them has.
    pub fn frame(&self, m: &Model, frame: usize) -> Remap {
        let numbered: Vec<usize> = (0..self.textures.len()).collect();
        let mut textures = each(&numbered, |_, &n| {
            let mut t = self.textures[n].clone();
            if t.same.is_none() && t.moves(m) {
                let face = &m.faces[n];
                for i in 0..t.px.len() {
                    if let Source::Picture(k) = t.px[i].source
                        && !m.pictures[k].frames.is_empty()
                    {
                        let at = m.pictures[k].place(&m.faces, n, t.px[i].on.unwrap_or(t.middle(face, i)));
                        let color = at.map_or([0; 4], |at| m.pictures[k].color(frame, Some(n), at.xy() + ASIDE));
                        t.px[i].color = if color[3] > 0 { color } else { t.px[i].below };
                    }
                }
                for i in 0..t.px.len() {
                    if let Some(of) = t.px[i].like {
                        t.px[i].color = t.px[of].color;
                    }
                }
            }
            t
        });
        for n in 0..textures.len() {
            if let Some(of) = textures[n].same {
                textures[n] = Texture { same: Some(of), ..textures[of].clone() };
            }
        }
        Remap { textures, warnings: self.warnings.clone() }
    }
}

/// So many places to a pixel each way, to find out what hides what.
const FINE: usize = 2;
/// Texels to a unit for a face nobody says anything about and no picture shows.
const UNKNOWN: f32 = 32.0;
const LARGEST: f32 = 4096.0;
/// Just between two pixels it should not be chance which one it is.
const ASIDE: f32 = 1e-3;

/// What each picture shows of each face: all of the work that does not depend on which picture is taken.
pub struct Sight {
    faces: Vec<FaceSight>,
    /// For each face of the model which of these it is.
    of: Vec<usize>,
}

/// What each picture sees of the model, if it is to be used.
struct Shown {
    hits: Vec<Option<Hits>>,
    /// Faces are worked on one after the other, so there are threads left within each.
    alone: bool,
}

struct FaceSight {
    w: usize,
    h: usize,
    /// Which texels are on the face.
    on: Vec<bool>,
    /// How fine a picture is that has a pixel for each texel, in pixels to a unit. More than that is of no use.
    full: f32,
    /// With fewer pixels to a unit a picture was left out.
    least: f32,
    /// If something else is made of it in the end.
    raster: Option<Raster>,
    /// For each picture, texel by texel. Empty if it is not to be used here.
    views: Vec<Vec<Option<Seen>>>,
}

pub fn remap(m: &Model, without: Option<usize>) -> Remap {
    Sight::new(m).remap(m, without)
}

/// The same model straightened in several ways, instead of the one it says itself. What does not depend on that is done only once.
pub fn remap_each(m: &Model, ways: &[Straighten]) -> Vec<Remap> {
    remap_ways(m, ways, None)
}

fn remap_ways(m: &Model, ways: &[Straighten], without: Option<usize>) -> Vec<Remap> {
    if m.resolved {
        return ways.iter().map(|_| remap(m, without)).collect();
    }
    let seen = Shown { alone: true, ..all_seen(m) };
    let first = alike(m);
    // For each face, and of that for each way.
    let mut parts: Vec<Vec<Option<Finished>>> = m.faces.iter().map(|_| Vec::new()).collect();
    let kinds: Vec<usize> = (0..m.faces.len()).filter(|&n| first[n] == n).collect();
    let made = each(&kinds, |_, &n| {
        let plain = face_sight(m, n, &seen, None);
        let art = before(m, n, &plain, None);
        let measure = std::cell::LazyCell::new(|| Measure::new(&art, &m.faces[n], &m.pictures));
        let jobs: Vec<(usize, usize, Option<Raster>)> = (n..m.faces.len())
            .filter(|&k| first[k] == n)
            .flat_map(|k| ways.iter().enumerate().map(move |(way, &how)| (k, way, how)))
            .map(|(k, way, how)| (k, way, raster_of(m, k, how, &art, || *measure)))
            .collect();
        // Most of them are looked at equally finely.
        let mut fine: Vec<(Vec2, Texture, Option<Runs>)> = Vec::new();
        for r in jobs.iter().filter_map(|j| j.2).filter(|r| r.before() != Vec2::ZERO) {
            if fine.iter().all(|f| f.0 != r.before()) {
                let t = before(m, n, &finer(m, n, &seen, &plain, r), without);
                let runs = r.projects().then(|| Runs::new(&t, &m.pictures));
                fine.push((r.before(), t, runs));
            }
        }
        // As it is, if nothing is to be done or it is straight already.
        let wished = jobs.iter().any(|j| ways[j.1].off) || m.wishes[n].same.is_some();
        let wished = wished.then(|| before(m, n, &face_sight(m, n, &seen, m.wishes[n].density), without));
        let art = if without.is_some() { before(m, n, &plain, without) } else { art };
        let done = each(&jobs, |_, &(k, way, r)| {
            let of = r.and_then(|r| Some((r, fine.iter().find(|f| f.0 == r.before())?)));
            match of {
                Some((r, (_, t, runs))) => {
                    let (texture, edge) = straight(m, k, t, runs.as_ref(), r);
                    Finished { raster: Some(r), texture, edge }
                }
                None => {
                    let wished = wished.as_ref().filter(|_| ways[way].off || m.wishes[k].same.is_some());
                    Finished { raster: None, texture: wished.unwrap_or(&art).clone(), edge: None }
                }
            }
        });
        jobs.iter().map(|j| j.0).zip(done).collect::<Vec<_>>()
    });
    made.into_iter().flatten().for_each(|(k, d)| parts[k].push(Some(d)));
    let one = |(way, how): (usize, &Straighten)| {
        let mut warnings = Vec::new();
        let mut own: Vec<Finished> = parts.iter_mut().filter_map(|p| p[way].take()).collect();
        if how.one_eye() {
            join(&m.faces, &mut own);
        }
        let mut textures: Vec<Texture> = own.into_iter().map(|o| o.texture).collect();
        textures.iter_mut().enumerate().for_each(|(n, t)| finish(m, n, t, &mut warnings));
        share_same(m, &mut textures);
        Remap { textures, warnings }
    };
    ways.iter().enumerate().map(one).collect()
}

/// For each face the first one all pictures show in just the same way, with the same wishes: what is known of that holds for it as well. So the
/// squares of a floor that are all one tile are looked at only once.
fn alike(m: &Model) -> Vec<usize> {
    let shows = |k: usize, n: usize| !m.pictures[k].off && wanted(m, k, n);
    let same = |a: usize, b: usize| {
        let (f, g, v, w) = (&m.faces[a], &m.faces[b], &m.wishes[a], &m.wishes[b]);
        let flat = f.is_flat() && g.is_flat() && f.size == g.size && f.outline() == g.outline();
        let wishes = v.same.is_none() && w.same.is_none() && v.density == w.density && v.open == w.open;
        flat && wishes
            && (f.sheet, f.overhang) == (g.sheet, g.overhang)
            && m.pictures
                .iter()
                .enumerate()
                .all(|(k, p)| shows(k, a) == shows(k, b) && (!shows(k, a) || p.view.same_on(a, b) && p.filters.same(a, b)))
    };
    (0..m.faces.len()).map(|n| (0..n).find(|&k| same(k, n)).unwrap_or(n)).collect()
}

/// Whether a picture may be used for a face, as both say it.
fn wanted(m: &Model, k: usize, n: usize) -> bool {
    m.wishes[n].from.as_ref().is_none_or(|f| f.contains(&k)) && m.pictures[k].shows.as_ref().is_none_or(|f| f.contains(&n))
}

/// The faces that have the texture of another one get it.
fn share_same(m: &Model, textures: &mut [Texture]) {
    for n in 0..textures.len() {
        if let Some(of) = m.wishes[n].same {
            textures[n] = Texture { same: Some(of), ..textures[of].clone() };
        }
    }
}

/// What each picture sees of the model.
fn all_seen(m: &Model) -> Shown {
    let hits: Vec<Option<Hits>> = each(&m.pictures, |_, p| {
        if p.view.is_laid() {
            // There nothing hides anything.
            return (!p.off).then(|| Hits { w: 0, h: 0, px: Vec::new() });
        }
        // Each sheet is drawn on as if the others were not there, and what is behind them as well.
        (!p.off).then(|| hits_where(&m.faces, &p.view, p.image.w, p.image.h, FINE, |f, on| m.faces[f].hides(on)))
    });
    // Of a few faces each may take several threads.
    let mut seen = Shown { hits, alone: m.faces.len() < 4 };
    hide(m, &mut seen);
    seen
}

impl Sight {
    pub fn new(m: &Model) -> Sight {
        // With one eye the textures depend on each other, so there is nothing to be known of a face alone.
        if m.resolved || m.straighten.is_some_and(|s| s.one_eye()) {
            return Sight { faces: Vec::new(), of: Vec::new() };
        }
        let (seen, first) = (all_seen(m), alike(m));
        let own: Vec<usize> = (0..first.len()).filter(|&n| first[n] == n).collect();
        let of = first.iter().map(|f| own.partition_point(|n| n < f)).collect();
        Sight { faces: each(&own, |_, &n| straight_sight(m, n, &seen)), of }
    }

    /// `without`: as if that picture were not there. The textures stay as large as they are with it.
    pub fn remap(&self, m: &Model, without: Option<usize>) -> Remap {
        if m.resolved {
            return Remap { textures: each(&m.faces, |n, _| finished(m, n, without)), warnings: Vec::new() };
        }
        if let Some(how) = m.straighten.filter(|s| s.one_eye()) {
            return remap_ways(m, &[how], without).remove(0);
        }
        let mut warnings = Vec::new();
        let mut textures: Vec<Texture> =
            self.of.iter().enumerate().map(|(n, &f)| texture(m, n, &self.faces[f], without, &mut warnings)).collect();
        share_same(m, &mut textures);
        Remap { textures, warnings }
    }
}

/// For the pictures in which sheets hide something: what one sees there with these. What is on a sheet has to be known first, so that is found
/// as if none hid another.
fn hide(m: &Model, seen: &mut Shown) {
    let own = |f: usize| m.wishes[f].same.unwrap_or(f);
    let pictures: Vec<usize> = (0..m.pictures.len()).filter(|&k| !m.pictures[k].off && !m.pictures[k].hides.is_empty()).collect();
    let mut sheets: Vec<usize> = pictures.iter().flat_map(|&k| m.pictures[k].hides.iter().map(|&f| own(f))).collect();
    sheets.sort_unstable();
    sheets.dedup();
    let textures = each(&sheets, |_, &n| texture(m, n, &face_sight(m, n, seen, m.wishes[n].density), None, &mut Vec::new()));
    let there = |f: usize, on: Vec2| {
        let t = sheets.iter().position(|&s| s == own(f)).map(|k| &textures[k]);
        t.is_some_and(|t| t.px[t.texel(&m.faces[f], on)].color[3] > 0)
    };
    let again = each(&pictures, |_, &k| {
        let p = &m.pictures[k];
        hits_where(&m.faces, &p.view, p.image.w, p.image.h, FINE, |f, on| m.faces[f].hides(on) || p.hides.contains(&f) && there(f, on))
    });
    pictures.into_iter().zip(again).for_each(|(k, h)| seen.hits[k] = Some(h));
}

/// The texture of a face that has a picture for itself, just as it is.
fn finished(m: &Model, n: usize, without: Option<usize>) -> Texture {
    let face = &m.faces[n];
    let of = m.pictures.iter().position(|p| p.shows.as_ref().is_some_and(|s| s.contains(&n))).filter(|k| Some(*k) != without);
    let blank = Image::new(1, 1, [0; 4]);
    let image = of.map_or(&blank, |k| &m.pictures[k].image);
    let (w, h) = (image.w, image.h);
    let step = face.size / vec2(w as f32, h as f32);
    // Of several that share it the one it is called like has it, or else the first.
    let shared = of.and_then(|k| {
        let all = m.pictures[k].shows.as_ref()?;
        all.iter().find(|&&f| m.faces[f].name == m.pictures[k].name).or(all.first()).copied()
    });
    let same = shared.filter(|&f| f != n);
    let texel = |(i, &color): (usize, &Rgba)| match of {
        Some(k) if color[3] > 0 => Texel { color, source: Source::Picture(k), pixel: [i % w, i / w], density: 1.0, ..NOTHING },
        _ if face.has(middle(face, w, h, i), step * 0.75) => NOTHING,
        _ => Texel { source: Source::Outside, ..NOTHING },
    };
    let px = image.px.iter().enumerate().map(texel).collect();
    let mut t = Texture { w, h, px, scores: vec![Score::default(); m.pictures.len()], base: of, same, made_for: made_for(face, w, h) };
    if let Some(k) = of {
        let used = t.share(|t| t.source == Source::Picture(k));
        t.scores[k] = Score { shows: used, worth: used, used, tone: None };
    }
    t
}

/// The same for each of them, on as many threads as there are processors, eight at most.
pub(crate) fn each<T: Sync, R: Send>(of: &[T], f: impl Fn(usize, &T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(of.len());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let take = || Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).filter(|&n| n < of.len());
        std::iter::from_fn(take).map(|n| (n, f(n, &of[n]))).collect::<Vec<_>>()
    };
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let running: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        running.into_iter().flat_map(|r| r.join().expect("a thread that works on a face or picture")).collect()
    });
    out.sort_by_key(|r| r.0);
    out.into_iter().map(|r| r.1).collect()
}

/// The same for each of them, to change it.
pub(crate) fn each_mut<T: Send>(of: &mut [T], f: impl Fn(usize, &mut T) + Sync) {
    let left = std::sync::Mutex::new(of.iter_mut().enumerate());
    // Only as long as one is taken it is locked.
    let next = || left.lock().expect("nothing can go wrong while one is taken").next();
    let threads: Vec<()> = vec![(); std::thread::available_parallelism().map_or(1, |n| n.get()).min(8)];
    each(&threads, |_, ()| {
        while let Some((n, x)) = next() {
            f(n, x);
        }
    });
}

/// A texel as one picture has it.
#[derive(Clone, Copy)]
struct Seen {
    density: f32,
    /// The same to a unit of space instead of a texel, counted across.
    rate: f32,
    /// Small, as there are millions of these.
    pixel: [u32; 2],
    color: Rgba,
}

impl Seen {
    fn pixel(&self) -> [usize; 2] {
        self.pixel.map(|v| v as usize)
    }
}

/// A texel as a picture has it, if it is to be used.
fn at(views: &[&[Option<Seen>]], k: usize, i: usize) -> Option<Seen> {
    views[k].get(i).copied().flatten()
}

/// From one side of `on` to the other. A fold goes from one edge to the next with a jump, which says nothing about how fine it is there: so
/// that takes the side without one.
fn way(p: &Picture, from: impl Fn(Vec2) -> Option<Vec3>, on: Vec2, d: Vec2) -> Option<Vec3> {
    between(p, [from(on - d / 2.0)?, from(on + d / 2.0)?], || from(on))
}

/// The same, if both sides are known already.
fn between(p: &Picture, [a, b]: [Vec3; 2], middle: impl Fn() -> Option<Vec3>) -> Option<Vec3> {
    if !p.fold {
        return Some(b - a);
    }
    let middle = middle()?;
    Some(if (b - middle).length_squared() < (middle - a).length_squared() { b - middle } else { middle - a } * 2.0)
}

/// The ways in the file for one texel across and down around `on`. `from`: where in the file a place is from.
fn ways(p: &Picture, from: impl Fn(Vec2) -> Option<Vec2>, on: Vec2, step: Vec2) -> Option<[Vec2; 2]> {
    let way = |d: Vec2| way(p, |on| Some(from(on)?.extend(0.0)), on, d).map(|w| w.xy());
    Some([way(vec2(step.x, 0.0))?, way(vec2(0.0, step.y))?])
}

/// The same in pixels of the art, if the picture is cut out of a model: its own ones are only texels there. `pixel`: of the picture.
fn drawn_ways(m: &Model, n: usize, k: usize, pixel: [usize; 2], on: Vec2, step: Vec2) -> Option<[Vec2; 2]> {
    let p = &m.pictures[k];
    let ways = ways(p, |on| Some(p.back(n, p.place(&m.faces, n, on)?.xy())), on, step)?;
    Some(p.art(pixel).map_or(ways, |a| ways.map(|w| a.way * w)))
}

/// What is known of the art behind each texel, for a picture that is this texture. What was filled is as the texel it was taken from.
pub(crate) fn art(m: &Model, n: usize, t: &Texture) -> Vec<Option<Art>> {
    let n = t.same.unwrap_or(n);
    let (face, step) = (&m.faces[n], m.faces[n].size / vec2(t.w as f32, t.h as f32));
    // Each picture has numbers of its own.
    let mut begins = vec![0];
    for p in &m.pictures {
        let last = begins[begins.len() - 1];
        begins.push(last + (p.image.w * p.image.h).max(p.cutout.as_ref().map_or(0, |c| c.pixels())));
    }
    let how = m.straighten.filter(|s| !s.off);
    let screen = how.is_some_and(|s| s.projects(face));
    let one = |i: usize| {
        let of = t.px[i].like.unwrap_or(i);
        let x = &t.px[of];
        let Source::Picture(k) = x.source else { return None };
        let p = &m.pictures[k];
        let [mut u, mut v] = drawn_ways(m, n, k, x.pixel, t.middle(face, of), step)?;
        if how.is_some() && !screen {
            // Square now, and a texel at least.
            let wide = u.perp_dot(v).abs().sqrt().min(1.0);
            (u, v) = (vec2(wide, 0.0), vec2(0.0, wide));
        }
        let own = p.art(x.pixel);
        Some(Art {
            pixel: begins[k] + own.map_or(x.pixel[1] * p.image.w + x.pixel[0], |a| a.pixel),
            way: Mat2::from_cols(u, v),
            drawn: of == i && !screen && p.is_drawn(x.pixel),
            keep: p.keeps(x.pixel),
        })
    };
    let rows: Vec<usize> = (0..t.h).collect();
    each(&rows, |_, y| (y * t.w..(y + 1) * t.w).map(one).collect::<Vec<_>>()).concat()
}

/// How large the pixels of the art are on a texture of this face. None if nothing on it was drawn, or if it is straightened into a projection:
/// there they are as large as that takes, and even already.
pub fn drawn(m: &Model, n: usize, t: &Texture) -> Option<Drawn> {
    let n = t.same.unwrap_or(n);
    if m.resolved {
        return m.picture_of(n)?.drawn;
    }
    let how = m.straighten.filter(|s| !s.off);
    let (face, step) = (&m.faces[n], m.faces[n].size / vec2(t.w as f32, t.h as f32));
    if how.is_some_and(|s| s.projects(face)) {
        return None;
    }
    // So many places tell enough.
    const ENOUGH: usize = 20_000;
    let one = |i: usize| {
        let Source::Picture(k) = t.px[i].source else { return None };
        let p = &m.pictures[k];
        if !p.is_drawn(t.px[i].pixel) {
            return None;
        }
        let [u, v] = drawn_ways(m, n, k, t.px[i].pixel, t.middle(face, i), step)?;
        let area = 1.0 / u.perp_dot(v).abs();
        if !(area.is_finite() && area > 0.0) {
            return None;
        }
        if how.is_some() {
            // Square now, and a texel at least.
            return Some([area.sqrt().max(1.0); 2]);
        }
        // Its two edges, in texels. Across is the one that lies more that way, and down what is left of its size.
        let edges = [vec2(v.y, u.y), vec2(v.x, u.x)].map(|e| e * area);
        let level = |e: Vec2| e.x.abs() / e.length().max(1e-12);
        let across = if level(edges[0]) >= level(edges[1]) { edges[0] } else { edges[1] }.length();
        Some([across, area / across])
    };
    let every = (((t.w * t.h) as f32 / ENOUGH as f32).sqrt().ceil() as usize).max(1);
    let at = (0..t.h).step_by(every).flat_map(|y| (0..t.w).step_by(every).map(move |x| y * t.w + x));
    let all: Vec<[f32; 2]> = at.filter_map(one).collect();
    let of = |k: usize| {
        let values = || all.iter().map(|a| a[k]);
        let mean = values().sum::<f32>() / all.len() as f32;
        [values().fold(f32::INFINITY, f32::min), mean, values().fold(0.0, f32::max)].map(|v| (v * 1000.0).round() / 1000.0)
    };
    (!all.is_empty()).then(|| Drawn { across: of(0), down: of(1) })
}

/// Pixels of the file to such a step, in the direction with fewest and in that with most.
fn pixels([u, v]: [Vec2; 2]) -> Option<[f32; 2]> {
    // A picture turned over is as dense as before.
    density(u, v).or_else(|| density(v, u))
}

fn look(m: &Model, k: usize, hits: &Hits, n: usize, on: Vec2, step: Vec2) -> Option<Seen> {
    let (faces, p) = (&m.faces, &m.pictures[k]);
    let place = |on: Vec2| p.place(faces, n, on);
    let at = place(on)?;
    // Millions of times this is done, mostly for nothing if a picture is only on a small part. So that is asked first, and each place is looked for
    // only once.
    let (pixel, color) = p.look(Some(n), at.xy() + ASIDE).filter(|l| l.1[3] > 0)?;
    let ends = |d: Vec2| Some([place(on - d / 2.0)?, place(on + d / 2.0)?]);
    let ends = [ends(vec2(step.x, 0.0))?, ends(vec2(0.0, step.y))?];
    let [across, down] = [between(p, ends[0], || Some(at))?, between(p, ends[1], || Some(at))?];
    // Whether it is seen from outside is a matter of the projection; how dense it is, of the file.
    (across.xy().perp_dot(down.xy()) > 0.0).then_some(())?;
    let back = |at: Vec3| p.back(n, at.xy()).extend(0.0);
    let back = |ends: [Vec3; 2]| Some(between(p, ends.map(back), || Some(back(at)))?.xy());
    let ways = [back(ends[0])?, back(ends[1])?];
    let [u, v] = p.art(pixel).map_or(ways, |a| ways.map(|w| a.way * w));
    let [density, _] = pixels([u, v])?;
    let [rate, _] = pixels([u / step.x, v / step.y * m.tall])?;
    let fine = at.xy() * FINE as f32;
    let hidden = hits.get(fine.x.floor() as i32, fine.y.floor() as i32).is_some_and(|h| {
        // Where faces meet, the other one may be there by a hair.
        let near = across.z.abs() + down.z.abs() + 1e-4;
        // What is bent may stand before itself.
        let other = h.face != n || !faces[n].is_flat() && h.on.distance(on) > 4.0 * step.max_element();
        other && h.away < at.z - near
    });
    (!hidden).then_some(Seen { density, rate, pixel: pixel.map(|v| v as u32), color })
}

/// How fine the finest picture of a face is there: pixels to a unit of space, across, in the direction where it has most. Those of the picture,
/// and those of the art, which are others only if it is cut out of a model.
fn finest(m: &Model, n: usize, allowed: &[bool], seen: &Shown) -> Option<[f32; 2]> {
    const PLACES: usize = 24;
    let f = &m.faces[n];
    // As one texel would be that is as large as a unit.
    let unit = f.size.max_element() / 256.0;
    let step = vec2(unit, unit * m.tall);
    let mut best: Option<[f32; 2]> = None;
    for (k, hits) in seen.hits.iter().enumerate().filter(|(k, _)| allowed[*k]).filter_map(|(k, h)| Some((k, h.as_ref()?))) {
        let p = &m.pictures[k];
        let mut found = [Vec::new(), Vec::new()];
        for i in 0..PLACES * PLACES {
            let on = vec2((i % PLACES) as f32 + 0.5, (i / PLACES) as f32 + 0.5) / PLACES as f32 * f.size;
            if f.has(on, Vec2::ZERO)
                && let Some(s) = look(m, k, hits, n, on, step)
            {
                let from = |on: Vec2| Some(p.back(n, p.place(&m.faces, n, on)?.xy()));
                for (found, ways) in found.iter_mut().zip([ways(p, from, on, step), drawn_ways(m, n, k, s.pixel(), on, step)]) {
                    found.extend(ways.and_then(pixels).map(|[_, most]| most / unit));
                }
            }
        }
        let middle = |mut of: Vec<f32>| {
            of.sort_by(f32::total_cmp);
            of.get(of.len() / 2).copied()
        };
        let [own, art] = found.map(middle);
        if let (Some(own), Some(art)) = (own, art) {
            best = Some(best.map_or([own, art], |b| [b[0].max(own), b[1].max(art)]));
        }
    }
    best
}

/// The same, if it is to be [straightened](crate::straighten) as fine as that takes.
fn straight_sight(m: &Model, n: usize, seen: &Shown) -> FaceSight {
    let Some(how) = m.straighten.filter(|s| !s.off && m.wishes[n].same.is_none()) else {
        return face_sight(m, n, seen, m.wishes[n].density);
    };
    // As many texels as it takes, whatever is wished for in the end.
    let s = face_sight(m, n, seen, None);
    let t = picked(m, n, &s, None);
    let Some(r) = raster_of(m, n, how, &t, || Measure::new(&t, &m.faces[n], &m.pictures)) else { return s };
    finer(m, n, seen, &s, r)
}

/// `art`: with a texel for each pixel at least, and `measure` of that.
fn raster_of(m: &Model, n: usize, how: Straighten, art: &Texture, measure: impl Fn() -> Measure) -> Option<Raster> {
    if how.off || m.wishes[n].same.is_some() {
        return None;
    }
    raster(how, art, &m.faces[n], measure(), m.tall, m.wishes[n].density, LARGEST as usize)
}

/// The same pictures, looked at as finely as that takes.
fn finer(m: &Model, n: usize, seen: &Shown, s: &FaceSight, r: Raster) -> FaceSight {
    let allowed: Vec<bool> = s.views.iter().map(|v| !v.is_empty()).collect();
    FaceSight { full: s.full, ..sight_of(m, n, seen, &allowed, r.before() / m.faces[n].size, s.least, Some(r)) }
}

fn face_sight(m: &Model, n: usize, seen: &Shown, density: Option<f32>) -> FaceSight {
    let wish = &m.wishes[n];
    let allowed: Vec<bool> = (0..m.pictures.len()).map(|k| seen.hits[k].is_some() && wanted(m, k, n)).collect();
    // Made for another one.
    if wish.same.is_some() {
        return sight_of(m, n, seen, &vec![false; allowed.len()], Vec2::ZERO, 0.0, None);
    }
    let square = |rate: f32| vec2(rate, rate / m.tall);
    // What only fills in does not say how fine the rest is, unless there is nothing else.
    let real: Vec<bool> = (0..allowed.len()).map(|k| allowed[k] && m.pictures[k].weight > 0.0).collect();
    let best = finest(m, n, &real, seen).or_else(|| finest(m, n, &allowed, seen));
    // Measured against the finest picture and not in texels, or a finer texture would have less on it.
    let least = m.pick.least * best.map_or(0.0, |b| b[1]);
    if let Some(d) = density {
        return sight_of(m, n, seen, &allowed, square(d), least, None);
    }
    let Some([rate, _]) = best else {
        return sight_of(m, n, seen, &allowed, square(UNKNOWN), least, None);
    };
    // First to see which pictures are taken, then as fine as those are where they are finest: so none of their pixels is lost.
    let first = sight_of(m, n, seen, &allowed, square(rate), least, None);
    let t = texture(m, n, &first, None, &mut Vec::new());
    let Some([whole, small]) = needed(m, n, &t) else { return first };
    // Only how large it is makes a difference to what is seen, and often it was that large at once.
    let best = if size_of(&m.faces[n], whole) == vec2(first.w as f32, first.h as f32) {
        FaceSight { full: full(m, whole), ..first }
    } else {
        sight_of(m, n, seen, &allowed, whole, least, None)
    };
    // Where there is little to gain every texel is worth more than its room: a leg two texels wide.
    if best.w * best.h < WORTH_IT || small.element_product() > 0.9 * whole.element_product() {
        return best;
    }
    // Smaller, but only if it has the same pixels.
    let small = FaceSight { full: best.full, ..sight_of(m, n, seen, &allowed, small, least, None) };
    let [a, b] = [&small, &best].map(|s| texture(m, n, s, None, &mut Vec::new()));
    let open = |t: &Texture| t.share(|t| t.source == Source::Open);
    let as_good = open(&a) <= open(&b) + MORE_LOST && lost(m, &a, n).iter().zip(lost(m, &b, n)).all(|(a, b)| *a <= b + MORE_LOST);
    // And each where it was: aslant on a texel of the smaller one may lie many pixels that are not in one line.
    let face = &m.faces[n];
    let moved = |i: &usize| {
        let (x, y) = (&a.px[a.texel(face, b.middle(face, *i))], &b.px[*i]);
        x.source == y.source && (0..2).any(|k| x.pixel[k].abs_diff(y.pixel[k]) > 1)
    };
    let moved = (0..b.px.len()).filter(moved).count();
    if as_good && (moved as f32) < MOVED * b.px.len() as f32 { small } else { best }
}

/// Only textures of at least so many texels are made smaller.
const WORTH_IT: usize = 4096;
/// A smaller one may lose so much more of a picture, and have so much more of it open, and still be as good.
const MORE_LOST: f32 = 0.005;
/// And such a part of it may be more than a pixel off.
const MOVED: f32 = 0.01;

/// Texels to a unit of space, across and down, so that there is one at least for each pixel that is taken. The second one is with fewer: on a
/// floor in perspective a step away from who looks also goes to the side, but that is in the texels across already.
fn needed(m: &Model, n: usize, t: &Texture) -> Option<[Vec2; 2]> {
    // Nearly all: a single place at an edge should not make all of it larger.
    const PART: f32 = 0.995;
    /// What differs by less is the same: so much is only arithmetic, for pictures of up to 4096 pixels.
    const SAME: f64 = 2e-3;
    /// A picture that gives less than this part of the face has no say.
    const LEAST: f32 = 0.05;
    let face = &m.faces[n];
    let step = face.size / vec2(t.w as f32, t.h as f32);
    let (mut across, mut down) = (Vec::new(), Vec::new());
    let any = t.scores.iter().zip(&m.pictures).any(|(s, p)| s.used >= LEAST && p.weight > 0.0);
    for (i, x) in t.px.iter().enumerate() {
        let Source::Picture(k) = x.source else { continue };
        if t.scores[k].used < LEAST || any && m.pictures[k].weight == 0.0 {
            continue;
        }
        let from = |on: Vec2| Some(m.pictures[k].back(n, m.pictures[k].place(&m.faces, n, on)?.xy()));
        let on = t.middle(face, i);
        // Both ways added up: aslant one crosses more pixels than the way is long.
        let rate = |d: Vec2| {
            let (a, b) = (on - d / 2.0, on + d / 2.0);
            // As far as they are apart, which is not quite `d`: that small they are rounded.
            let all = way(&m.pictures[k], |on| Some(from(on)?.extend(0.0)), on, d)?;
            Some(all.xy() / a.distance(b))
        };
        if let (Some(u), Some(v)) = (rate(vec2(step.x, 0.0)), rate(vec2(0.0, step.y))) {
            let beside = |a: Vec2, b: Vec2| a - b * (a.dot(b) / b.length_squared().max(1e-12));
            let sum = |v: Vec2| v.abs().element_sum();
            across.push([sum(u), sum(beside(u, v))]);
            down.push([sum(v), sum(beside(v, u))]);
        }
    }
    let most = |mut of: Vec<f32>| {
        of.sort_unstable_by(f32::total_cmp);
        let most = of.get(((of.len() as f32 * PART) as usize).min(of.len().saturating_sub(1))).copied().filter(|v| *v > 0.0)?;
        // If it is the same all over, errors cancel out in the mean, and there is not one texel too many.
        let mean = of.iter().map(|v| f64::from(*v)).sum::<f64>() / of.len() as f64;
        Some(if f64::from(most) - mean < mean * SAME { mean as f32 } else { most })
    };
    let of = |all: &[[f32; 2]], k: usize| most(all.iter().map(|a| a[k]).collect());
    let whole = vec2(of(&across, 0)?, of(&down, 0)?);
    // Either way may hold what both have.
    let less = [(0, 1), (1, 0)].into_iter().filter_map(|(a, b)| Some(vec2(of(&across, a)?, of(&down, b)?)));
    Some([whole, less.min_by(|a, b| a.element_product().total_cmp(&b.element_product())).unwrap_or(whole)])
}

/// How many texels a face has with so many to a unit.
fn size_of(face: &Face, rate: Vec2) -> Vec2 {
    // Just above a whole number is only the arithmetic.
    (face.size * rate - 2e-2).ceil().clamp(Vec2::ONE, Vec2::splat(LARGEST))
}

/// See [`FaceSight::full`]. Not by what a texel has of it: with texels that are not square one picture would win for how it lies.
fn full(m: &Model, rate: Vec2) -> f32 {
    rate.x.max(rate.y * m.tall).max(1e-6)
}

/// `least`: with fewer pixels to a unit a picture counts as not there.
fn sight_of(m: &Model, n: usize, seen: &Shown, allowed: &[bool], rate: Vec2, least: f32, raster: Option<Raster>) -> FaceSight {
    let face = &m.faces[n];
    let size = size_of(face, rate);
    let (w, h, step) = (size.x as usize, size.y as usize, face.size / size);
    // Also texels the edge only touches, or it would be ragged.
    let touched = |i: usize| face.has(middle(face, w, h, i), step * 0.75);
    // What stands out over the edge is wanted too, and only the pictures know how far that is.
    let over = face.overhang;
    let mut on: Vec<bool> = (0..w * h).map(|i| over || touched(i)).collect();
    // But a scene has no edge there, so of that it is what has its middle on the face.
    let inside = |k: usize, i: usize| {
        let whole = || {
            raster
                .map_or(middle(face, w, h, i), |r| middle(face, r.size[0], r.size[1], i / w / r.parts[1] * r.size[0] + i % w / r.parts[0]))
        };
        !(over && m.pictures[k].scene) || face.has(whole(), Vec2::ZERO)
    };
    // What is made up may be as coarse as it likes.
    let good = |k: usize, s: &Seen| s.rate >= least || !m.pictures[k].is_drawn(s.pixel());
    // Faces may have a thread each already, so only where they have none and there is much to do.
    let rows: Vec<usize> = (0..h).step_by(if seen.alone && w * h > 1 << 16 { h.div_ceil(32) } else { h }).collect();
    let part = rows.get(1).copied().unwrap_or(h);
    let view = |k: usize| match &seen.hits[k] {
        Some(hits) if allowed[k] => {
            let one = |i: usize| {
                (on[i] && inside(k, i)).then(|| look(m, k, hits, n, middle(face, w, h, i), step)).flatten().filter(|s| good(k, s))
            };
            each(&rows, |_, &y| (y * w..(y + part).min(h) * w).map(one).collect::<Vec<_>>()).concat()
        }
        _ => Vec::new(),
    };
    let views: Vec<Vec<Option<Seen>>> = (0..m.pictures.len()).map(view).collect();
    if over {
        on = (0..w * h).map(|i| touched(i) || views.iter().any(|v| v.get(i).is_some_and(Option::is_some))).collect();
    }
    FaceSight { w, h, on, full: full(m, rate), raster, least, views }
}

/// The middle of a texel, measured in space.
fn middle(face: &Face, w: usize, h: usize, i: usize) -> Vec2 {
    vec2((i % w) as f32 + 0.5, (i / w) as f32 + 0.5) / vec2(w as f32, h as f32) * face.size
}

fn texture(m: &Model, n: usize, sight: &FaceSight, without: Option<usize>, warnings: &mut Vec<(usize, String)>) -> Texture {
    after(m, n, &before(m, n, sight, without), sight.raster, warnings)
}

/// All that is about pictures.
fn before(m: &Model, n: usize, sight: &FaceSight, without: Option<usize>) -> Texture {
    let mut t = picked(m, n, sight, without);
    if m.pick.fade > 0.0 || m.pick.grain > 0.0 {
        soften_seams(m, sight, &mut t, m.faces[n].size);
    }
    t
}

/// All that is about the texture.
fn after(m: &Model, n: usize, t: &Texture, raster: Option<Raster>, warnings: &mut Vec<(usize, String)>) -> Texture {
    let mut t = raster.map_or_else(|| t.clone(), |r| straight(m, n, t, None, r).0);
    finish(m, n, &mut t, warnings);
    t
}

/// In a raster of its own, with what other faces need to know of it.
fn straight(m: &Model, n: usize, t: &Texture, runs: Option<&Runs>, r: Raster) -> (Texture, Option<Edge>) {
    let ([w, h], face) = (r.size, &m.faces[n]);
    let (px, edge) = straighten(t, runs, face, r, NOTHING, &m.pictures);
    (Texture { w, h, px, scores: t.scores.clone(), base: t.base, same: t.same, made_for: made_for(face, w, h) }, edge)
}

/// What is filled, and painted by hand.
fn finish(m: &Model, n: usize, t: &mut Texture, warnings: &mut Vec<(usize, String)>) {
    let (face, wish) = (&m.faces[n], &m.wishes[n]);
    let (w, h) = (t.w, t.h);
    wish.fill.iter().for_each(|&way| fill(t, way));
    for p in m.patches.iter().filter(|p| p.face == n) {
        if p.made_for != t.made_for || (p.image.w, p.image.h) != (w, h) {
            warnings.push((
                n,
                format!(
                    "{}: the patch {} was painted for another shape or size of this face ({}, now {}, {w} x {h}) and is left out",
                    face.name,
                    p.file.display(),
                    p.made_for,
                    t.made_for
                ),
            ));
            continue;
        }
        for (texel, &c) in t.px.iter_mut().zip(&p.image.px).filter(|(t, c)| c[3] > 0 && t.source != Source::Outside) {
            *texel = Texel { color: if c[3] == ERASE { [0; 4] } else { [c[0], c[1], c[2], 255] }, source: Source::Patch, ..NOTHING };
        }
    }
}

/// As the model's `pick` says it. What moves is left out: it would need this for each of its frames.
fn soften_seams(m: &Model, sight: &FaceSight, t: &mut Texture, size: Vec2) {
    let drawn = |x: &Texel| if let Source::Picture(k) = x.source { Some((k, m.pictures[k].drawn_pixel(x.pixel))) } else { None };
    let from: Vec<_> = t.px.iter().map(drawn).collect();
    let still = |k: usize| m.pictures[k].frames.is_empty() && m.pictures[k].weight > 0.0;
    let all = 0..m.pictures.len();
    let alike: Vec<Vec<bool>> = (all.clone())
        .map(|a| all.clone().map(|b| still(a) && still(b) && m.pictures[a].weight == m.pictures[b].weight).collect())
        .collect();
    let color = |k: usize, i: usize| {
        let c = sight.views[k].get(i).copied().flatten()?.color;
        (c[3] > 0).then(|| Vec3::new(c[0].into(), c[1].into(), c[2].into()))
    };
    let side = Side { w: t.w, h: t.h, step: size / vec2(t.w as f32, t.h as f32), from: &from, color, alike: &alike };
    for (x, c) in t.px.iter_mut().zip(soften(&side, m.pick.fade, m.pick.grain)) {
        if let Some(c) = c {
            let [r, g, b] = c.round().to_array().map(|v| v as u8);
            x.color = [r, g, b, x.color[3]];
        }
    }
}

/// What each texel is of the pictures, before anything is filled or painted.
fn picked(m: &Model, n: usize, sight: &FaceSight, without: Option<usize>) -> Texture {
    let (face, wish, on) = (&m.faces[n], &m.wishes[n], &sight.on);
    let (w, h) = (sight.w, sight.h);
    let mut t = Texture {
        w,
        h,
        px: vec![NOTHING; w * h],
        scores: vec![Score::default(); m.pictures.len()],
        base: None,
        same: None,
        made_for: made_for(face, w, h),
    };
    let all = on.iter().filter(|o| **o).count().max(1) as f32;
    let views: Vec<&[Option<Seen>]> =
        sight.views.iter().enumerate().map(|(k, v)| if Some(k) == without { &[] } else { v.as_slice() }).collect();
    let worth = |k: usize, i: usize| at(&views, k, i).map_or(0.0, |s| (s.rate / sight.full).min(1.0) * m.pictures[k].weight);
    for (k, s) in t.scores.iter_mut().enumerate() {
        s.shows = views[k].iter().flatten().count() as f32 / all;
        s.worth = (0..views[k].len()).map(|i| worth(k, i)).sum::<f32>() / all;
    }

    let from = pick(m, w, h, &views, &worth, &t.scores, all);
    t.base = from.1;
    let still: Vec<usize> = (0..m.pictures.len()).filter(|&k| m.pictures[k].frames.is_empty()).collect();
    let below = |k: usize, i: usize| {
        if m.pictures[k].frames.is_empty() {
            return [0; 4];
        }
        let there = still.iter().filter_map(|&k| Some((worth(k, i), at(&views, k, i)?)));
        there.max_by(|a, b| a.0.total_cmp(&b.0)).map_or([0; 4], |b| b.1.color)
    };
    // Where the main picture is see-through, and not merely has nothing to say.
    let step = face.size / vec2(w as f32, h as f32);
    let empty = |i: usize| {
        let main = from.1.filter(|&b| wish.open && at(&views, b, i).is_none());
        main.is_some_and(|b| {
            // Just beside the middle, as everywhere.
            let p = &m.pictures[b];
            let there = p.place(&m.faces, n, middle(face, w, h, i)).and_then(|q| p.look(Some(n), q.xy() + ASIDE));
            there.is_some_and(|l| l.1[3] == 0) && p.sight(&m.faces, n, middle(face, w, h, i), step) != Glance::Behind
        })
    };
    // A gap between teeth is no hole. If there is another raster to come, that is for its texels to say.
    let beside = |i: usize| face.overhang && sight.raster.is_none() && !face.well_within(middle(face, w, h, i), step);
    let mut used = vec![0usize; m.pictures.len()];
    for (i, texel) in t.px.iter_mut().enumerate() {
        if !on[i] {
            texel.source = Source::Outside;
        } else if empty(i) {
            texel.source = if beside(i) { Source::Outside } else { Source::Empty };
        } else if let Some((k, s)) = from.0[i].and_then(|k| Some((k, at(&views, k, i)?))) {
            // Only what moves has to know it later.
            let on = (!m.pictures[k].frames.is_empty() && sight.raster.is_some()).then(|| middle(face, w, h, i));
            *texel = Texel {
                color: s.color,
                source: Source::Picture(k),
                pixel: s.pixel(),
                density: s.density,
                on,
                like: None,
                below: below(k, i),
            };
            used[k] += 1;
        } else if beside(i) {
            texel.source = Source::Outside;
        }
    }
    t.scores.iter_mut().zip(used).for_each(|(s, n)| s.used = n as f32 / all);
    // One that is made up, such as a joint laid over all, says nothing of how bright the art is.
    let drawn = |k: &usize| !m.pictures[*k].made();
    let most = (0..m.pictures.len()).filter(drawn).max_by(|a, b| t.scores[*a].used.total_cmp(&t.scores[*b].used));
    if let Some(b) = t.base.map(|b| Some(b).filter(drawn).or(most).unwrap_or(b)) {
        for k in (0..m.pictures.len()).filter(|&k| k != b && (drawn(&k) || !drawn(&b))) {
            t.scores[k].tone = tone(b, k, &views);
        }
    }

    t
}

/// Which face lies beyond the edge of this one at a place not more than `far` outside it, if they are folded flat, and where on that face.
pub fn neighbour(faces: &[Face], n: usize, p: Vec2, far: f32) -> Option<(usize, Vec2)> {
    let edges = |f: &Face| (0..f.corners.len()).map(|i| (i, (i + 1) % f.corners.len())).collect::<Vec<_>>();
    let f = &faces[n];
    // The nearest place on an edge, and how far away it is.
    let near = edges(f).into_iter().filter_map(|(i, j)| {
        let (a, along) = (f.outline()[i], f.outline()[j] - f.outline()[i]);
        let part = ((p - a).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
        let from = p - (a + along * part);
        // Beyond a corner there is nothing, but where an edge is round one has to look around small ones.
        let aslant = from.normalize_or_zero().dot(along.normalize_or_zero()).abs();
        (aslant < 0.3).then(|| (from.length(), f.corners[i].lerp(f.corners[j], part)))
    });
    let (away, at) = near.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|e| e.0 <= far)?;
    faces.iter().enumerate().filter(|(k, _)| *k != n).find_map(|(k, g)| {
        edges(g).into_iter().find_map(|(i, j)| {
            let along = g.corners[j] - g.corners[i];
            let part = ((at - g.corners[i]).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
            if at.distance(g.corners[i] + along * part) > 1e-3 * f.size.max_element() {
                return None;
            }
            let (a, b) = (g.outline()[i], g.outline()[j]);
            let on = a.lerp(b, part) + vec2(b.y - a.y, a.x - b.x).normalize_or_zero() * away;
            g.has(on, Vec2::ZERO).then_some((k, on))
        })
    })
}

/// A face with what its neighbours have beyond its edges, folded flat: lines that should go on from one face to the next do so here, or
/// they do not. `margin`: so many texels all around, and as many into what is cut out of it.
pub fn with_neighbours(m: &Model, textures: &[Texture], n: usize, margin: usize) -> Image {
    let (f, t) = (&m.faces[n], &textures[n]);
    let step = f.size / vec2(t.w as f32, t.h as f32);
    Image::from_fn(t.w + 2 * margin, t.h + 2 * margin, |x, y| {
        let i = |v: usize, most: usize| v.checked_sub(margin).filter(|&v| v < most);
        match (i(x, t.w), i(y, t.h)) {
            (Some(x), Some(y)) if t.px[y * t.w + x].source != Source::Outside => t.px[y * t.w + x].color,
            _ => {
                let p = (vec2(x as f32, y as f32) - margin as f32 + 0.5) * step;
                let there = neighbour(&m.faces, n, p, margin as f32 * step.max_element());
                there.map_or([0; 4], |(k, on)| textures[k].px[textures[k].texel(&m.faces[k], on)].color)
            }
        }
    })
}

/// How much is lost of what a face takes from each picture, from 0 to 1: pixels that belong there, but no texel has them. Of a
/// [cutout](crate::cutout) those of the art.
pub fn lost(m: &Model, t: &Texture, n: usize) -> Vec<f32> {
    let n = t.same.unwrap_or(n);
    // Nothing of the others is looked at.
    let mut faces = m.faces.clone();
    faces.iter_mut().enumerate().filter(|(k, _)| *k != n).for_each(|(_, f)| f.triangles.clear());
    let one = |k: usize| {
        let p = &m.pictures[k];
        // Of what is made up nothing can be lost.
        if t.scores[k].used == 0.0 || p.made() {
            return 0.0;
        }
        let taken: HashSet<[usize; 2]> = t.px.iter().filter(|x| x.source == Source::Picture(k)).map(|x| p.drawn_pixel(x.pixel)).collect();
        let alone = hits_where(&faces, &p.view, p.image.w, p.image.h, 1, |f, on| {
            f == n && t.px[t.texel(&m.faces[n], on)].source == Source::Picture(k)
        });
        let (mut all, mut gone) = (HashSet::new(), 0);
        for i in (0..alone.px.len()).filter(|&i| alone.px[i].is_some()) {
            let at = vec2((i % alone.w) as f32 + 0.5, (i / alone.w) as f32 + 0.5);
            if let Some((pixel, _)) = p.look(Some(n), at).filter(|l| l.1[3] > 0)
                && let pixel = p.drawn_pixel(pixel)
                && all.insert(pixel)
            {
                gone += usize::from(!taken.contains(&pixel));
            }
        }
        gone as f32 / all.len().max(1) as f32
    };
    (0..m.pictures.len()).map(one).collect()
}

/// How opaque a pixel of a patch is that makes its texel see-through. 0 leaves the texel alone.
pub const ERASE: u8 = 1;

/// Which picture each texel is from, and the first one of all.
#[allow(clippy::too_many_arguments)] // all of it is only of use here
fn pick(
    m: &Model,
    w: usize,
    h: usize,
    views: &[&[Option<Seen>]],
    worth: &(impl Fn(usize, usize) -> f32 + Sync),
    scores: &[Score],
    all: f32,
) -> (Vec<Option<usize>>, Option<usize>) {
    let mut from: Vec<Option<usize>> = vec![None; w * h];
    // Of several that are as good it is the first in the file, or the arithmetic would decide it, and otherwise for each size.
    let top = scores.iter().map(|s| s.worth).fold(0.0, f32::max);
    let most = (0..views.len()).find(|&k| scores[k].worth > 0.0 && scores[k].worth >= 0.99 * top);
    let mut next = most;
    let mut left: Vec<usize> = (0..views.len()).filter(|&k| Some(k) != most && !views[k].is_empty()).collect();
    // What each adds is the same as before, unless something has changed where it shows anything.
    let mut gains: Vec<Option<f32>> = vec![None; views.len()];
    while let Some(k) = next {
        let new = taken(m, w, h, k, &from, views, worth, all);
        for &i in &new {
            from[i] = Some(k);
        }
        left.iter().filter(|&&k| !views[k].is_empty() && new.iter().any(|&i| at(views, k, i).is_some())).for_each(|&k| gains[k] = None);
        // Then the one that adds most to what is there now.
        let gain = |k: usize| {
            let of = taken(m, w, h, k, &from, views, worth, all);
            of.into_iter().map(|i| worth(k, i) - from[i].map_or(0.0, |o| worth(o, i))).sum::<f32>()
        };
        let open: Vec<usize> = left.iter().copied().filter(|&k| gains[k].is_none()).collect();
        open.iter().zip(each(&open, |_, &k| gain(k))).for_each(|(&k, g)| gains[k] = Some(g));
        let best =
            left.iter().enumerate().map(|(n, &k)| (n, gains[k].unwrap_or(0.0))).filter(|g| g.1 > 0.0).max_by(|a, b| a.1.total_cmp(&b.1));
        next = best.map(|(n, _)| left.remove(n));
    }
    // What counts for nothing comes last, one after the other as they stand in the model.
    let mut base = most;
    for k in (0..views.len()).filter(|&k| m.pictures[k].weight == 0.0) {
        for (_, f) in from.iter_mut().enumerate().filter(|(i, f)| f.is_none() && at(views, k, *i).is_some()) {
            *f = Some(k);
            base = base.or(Some(k));
        }
    }
    (from, base)
}

/// The texels a picture would take from what there is: all that are open, and of the others the patches where it is denser. A patch has to be
/// worth a seam, so in a large enough part of it, in one piece, it must be clearly denser. But the seam then lies where both are the same.
#[allow(clippy::too_many_arguments)]
fn taken(
    m: &Model,
    w: usize,
    h: usize,
    k: usize,
    from: &[Option<usize>],
    views: &[&[Option<Seen>]],
    worth: &(impl Fn(usize, usize) -> f32 + Sync),
    all: f32,
) -> Vec<usize> {
    // So many times denser.
    let better = |i: usize, times: f32| at(views, k, i).is_some() && from[i].is_some_and(|o| worth(k, i) > worth(o, i) * times);
    if views[k].is_empty() {
        return Vec::new();
    }
    let mut out: Vec<usize> = (0..w * h).filter(|&i| from[i].is_none() && at(views, k, i).is_some()).collect();
    // The first one takes over from nobody.
    if from.iter().all(Option::is_none) {
        return out;
    }
    let clear = patches(w, h, |i| better(i, 1.0 + m.pick.margin));
    let worth_it: HashSet<usize> = clear.into_iter().filter(|p| p.len() as f32 >= m.pick.patch * all).map(|p| p[0]).collect();
    if worth_it.is_empty() {
        return out;
    }
    // By more than what is only arithmetic.
    let whole = patches(w, h, |i| better(i, 1.0 + m.pick.margin.min(1e-3)));
    out.extend(whole.into_iter().filter(|p| p.iter().any(|i| worth_it.contains(i))).flatten());
    out
}

/// All texels that are so, in pieces that hang together.
fn patches(w: usize, h: usize, is: impl Fn(usize) -> bool) -> Vec<Vec<usize>> {
    let mut done = vec![false; w * h];
    let mut out = Vec::new();
    for start in 0..w * h {
        if done[start] || !is(start) {
            continue;
        }
        done[start] = true;
        let (mut patch, mut next) = (vec![start], 0);
        while next < patch.len() {
            for n in neighbours(w, h, patch[next]) {
                if !done[n] && is(n) {
                    done[n] = true;
                    patch.push(n);
                }
            }
            next += 1;
        }
        out.push(patch);
    }
    out
}

fn neighbours(w: usize, h: usize, i: usize) -> impl Iterator<Item = usize> {
    let (x, y) = (i % w, i / w);
    [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)].into_iter().flatten()
}

/// How many times brighter `a` is than `b` where both show the same.
fn tone(a: usize, b: usize, views: &[&[Option<Seen>]]) -> Option<[f32; 3]> {
    let (mut sums, mut n) = ([[0.0f32; 3]; 2], 0);
    for (p, q) in views[a].iter().zip(views[b]).filter_map(|(p, q)| Some((p.as_ref()?, q.as_ref()?))) {
        for (sum, s) in sums.iter_mut().zip([p, q]) {
            (0..3).for_each(|i| sum[i] += f32::from(s.color[i]));
        }
        n += 1;
    }
    (n >= 16).then(|| [0, 1, 2].map(|i| sums[0][i].max(1.0) / sums[1][i].max(1.0)))
}

fn fill(t: &mut Texture, way: Fill) {
    let (w, h) = (t.w as i32, t.h as i32);
    let known = |t: &Texel| !matches!(t.source, Source::Open | Source::Empty | Source::Outside);
    let before = t.px.clone();
    let open: Vec<usize> = (0..before.len()).filter(|&i| before[i].source == Source::Open).collect();
    let mut set = |i: usize, from: usize| {
        t.px[i] = Texel { color: before[from].color, source: Source::Filled, like: before[from].like.or(Some(from)), ..NOTHING }
    };
    match way {
        Fill::Step([0, 0]) => {}
        Fill::Step([dx, dy]) => {
            for i in open {
                let (x, y) = (i as i32 % w, i as i32 / w);
                let line = (1..).map(|k| (x + dx * k, y + dy * k)).take_while(|&(x, y)| (0..w).contains(&x) && (0..h).contains(&y));
                if let Some(from) = line.map(|(x, y)| (y * w + x) as usize).find(|&j| known(&before[j])) {
                    set(i, from);
                }
            }
        }
        Fill::Nearest => {
            let mut of: Vec<Option<usize>> = (0..before.len()).map(|i| known(&before[i]).then_some(i)).collect();
            let mut todo: VecDeque<usize> = (0..before.len()).filter(|&i| of[i].is_some()).collect();
            while let Some(i) = todo.pop_front() {
                for n in neighbours(t.w, t.h, i) {
                    if of[n].is_none() {
                        of[n] = of[i];
                        todo.push_back(n);
                    }
                }
            }
            for (i, from) in open.into_iter().filter_map(|i| Some((i, of[i]?))) {
                set(i, from);
            }
        }
    }
}

fn made_for(face: &Face, w: usize, h: usize) -> String {
    // FNV-1a over a thousandth of a unit: what one cannot see should not count.
    let mut sum = 0xcbf2_9ce4_8422_2325u64;
    let mut add = |v: i64| v.to_le_bytes().into_iter().for_each(|b| sum = (sum ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    for p in face.outline() {
        add((p.x * 1000.0).round() as i64);
        add((p.y * 1000.0).round() as i64);
    }
    add(w as i64);
    add(h as i64);
    format!("{:08x}", (sum ^ sum >> 32) as u32)
}

/// What was changed by hand in a texture, as a patch: `edited` against the texture as it is.
pub fn patch(t: &Texture, edited: &Image) -> crate::Result<Image> {
    if (edited.w, edited.h) != (t.w, t.h) {
        return Err(format!("the edited texture is {} x {}, the face's {} x {}", edited.w, edited.h, t.w, t.h).into());
    }
    let same = |a: Rgba, b: Rgba| a == b || a[3] == 0 && b[3] == 0;
    let change = |(t, &e): (&Texel, &Rgba)| {
        // An earlier patch stays in the new one, which takes its place.
        if same(t.color, e) && t.source != Source::Patch {
            [0; 4]
        } else if e[3] == 0 {
            [0, 0, 0, ERASE]
        } else {
            [e[0], e[1], e[2], 255]
        }
    };
    Ok(Image { w: t.w, h: t.h, px: t.px.iter().zip(&edited.px).map(change).collect() })
}
