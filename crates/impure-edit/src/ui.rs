//! The three views, and what is around them.

use crate::knobs;
use crate::paint::{self, color_of};
use crate::state::{Colors, Drag, Side, State};
use crate::{adding, floating, importing, playing, walking, wiring};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use impure::align::drag;
use impure::glam::{Vec2, Vec3Swizzles};
use impure::projection::View;
use impure::remap::{Source, neighbour};

const WARNING: Color32 = Color32::from_rgb(255, 170, 60);

pub fn show(ui: &mut Ui, s: &mut State) {
    s.pointed = s.pointing.take();
    // While something is asked, keys are for the answer.
    if !s.closing {
        keys(ui.ctx(), s);
    }
    if !ui.input(|i| i.pointer.any_down()) {
        s.done();
    }
    s.advance(ui.input(|i| i.stable_dt).min(0.5));
    if let Some(a) = s.animations.get(s.play.animation).filter(|_| s.play.on) {
        // Not oftener than there is something new, and soon enough to be on time.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f32((0.25 / a.fps).clamp(0.005, 0.1)));
    }
    egui::Panel::top("top").show(ui, |ui| top(ui, s));
    egui::Panel::bottom("bottom").exact_size(24.0).show(ui, |ui| bottom(ui, s));
    closing(ui.ctx(), s);
    if s.whole {
        wiring::show(ui, s);
        return;
    }
    if s.loaded.is_some() {
        let width = ui.available_width();
        if s.filter.is_some() || s.flat {
            // The picture is in the middle then, and needs all the room there is.
            egui::Panel::left("editing").default_size(width * 0.2).show(ui, |ui| pictures(ui, s));
        } else {
            egui::Panel::left("pictures").default_size(width * 0.32).show(ui, |ui| pictures(ui, s));
            egui::Panel::right("textures").default_size(width * 0.27).show(ui, |ui| textures(ui, s));
        }
    }
    egui::CentralPanel::default().show(ui, |ui| {
        if s.loaded.is_none() {
            begin(ui, s);
        } else if s.flat {
            unfolded(ui, s);
        } else if let Some(kind) = s.editing() {
            if kind == "mask" { crate::masking::show(ui, s) } else { crate::matching::show(ui, s, &kind) }
        } else {
            floating::tools(ui, s);
            let shown = model(ui, s);
            floating::show(ui, s, shown);
        }
    });
    adding::show(ui.ctx(), s);
    importing::show(ui.ctx(), s);
    if s.pointed != s.pointing {
        ui.ctx().request_repaint();
    }
}

/// What to do about changes that are not saved, before the window closes.
fn closing(ctx: &egui::Context, s: &mut State) {
    if !s.closing {
        return;
    }
    let answer = egui::Modal::new(egui::Id::unique("closing")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.heading("Save the changes?");
        ui.add_space(6.0);
        let name = s.file.file_name().unwrap_or_default().to_string_lossy();
        ui.label(if s.new {
            format!("{name} is new and was never saved.")
        } else {
            format!("There are changes to {name} that are not saved.")
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button("Save and close").clicked() {
                s.save(false);
                // If that did not work, one should see why.
                s.closing = false;
                if !s.changed() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            if ui.button("Close without saving").clicked() {
                (s.closing, s.discard) = (false, true);
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Cancel").on_hover_text("Go on (Esc)").clicked() {
                    s.closing = false;
                }
            });
        });
    });
    // Esc, or a click beside it.
    if answer.should_close() {
        s.closing = false;
    }
}

fn keys(ctx: &egui::Context, s: &mut State) {
    use egui::{Key, KeyboardShortcut, Modifiers};
    let both = Modifiers::COMMAND | Modifiers::SHIFT;
    let pressed = |m: Modifiers, k: Key| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, k)));
    // The longer one first, or the shorter one takes it.
    if pressed(both, Key::Z) || pressed(Modifiers::COMMAND, Key::Y) {
        s.undo(true);
    }
    if pressed(Modifiers::COMMAND, Key::Z) {
        s.undo(false);
    }
    if (s.filter.is_some() || s.flat) && !ctx.text_edit_focused() && pressed(Modifiers::NONE, Key::Escape) {
        s.leave();
    }
    if s.count > 0 && !ctx.text_edit_focused() && pressed(Modifiers::NONE, Key::Space) {
        playing::toggle(s);
    }
    if pressed(Modifiers::COMMAND, Key::S) {
        s.save(false);
    }
}

/// Nothing can be shown: a new model, or a file that has something wrong.
fn begin(ui: &mut Ui, s: &mut State) {
    ui.add_space(ui.available_height() * 0.3);
    ui.vertical_centered(|ui| {
        if s.error.is_some() {
            ui.label("Nothing to show yet. The file is read again as soon as it changes.");
            return;
        }
        ui.heading("A new model");
        ui.label("What shape does it have? Take one from a file, such as those in samples/shapes. More can be added at any time.");
        ui.add_space(8.0);
        ui.allocate_ui(vec2(640.0, 30.0), |ui| ui.horizontal(|ui| knobs::shapes(ui, s)));
    });
}

fn top(ui: &mut Ui, s: &mut State) {
    ui.horizontal(|ui| {
        let stem = s.file.file_stem().unwrap_or_default().to_string_lossy();
        ui.strong(s.file_table.get("name").and_then(|n| n.as_str()).unwrap_or(&stem));
        ui.separator();
        let changed = s.changed();
        if ui.add_enabled(changed, egui::Button::new("Save")).on_hover_text("Ctrl+S").clicked() {
            s.save(false);
        }
        let [undo, redo] = s.can_undo();
        if ui.add_enabled(undo, egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() {
            s.undo(false);
        }
        if ui.add_enabled(redo, egui::Button::new("Redo")).on_hover_text("Ctrl+Shift+Z").clicked() {
            s.undo(true);
        }
        if changed {
            ui.colored_label(WARNING, "not saved");
        }
        ui.separator();
        for (c, name) in [(Colors::Texture, "Texture"), (Colors::Source, "Source"), (Colors::Density, "Density")] {
            ui.selectable_value(&mut s.colors, c, name);
        }
        ui.separator();
        if s.whole {
            ui.checkbox(&mut s.clear, "Hide what is empty")
                .on_hover_text("Without the checkerboard: one looks through whatever has no picture on it, as in a game");
            walking::switch(ui, s);
        } else {
            ui.checkbox(&mut s.seams, "Seams");
            ui.checkbox(&mut s.edges, "Edges");
            ui.checkbox(&mut s.unfold, "Neighbours")
                .on_hover_text("Around each texture what lies beyond its edges, folded flat: do lines go on?");
        }
        if ui.button("Reset view").clicked() {
            s.reset_view();
        }
        if let Some(n) = &s.note {
            ui.separator();
            ui.label(n);
        }
    });
    wiring::tabs(ui, s);
    playing::bar(ui, s);
    if s.conflict {
        ui.horizontal(|ui| {
            ui.colored_label(WARNING, "Something else changed the file, and there are changes here that are not saved.");
            if ui.button("Keep mine, write over the file").clicked() {
                s.save(true);
            }
            if ui.button("Take the file, forget mine").clicked() {
                s.take_file();
            }
        });
    }
    if let Some(e) = &s.error {
        ui.colored_label(WARNING, e);
    }
    for (_, w) in s.loaded.iter().flat_map(|l| &l.remap.warnings) {
        ui.colored_label(WARNING, w);
    }
}

/// What the mouse is on.
fn bottom(ui: &mut Ui, s: &State) {
    if s.whole && s.walk.on {
        ui.weak("W and S go ahead and back, A and D aside, Q and E turn, and so do the arrows. Drag to look around.");
        return;
    }
    if s.whole {
        ui.weak("Drag to turn, right button to move, wheel to come nearer. On the left: what is shown from where. Its models are changed each by itself, above.");
        return;
    }
    let Some((l, (face, on))) = s.loaded.as_ref().zip(s.pointed) else {
        ui.weak(match s.editing().as_deref() {
            _ if s.flat => "Drag a joint, or whatever is drawn in the wrong place, to where it belongs. Right button to move, wheel to come nearer.",
            Some("anchors") => {
                "Click a place in the picture and the same one on the model; a line goes on until Enter. Drag any point; the right button takes one away."
            }
            Some(_) => "Wheel to come nearer, right button to move. Esc goes back to the whole model.",
            None => "Point at a place to see where it is from. Model: drag to turn, right button to move, wheel to come nearer.",
        });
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
        Source::Empty => "empty, as its main picture is there".into(),
        Source::Outside => "beyond the edge".into(),
    };
    let part = on / f.size;
    let beside = part.min_element() < 0.0 || part.max_element() > 1.0;
    let from = if beside { "beside it, a neighbour's".into() } else { format!("from {from}") };
    // The place as `align` in a model wants it.
    ui.label(format!("{} at {:.3}, {:.3}   texel {}, {}   {from}", f.name, part.x, part.y, i % t.w, i / t.w));
}

fn pictures(ui: &mut Ui, s: &mut State) {
    // As wide as it is, also with little in it.
    ui.set_min_width(ui.available_width());
    let before = s.picture;
    let (mut asked, mut add) = (None, false);
    let Some(l) = &s.loaded else { return };
    ui.horizontal_wrapped(|ui| {
        add = ui.button("Add picture").on_hover_text("From any folder; or drop files on the window").clicked();
        for (i, p) in l.model.pictures.iter().enumerate() {
            let name = if p.off { RichText::new(&p.name).strikethrough() } else { RichText::new(&p.name) };
            swatch(ui, color_of(i));
            let r = ui.selectable_value(&mut s.picture, i, name).on_hover_text("The right button has more");
            r.context_menu(|ui| {
                for (n, what) in ["Duplicate", "Duplicate mirrored", "Remove"].into_iter().enumerate() {
                    if ui.button(what).clicked() {
                        asked = Some((i, n));
                        ui.close();
                    }
                }
            });
            // Only at the chosen one, or it is easily hit by mistake.
            if s.picture == i && ui.small_button("x").on_hover_text("Take it out of the model; its file stays").clicked() {
                asked = Some((i, 2));
            }
        }
    });
    if add {
        let new = adding::Adding::new(s);
        s.adding = Some(new);
    }
    let faces = l.model.faces.clone();
    if let Some((i, what)) = asked {
        let wide = l.model.pictures[i].image.w as f64;
        s.picture = i;
        match what {
            0 => s.duplicate(None),
            1 => s.duplicate(Some((wide, &faces))),
            _ => s.remove_picture(),
        }
        return;
    }
    if l.model.pictures.is_empty() {
        ui.weak("The model has no picture yet.");
        return;
    }
    if s.filter.is_some() || s.flat {
        if s.picture != before {
            s.filter = None;
        }
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| knobs::picture(ui, s));
        return;
    }
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        for (side, name, what) in [
            (Side::File, "File", "As it is in the file"),
            (Side::Picture, "Picture", "As its filters leave it"),
            (Side::Model, "Model", "The model, drawn as this picture was"),
            (Side::Difference, "Difference", "Between the two: the brighter, the further apart"),
            (Side::Others, "Without it", "The model as only the other pictures make it: the test of the shape"),
            (Side::OthersDifference, "Difference without it", "Between that and the picture"),
        ] {
            ui.selectable_value(&mut s.side, side, name).on_hover_text(what);
        }
    });
    if s.picture != before {
        s.filter = None;
    }
    let Some(id) = paint::side(ui.ctx(), s) else { return };
    let (n, side) = (s.picture, s.side);
    let Some(l) = &s.loaded else { return };
    let Some((_, own, others)) = &l.checks else { return };
    let p = &l.model.pictures[n];
    // What there is to see: the picture, and the model in it, with a little around.
    let (w, h) = (p.image.w, p.image.h);
    let more = 4;
    let there = |i: usize| if side == Side::File { p.image.px[i][3] > 0 } else { own.picture.px[i][3] > 0 || own.hits.px[i].is_some() };
    let (mut least, mut most) = ([w, h], [0, 0]);
    for (x, y) in (0..w * h).filter(|&i| there(i)).map(|i| (i % w, i / w)) {
        least = [least[0].min(x), least[1].min(y)];
        most = [most[0].max(x + 1), most[1].max(y + 1)];
    }
    if most[0] == 0 {
        (least, most) = ([0, 0], [w, h]);
    }
    let least = least.map(|v| v.saturating_sub(more) as f32);
    let most = [(most[0] + more).min(w) as f32, (most[1] + more).min(h) as f32];
    let tall = l.model.tall;
    let (size, room) = (vec2(most[0] - least[0], (most[1] - least[1]) * tall), ui.available_size());
    let scale = (room.x / size.x).min(room.y * 0.6 / size.y).max(0.1);
    let (rect, r) = ui.allocate_exact_size(size * scale, Sense::hover());
    let uv = Rect::from_min_max(pos2(least[0] / w as f32, least[1] / h as f32), pos2(most[0] / w as f32, most[1] / h as f32));
    ui.painter().rect_filled(rect, 0.0, Color32::from_gray(40));
    ui.painter().image(id, rect, uv, Color32::WHITE);
    let screen = |at: Vec2| rect.min + vec2(at.x - least[0], (at.y - least[1]) * tall) * scale;
    let painter = ui.painter_at(rect);
    let hits = &own.hits;
    if s.edges && side != Side::File {
        let mut seen = vec![false; l.model.faces.len()];
        hits.px.iter().flatten().for_each(|h| seen[h.face] = true);
        for face in (0..seen.len()).filter(|&f| seen[f]) {
            outline(&painter, s, &p.view, face, screen, Color32::from_rgba_unmultiplied(0, 255, 255, 110));
        }
    }
    if let Some(at) = r.hover_pos().filter(|_| side != Side::File) {
        let q = (at - rect.min) / scale;
        if let Some(h) = hits.get((q.x + least[0]) as i32, (q.y / tall + least[1]) as i32) {
            s.pointing = Some((h.face, h.on));
        }
    }
    if side != Side::File
        && let Some((face, on)) = s.pointed.filter(|&(f, _)| hits.px.iter().flatten().any(|h| h.face == f))
        && let Some(at) = p.place(&l.model.faces, face, on)
    {
        cross(&painter, screen(at.xy()));
    }

    ui.add_space(4.0);
    let sum = others.as_ref().filter(|_| matches!(side, Side::Others | Side::OthersDifference)).unwrap_or(own).sum();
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
    ui.separator();
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| knobs::picture(ui, s));
}

/// The edges of a face as a view sees them, which need not be straight.
pub fn outline(painter: &egui::Painter, s: &State, view: &View, face: usize, screen: impl Fn(Vec2) -> Pos2, color: Color32) {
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
    ui.horizontal(|ui| {
        knobs::same(ui, s);
        knobs::open(ui, s);
        knobs::overhang(ui, s);
        knobs::add_made(ui, s);
    });
    let what = "Large, with its neighbours folded flat around it: do lines go on across the edges? And if not, drag them";
    if ui.button("Unfold").on_hover_text(what).clicked() {
        s.flat = true;
    }
    knobs::pick(ui, s);
    knobs::straighten(ui, s);
    knobs::shape(ui, s);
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
    let face = s.face;
    if let Some(l) = &mut s.loaded {
        l.lost(face);
    }
    let Some(l) = &s.loaded else { return };
    let t = &l.remap.textures[s.face];
    ui.strong(&l.model.faces[s.face].name);
    let share = |is: Source| t.share(|t| t.source == is) * 100.0;
    let (open, filled, patched) = (share(Source::Open), share(Source::Filled), share(Source::Patch));
    ui.label(format!("{} x {}, open {open:.0} %, filled {filled:.0} %, by hand {patched:.0} %", t.w, t.h));
    egui::Grid::new("scores").striped(true).num_columns(6).show(ui, |ui| {
        for (name, what) in [
            ("picture", "* the one it began with"),
            ("shows", "How much of the face it shows"),
            ("worth", "The same, each texel counting by its density"),
            ("used", "How much of the face is taken from it"),
            ("lost", "How much of what belongs there has no texel. More texels keep more: `density` of the face. No fault by itself: made for an eye, what is far away has little room"),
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
            let lost = l.lost.as_ref().map_or(0.0, |l| l.1[k]);
            ui.label(if score.used > 0.0 { format!("{:.0} %", lost * 100.0) } else { String::new() });
            ui.label(score.tone.map_or(String::new(), |t| format!("{:.2} {:.2} {:.2}", t[0], t[1], t[2])));
            ui.end_row();
        }
    });
    if t.base.is_none() {
        ui.weak("No picture shows this face.");
    }
}

fn texture(ui: &mut Ui, s: &mut State, n: usize) {
    let Some(id) = paint::texture(ui.ctx(), s, n, false) else { return };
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

/// The same, with the way back above it.
fn unfolded(ui: &mut Ui, s: &mut State) {
    ui.horizontal(|ui| {
        if ui.button("< Back").on_hover_text("To where one was (Esc: to the whole model)").clicked() {
            s.flat = false;
        }
        if let Some(l) = &s.loaded {
            ui.strong(format!("{}, unfolded", l.model.faces[s.face].name));
        }
        ui.weak("what is dragged becomes a stretch in the picture it is from");
    });
    face(ui, s);
}

/// The chosen face, large, with its neighbours folded flat around it. What is dragged there becomes a stretch in the picture it is from.
fn face(ui: &mut Ui, s: &mut State) {
    let n = s.face;
    let Some(id) = paint::texture(ui.ctx(), s, n, true) else { return };
    let Some(l) = &s.loaded else { return };
    let (size, texels) = (l.model.faces[n].size, &l.remap.textures[n]);
    let margin = size / Vec2::new(texels.w as f32, texels.h as f32) * paint::MARGIN as f32;
    let all = size + margin * 2.0;
    let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let fits = (rect.width() / all.x).min(rect.height() / all.y);
    if r.double_clicked() {
        (s.zoom, s.shift) = (1.0, [0.0; 2]);
    }
    if let Some(at) = r.hover_pos() {
        let by = (ui.input(|i| i.smooth_scroll_delta().y) * 0.004).exp();
        let new = (s.zoom * by).clamp(0.5, 60.0);
        // What is below the mouse stays there.
        let from = at - rect.center() - egui::Vec2::from(s.shift);
        s.shift = (egui::Vec2::from(s.shift) - from * (new / s.zoom - 1.0)).into();
        s.zoom = new;
    }
    if r.dragged_by(egui::PointerButton::Secondary) || r.dragged_by(egui::PointerButton::Middle) {
        s.shift = (egui::Vec2::from(s.shift) + r.drag_delta()).into();
    }
    let scale = fits * s.zoom;
    let whole = Rect::from_center_size(rect.center() + egui::Vec2::from(s.shift), vec2(all.x, all.y) * scale);
    let painter = ui.painter_at(rect);
    painter.image(id, whole, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let first = whole.min + vec2(margin.x, margin.y) * scale;
    let screen = |on: Vec2| first + vec2(on.x, on.y) * scale;
    let on = |at: Pos2| Vec2::new((at.x - first.x) / scale, (at.y - first.y) / scale);
    if s.edges {
        let o = l.model.faces[n].outline();
        for (i, &a) in o.iter().enumerate() {
            painter.line_segment(
                [screen(a), screen(o[(i + 1) % o.len()])],
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 255, 255, 110)),
            );
        }
    }
    // What is there: this face, or one beside it.
    let faces = &l.model.faces;
    let there = |at: Pos2| {
        let p = on(at);
        let (k, on) = if faces[n].has(p, Vec2::ZERO) { (n, p) } else { neighbour(faces, n, p, margin.max_element())? };
        // What is shown of another face is changed there.
        Some((l.model.wishes[k].same.unwrap_or(k), on))
    };
    if let Some(at) = r.hover_pos() {
        s.pointing = there(at);
    }

    let now = r.interact_pointer_pos().and_then(there);
    // Where a drag begins: the face, the place on it, and what is there.
    let pressed = ui.input(|i| i.pointer.press_origin()).filter(|_| r.drag_started_by(egui::PointerButton::Primary));
    let began = pressed.map(|at| {
        there(at).and_then(|(k, on)| {
            let t = &l.remap.textures[k];
            if let Source::Picture(picture) = t.px[t.texel(&faces[k], on)].source { Some((picture, k, on)) } else { None }
        })
    });
    match began {
        Some(Some((picture, face, from))) => {
            s.done();
            s.drag = Some(Drag { picture, face, from, to: from, before: s.text.clone() });
            s.picture = picture;
        }
        Some(None) => s.note = Some("Nothing of a picture is there to be dragged.".into()),
        None => {}
    }
    if let Some(d) = &mut s.drag {
        // Off the face it began on nothing more is moved.
        if let Some((_, to)) = now.filter(|t| t.0 == d.face) {
            d.to = to;
        }
        let (k, g, from, to, before) = (d.picture, d.face, d.from, d.to, d.before.clone());
        // From how it was, each time: only the way from the beginning to where the mouse is now counts.
        if let Some(l) = &s.loaded
            && let Some(p) = l.model.pictures.get(k)
        {
            let made = match drag(p, &l.model.faces, g, from, to) {
                Some(stretch) => s.document(&before).and_then(|mut d| d.add_filter(k, &stretch.text()).map(|_| d.text())),
                None => Ok(before),
            };
            match made {
                Ok(text) => s.put("drag", text),
                Err(e) => s.note = Some(e.to_string()),
            }
            s.filter = s.filters(k).checked_sub(1);
        }
        if !ui.input(|i| i.pointer.any_down()) {
            s.drag = None;
            s.done();
        }
    } else if let Some((_, on)) = s.pointed.filter(|p| p.0 == n) {
        cross(&painter, screen(on));
    }
    // While dragging: from where to where.
    if let (Some(_), Some(from), Some(to)) = (&s.drag, ui.input(|i| i.pointer.press_origin()), r.interact_pointer_pos()) {
        painter.line_segment([from, to], Stroke::new(1.5, Color32::from_rgb(255, 90, 255)));
        painter.circle_stroke(from, 4.0, Stroke::new(1.5, Color32::from_rgb(255, 220, 60)));
    }
}

/// What one needs to draw over it: its place, how many of its pixels there are to one of the screen's points, and their number.
pub struct Shown {
    pub r: egui::Response,
    pub fine: f32,
    pub size: [usize; 2],
}

/// Turning, moving and coming nearer with the mouse. How many pixels to draw to a point of the screen, and how many there are.
pub fn turn(ui: &Ui, r: &egui::Response, s: &mut State) -> (f32, [usize; 2]) {
    let (rect, moved, o) = (r.rect, r.drag_delta(), &mut s.orbit);
    if r.dragged_by(egui::PointerButton::Primary) {
        o.yaw -= moved.x * 0.4;
        o.pitch = (o.pitch + moved.y * 0.4).clamp(-89.0, 89.0);
    } else if r.dragged() {
        let [right, up, _] = o.axes();
        let far = o.away / o.focal(rect.height().min(rect.width()) as usize).max(1.0);
        o.to += (up * moved.y - right * moved.x) * far;
    }
    if r.hovered() {
        o.away = (o.away * (-ui.input(|i| i.smooth_scroll_delta().y) * 0.002).exp()).clamp(0.01, 1e4);
    }
    // One place to a pixel of the screen, unless there are very many of those.
    let fine = ui.ctx().pixels_per_point().min(1600.0 / rect.width().max(1.0));
    (fine, [(rect.width() * fine) as usize, (rect.height() * fine) as usize].map(|v| v.max(1)))
}

pub fn model(ui: &mut Ui, s: &mut State) -> Option<Shown> {
    if s.loaded.is_none() {
        ui.centered_and_justified(|ui| ui.label("Nothing to show yet. The file is read again as soon as it changes."));
        return None;
    }
    let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    if r.double_clicked() {
        s.reset_view();
    }
    let (fine, size) = turn(ui, &r, s);
    let id = paint::model(ui.ctx(), s, size)?;
    ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let hits = s.cache.hits.as_ref()?;
    if let Some(at) = r.hover_pos().filter(|_| !r.dragged()) {
        let q = (at - rect.min) * fine;
        if let Some(h) = hits.get(q.x as i32, q.y as i32) {
            s.pointing = Some((h.face, h.on));
            if r.clicked() {
                s.face = h.face;
            }
        }
    }
    let (Ok(view), Some(l)) = (s.orbit.view(size[0], size[1]), &s.loaded) else { return None };
    let screen = |at: Vec2| rect.min + vec2(at.x, at.y) / fine;
    let painter = ui.painter_at(rect);
    if s.edges {
        outline(&painter, s, &view, s.face, screen, Color32::from_rgba_unmultiplied(0, 255, 255, 160));
    }
    if s.editing().as_deref() != Some("anchors")
        && let Some((face, on)) = s.pointed
        && let Some(at) = view.place(l.model.faces[face].at(on), face, on)
    {
        cross(&painter, screen(at.xy()));
    }
    if s.colors == Colors::Density {
        legend(&painter, rect);
    }
    Some(Shown { r, fine, size })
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
