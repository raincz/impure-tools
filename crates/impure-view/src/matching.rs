//! A filter is being edited: the picture beside the model, all other filters as they are, and what this one has to pull at.

use crate::knobs::handles;
use crate::paint::{self, color_of};
use crate::state::State;
use crate::ui::{Shown, model, outline};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use impure::edit::Step;
use impure::fit::{fit, groups};
use impure::geometry::Face;
use impure::glam::Vec2;
use impure::model::{Model, apart};
use impure::path;
use impure::projection::View;

/// So near to a corner of the model the mouse is taken to be on it.
const CATCH: f32 = 10.0;
const PENDING: Color32 = Color32::WHITE;

pub fn show(ui: &mut Ui, s: &mut State, kind: &str) {
    if s.matching.picture != s.picture {
        (s.matching.on, s.matching.at) = (Vec::new(), Vec::new());
        s.matching.picture = s.picture;
    }
    let points = kind == "links";
    ui.horizontal_wrapped(|ui| {
        if !header(ui, s, kind) {
            return;
        }
        match kind {
            "links" => tools(ui, s),
            "stretch" => {
                ui.weak("yellow: the line, pink: where it goes, orange: how far the picture gives way");
                let what = "The face large, with its neighbours: drag a joint there to where it belongs, and a stretch is made of it";
                if ui.button("On the unfolded face").on_hover_text(what).clicked() {
                    s.flat = true;
                }
            }
            "key" => drop(ui.weak("Click the colour in the picture that is to be see-through")),
            "crop" | "cut" => drop(ui.weak("Drag its corners")),
            "trim" => drop(ui.weak("Drag its corners; double click on the line for another one, the right button takes one away")),
            "gradient" => drop(ui.weak("Drag its two ends; how bright it is there is on the left")),
            _ => drop(ui.weak("Its numbers are on the left")),
        }
    });
    if s.editing().as_deref() != Some(kind) {
        return;
    }
    let all = ui.available_rect_before_wrap();
    let middle = all.center().x;
    let left = Rect::from_min_max(all.min, pos2(middle - 4.0, all.max.y));
    let right = Rect::from_min_max(pos2(middle + 4.0, all.min.y), all.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(left).id_salt("picture"), |ui| picture(ui, s, kind));
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(right).id_salt("model"),
        |ui| {
            if points { on_model(ui, s) } else { drop(model(ui, s)) }
        },
    );
    if points {
        tie(s);
    }
}

/// The way back, and what this is. Whether one stays.
pub fn header(ui: &mut Ui, s: &mut State, kind: &str) -> bool {
    if ui.button("< Back").on_hover_text("To the whole model (Esc)").clicked() {
        s.leave();
        return false;
    }
    let name = s.loaded.as_ref().and_then(|l| l.model.pictures.get(s.picture)).map_or("", |p| p.name.as_str());
    ui.strong(format!("{name}: {}", if kind == "links" { "match points" } else { kind }));
    ui.separator();
    true
}

fn tools(ui: &mut Ui, s: &mut State) {
    let k = s.picture;
    for (lines, name) in [(false, "Points"), (true, "Lines")] {
        if ui.selectable_label(s.matching.lines == lines, name).clicked() {
            s.matching.lines = lines;
            (s.matching.on, s.matching.at) = (Vec::new(), Vec::new());
        }
    }
    ui.separator();
    let all = groups(&s.table, k);
    let mut chosen: Vec<String> =
        s.matching.knobs.clone().unwrap_or_else(|| all.iter().filter(|g| g.usual).map(|g| g.name.clone()).collect());
    chosen.retain(|c| all.iter().any(|g| g.name == *c));
    ui.menu_button("may change", |ui| {
        ui.weak("What is changed to put the picture in its place");
        for g in &all {
            let mut on = chosen.contains(&g.name);
            if ui.checkbox(&mut on, &g.name).changed() {
                if on {
                    chosen.push(g.name.clone())
                } else {
                    chosen.retain(|c| *c != g.name)
                }
                s.matching.knobs = Some(chosen.clone());
            }
        }
    });
    let Some(p) = s.loaded.as_ref().and_then(|l| l.model.pictures.get(k)) else { return };
    let (links, size) = (p.links.len(), [p.image.w, p.image.h]);
    let what = "Moves the whole picture so that all points are as near to each other as can be, by changing these numbers";
    let button = egui::Button::new(format!("Put it in place ({})", chosen.join(", ")));
    if ui.add_enabled(links > 0 && !chosen.is_empty(), button).on_hover_text(what).clicked() {
        let knobs: Vec<Vec<Step>> = all.iter().filter(|g| chosen.contains(&g.name)).flat_map(|g| g.knobs.iter().cloned()).collect();
        match fit(&s.table, k, &knobs, size) {
            Ok(f) => {
                s.done();
                s.edit("fit", |d| d.put_fit(k, &knobs, &f.values));
                let few = if f.measured < knobs.len() { "; too few points to be sure of all numbers" } else { "" };
                s.note = Some(format!("{:.1} pixels apart before, {:.1} now{few}", f.before, f.after));
            }
            Err(e) => s.note = Some(e.to_string()),
        }
    }
    let filters = s.table.get("picture").and_then(|p| p.get(k)?.get("filters")?.as_array()).cloned().unwrap_or_default();
    let there = filters.iter().position(|f| f.get("kind").and_then(|k| k.as_str()) == Some("links"));
    let off = there.is_some_and(|n| filters[n].get("off").and_then(|o| o.as_bool()).unwrap_or(false));
    let mut on = there.is_some() && !off;
    let what = "Bends the picture until all points meet. Put it in place first: what is left then is what it has in the wrong place. The same as the \
                filter being on";
    if ui.checkbox(&mut on, "Bend it to the points").on_hover_text(what).changed() {
        s.done();
        s.edit("stretch to links", |d| match there {
            Some(n) => d.put(&path!["picture", k, "filters", n], "off", !on),
            None => d.add_filter(k, "{ kind = \"links\", reach = 0 }").map(|_| ()),
        });
    }
    ui.separator();
    // How well they fit without that help.
    if let Some(l) = &s.loaded {
        let far: Vec<(usize, f32)> = distances(&l.model, k).into_iter().enumerate().filter_map(|(i, d)| Some((i, d?))).collect();
        if let Some(worst) = far.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
            let mean = far.iter().map(|f| f.1).sum::<f32>() / far.len() as f32;
            ui.label(format!("{links} points, {mean:.1} pixels apart, number {} most: {:.1}", worst.0 + 1, worst.1));
        }
    }
    if links == 0 && s.matching.on.is_empty() && s.matching.at.is_empty() {
        ui.colored_label(PENDING, "Click a place in the picture, and the same place on the model");
    }
    let m = &s.matching;
    if m.on.len() + m.at.len() > 0 {
        let (need, more) = (if m.lines { 2 } else { 1 }, |n: usize| if n == 0 { "that is all" } else { "more to click" });
        ui.colored_label(PENDING, format!("picture: {}, model: {}", more(need - m.at.len().min(need)), more(need - m.on.len().min(need))));
        if ui.small_button("Forget it").clicked() {
            (s.matching.on, s.matching.at) = (Vec::new(), Vec::new());
        }
    }
}

/// How far apart the ends of each link are, in pixels.
fn distances(m: &Model, k: usize) -> Vec<Option<f32>> {
    let ends = m.pictures[k].ends(&m.faces);
    ends.into_iter().map(|e| e.map(|(d, m)| apart(&d, &m).iter().map(|v| v.length()).fold(0.0, f32::max))).collect()
}

/// When both sides are complete they become a link.
fn tie(s: &mut State) {
    let need = if s.matching.lines { 2 } else { 1 };
    if s.matching.on.len() < need || s.matching.at.len() < need {
        return;
    }
    let (on, at) = (std::mem::take(&mut s.matching.on), std::mem::take(&mut s.matching.at));
    let Some(l) = &s.loaded else { return };
    let faces = &l.model.faces;
    // The second end may be on a corner that belongs to the first one's face as well.
    let face = on[0].0;
    let there = |&(f, p): &(usize, Vec2)| {
        if f == face {
            return Some(p);
        }
        let place = faces[f].at(p);
        faces[face].outline().iter().copied().find(|&q| faces[face].at(q).distance(place) < 1e-4)
    };
    let Some(on) = on.iter().map(there).collect::<Option<Vec<Vec2>>>() else {
        s.note = Some("Both ends of a line have to be on one face.".into());
        return;
    };
    let text = |p: &[Vec2], round: f32| {
        let one = |p: &Vec2| format!("[{}, {}]", (p.x * round).round() / round, (p.y * round).round() / round);
        if let [a, b] = p { format!("[{}, {}]", one(a), one(b)) } else { one(&p[0]) }
    };
    let on: Vec<Vec2> = on.iter().map(|p| *p / faces[face].size).collect();
    let link = format!("{{ face = {:?}, on = {}, at = {} }}", faces[face].name, text(&on, 1e4), text(&at, 10.0));
    let k = s.picture;
    s.done();
    s.edit("link", |d| d.add_link(k, &link).map(|_| ()));
}

/// Something round with a number to pull at: where to, and whether it was clicked away.
fn mark(ui: &Ui, painter: &Painter, at: Pos2, color: Color32, name: &str, id: (usize, usize)) -> (Option<Pos2>, bool) {
    let r = ui.interact(Rect::from_center_size(at, vec2(16.0, 16.0)), ui.scope_id().with(("link", id)), Sense::click_and_drag());
    let wide = if r.hovered() || r.dragged() { 7.0 } else { 5.0 };
    painter.circle_stroke(at, wide, Stroke::new(3.5, Color32::BLACK));
    painter.circle_stroke(at, wide, Stroke::new(2.0, color));
    painter.circle_filled(at, 1.5, color);
    painter.text(at + vec2(8.0, -8.0), Align2::LEFT_BOTTOM, name, FontId::proportional(13.0), color);
    (r.dragged_by(egui::PointerButton::Primary).then(|| r.interact_pointer_pos()).flatten(), r.secondary_clicked())
}

fn remove(s: &mut State, n: usize) {
    let k = s.picture;
    s.done();
    s.edit("remove link", |d| d.remove_link(k, n));
}

/// The numbers of one end of a link: `end` of a line, or the only one.
fn end_of(k: usize, link: usize, key: &str, line: bool, end: usize) -> [Vec<Step>; 2] {
    [0, 1].map(|xy| {
        let mut path = path!["picture", k, "links", link, key].to_vec();
        if line {
            path.push(end.into());
        }
        path.push(xy.into());
        path
    })
}

fn picture(ui: &mut Ui, s: &mut State, kind: &str) {
    let k = s.picture;
    let Some(id) = (if kind == "links" { paint::still(ui.ctx(), s) } else { paint::matched(ui.ctx(), s) }) else { return };
    let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let Some(l) = &s.loaded else { return };
    let (p, tall) = (&l.model.pictures[k], l.model.tall);
    let (w, h) = (p.image.w as f32, p.image.h as f32);
    let filters = if kind == "links" { p.filters.without_links() } else { p.filters.clone() };
    // What there is of it, with a little around.
    let there = (0..p.image.px.len()).filter(|&i| p.image.px[i][3] > 0).map(|i| Vec2::new((i % p.image.w) as f32, (i / p.image.w) as f32));
    let there = there.map(|q| filters.forth(None, q + 0.5, w));
    let (least, most) = there.fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(a, b), q| (a.min(q), b.max(q)));
    let (least, most) = if least.x > most.x { (Vec2::ZERO, Vec2::new(w, h)) } else { (least - 6.0, most + 6.0) };
    let (size, center) = (most - least, (least + most) / 2.0);
    let fits = (rect.width() / size.x).min(rect.height() / size.y / tall);

    let m = &mut s.matching;
    if r.double_clicked() {
        (m.zoom, m.shift) = (1.0, [0.0; 2]);
    }
    if let Some(at) = r.hover_pos() {
        let new = (m.zoom * (ui.input(|i| i.smooth_scroll_delta().y) * 0.004).exp()).clamp(0.3, 40.0);
        let from = at - rect.center() - egui::Vec2::from(m.shift);
        m.shift = (egui::Vec2::from(m.shift) - from * (new / m.zoom - 1.0)).into();
        m.zoom = new;
    }
    if r.dragged_by(egui::PointerButton::Secondary) || r.dragged_by(egui::PointerButton::Middle) {
        m.shift = (egui::Vec2::from(m.shift) + r.drag_delta()).into();
    }
    let (scale, middle) = (fits * m.zoom, rect.center() + egui::Vec2::from(m.shift));
    let screen = |p: Vec2| middle + vec2(p.x - center.x, (p.y - center.y) * tall) * scale;
    let back = |at: Pos2| Vec2::new((at.x - middle.x) / scale, (at.y - middle.y) / scale / tall) + center;

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_gray(40));
    let whole = Rect::from_min_max(screen(Vec2::ZERO), screen(Vec2::new(w, h)));
    painter.image(id, whole, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    if s.edges {
        for f in (0..l.model.faces.len()).filter(|&f| looks_here(&p.view, &l.model.faces, f)) {
            outline(&painter, s, &p.view, f, screen, Color32::from_rgba_unmultiplied(0, 255, 255, 130));
        }
    }

    let file = |at: Pos2| filters.back(None, back(at), w);
    if kind != "links" {
        // What is below the mouse, also on the model.
        let below = r.hover_pos().map(&back).and_then(|q| l.checks.as_ref()?.1.hits.get(q.x.floor() as i32, q.y.floor() as i32));
        let clicked = r.clicked().then(|| r.interact_pointer_pos()).flatten().map(file);
        let there = |q: &Vec2| q.x >= 0.0 && q.y >= 0.0 && q.x < w && q.y < h;
        let color = clicked.filter(there).map(|q| p.image.get(q.x as usize, q.y as usize)).filter(|c| kind == "key" && c[3] > 0);
        s.pointing = below.map(|h| (h.face, h.on)).or(s.pointing);
        if let (Some(c), Some(n)) = (color, s.filter) {
            s.done();
            s.edit("key", |d| (0..3).try_for_each(|i| d.set_number(&path!["picture", k, "filters", n, "color", i], c[i].into())));
        }
        let glam = |p: egui::Vec2| Vec2::new(p.x, p.y);
        handles(
            ui,
            &painter,
            s,
            |p| screen(glam(p)),
            |at| {
                let p = back(at);
                vec2(p.x, p.y)
            },
        );
        return;
    }
    let far = distances(&l.model, k);
    let (mut gone, mut moved) = (None, None);
    for (i, link) in p.links.iter().enumerate() {
        let color = color_of(i);
        let drawn: Vec<Pos2> = link.at.iter().map(|&a| screen(filters.forth(None, a, w))).collect();
        let on = |on: &Vec2| p.view.place(l.model.faces[link.face].at(*on), link.face, *on).map(|q| screen(q.truncate()));
        let model: Vec<Option<Pos2>> = link.on.iter().map(on).collect();
        let line = drawn.len() == 2;
        if line {
            painter.line_segment([drawn[0], drawn[1]], Stroke::new(2.0, color));
            if let [Some(a), Some(b)] = model[..] {
                painter.line_segment([a, b], Stroke::new(1.0, color));
            }
        }
        for (e, (at, to)) in drawn.iter().zip(&model).enumerate() {
            // Where the model has it.
            if let Some(to) = to {
                painter.line_segment([*at, *to], Stroke::new(1.5, Color32::from_rgb(255, 60, 60)));
                painter.line_segment([*to - vec2(5.0, 5.0), *to + vec2(5.0, 5.0)], Stroke::new(1.5, color));
                painter.line_segment([*to - vec2(5.0, -5.0), *to + vec2(5.0, -5.0)], Stroke::new(1.5, color));
            }
            let off = far[i].filter(|_| e == 0).map_or(String::new(), |d| format!("  {d:.1}"));
            let (to, away) = mark(ui, &painter, *at, color, &format!("{}{off}", i + 1), (i, e));
            if let Some(to) = to {
                moved = Some((end_of(k, i, "at", line, e), file(to), format!("link {i} {e}")));
            }
            gone = gone.or(away.then_some(i));
        }
    }
    let pending: Vec<Pos2> = s.matching.at.iter().map(|&a| screen(filters.forth(None, a, w))).collect();
    for &at in &pending {
        painter.circle_stroke(at, 6.0, Stroke::new(2.0, PENDING));
    }
    let clicked = r.clicked().then(|| r.interact_pointer_pos()).flatten().map(file);
    if let Some(at) = clicked.filter(|_| s.matching.at.len() < if s.matching.lines { 2 } else { 1 }) {
        s.matching.at.push(at);
    } else if let (Some(at), Some(last)) = (clicked, s.matching.at.last_mut()) {
        // Clicked again: that was meant.
        *last = at;
    }
    if let Some((paths, to, what)) = moved {
        let to = [to.x, to.y].map(|v| f64::from((v * 10.0).round() / 10.0));
        s.edit(&what, |d| paths.iter().zip(to).try_for_each(|(p, v)| d.set_number(p, v)));
    }
    if let Some(n) = gone {
        remove(s, n);
    }
}

/// Whether one sees the outside of a face, or of a part of a bent one.
fn looks_here(view: &View, faces: &[Face], n: usize) -> bool {
    let f = &faces[n];
    let place = |on: Vec2| view.place(f.at(on), n, on).map(|p| p.truncate());
    f.triangles.iter().filter_map(|&[a, b, c]| Some([place(a)?, place(b)?, place(c)?])).any(|[a, b, c]| (c - a).perp_dot(b - a) > 1e-6)
}

fn on_model(ui: &mut Ui, s: &mut State) {
    let k = s.picture;
    let Some(Shown { r, fine, size }) = model(ui, s) else { return };
    let (Ok(view), Some(l)) = (s.orbit.view(size[0], size[1]), &s.loaded) else { return };
    let (rect, faces) = (r.rect, &l.model.faces);
    let painter = ui.painter_at(rect);
    let screen = |at: Vec2| rect.min + vec2(at.x, at.y) / fine;
    let place = |f: usize, on: Vec2| view.place(faces[f].at(on), f, on).map(|p| screen(p.truncate()));
    let seen: Vec<bool> = (0..faces.len()).map(|f| looks_here(&view, faces, f)).collect();
    if s.edges {
        for f in (0..faces.len()).filter(|&f| seen[f]) {
            outline(&painter, s, &view, f, screen, Color32::from_rgba_unmultiplied(0, 255, 255, 130));
        }
    }
    let hit = |at: Pos2| {
        let q = (at - rect.min) * fine;
        s.cache.hits.as_ref()?.get(q.x as i32, q.y as i32)
    };
    // The nearest corner of what one sees, or else just that place.
    let there = |at: Pos2| -> Option<(usize, Vec2)> {
        let own = hit(at).map(|h| h.face);
        let corners = (0..faces.len()).filter(|&f| seen[f]).flat_map(|f| faces[f].outline().iter().map(move |&on| (f, on)));
        let near = corners.filter_map(|(f, on)| Some((f, on, place(f, on)?.distance(at)))).filter(|c| c.2 < CATCH);
        // Of faces that share it the one below the mouse.
        let best = near.min_by(|a, b| a.2.total_cmp(&b.2).then((own != Some(a.0)).cmp(&(own != Some(b.0)))));
        best.map(|(f, on, _)| (f, on)).or(hit(at).map(|h| (h.face, h.on)))
    };
    let (mut gone, mut moved) = (None, None);
    for (i, link) in l.model.pictures[k].links.iter().enumerate() {
        let ends: Vec<Option<Pos2>> = link.on.iter().map(|&on| place(link.face, on)).collect();
        let color = if seen[link.face] { color_of(i) } else { color_of(i).gamma_multiply(0.35) };
        if let [Some(a), Some(b)] = ends[..] {
            painter.line_segment([a, b], Stroke::new(2.0, color));
        }
        for (e, at) in ends.iter().enumerate().filter_map(|(e, at)| Some((e, (*at)?))) {
            let (to, away) = mark(ui, &painter, at, color, &(i + 1).to_string(), (i, e));
            // A line stays on its face.
            if let Some((f, on)) = to.and_then(there).filter(|t| ends.len() == 1 || t.0 == link.face) {
                moved = Some((i, f, on / faces[f].size, ends.len() == 2, e));
            }
            gone = gone.or(away.then_some(i));
        }
    }
    let hover = r.hover_pos().filter(|_| !r.dragged()).and_then(there);
    if let Some(at) = hover.and_then(|(f, on)| place(f, on)) {
        painter.circle_stroke(at, 4.0, Stroke::new(1.5, PENDING));
    }
    for at in s.matching.on.iter().filter_map(|&(f, on)| place(f, on)) {
        painter.circle_stroke(at, 6.0, Stroke::new(2.0, PENDING));
    }
    let clicked = r.clicked().then(|| r.interact_pointer_pos()).flatten().and_then(there);
    let name = moved.as_ref().map(|m| faces[m.1].name.clone());
    if let Some(on) = clicked {
        let need = if s.matching.lines { 2 } else { 1 };
        if s.matching.on.len() < need {
            s.matching.on.push(on);
        } else if let Some(last) = s.matching.on.last_mut() {
            *last = on;
        }
    }
    if let (Some((i, _, on, line, e)), Some(name)) = (moved, name) {
        let paths = end_of(k, i, "on", line, e);
        s.edit(&format!("place {i} {e}"), |d| {
            d.set(&path!["picture", k, "links", i, "face"], name)?;
            paths.iter().zip([on.x, on.y]).try_for_each(|(p, v)| d.set_number(p, v.into()))
        });
    }
    if let Some(n) = gone {
        remove(s, n);
    }
}
