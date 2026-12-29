//! Pictures for the screen.

use crate::state::{Colors, Orbit, Side, State};
use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use impure::check::Fit;
use impure::glam::Vec2;
use impure::image::Rgba;
use impure::model::Model;
use impure::object::{Movement, angles, mixed};
use impure::raster::Hits;
use impure::remap::{Source, Texture, seen, with_neighbours};
use impure::stand::Ground;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    Still { version: usize, picture: usize, frame: usize },
    Texture { version: usize, frame: usize, colors: Colors, seams: bool, unfold: bool, face: usize },
    Side { version: usize, picture: usize, side: Side, frame: usize, faint: bool },
    Model { version: usize, frame: usize, colors: Colors, seams: bool, orbit: Orbit, size: [usize; 2] },
    Whole { version: usize, frame: usize, colors: Colors, clear: bool, orbit: Orbit, size: [usize; 2] },
    Mask { version: usize, picture: usize, filter: usize, frame: usize },
    Walk { version: usize, frame: usize, colors: Colors, clear: bool, seen: crate::walking::Seen, size: [usize; 2] },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    Texture(usize),
    Large,
    Match,
    Side,
    Model,
}

/// What was drawn, until something of it changes.
#[derive(Default)]
pub struct Cache {
    drawn: HashMap<Place, (Key, TextureHandle)>,
    /// Of the model as it is on the screen.
    pub hits: Option<Hits>,
}

impl Cache {
    fn get(&mut self, ctx: &egui::Context, place: Place, key: Key, draw: impl FnOnce() -> ColorImage) -> egui::TextureId {
        match self.drawn.get_mut(&place) {
            Some((k, t)) if *k == key => return t.id(),
            Some((k, t)) => {
                *k = key;
                t.set(draw(), TextureOptions::NEAREST);
            }
            None => {
                let t = ctx.load_texture(format!("{place:?}"), draw(), TextureOptions::NEAREST);
                self.drawn.insert(place, (key, t));
            }
        }
        self.drawn[&place].1.id()
    }
}

/// A colour for each picture, far apart for neighbours.
pub fn color_of(picture: usize) -> Color32 {
    let hue = (0.08 + picture as f32 * 0.618_034).fract();
    egui::ecolor::Hsva::new(hue, 0.7, 0.95, 1.0).into()
}

/// So many texels of the neighbours.
pub const MARGIN: usize = 12;

pub const FILLED: Color32 = Color32::from_rgb(230, 230, 230);
pub const PATCHED: Color32 = Color32::from_rgb(255, 0, 255);

/// Red for a pixel smeared over many texels, by way of yellow, to green for one pixel to each.
pub fn density_color(d: f32) -> Color32 {
    let d = d.clamp(0.0, 1.0);
    Color32::from_rgb((255.0 * (2.0 - 2.0 * d).min(1.0)) as u8, (220.0 * (2.0 * d).min(1.0)) as u8, 40)
}

fn seam(t: &Texture, i: usize) -> bool {
    let own = t.px[i].source;
    let other = |j: usize| t.px[j].source != own && t.px[j].source != Source::Outside;
    own != Source::Outside && ((i % t.w + 1 < t.w && other(i + 1)) || (i + t.w < t.px.len() && other(i + t.w)))
}

/// How a texel is shown.
fn texel(t: &Texture, i: usize, colors: Colors, seams: bool) -> Color32 {
    let x = &t.px[i];
    // Nothing known, in small squares.
    let open = if (i % t.w / 2 + i / t.w / 2).is_multiple_of(2) { Color32::from_gray(70) } else { Color32::from_gray(95) };
    if seams && seam(t, i) {
        return Color32::WHITE;
    }
    let solid = |c: Rgba| Color32::from_rgb(c[0], c[1], c[2]);
    let mixed = |by: Color32| {
        let light = (u32::from(x.color[0]) * 2 + u32::from(x.color[1]) * 5 + u32::from(x.color[2])) / 8;
        Color32::from_rgb(
            ((u32::from(by.r()) * (light + 90)) / 345) as u8,
            ((u32::from(by.g()) * (light + 90)) / 345) as u8,
            ((u32::from(by.b()) * (light + 90)) / 345) as u8,
        )
    };
    match (x.source, colors) {
        (Source::Outside | Source::Empty, _) => Color32::TRANSPARENT,
        (Source::Open, _) => open,
        // Only other frames have something there.
        (Source::Picture(_) | Source::Filled, Colors::Texture) if x.color[3] == 0 => open,
        (_, Colors::Texture) if x.color[3] == 0 => Color32::TRANSPARENT,
        (_, Colors::Texture) => solid(x.color),
        (Source::Filled, _) => mixed(FILLED),
        (Source::Patch, _) => mixed(PATCHED),
        (Source::Picture(p), Colors::Source) => mixed(color_of(p)),
        (Source::Picture(_), Colors::Density) => density_color(x.density),
    }
}

fn image(w: usize, h: usize, px: Vec<Color32>) -> ColorImage {
    ColorImage::new([w, h], px)
}

/// The texture of a face; `large` for the middle, always with its neighbours.
pub fn texture(ctx: &egui::Context, s: &mut State, face: usize, large: bool) -> Option<egui::TextureId> {
    let frame = s.shown()?.1;
    let l = s.loaded.as_ref()?;
    let all = l.textures(frame);
    let t = &all[face];
    let (colors, seams, unfold) = (s.colors, s.seams, s.unfold || large);
    let key = Key::Texture { version: s.version, frame, colors, seams, unfold, face };
    let draw = || {
        let own = |i: usize| texel(t, i, colors, seams);
        if !unfold {
            return image(t.w, t.h, (0..t.px.len()).map(own).collect());
        }
        let around = with_neighbours(&l.model, all, face, MARGIN);
        let color = |(i, c): (usize, &Rgba)| {
            let (x, y) = ((i % around.w).wrapping_sub(MARGIN), (i / around.w).wrapping_sub(MARGIN));
            let within = x < t.w && y < t.h && t.px[y * t.w + x].source != Source::Outside;
            if within { own(y * t.w + x) } else { Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]) }
        };
        image(around.w, around.h, around.px.iter().enumerate().map(color).collect())
    };
    Some(s.cache.get(ctx, if large { Place::Large } else { Place::Texture(face) }, key, draw))
}

/// The chosen picture, or what belongs to it.
pub fn side(ctx: &egui::Context, s: &mut State) -> Option<egui::TextureId> {
    of_picture(ctx, s, s.side, Place::Side)
}

/// The chosen picture as its filters leave it, once more for the middle.
pub fn matched(ctx: &egui::Context, s: &mut State) -> Option<egui::TextureId> {
    of_picture(ctx, s, Side::Picture, Place::Match)
}

/// The chosen picture for tying points to it: not bent to them, or it would run away from the mouse.
pub fn still(ctx: &egui::Context, s: &mut State) -> Option<egui::TextureId> {
    let key = Key::Still { version: s.version, picture: s.picture, frame: s.play.frame };
    let p = s.loaded.as_ref()?.model.pictures.get(s.picture)?;
    let draw = || {
        let filters = p.filters.without_anchors();
        let sheet = p.sheet(s.play.frame);
        let look = |i: usize| filters.look(sheet?, None, Vec2::new((i % p.image.w) as f32 + 0.5, (i / p.image.w) as f32 + 0.5));
        let color = |c: Rgba| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
        image(p.image.w, p.image.h, (0..p.image.px.len()).map(|i| look(i).map_or(Color32::TRANSPARENT, |l| color(l.1))).collect())
    };
    Some(s.cache.get(ctx, Place::Match, key, draw))
}

/// The chosen picture with all of its filters but this mask, the `n`th that is in use, as `face` has it. What the mask takes away is dark and
/// reddish, so that one sees what could be put back.
pub fn masked(ctx: &egui::Context, s: &mut State, n: usize, face: Option<usize>) -> Option<egui::TextureId> {
    let key = Key::Mask { version: s.version, picture: s.picture, filter: n, frame: s.play.frame };
    let p = s.loaded.as_ref()?.model.pictures.get(s.picture)?;
    let draw = || {
        let (filters, later, wide) = (p.filters.without(n), p.filters.after(n), p.image.w as f32);
        let (sheet, mask) = (p.sheet(s.play.frame), p.filters.mask(n));
        let one = |i: usize| {
            let at = Vec2::new((i % p.image.w) as f32 + 0.5, (i / p.image.w) as f32 + 0.5);
            let Some([r, g, b, a]) = sheet.and_then(|s| filters.look(s, face, at)).map(|l| l.1) else { return Color32::TRANSPARENT };
            if mask.is_none_or(|m| m.has(later.back(face, at, wide))) {
                return Color32::from_rgba_unmultiplied(r, g, b, a);
            }
            let light = ((u32::from(r) * 2 + u32::from(g) * 5 + u32::from(b)) / 8) as u8;
            Color32::from_rgba_unmultiplied(60 + light / 4, 14 + light / 6, 24 + light / 6, a)
        };
        image(p.image.w, p.image.h, (0..p.image.px.len()).map(one).collect())
    };
    Some(s.cache.get(ctx, Place::Match, key, draw))
}

fn of_picture(ctx: &egui::Context, s: &mut State, side: Side, place: Place) -> Option<egui::TextureId> {
    let (picture, frame, on) = (s.picture, s.play.frame, s.play.on);
    let l = s.loaded.as_mut()?;
    l.model.pictures.get(picture)?;
    l.check(picture, matches!(side, Side::Others | Side::OthersDifference));
    let (_, own, others) = l.checks.as_ref()?;
    let others = others.as_ref().unwrap_or(own);
    let p = &l.model.pictures[picture];
    let moves = !p.frames.is_empty();
    // While it stands still one sees by the others whether it is in its place.
    let key = Key::Side { version: s.version, picture, side, frame: if moves { frame } else { 0 }, faint: moves && !on };
    let draw = || {
        let rgba = |c: &Rgba| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
        let at = |i: usize| Vec2::new((i % p.image.w) as f32 + 0.5, (i / p.image.w) as f32 + 0.5);
        let faint = |(i, c): (usize, &Rgba)| match p.sheet(frame).map_or([0; 4], |s| s.px[i]) {
            [.., 0] if !on => Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3] / 4),
            c => rgba(&c),
        };
        let px = match side {
            Side::File if moves => p.image.px.iter().enumerate().map(faint).collect(),
            Side::Picture if moves => {
                own.hits.px.iter().enumerate().map(|(i, h)| rgba(&p.color(frame, h.as_ref().map(|h| h.face), at(i)))).collect()
            }
            Side::File => p.image.px.iter().map(rgba).collect(),
            Side::Picture => own.picture.px.iter().map(rgba).collect(),
            Side::Model => own.image.px.iter().map(rgba).collect(),
            Side::Others => others.image.px.iter().map(rgba).collect(),
            Side::Difference => own.fit.iter().map(fit_color).collect(),
            Side::OthersDifference => others.fit.iter().map(fit_color).collect(),
        };
        image(p.image.w, p.image.h, px)
    };
    Some(s.cache.get(ctx, place, key, draw))
}

pub const BARE: Color32 = Color32::from_rgb(140, 80, 230);
pub const MISSING: Color32 = Color32::from_rgb(255, 60, 60);
pub const EXTRA: Color32 = Color32::from_rgb(60, 160, 255);

fn fit_color(f: &Fit) -> Color32 {
    match f {
        Fit::Nothing => Color32::TRANSPARENT,
        Fit::Apart(a) => Color32::from_gray((a.sqrt() * 255.0) as u8),
        Fit::Bare => BARE,
        Fit::Missing => MISSING,
        Fit::Extra => EXTRA,
    }
}

/// The model as one sees it from where one is.
pub fn model(ctx: &egui::Context, s: &mut State, size: [usize; 2]) -> Option<egui::TextureId> {
    let frame = s.shown()?.1;
    let l = s.loaded.as_ref()?;
    let (colors, seams, orbit) = (s.colors, s.seams, s.orbit);
    let textures = l.textures(frame);
    let key = Key::Model { version: s.version, frame, colors, seams, orbit, size };
    let mut new = None;
    let draw = || {
        let [w, h] = size;
        let Ok(view) = orbit.view(w, h) else { return image(w, h, vec![Color32::TRANSPARENT; w * h]) };
        let seen = seen(&l.model, textures, &view, w, h);
        let look = |m: &Model, h: &impure::raster::Hit| {
            let t = &textures[h.face];
            texel(t, t.texel(&m.faces[h.face], h.on), colors, seams)
        };
        let px = seen.px.iter().map(|h| h.as_ref().map_or(Color32::TRANSPARENT, |h| look(&l.model, h))).collect();
        new = Some(seen);
        image(w, h, px)
    };
    let id = s.cache.get(ctx, Place::Model, key, draw);
    if new.is_some() {
        s.cache.hits = new;
    }
    Some(id)
}

/// All models together, as one sees them from where one is.
pub fn whole(ctx: &egui::Context, s: &mut State, size: [usize; 2]) -> Option<egui::TextureId> {
    let (colors, clear, orbit) = (s.colors, s.clear, s.orbit);
    s.whole()?;
    let frame = s.play.frame;
    s.object.as_mut()?.ready(frame);
    let o = s.object.as_ref()?;
    let key = Key::Whole { version: s.version, frame, colors, clear, orbit, size };
    let draw = || {
        let [w, h] = size;
        let Ok(view) = orbit.view(w, h) else { return image(w, h, vec![Color32::TRANSPARENT; w * h]) };
        let textures = o.textures(frame);
        let blend = o.scene.blend(&textures, &view, [orbit.yaw, orbit.pitch], clear, w, h);
        let look = |h: &impure::raster::Hit| {
            let p = o.scene.of[h.face];
            let t = &textures[p.model][p.face];
            let c = texel(t, t.texel(&o.scene.faces[h.face], h.on), colors, false);
            // Whole or not at all.
            (c != Color32::TRANSPARENT).then(|| c.to_array())
        };
        image(w, h, mixed(&blend, look).into_iter().map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a)).collect())
    };
    Some(s.cache.get(ctx, Place::Model, key, draw))
}

/// The same for somebody who stands in it, and for whom it goes on without end. None as long as it does not.
pub fn walk(ctx: &egui::Context, s: &mut State, seen: crate::walking::Seen, size: [usize; 2]) -> Option<egui::TextureId> {
    let (colors, clear, frame) = (s.colors, s.clear, s.play.frame);
    s.whole()?;
    let o = s.object.as_mut()?;
    let word = s.walk.said(&o.shows);
    o.ready(frame);
    o.go_on(seen.over);
    let o = s.object.as_ref()?;
    let key = Key::Walk { version: s.version, frame, colors, clear, seen, size };
    let mut took = None;
    let draw = || {
        let began = std::time::Instant::now();
        let (scene, textures) = (o.endless(seen.over), o.textures(frame));
        let step = Some(Movement { word: &word, part: seen.part }).filter(|s| s.part > 0.0);
        let pictures = scene.pictures(angles(seen.look.eye), step);
        let [w, h] = size;
        let ground =
            Ground { faces: &scene.faces, pictures: &pictures, look: seen.look, focal: w.min(h) as f32 * 1.4, size, far: seen.far };
        let texture = |n: usize| &textures[scene.of[n].model][scene.of[n].face];
        let solid = |n: usize, on: Vec2| {
            let (t, f) = (texture(n), &scene.faces[n]);
            if clear { t.px[t.texel(f, on)].color[3] > 0 } else { !f.see_through() || t.there(f, t.texel(f, on)) }
        };
        let color = |n: usize, on: Vec2| texel(texture(n), texture(n).texel(&scene.faces[n], on), colors, false).to_array();
        let px = ground.draw(solid, |n| scene.of[n].show, color);
        took = Some(began.elapsed().as_secs_f32() / (w * h) as f32);
        image(w, h, px.into_iter().map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a)).collect())
    };
    let id = s.cache.get(ctx, Place::Model, key, draw);
    s.walk.took = took.unwrap_or(s.walk.took);
    Some(id)
}
