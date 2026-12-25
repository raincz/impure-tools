//! The three views, and what is around them.

use crate::paint::{self, color_of};
use crate::state::{Colors, Side, State};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use impure::glam::{Vec2, Vec3Swizzles};
use impure::projection::View;
use impure::remap::Source;

const WARNING: Color32 = Color32::from_rgb(255, 170, 60);

pub fn show(ui: &mut Ui, s: &mut State) {
    s.pointed = s.pointing.take();
    egui::Panel::top("top").show(ui, |ui| top(ui, s));
    egui::Panel::bottom("bottom").exact_size(24.0).show(ui, |ui| bottom(ui, s));
    if s.loaded.is_some() {
        let width = ui.available_width();
        egui::Panel::left("pictures").default_size(width * 0.32).show(ui, |ui| pictures(ui, s));
        egui::Panel::right("textures").default_size(width * 0.27).show(ui, |ui| textures(ui, s));
    }
    egui::CentralPanel::default().show(ui, |ui| model(ui, s));
    if s.pointed != s.pointing {
        ui.ctx().request_repaint();
    }
}

fn top(ui: &mut Ui, s: &mut State) {
    ui.horizontal(|ui| {
        if let Some(l) = &s.loaded {
            ui.strong(&l.model.name);
            ui.separator();
        }
        for (c, name) in [(Colors::Texture, "Texture"), (Colors::Source, "Source"), (Colors::Density, "Density")] {
            ui.selectable_value(&mut s.colors, c, name);
        }
        ui.separator();
        ui.checkbox(&mut s.seams, "Seams");
        ui.checkbox(&mut s.edges, "Edges");
        ui.checkbox(&mut s.unfold, "Neighbours")
            .on_hover_text("Around each texture what lies beyond its edges, folded flat: do lines go on?");
        if ui.button("Reset view").clicked() {
            s.reset_view();
        }
    });
    if let Some(e) = &s.error {
        ui.colored_label(WARNING, e);
    }
    for w in s.loaded.iter().flat_map(|l| &l.remap.warnings) {
        ui.colored_label(WARNING, w);
    }
}

/// What the mouse is on.
fn bottom(ui: &mut Ui, s: &State) {
    let Some((l, (face, on))) = s.loaded.as_ref().zip(s.pointed) else {
        ui.weak("Point at a place to see where it is from. Model: drag to turn, right button to move, wheel to come nearer.");
        return;
    };
    let (f, t) = (&l.model.faces[face], &l.remap.textures[face]);
    let i = t.texel(f, on);
    let x = &t.px[i];
    let from = match x.source {
        Source::Picture(p) => {
            format!("{} at {}, {}: {:.2} pixels to a texel", l.model.pictures[p].name, x.pixel[0], x.pixel[1], x.density)
        }
        Source::Filled => "filled in".into(),
        Source::Patch => "painted by hand".into(),
        Source::Open => "open, no picture shows it".into(),
        Source::Outside => "beyond the edge".into(),
    };
    let part = on / f.size;
    let beside = part.min_element() < 0.0 || part.max_element() > 1.0;
    let from = if beside { "beside it, a neighbour's".into() } else { format!("from {from}") };
    // The place as `align` in a model wants it.
    ui.label(format!("{} at {:.3}, {:.3}   texel {}, {}   {from}", f.name, part.x, part.y, i % t.w, i / t.w));
}

fn pictures(ui: &mut Ui, s: &mut State) {
    let Some(l) = &s.loaded else { return };
    ui.horizontal_wrapped(|ui| {
        for (i, p) in l.model.pictures.iter().enumerate() {
            let name = if p.off { RichText::new(&p.name).strikethrough() } else { RichText::new(&p.name) };
            swatch(ui, color_of(i));
            ui.selectable_value(&mut s.picture, i, name);
        }
    });
    if l.model.pictures.is_empty() {
        ui.weak("The model has no picture yet.");
        return;
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        for (side, name, what) in [
            (Side::Picture, "Picture", "As the game has it"),
            (Side::Model, "Model", "The model, drawn as this picture was"),
            (Side::Difference, "Difference", "Between the two: the brighter, the further apart"),
            (Side::Others, "Without it", "The model as only the other pictures make it: the test of the shape"),
            (Side::OthersDifference, "Difference without it", "Between that and the picture"),
        ] {
            ui.selectable_value(&mut s.side, side, name).on_hover_text(what);
        }
    });
    let Some(id) = paint::side(ui.ctx(), s) else { return };
    let (n, side) = (s.picture, s.side);
    let Some(l) = &s.loaded else { return };
    let Some((_, checks)) = &l.checks else { return };
    let p = &l.model.pictures[n];
    // What there is to see: the picture, and the model in it, with a little around.
    let (w, h) = (p.image.w, p.image.h);
    let there = |i: usize| p.image.px[i][3] > 0 || checks[0].hits.px[i].is_some();
    let (mut least, mut most) = ([w, h], [0, 0]);
    for (x, y) in (0..w * h).filter(|&i| there(i)).map(|i| (i % w, i / w)) {
        least = [least[0].min(x), least[1].min(y)];
        most = [most[0].max(x + 1), most[1].max(y + 1)];
    }
    if most[0] == 0 {
        (least, most) = ([0, 0], [w, h]);
    }
    let least = least.map(|v| v.saturating_sub(4) as f32);
    let most = [(most[0] + 4).min(w) as f32, (most[1] + 4).min(h) as f32];
    let tall = l.model.tall;
    let (size, room) = (vec2(most[0] - least[0], (most[1] - least[1]) * tall), ui.available_size());
    let scale = (room.x / size.x).min(room.y * 0.6 / size.y).max(0.1);
    let (rect, r) = ui.allocate_exact_size(size * scale, Sense::hover());
    let uv = Rect::from_min_max(pos2(least[0] / w as f32, least[1] / h as f32), pos2(most[0] / w as f32, most[1] / h as f32));
    ui.painter().rect_filled(rect, 0.0, Color32::from_gray(40));
    ui.painter().image(id, rect, uv, Color32::WHITE);
    let screen = |at: Vec2| rect.min + vec2(at.x - least[0], (at.y - least[1]) * tall) * scale;
    let painter = ui.painter_at(rect);
    let hits = &checks[0].hits;
    if s.edges {
        let mut seen = vec![false; l.model.faces.len()];
        hits.px.iter().flatten().for_each(|h| seen[h.face] = true);
        for face in (0..seen.len()).filter(|&f| seen[f]) {
            outline(&painter, s, &p.view, face, screen, Color32::from_rgba_unmultiplied(0, 255, 255, 110));
        }
    }
    if let Some(at) = r.hover_pos() {
        let q = (at - rect.min) / scale;
        if let Some(h) = hits.get((q.x + least[0]) as i32, (q.y / tall + least[1]) as i32) {
            s.pointing = Some((h.face, p.belongs(h.face, h.on)));
        }
    }
    if let Some((face, on)) = s.pointed.filter(|&(f, _)| hits.px.iter().flatten().any(|h| h.face == f))
        && let Some(at) = p.place(&l.model.faces, face, on)
    {
        cross(&painter, screen(at.xy()));
    }

    ui.add_space(4.0);
    let sum = checks[usize::from(matches!(side, Side::Others | Side::OthersDifference))].sum();
    ui.label(format!("{:.1} % apart over {} pixels", sum.apart * 100.0, sum.compared));
    ui.horizontal_wrapped(|ui| {
        for (color, count, what) in [
            (paint::MISSING, sum.missing, "drawn, but no shape there"),
            (paint::EXTRA, sum.extra, "shape, but nothing drawn"),
            (paint::BARE, sum.bare, "shape without texture"),
        ] {
            swatch(ui, color);
            ui.label(format!("{count} {what}"));
        }
    });
}

/// The edges of a face as a view sees them, which need not be straight.
fn outline(painter: &egui::Painter, s: &State, view: &View, face: usize, screen: impl Fn(Vec2) -> Pos2, color: Color32) {
    let Some(l) = &s.loaded else { return };
    let (f, o) = (&l.model.faces[face], l.model.faces[face].outline());
    const PARTS: usize = 12;
    for (i, &a) in o.iter().enumerate() {
        let b = o[(i + 1) % o.len()];
        let at = |k: usize| {
            let on = a.lerp(b, k as f32 / PARTS as f32);
            view.place(f.at(on), face, on).map(|p| screen(p.xy()))
        };
        for (a, b) in (0..PARTS).filter_map(|k| Some((at(k)?, at(k + 1)?))) {
            painter.line_segment([a, b], Stroke::new(1.0, color));
        }
    }
}

fn cross(painter: &egui::Painter, at: Pos2) {
    for (width, color) in [(3.0, Color32::BLACK), (1.5, Color32::from_rgb(255, 80, 255))] {
        painter.circle_stroke(at, 6.0, Stroke::new(width, color));
        painter.line_segment([at - vec2(10.0, 0.0), at + vec2(10.0, 0.0)], Stroke::new(width, color));
        painter.line_segment([at - vec2(0.0, 10.0), at + vec2(0.0, 10.0)], Stroke::new(width, color));
    }
}

fn textures(ui: &mut Ui, s: &mut State) {
    scores(ui, s);
    ui.separator();
    let faces = s.loaded.as_ref().map_or(0, |l| l.model.faces.len());
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| (0..faces).for_each(|f| texture(ui, s, f)));
}

fn swatch(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.0, color);
}

/// What each picture gives to the chosen face.
fn scores(ui: &mut Ui, s: &mut State) {
    let Some(l) = &s.loaded else { return };
    let t = &l.remap.textures[s.face];
    ui.strong(&l.model.faces[s.face].name);
    let share = |is: Source| t.share(|t| t.source == is) * 100.0;
    let (open, filled, patched) = (share(Source::Open), share(Source::Filled), share(Source::Patch));
    ui.label(format!("{} x {}, open {open:.0} %, filled {filled:.0} %, by hand {patched:.0} %", t.w, t.h));
    egui::Grid::new("scores").striped(true).num_columns(5).show(ui, |ui| {
        for (name, what) in [
            ("picture", "* the one it began with"),
            ("shows", "How much of the face it shows"),
            ("worth", "The same, each texel counting by its density"),
            ("used", "How much of the face is taken from it"),
            ("tone", "How many times brighter the first picture is: the gain that would make them equal"),
        ] {
            ui.weak(name).on_hover_text(what);
        }
        ui.end_row();
        for (k, (p, score)) in l.model.pictures.iter().zip(&t.scores).enumerate().filter(|(_, (_, s))| s.shows > 0.0) {
            ui.horizontal(|ui| {
                swatch(ui, color_of(k));
                let name = if t.base == Some(k) { format!("{} *", p.name) } else { p.name.clone() };
                if ui.selectable_label(s.picture == k, name).clicked() {
                    s.picture = k;
                }
            });
            ui.label(format!("{:.0} %", score.shows * 100.0));
            ui.label(format!("{:.2}", score.worth));
            ui.label(format!("{:.0} %", score.used * 100.0));
            ui.label(score.tone.map_or(String::new(), |t| format!("{:.2} {:.2} {:.2}", t[0], t[1], t[2])));
            ui.end_row();
        }
    });
    if t.base.is_none() {
        ui.weak("No picture shows this face.");
    }
}

fn texture(ui: &mut Ui, s: &mut State, n: usize) {
    let Some(id) = paint::texture(ui.ctx(), s, n) else { return };
    let Some(l) = &s.loaded else { return };
    let (f, t) = (&l.model.faces[n], &l.remap.textures[n]);
    ui.add_space(6.0);
    if ui.selectable_label(s.face == n, format!("{}  {} x {}", f.name, t.w, t.h)).clicked() {
        s.face = n;
    }
    // In its true proportions. Faces without anything need no room.
    let known = t.base.is_some() || t.px.iter().any(|t| matches!(t.source, Source::Filled | Source::Patch));
    let width = if known { ui.available_width() - 12.0 } else { 60.0 };
    let margin = if s.unfold { f.size / Vec2::new(t.w as f32, t.h as f32) * paint::MARGIN as f32 } else { Vec2::ZERO };
    let size = f.size + margin * 2.0;
    let scale = (width / size.x).min(if known { 260.0 } else { 40.0 } / size.y);
    let (rect, r) = ui.allocate_exact_size(vec2(size.x, size.y) * scale, Sense::click());
    ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    // With a margin the texture itself begins further in.
    let rect = Rect::from_min_size(rect.min + vec2(margin.x, margin.y) * scale, vec2(f.size.x, f.size.y) * scale);
    let whole = r.rect;
    if r.clicked() {
        s.face = n;
    }
    if let Some(at) = r.hover_pos() {
        let on = (at - rect.min) / scale;
        s.pointing = Some((n, Vec2::new(on.x, on.y)));
    }
    if let Some((_, on)) = s.pointed.filter(|p| p.0 == n) {
        cross(&ui.painter_at(whole), rect.min + vec2(on.x, on.y) * scale);
    }
}

fn model(ui: &mut Ui, s: &mut State) {
    if s.loaded.is_none() {
        ui.centered_and_justified(|ui| ui.label("Nothing to show yet. The file is read again as soon as it changes."));
        return;
    }
    let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    if r.double_clicked() {
        s.reset_view();
    }
    let (moved, o) = (r.drag_delta(), &mut s.orbit);
    if r.dragged_by(egui::PointerButton::Primary) {
        o.yaw -= moved.x * 0.4;
        o.pitch = (o.pitch + moved.y * 0.4).clamp(-89.0, 89.0);
    } else if r.dragged() {
        let [right, up, _] = o.axes();
        let far = o.away / o.focal(rect.height() as usize).max(1.0);
        o.to += (up * moved.y - right * moved.x) * far;
    }
    if r.hovered() {
        o.away = (o.away * (-ui.input(|i| i.smooth_scroll_delta().y) * 0.002).exp()).clamp(0.01, 1e4);
    }
    // One place to a pixel of the screen, unless there are very many of those.
    let fine = ui.ctx().pixels_per_point().min(1600.0 / rect.width().max(1.0));
    let size = [(rect.width() * fine) as usize, (rect.height() * fine) as usize].map(|v| v.max(1));
    let Some(id) = paint::model(ui.ctx(), s, size) else { return };
    ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let Some(hits) = &s.cache.hits else { return };
    if let Some(at) = r.hover_pos().filter(|_| !r.dragged()) {
        let q = (at - rect.min) * fine;
        if let Some(h) = hits.get(q.x as i32, q.y as i32) {
            s.pointing = Some((h.face, h.on));
            if r.clicked() {
                s.face = h.face;
            }
        }
    }
    let (Ok(view), Some(l)) = (s.orbit.view(size[0], size[1]), &s.loaded) else { return };
    let screen = |at: Vec2| rect.min + vec2(at.x, at.y) / fine;
    let painter = ui.painter_at(rect);
    if s.edges {
        outline(&painter, s, &view, s.face, screen, Color32::from_rgba_unmultiplied(0, 255, 255, 160));
    }
    if let Some((face, on)) = s.pointed
        && let Some(at) = view.place(l.model.faces[face].at(on), face, on)
    {
        cross(&painter, screen(at.xy()));
    }
    if s.colors == Colors::Density {
        legend(&painter, rect);
    }
}

fn legend(painter: &egui::Painter, rect: Rect) {
    let at = rect.left_bottom() + vec2(12.0, -30.0);
    for i in 0..60 {
        let part = Rect::from_min_size(at + vec2(i as f32 * 2.0, 0.0), vec2(2.0, 10.0));
        painter.rect_filled(part, 0.0, paint::density_color(i as f32 / 59.0));
    }
    let text =
        |x: f32, t: &str| painter.text(at + vec2(x, -14.0), egui::Align2::LEFT_TOP, t, egui::FontId::proportional(11.0), Color32::GRAY);
    text(0.0, "0");
    text(80.0, "1 pixel to a texel");
}
