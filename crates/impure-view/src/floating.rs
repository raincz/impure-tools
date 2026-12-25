//! The chosen picture as a plane that floats beside the model and is drawn onto it, to be moved and turned by hand.

use crate::adding::content;
use crate::knobs::handle;
use crate::paint;
use crate::state::State;
use crate::ui::Shown;
use eframe::egui::{self, Color32, Mesh, Pos2, Stroke, Ui, epaint::Vertex, pos2, vec2};
use impure::edit::Document;
use impure::glam::{Vec2, Vec3};
use impure::model::Model;
use impure::path;
use impure::projection::{Projection, axes};

const LINE: Color32 = Color32::from_rgb(255, 220, 60);
const RAY: Color32 = Color32::from_rgb(120, 200, 255);

/// As a model has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub at: Vec3,
    pub turn: f32,
    pub tilt: f32,
    pub roll: f32,
    pub pixels: f32,
}

impl Plane {
    fn of(s: &State) -> Option<Plane> {
        let p = s.table.get("picture")?.get(s.picture)?.get("projection")?.clone();
        match p.try_into().ok()? {
            Projection::Plane { at, turn, tilt, roll, pixels } => Some(Plane { at: at.into(), turn, tilt, roll, pixels }),
            _ => None,
        }
    }

    pub fn text(&self) -> String {
        let r = |v: f32| (v * 1e4).round() / 1e4 + 0.0;
        let at = self.at.to_array().map(r);
        let [turn, tilt, roll, pixels] = [self.turn, self.tilt, self.roll, self.pixels].map(r);
        format!("{{ kind = \"plane\", at = {at:?}, turn = {turn}, tilt = {tilt}, roll = {roll}, pixels = {pixels} }}")
    }

    fn write(&self, d: &mut Document, picture: usize) -> impure::Result<()> {
        let here = path!["picture", picture, "projection"];
        for (k, v) in [("turn", self.turn), ("tilt", self.tilt), ("roll", self.roll), ("pixels", self.pixels)] {
            d.put(&here, k, 0)?;
            d.set_number(&path!["picture", picture, "projection", k], v.into())?;
        }
        (0..3).try_for_each(|i| d.set_number(&path!["picture", picture, "projection", "at", i], self.at[i].into()))
    }

    fn axes(&self) -> [Vec3; 3] {
        axes(self.turn, self.tilt, self.roll)
    }

    /// Around the middle of the model to another side, as far from it as before.
    fn stand(&mut self, around: Vec3, turn: f32, tilt: f32) {
        let d = self.at - around;
        let from = self.axes().map(|a| d.dot(a));
        (self.turn, self.tilt) = (turn, tilt);
        self.at = around + self.axes().into_iter().zip(from).map(|(a, v)| a * v).sum::<Vec3>();
    }

    /// Before the model, seen from this side, as large as it, with what is on the picture at its middle. `part`: left, top, right and bottom of that.
    pub fn before(m: &Model, turn: f32, tilt: f32, part: [usize; 4], size: [usize; 2]) -> Plane {
        let (middle, whole) = extent(m);
        let [right, _, back] = axes(turn, tilt, 0.0);
        let along = m.faces.iter().flat_map(|f| f.corners.iter()).map(|c| (*c - middle).dot(right).abs()).fold(1e-3, f32::max) * 2.0;
        let mut p = Plane { at: middle, turn, tilt, roll: 0.0, pixels: (part[2] - part[0]) as f32 / along };
        // Clear of it from any side: that is at most half of its longest way.
        p.at = middle + back * whole * 0.6;
        p.at -= p.beside(part, size, m.tall);
        p
    }

    /// From the middle of the picture to that of what is on it.
    fn beside(&self, part: [usize; 4], [w, h]: [usize; 2], tall: f32) -> Vec3 {
        let [l, t, r, b] = part.map(|v| v as f32);
        let [right, up, _] = self.axes();
        (right * ((l + r) - w as f32) / 2.0 - up * ((t + b) - h as f32) / 2.0 * tall) / self.pixels
    }
}

/// Far enough away to see the model and what floats beside it.
pub fn step_back(s: &mut State) {
    if let Some(l) = &s.loaded {
        let (middle, whole) = extent(&l.model);
        (s.orbit.to, s.orbit.away) = (middle, s.orbit.away.max(whole * 2.6));
    }
}

/// The middle of the model, and how large it is.
fn extent(m: &Model) -> (Vec3, f32) {
    let all = || m.faces.iter().flat_map(|f| f.corners.iter().copied());
    let (least, most) = (all().fold(Vec3::INFINITY, Vec3::min), all().fold(Vec3::NEG_INFINITY, Vec3::max));
    ((least + most) / 2.0, least.distance(most).max(1e-3))
}

const POINTS: &str = "Say of places on the model where they are in the picture: to put it in its place, and to bend it where it is not drawn like \
                      the shape. This is a filter, and stays in the list";

const SIDES: [(&str, f32, f32); 6] =
    [("Front", 0.0, 0.0), ("Right", 90.0, 0.0), ("Back", 180.0, 0.0), ("Left", -90.0, 0.0), ("Above", 0.0, 90.0), ("Below", 0.0, -90.0)];

/// What one can do with it, above the model.
pub fn tools(ui: &mut Ui, s: &mut State) {
    let k = s.picture;
    let Some(l) = &s.loaded else { return };
    let Some(p) = l.model.pictures.get(k) else { return };
    let ((middle, _), name) = (extent(&l.model), p.name.clone());
    let (yaw, pitch) = (s.orbit.yaw, s.orbit.pitch);
    ui.horizontal_wrapped(|ui| {
        ui.strong(&name);
        let Some(plane) = Plane::of(s) else {
            let what = "The picture then floats beside the model, before the side you look at, and its pixels go straight from there onto whatever they \
                        meet. This takes the place of the way it is projected now";
            if ui.button("Match points").on_hover_text(POINTS).clicked() {
                s.match_points(false);
                return;
            }
            if ui.button("Let it float").on_hover_text(what).clicked() {
                let [turn, tilt] = side_of(yaw, pitch);
                let Some(l) = &s.loaded else { return };
                let p = &l.model.pictures[k];
                let new = Plane::before(&l.model, turn, tilt, content(&p.filtered()), [p.image.w, p.image.h]);
                s.done();
                s.edit("float", |d| {
                    // Where the model stood for the old way means nothing now.
                    for (key, none) in [("at", "[0, 0, 0]"), ("turn", "0")] {
                        d.put(&path!["picture", k], key, none.parse::<impure::edit::Value>()?)?;
                    }
                    d.set(&path!["picture", k, "projection"], new.text().parse::<impure::edit::Value>()?)
                });
                s.float = true;
                step_back(s);
            }
            return;
        };
        ui.checkbox(&mut s.float, "Show it").on_hover_text("The floating picture; it is drawn onto the model either way");
        ui.weak("stand it");
        let mut new = plane;
        for (name, turn, tilt) in SIDES {
            if ui.selectable_label((plane.turn, plane.tilt) == (turn, tilt), name).clicked() {
                new.stand(middle, turn, tilt);
            }
        }
        if ui.button("Where I look from").clicked() {
            // Within half a turn, as one would write it.
            new.stand(middle, (yaw + 180.0).rem_euclid(360.0).round() - 180.0, pitch.round());
        }
        if new != plane {
            s.done();
            s.edit("stand", |d| new.write(d, k));
        }
        if ui.button("Look from there").on_hover_text("Turns the model so that one sees it as the picture does").clicked() {
            (s.orbit.yaw, s.orbit.pitch, s.orbit.to) = (plane.turn, plane.tilt.clamp(-89.0, 89.0), middle);
        }
        if ui.button("Match points").on_hover_text(POINTS).clicked() {
            s.match_points(false);
        }
    });
}

/// The nearest of the six sides to where one looks from.
pub fn side_of(yaw: f32, pitch: f32) -> [f32; 2] {
    if pitch.abs() > 50.0 {
        return [0.0, 90.0 * pitch.signum()];
    }
    let quarters = (yaw / 90.0).round().rem_euclid(4.0);
    [if quarters == 3.0 { -90.0 } else { quarters * 90.0 }, 0.0]
}

/// Whole degrees, and right angles and halves of them catch.
fn caught(v: f32) -> f32 {
    let near = (v / 45.0).round() * 45.0;
    if (v - near).abs() < 4.0 { near } else { v.round() }
}

/// The plane itself, over the model.
pub fn show(ui: &Ui, s: &mut State, shown: Option<Shown>) {
    let Some(Shown { r, fine, size: [vw, vh] }) = shown else { return };
    let Some(plane) = Plane::of(s).filter(|_| s.float) else { return };
    let Some(id) = paint::matched(ui.ctx(), s) else { return };
    let k = s.picture;
    let (version, orbit) = (s.version, s.orbit);
    let Some(l) = &s.loaded else { return };
    let p = &l.model.pictures[k];
    // Looked for only when something changed.
    let part = match s.content {
        Some((v, n, part)) if (v, n) == (version, k) => part,
        _ => content(&p.filtered()),
    };
    let (size, tall) = ([p.image.w, p.image.h], l.model.tall);
    let Ok(view) = orbit.view(vw, vh) else { return };
    let rect = r.rect;
    let place = |q: Vec3| view.place(q, 0, Vec2::ZERO).map(|q| rect.min + vec2(q.x, q.y) / fine);
    let (middle, whole) = extent(&l.model);
    let [right, up, back] = plane.axes();
    let pixel = |x: f32, y: f32| plane.at + (right * (x - size[0] as f32 / 2.0) - up * (y - size[1] as f32 / 2.0) * tall) / plane.pixels;
    let painter = ui.painter_at(rect);

    // In small pieces, as the screen's own way of drawing a picture knows no perspective. Seen from behind it only shines through.
    let eye = orbit.to + orbit.axes()[2] * orbit.away;
    let faces_us = back.dot(eye - plane.at) > 0.0;
    let tint = Color32::from_white_alpha(if faces_us { 190 } else { 70 });
    const N: usize = 12;
    let [l0, t0, r0, b0] = part.map(|v| v as f32);
    let mut mesh = Mesh::with_texture(id);
    let spots: Vec<Option<Pos2>> = (0..=N)
        .flat_map(|j| (0..=N).map(move |i| (i as f32 / N as f32, j as f32 / N as f32)))
        .map(|(u, v)| {
            let (x, y) = (l0 + (r0 - l0) * u, t0 + (b0 - t0) * v);
            let at = place(pixel(x, y));
            mesh.vertices.push(Vertex { pos: at.unwrap_or(rect.min), uv: pos2(x / size[0] as f32, y / size[1] as f32), color: tint });
            at
        })
        .collect();
    for (i, j) in (0..N).flat_map(|j| (0..N).map(move |i| (i, j))) {
        let a = j * (N + 1) + i;
        for t in [[a, a + 1, a + N + 1], [a + 1, a + N + 2, a + N + 1]] {
            if t.iter().all(|&i| spots[i].is_some()) {
                mesh.indices.extend(t.map(|i| i as u32));
            }
        }
    }
    let corners = [(l0, t0), (r0, t0), (r0, b0), (l0, b0)];
    // Where its pixels go: from the corners and from between them.
    let hits = l.checks.as_ref().filter(|c| c.0 == k).map(|c| &c.1.hits);
    let between = |t: f32, a: f32, b: f32| a + (b - a) * t;
    for (u, v) in [(0.0, 0.0), (0.5, 0.0), (1.0, 0.0), (0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (0.0, 1.0), (0.5, 1.0), (1.0, 1.0)] {
        let (x, y) = (between(u, l0 + 0.5, r0 - 0.5), between(v, t0 + 0.5, b0 - 0.5));
        let far = hits.and_then(|h| h.get(x as i32, y as i32)).map(|h| h.away);
        let (from, to) = (pixel(x, y), pixel(x, y) - back * far.unwrap_or(whole * 0.5));
        if let (Some(a), Some(b)) = (place(from), place(to)) {
            painter.line_segment([a, b], Stroke::new(1.0, RAY.gamma_multiply(if far.is_some() { 0.8 } else { 0.2 })));
            if far.is_some() {
                painter.circle_filled(b, 2.5, RAY);
            }
        }
    }
    painter.add(mesh);
    let around: Vec<Pos2> = corners.iter().filter_map(|&(x, y)| place(pixel(x, y))).collect();
    if around.len() == 4 {
        painter.add(egui::Shape::closed_line(around, Stroke::new(1.5, LINE)));
    }

    // What one can pull at.
    let center = pixel((l0 + r0) / 2.0, (t0 + b0) / 2.0);
    let (half_w, half_h) = ((r0 - l0) / 2.0 / plane.pixels, (b0 - t0) / 2.0 * tall / plane.pixels);
    let arm = whole * 0.25;
    let ray = |at: Pos2| {
        let q = (at - rect.min) * fine;
        let [x, y, z] = orbit.axes();
        let focal = orbit.focal(vw.min(vh));
        (eye, (x * (q.x - vw as f32 / 2.0) / focal - y * (q.y - vh as f32 / 2.0) / focal - z).normalize())
    };
    // Where on the plane the mouse is. Not if one looks along it.
    let on_plane = |at: Pos2| {
        let (from, way) = ray(at);
        let slope = way.dot(back);
        (slope.abs() > 0.08).then(|| from + way * ((center - from).dot(back) / slope)).filter(|q| (*q - from).dot(way) > 0.0)
    };
    // The plane with the middle of what is on it there, whatever else changed.
    let kept = |mut n: Plane, there: Vec3| {
        n.at = there - n.beside(part, size, tall);
        n
    };
    let mut new = None;
    let tip = center + back * arm;
    if let (Some(a), Some(b)) = (place(center), place(tip)) {
        painter.line_segment([a, b], Stroke::new(2.0, LINE));
        if let Some(to) = handle(ui, &painter, b, Color32::from_rgb(255, 150, 60), "Push it nearer or pull it away") {
            // The place on the line through both that is nearest to where the mouse points.
            let (from, way) = ray(to);
            let (d, slope) = (tip - from, back.dot(way));
            let bend = 1.0 - slope * slope;
            if bend > 0.01 {
                let t = (slope * way.dot(d) - back.dot(d)) / bend;
                new = Some(kept(plane, center + back * t));
            }
        }
        if let Some(to) = handle(ui, &painter, a, LINE, "Slide it") {
            new = new.or(on_plane(to).map(|q| kept(plane, q)));
        }
    }
    if let Some(at) = place(center + up * half_h)
        && handle(ui, &painter, at, Color32::from_rgb(120, 255, 120), "Turn it around the model: sideways, or up and down to tilt it")
            .is_some()
    {
        let moved = ui.input(|i| i.pointer.delta());
        // On the far side it goes the other way.
        let side = if faces_us { 1.0 } else { -1.0 };
        let raw = s.turning.unwrap_or([plane.turn, plane.tilt]);
        let raw = [raw[0] + moved.x * 0.4 * side, (raw[1] - moved.y * 0.4).clamp(-90.0, 90.0)];
        s.turning = Some(raw);
        let mut n = plane;
        n.stand(middle, (caught(raw[0]) + 180.0).rem_euclid(360.0) - 180.0, caught(raw[1]));
        new = Some(n);
    } else if !ui.input(|i| i.pointer.any_down()) {
        s.turning = None;
    }
    if let Some(at) = place(center + right * half_w - up * half_h)
        && let Some(to) = handle(ui, &painter, at, Color32::from_rgb(255, 90, 255), "Larger or smaller").and_then(on_plane)
    {
        let scale = to.distance(center) / half_w.hypot(half_h);
        if scale > 0.01 {
            new = Some(kept(Plane { pixels: plane.pixels / scale, ..plane }, center));
        }
    }
    if let Some(at) = place(center + right * half_w)
        && let Some(to) = handle(ui, &painter, at, RAY, "Turn it in itself").and_then(on_plane)
    {
        let [flat, high, _] = axes(plane.turn, plane.tilt, 0.0);
        let d = to - center;
        new = Some(kept(Plane { roll: caught(d.dot(high).atan2(d.dot(flat)).to_degrees()), ..plane }, center));
    }
    s.content = Some((version, k, part));
    if let Some(n) = new.filter(|n| *n != plane) {
        s.edit("float", |d| n.write(d, k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adding::{Drawn, put};
    use impure::image::Image;
    use impure::remap::Source;
    use std::path::Path;

    #[test]
    fn a_plane_goes_round_the_model_and_lands_on_what_it_meets() {
        let dir = std::env::temp_dir().join(format!("impure-plane-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Something beside the middle of its page.
        let image = Image::from_fn(100, 60, |x, y| if x >= 50 && y < 40 { [x as u8, y as u8, 9, 255] } else { [0; 4] });
        image.save(&dir.join("a.png")).unwrap();
        let mut s = State::new(dir.join("new.toml"), None);
        s.edit("shape", |d| d.add_part("at = [2, 0, 1]\nshape = { kind = \"block\", size = [1, 1, 1] }\n").map(|_| ()));
        s.reset_view();
        put(&mut s, Path::new("a.png"), &image, Drawn::Plane);
        let plane = Plane::of(&s).unwrap();
        assert_eq!((plane.turn, plane.tilt), (0.0, 0.0), "before the side one looks at first");
        for (name, turn, tilt) in SIDES {
            let mut n = plane;
            n.stand(extent(&s.loaded.as_ref().unwrap().model).0, turn, tilt);
            s.edit("stand", |d| n.write(d, 0));
            let l = s.loaded.as_ref().unwrap();
            let covered = |f: usize| l.remap.textures[f].share(|t| t.source != Source::Open);
            let on: Vec<&str> = (0..6).filter(|&f| covered(f) > 0.7).map(|f| l.model.faces[f].name.as_str()).collect();
            let side = match name {
                "Above" => "top".to_string(),
                "Below" => "bottom".into(),
                n => n.to_lowercase(),
            };
            assert_eq!(on, [side.as_str()], "{name}: {}", s.text);
        }
        // Between two sides it lands on both.
        let mut n = plane;
        n.stand(extent(&s.loaded.as_ref().unwrap().model).0, 45.0, 0.0);
        n.pixels *= 0.7;
        s.edit("stand", |d| n.write(d, 0));
        let t = &s.loaded.as_ref().unwrap().remap.textures;
        assert!([0, 1].iter().all(|&f| t[f].share(|t| t.source != Source::Open) > 0.4), "{}", s.text);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn angles_catch_and_sides_are_known() {
        assert_eq!([caught(43.0), caught(-92.4), caught(20.3), caught(178.0)], [45.0, -90.0, 20.0, 180.0]);
        assert_eq!(
            [side_of(30.0, 20.0), side_of(60.0, 0.0), side_of(-100.0, 10.0), side_of(200.0, 0.0), side_of(10.0, 80.0)],
            [[0.0, 0.0], [90.0, 0.0], [-90.0, 0.0], [180.0, 0.0], [0.0, 90.0]]
        );
    }
}
