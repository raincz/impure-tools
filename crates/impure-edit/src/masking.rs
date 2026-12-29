//! Cutting a picture out with a brush: what goes, what comes back, and how far back the sheet stands. The picture is on the left, and beside it
//! what becomes of it, at once.

use crate::matching::{Laid, header};
use crate::paint;
use crate::state::State;
use crate::ui::{model, outline, turn};
use eframe::egui::{self, Color32, Key, PointerButton, Rect, Sense, Slider, Stroke, Ui, pos2};
use impure::glam::Vec2;
use impure::look::looks_here;
use impure::projection::Edge;
use impure::slice::back_to;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Does {
    Erase,
    PutBack,
    /// Moves the sheet to where one of its edges is drawn at the mouse.
    Depth,
}

pub struct Brush {
    pub does: Does,
    /// In pixels of the picture.
    pub wide: f32,
    /// The one the sheet is held at.
    pub edge: Edge,
    /// Beside it is the whole object, and not only this model.
    pub all: bool,
    /// Where it was before, in the picture as it is where the mask is.
    last: Option<Vec2>,
    /// What fills the room, and what for: the model, the picture, the filter and the sheet. It stays when the sheet is moved, or the picture would
    /// run away from the mouse.
    seen: Option<([usize; 4], [Vec2; 2])>,
}

impl Default for Brush {
    fn default() -> Brush {
        Brush { does: Does::Erase, wide: 3.0, edge: Edge::Bottom, all: false, last: None, seen: None }
    }
}

/// The chosen filter among those that are in use. None if it is off.
fn number(s: &State) -> Option<usize> {
    let all = s.table.get("picture")?.get(s.picture)?.get("filters")?.as_array()?;
    let off = |f: &toml::Value| f.get("off").and_then(|o| o.as_bool()) == Some(true);
    let n = s.filter?;
    (!off(all.get(n)?)).then(|| all[..n].iter().filter(|f| !off(f)).count())
}

/// The sheet that is cut: the only one the mask is for, or the chosen face.
fn sheet(s: &State, n: usize) -> Option<usize> {
    let m = &s.loaded.as_ref()?.model;
    let of = match m.pictures.get(s.picture)?.filters.is_for(n) {
        Some(&[one]) => one,
        Some(all) if !all.contains(&s.face) => return None,
        _ => s.face,
    };
    Some(of).filter(|&f| m.faces.get(f).is_some_and(|f| f.sheet))
}

/// Where the sheet is in the picture, with something around it: its upper left and its lower right corner.
fn place(s: &State, n: usize) -> Option<[Vec2; 2]> {
    let f = sheet(s, n)?;
    let m = &s.loaded.as_ref()?.model;
    let (p, face) = (m.pictures.get(s.picture)?, &m.faces[f]);
    let one = |&on: &Vec2| p.view.place(face.at(on), f, on).map(|q| q.truncate());
    let at: Vec<Vec2> = face.outline().iter().map(one).collect::<Option<_>>()?;
    let (least, most) = at.iter().fold((Vec2::INFINITY, Vec2::NEG_INFINITY), |(a, b), q| (a.min(*q), b.max(*q)));
    let (least, most) = (least.max(Vec2::ZERO), most.min(Vec2::new(p.image.w as f32, p.image.h as f32)));
    (least.x < most.x && least.y < most.y).then(|| [least - 6.0, most + 6.0])
}

/// The same as it was when this mask was opened.
fn seen(s: &mut State, n: usize) -> Option<[Vec2; 2]> {
    let of = [s.model, s.picture, s.filter?, sheet(s, n)?];
    if s.brush.seen.is_none_or(|b| b.0 != of) {
        s.brush.seen = Some((of, place(s, n)?));
    }
    s.brush.seen.map(|b| b.1)
}

pub fn show(ui: &mut Ui, s: &mut State) {
    if s.matching.picture != s.picture {
        s.matching.forget();
        s.matching.picture = s.picture;
    }
    let mut there = false;
    ui.horizontal_wrapped(|ui| {
        there = header(ui, s, "mask");
        if there {
            tools(ui, s);
        }
    });
    if !there || s.editing().as_deref() != Some("mask") {
        return;
    }
    let Some(n) = number(s) else {
        ui.weak("This mask is switched off: switch it on, on the left, to change it");
        return;
    };
    let (all, tall) = (ui.available_rect_before_wrap(), s.loaded.as_ref().map_or(1.0, |l| l.model.tall));
    // What is wide and low has more room above the model than beside it.
    let low = seen(s, n).is_some_and(|[a, b]| b.x - a.x > 2.5 * (b.y - a.y) * tall);
    let (left, right) = if low { all.split_top_bottom_at_fraction(0.45) } else { all.split_left_right_at_fraction(0.5) };
    let (left, right) = (left.shrink(2.0), right.shrink(2.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(left).id_salt("picture"), |ui| picture(ui, s, n));
    ui.scope_builder(egui::UiBuilder::new().max_rect(right).id_salt("model"), |ui| {
        if s.brush.all && s.whole().is_some() {
            let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
            let (_, size) = turn(ui, &r, s);
            if let Some(id) = paint::whole(ui.ctx(), s, size) {
                ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
        } else {
            model(ui, s);
        }
    });
}

fn tools(ui: &mut Ui, s: &mut State) {
    let sheet = number(s).and_then(|n| sheet(s, n));
    let name = sheet.and_then(|f| Some(s.loaded.as_ref()?.model.faces[f].name.clone()));
    let b = &mut s.brush;
    for (does, text, what) in [
        (Does::Erase, "Erase", "Take away what the brush goes over (X changes between both; with Shift it does the other one)"),
        (Does::PutBack, "Put back", "What was taken away comes back (X changes between both; with Shift it does the other one)"),
    ] {
        if ui.selectable_label(b.does == does, text).on_hover_text(what).clicked() {
            b.does = does;
        }
    }
    ui.spacing_mut().slider_width = 90.0;
    ui.add(Slider::new(&mut b.wide, 1.0..=60.0).logarithmic(true).max_decimals(0).suffix(" wide"))
        .on_hover_text("In pixels of the picture. The keys [ and ] do the same");
    ui.separator();
    let what = "Click or pull in the picture: the sheet goes to where this edge of it is drawn at the mouse. So click where the stone meets the \
                floor, the wall or the ceiling";
    let can = egui::Button::selectable(b.does == Does::Depth, name.map_or("Depth".into(), |n| format!("Depth of {n}")));
    if ui.add_enabled(sheet.is_some(), can).on_hover_text(what).on_disabled_hover_text("Choose a sheet first").clicked() {
        b.does = Does::Depth;
    }
    if b.does == Does::Depth {
        for (edge, name) in [(Edge::Top, "upper"), (Edge::Bottom, "lower"), (Edge::Left, "left"), (Edge::Right, "right")] {
            ui.selectable_value(&mut b.edge, edge, name).on_hover_text("This edge comes to the mouse: the one the sheet is held at");
        }
        ui.weak("edge");
        if sheet.is_none() {
            b.does = Does::Erase;
        }
    }
    ui.separator();
    ui.checkbox(&mut b.all, "all models").on_hover_text("Beside it the whole object, as it is wired together, and not only this model");
    if ui.ctx().text_edit_focused() {
        return;
    }
    ui.input(|i| {
        if i.key_pressed(Key::X) {
            b.does = if b.does == Does::Erase { Does::PutBack } else { Does::Erase };
        }
        let more = |b: f32| (b * 1.25).ceil().min(60.0);
        let less = |b: f32| (b / 1.25).floor().max(1.0);
        if i.key_pressed(Key::CloseBracket) {
            b.wide = more(b.wide);
        }
        if i.key_pressed(Key::OpenBracket) {
            b.wide = less(b.wide);
        }
    });
}

fn picture(ui: &mut Ui, s: &mut State, n: usize) {
    let (k, sheet, on) = (s.picture, sheet(s, n), seen(s, n));
    let face = sheet.or_else(|| s.loaded.as_ref()?.model.pictures.get(k)?.filters.is_for(n)?.first().copied());
    let Some(id) = paint::masked(ui.ctx(), s, n, face) else { return };
    let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let Some(l) = &s.loaded else { return };
    let (p, tall) = (&l.model.pictures[k], l.model.tall);
    let (w, h) = (p.image.w as f32, p.image.h as f32);
    let on = on.unwrap_or([Vec2::ZERO, Vec2::new(w, h)]);
    let v = Laid::new(ui, &r, &mut s.matching, &p.image, &p.filters, tall, Some(on));
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_gray(40));
    let whole = Rect::from_min_max(v.screen(Vec2::ZERO), v.screen(Vec2::new(w, h)));
    painter.image(id, whole, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    for f in (0..l.model.faces.len()).filter(|&f| Some(f) == sheet || s.edges && looks_here(&p.view, &l.model.faces, f)) {
        let color = if Some(f) == sheet { Color32::from_rgb(255, 220, 60) } else { Color32::from_rgba_unmultiplied(0, 255, 255, 90) };
        outline(&painter, s, &p.view, f, |at| v.screen(at), color);
    }

    let at = r.hover_pos().or(r.interact_pointer_pos());
    let down = r.is_pointer_button_down_on() && ui.input(|i| i.pointer.button_down(PointerButton::Primary));
    // One that is over before the next picture still counts.
    let held =
        r.interact_pointer_pos().filter(|_| down || r.clicked_by(PointerButton::Primary) || r.drag_stopped_by(PointerButton::Primary));
    if s.brush.does == Does::Depth {
        if let Some((f, to)) = sheet.zip(held.map(|at| v.back(at))) {
            let name = l.model.faces[f].name.clone();
            match back_to(&l.model, k, f, s.brush.edge, to) {
                // It is there already.
                Some(by) if by.abs() < 5e-4 => {}
                Some(by) => s.edit("depth", |d| d.move_back(&name, by.into())),
                None => s.note = Some(format!("That edge of {name} never comes there, however far back it goes.")),
            }
        }
        return;
    }
    if let Some(at) = at {
        let wide = s.brush.wide / 2.0 * v.scale;
        painter.add(egui::Shape::ellipse_stroke(at, egui::vec2(wide, wide * tall), Stroke::new(2.5, Color32::BLACK)));
        painter.add(egui::Shape::ellipse_stroke(at, egui::vec2(wide, wide * tall), Stroke::new(1.0, Color32::WHITE)));
        ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    let Some(at) = held else {
        s.brush.last = None;
        return;
    };
    let to = p.filters.after(n).back(face, v.back(at), w);
    let from = s.brush.last.replace(to).unwrap_or(to);
    let Some(mut mask) = p.filters.mask(n).cloned() else { return };
    let back = (s.brush.does == Does::PutBack) != ui.input(|i| i.modifiers.shift);
    if mask.brush(from, to, s.brush.wide, back)
        && let Some(filter) = s.filter
    {
        s.edit(&format!("brush {k} {filter}"), |d| d.set_mask(k, filter, &mask));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use impure::image::Image;
    use impure::mask::Mask;

    /// One sheet before a wall, as a file of its own.
    const FILE: &str = "format = 1
[[model]]
name = \"m\"
[[model.part]]
name = \"layer\"
shape = { kind = \"mesh\", points = [[-0.5, 0, 0], [0.5, 0, 0], [0.5, 1, 0], [-0.5, 1, 0]], faces = [
    { name = \"1\", polygons = [[0, 1, 2, 3]], sheet = true },
] }
[[model.picture]]
file = \"a.png\"
scene = true
projection = { kind = \"level\", eye = [0, 0.5, 2], focal = 40, middle = [20, 20] }
filters = [
    { kind = \"gain\", color = [1, 1, 1], off = true },
    { kind = \"mask\", faces = [\"layer.1\"], rows = [[0, 0, 40]] },
]
";

    #[test]
    fn strokes_go_into_the_file_and_are_undone() {
        let dir = std::env::temp_dir().join(format!("impure-mask-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m.toml"), FILE).unwrap();
        Image::new(40, 40, [90, 90, 90, 255]).save(&dir.join("a.png")).unwrap();
        let mut s = State::new(dir.join("m.toml"), None);
        assert!(s.error.is_none(), "{:?}", s.error);
        s.go(Some(0));
        s.filter = Some(1);
        // The one that is off does not count.
        assert_eq!((number(&s), sheet(&s, 0)), (Some(0), Some(0)));
        let open = |s: &State| s.loaded.as_ref().unwrap().remap.textures[0].px.iter().filter(|t| t.color[3] == 0).count();
        assert_eq!(open(&s), 0);
        for x in [15.0, 20.0, 25.0] {
            let mut mask = s.loaded.as_ref().unwrap().model.pictures[0].filters.mask(0).unwrap().clone();
            mask.brush(Vec2::new(x, 20.0), Vec2::new(x, 22.0), 4.0, false);
            s.edit("brush", |d| d.set_mask(0, 1, &mask));
        }
        assert!(s.error.is_none() && open(&s) > 20 && s.text.contains("[18, 0, "), "{:?} {}", s.error, s.text);
        assert!(s.text.contains("faces = [\"layer.1\"]") && s.text.contains("off = true"));
        s.done();
        // Further back it is drawn smaller: its lower edge at line 26, and not 30.
        let by = back_to(&s.loaded.as_ref().unwrap().model, 0, 0, Edge::Bottom, Vec2::new(20.0, 26.0)).unwrap();
        s.edit("depth", |d| d.move_back("layer.1", by.into()));
        let m = &s.loaded.as_ref().unwrap().model;
        assert!((by - (0.5 * 40.0 / 6.0 - 2.0)).abs() < 1e-3 && (m.faces[0].at(Vec2::ZERO).z + by).abs() < 1e-3, "{by}");
        s.undo(false);
        s.undo(false);
        assert_eq!((s.text.as_str(), open(&s)), (FILE, 0));
        // One that is a picture becomes rows with the first stroke.
        s.edit("file", |d| d.set_filter(0, 1, "{ kind = \"mask\", file = \"a.png\" }"));
        assert!(s.error.is_none() && open(&s) > 0, "grey as dark as that goes");
        s.edit("rows", |d| d.set_mask(0, 1, &Mask::new(40, 40)));
        assert!(!s.text.contains("file = \"a.png\" }") && s.text.contains("[0, 0, 40]") && open(&s) == 0, "{}", s.text);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[ignore = "for measuring, with a file of one's own in IMPURE_FILE"]
    fn how_long_a_stroke_takes() {
        let mut s = State::new(std::env::var("IMPURE_FILE").unwrap().into(), None);
        s.go(Some(1));
        s.filter = Some(1);
        let begun = std::time::Instant::now();
        for k in 0..20 {
            let mut mask = s.loaded.as_ref().unwrap().model.pictures[0].filters.mask(number(&s).unwrap()).unwrap().clone();
            let at = Vec2::new(40.0 + 4.0 * k as f32, 26.0);
            mask.brush(at, at, 3.0, k % 2 == 0);
            s.edit("brush", |d| d.set_mask(0, 1, &mask));
        }
        let one = begun.elapsed() / 20;
        s.whole();
        println!("{one:?} for each, and {:?} for all models once", begun.elapsed() - one * 20);
    }
}
