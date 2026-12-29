//! A filter is being edited: the picture beside the model, all other filters as they are, and what this one has to pull at.

use crate::knobs::handles;
use crate::paint::{self, color_of};
use crate::state::State;
use crate::ui::{Shown, model, outline};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use impure::edit::{Document, Step};
use impure::filter::{Chain, Filter, FilterSpec};
use impure::fit::{another_kind, fit, groups};
use impure::flood::{Colors, Start};
use impure::geometry::Face;
use impure::glam::Vec2;
use impure::image::{Image, Rgba};
use impure::judge::turned;
use impure::look::looks_here;
use impure::model::{Model, apart};
use impure::path;

/// So near to a corner of the model the mouse is taken to be on it.
const CATCH: f32 = 10.0;
const PENDING: Color32 = Color32::WHITE;
const FOLDED: Color32 = Color32::from_rgb(255, 60, 60);

pub fn show(ui: &mut Ui, s: &mut State, kind: &str) {
    // The faces may have changed as well.
    let faces = s.loaded.as_ref().map_or(0, |l| l.model.faces.len());
    if s.matching.picture != s.picture || s.matching.on.iter().any(|on| on.0 >= faces) {
        s.matching.forget();
        s.matching.picture = s.picture;
    }
    let points = kind == "anchors";
    ui.horizontal_wrapped(|ui| {
        if !header(ui, s, kind) {
            return;
        }
        match kind {
            "anchors" => tools(ui, s),
            "stretch" => {
                ui.weak("yellow: the line, pink: where it goes, orange: how far the picture gives way");
                let what = "The face large, with its neighbours: drag a joint there to where it belongs, and a stretch is made of it";
                if ui.button("On the unfolded face").on_hover_text(what).clicked() {
                    s.flat = true;
                }
            }
            "key" => drop(ui.weak("Click the colour in the picture that is to be see-through")),
            "flood" => begins(ui, s),
            "crop" | "cut" => drop(ui.weak("Drag its corners")),
            "trim" => drop(ui.weak("Drag its corners; double click on the line for another one, the right button takes one away")),
            "gradient" => drop(ui.weak("Drag its two ends; how bright it is there is on the left")),
            _ => drop(ui.weak("Its numbers are on the left")),
        }
    });
    if s.editing().as_deref() != Some(kind) {
        return;
    }
    if points {
        // Always there: nothing may move below the mouse between two clicks.
        ui.horizontal(|ui| status(ui, s));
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
        let enter = !s.closing && !ui.ctx().text_edit_focused() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        tie(s, enter);
    }
}

/// The flood that is being edited, and where in the file it is.
fn flood(s: &State) -> Option<(Vec<Step>, Colors, f32, Start)> {
    let (k, n) = (s.picture, s.filter?);
    let t = s.table.get("picture")?.get(k)?.get("filters")?.get(n)?.as_table()?.clone();
    match FilterSpec::try_from(t).ok()?.kind {
        Filter::Flood { color, near, from, .. } => Some((path!["picture", k, "filters", n].to_vec(), color, near, from)),
        _ => None,
    }
}

/// Where the filling begins.
fn begins(ui: &mut Ui, s: &mut State) {
    let Some((here, _, _, from)) = flood(s) else { return };
    let places = matches!(from, Start::Places(_));
    for (is, name, to) in [(false, "From outside", "\"outside\""), (true, "From where I click", "[]")] {
        if ui.selectable_label(places == is, name).clicked() && places != is {
            s.done();
            s.edit("flood from", |d| d.put(&here, "from", to.parse::<impure::edit::Value>()?));
        }
    }
    ui.weak(if places { "Click what is to go; the right button takes a place away" } else { "Click the colour that is to go" });
}

/// A click in the picture, at that place of its file and on that colour.
fn pour(s: &mut State, at: Vec2, c: Rgba) {
    let Some((here, color, near, from)) = flood(s) else { return };
    let list = |all: &[[f32; 3]]| format!("[{}]", all.iter().map(|c| format!("{c:?}")).collect::<Vec<_>>().join(", ").replace(".0", ""));
    let new = [c[0], c[1], c[2]].map(f32::from);
    let one = || list(&[new]).trim_matches(['[', ']']).to_string();
    let (color, from) = match from {
        // The first one says what colour it is.
        Start::Places(all) if !all.is_empty() => {
            let mut colors = match &color {
                Colors::One(c) => vec![*c],
                Colors::Several(all) => all.clone(),
            };
            let more = !color.has(c, near);
            colors.extend(more.then_some(new));
            (more.then(|| list(&colors)), Some(all))
        }
        Start::Places(all) => (Some(format!("[{}]", one())), Some(all)),
        Start::From(_) => (Some(format!("[{}]", one())), None),
    };
    s.done();
    s.edit("flood", |d| {
        if let Some(c) = color {
            d.put(&here, "color", c.parse::<impure::edit::Value>()?)?;
        }
        match from {
            Some(mut all) => {
                all.push([at.x, at.y]);
                put_places(d, &here, &all)
            }
            None => Ok(()),
        }
    });
}

fn put_places(d: &mut Document, here: &[Step], all: &[[f32; 2]]) -> impure::Result<()> {
    let round = |v: f32| (v * 10.0).round() / 10.0;
    let text: Vec<String> = all.iter().map(|p| format!("[{}, {}]", round(p[0]), round(p[1]))).collect();
    d.put(here, "from", format!("[{}]", text.join(", ")).parse::<impure::edit::Value>()?)
}

/// The way back, and what this is. Whether one stays.
pub fn header(ui: &mut Ui, s: &mut State, kind: &str) -> bool {
    if ui.button("< Back").on_hover_text("To the whole model (Esc)").clicked() {
        s.leave();
        return false;
    }
    let name = s.loaded.as_ref().and_then(|l| l.model.pictures.get(s.picture)).map_or("", |p| p.name.as_str());
    ui.strong(format!("{name}: {}", if kind == "anchors" { "anchors" } else { kind }));
    ui.separator();
    true
}

fn tools(ui: &mut Ui, s: &mut State) {
    let k = s.picture;
    for (lines, name) in [(false, "Points"), (true, "Lines")] {
        if ui.selectable_label(s.matching.lines == lines, name).clicked() {
            s.matching.lines = lines;
            s.matching.forget();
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
        ui.separator();
        let mut kind = !s.matching.same_kind;
        let what =
            "Whether it floats flat or is drawn in perspective: changed only if another kind is clearly better, and the points can tell";
        if ui.checkbox(&mut kind, "kind of projection").on_hover_text(what).changed() {
            s.matching.same_kind = !kind;
        }
    });
    let Some(p) = s.loaded.as_ref().and_then(|l| l.model.pictures.get(k)) else { return };
    let (anchors, size) = (p.anchors.len(), [p.image.w, p.image.h]);
    let what = "Moves the whole picture so that all points are as near to each other as can be, by changing these numbers";
    let button = egui::Button::new(format!("Put it in place ({})", chosen.join(", ")));
    if ui.add_enabled(anchors > 0 && !chosen.is_empty(), button).on_hover_text(what).clicked() {
        let knobs: Vec<Vec<Step>> = all.iter().filter(|g| chosen.contains(&g.name)).flat_map(|g| g.knobs.iter().cloned()).collect();
        match fit(&s.table, k, &knobs, size) {
            Ok(f) if let Some(other) = (!s.matching.same_kind).then(|| another_kind(&s.table, k, size, f.after)).flatten() => {
                s.done();
                s.edit("kind", |d| d.set(&path!["picture", k, "projection"], other.projection.parse::<impure::edit::Value>()?));
                // Other numbers now.
                s.matching.knobs = None;
                if s.note.is_none() {
                    let (name, now) = (other.name, other.after);
                    s.note = Some(format!("Now a {name}: {now:.1} pixels apart. As it was drawn before, {:.1} at best", f.after));
                }
            }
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
    let there = filters.iter().position(|f| f.get("kind").and_then(|k| k.as_str()) == Some("anchors"));
    let off = there.is_some_and(|n| filters[n].get("off").and_then(|o| o.as_bool()).unwrap_or(false));
    let mut on = there.is_some() && !off;
    let what = "Bends the picture until all points meet. Put it in place first: what is left then is what it has in the wrong place. The same as the \
                filter being on";
    if ui.checkbox(&mut on, "Bend it to the points").on_hover_text(what).changed() {
        s.done();
        s.edit("stretch to anchors", |d| match there {
            Some(n) => d.put(&path!["picture", k, "filters", n], "off", !on),
            None => d.add_filter(k, "{ kind = \"anchors\", reach = 0 }").map(|_| ()),
        });
    }
}

/// The anchor that is not finished yet, and how well the others fit.
fn status(ui: &mut Ui, s: &mut State) {
    drawing(ui, s);
    let k = s.picture;
    let Some(l) = &mut s.loaded else { return };
    let folds = l.folds(k);
    let folded = folds.most.as_ref().map(|(_, by)| (folds.share, by.iter().map(|n| (n + 1).to_string()).collect::<Vec<_>>().join(" and ")));
    let turned = turned(&l.model, k);
    if let Some(&n) = turned.first() {
        let what = "Its places were clicked in the other order in the picture than on the model. How far apart they are does not show it, as of a \
                    line only what is beside it counts";
        ui.colored_label(FOLDED, format!("Number {} runs the other way round", n + 1)).on_hover_text(what);
        if ui.button("Turn it round").on_hover_text(what).clicked() {
            s.done();
            s.edit("turn anchor", |d| d.turn_anchor(k, n));
            return;
        }
        ui.separator();
    }
    if let Some((share, by)) = folded {
        let what = "Where it is red anchors that are close to each other pull in different ways, so that the picture is folded over or squeezed to \
                    nothing. One of them is wrong, or there are too many";
        ui.colored_label(FOLDED, format!("folded {:.1} %, most by {by}", (share * 100.0).max(0.1))).on_hover_text(what);
        ui.separator();
    }
    let Some(l) = &s.loaded else { return };
    // Without the help of the filter.
    let far: Vec<(usize, f32)> = distances(&l.model, s.picture).into_iter().enumerate().filter_map(|(i, d)| Some((i, d?))).collect();
    if let Some(worst) = far.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
        let mean = far.iter().map(|f| f.1).sum::<f32>() / far.len() as f32;
        ui.label(format!("{} anchors, {mean:.1} pixels apart, number {} most: {:.1}", far.len(), worst.0 + 1, worst.1));
    } else if s.matching.on.len() + s.matching.at.len() == 0 {
        ui.colored_label(PENDING, "Click a place in the picture, and the same place on the model");
    }
}

fn drawing(ui: &mut Ui, s: &mut State) {
    let m = &s.matching;
    let (on, at, least) = (m.on.len(), m.at.len(), least(s));
    if on + at == 0 {
        return;
    }
    ui.colored_label(PENDING, format!("picture: {at}, model: {on}"));
    if m.lines {
        let what = "As many places as one likes, but the same number on both sides, in the same order (Enter)";
        if ui.add_enabled(on == at && on >= least, egui::Button::new("End the line")).on_hover_text(what).clicked() {
            tie(s, true);
            return;
        }
    }
    let what = "For a place that is right already: what the model has there now stays there, whatever else is moved. Only the places on the \
                model have to be clicked";
    if ui.add_enabled(on > at && on >= least, egui::Button::new("Keep it as it is")).on_hover_text(what).clicked() {
        keep(s);
        return;
    }
    if ui.small_button("Forget it").clicked() {
        s.matching.forget();
    }
    ui.separator();
}

/// How far apart the ends of each anchor are, in pixels.
fn distances(m: &Model, k: usize) -> Vec<Option<f32>> {
    let ends = m.pictures[k].ends(&m.faces);
    ends.into_iter().map(|e| e.map(|(d, m)| apart(&d, &m).iter().map(|v| v.length()).fold(0.0, f32::max))).collect()
}

/// When both sides are complete they become an anchor: a point at once, a line when one says that it ends here.
fn tie(s: &mut State, finish: bool) {
    let m = &s.matching;
    if m.on.len() != m.at.len() || m.at.len() < least(s) || m.lines && !finish {
        return;
    }
    let Some(l) = &s.loaded else { return };
    let faces = &l.model.faces;
    let Some(runs) = runs(faces, &m.on) else { return };
    let text = |p: &[Vec2], round: f32| {
        let one = |p: &Vec2| format!("[{}, {}]", (p.x * round).round() / round, (p.y * round).round() / round);
        if let [p] = p { one(p) } else { format!("[{}]", p.iter().map(one).collect::<Vec<_>>().join(", ")) }
    };
    let anchor = |r: &Run| {
        let on: Vec<Vec2> = r.on.iter().map(|p| *p / faces[r.face].size).collect();
        format!("{{ face = {:?}, on = {}, at = {} }}", faces[r.face].name, text(&on, 1e4), text(&m.at[r.from..][..on.len()], 10.0))
    };
    let anchors: Vec<String> = runs.iter().map(anchor).collect();
    let k = s.picture;
    s.done();
    s.edit("anchor", |d| anchors.iter().try_for_each(|l| d.add_anchor(k, l).map(|_| ())));
    s.matching.forget();
}

/// So many places an anchor needs.
fn least(s: &State) -> usize {
    if s.matching.lines { 2 } else { 1 }
}

/// What the rest of the places on the model have there now becomes their side in the picture, so that they stay as they are.
fn keep(s: &mut State) {
    let Some(l) = &s.loaded else { return };
    let (p, faces) = (&l.model.pictures[s.picture], &l.model.faces);
    let now = |&(f, on): &(usize, Vec2)| Some(p.filters.back(None, p.place(faces, f, on)?.truncate(), p.image.w as f32));
    match s.matching.on.iter().skip(s.matching.at.len()).map(now).collect::<Option<Vec<_>>>() {
        Some(rest) => {
            s.matching.at.extend(rest);
            tie(s, true);
        }
        None => s.note = Some("One of these places is not in the picture.".into()),
    }
}

/// A piece of a line that is on one face, and which of its places is the first.
struct Run {
    face: usize,
    from: usize,
    on: Vec<Vec2>,
}

/// The same place on another face, if it is a corner of that one as well.
fn same_place(faces: &[Face], (f, on): (usize, Vec2), face: usize) -> Option<Vec2> {
    if f == face {
        return Some(on);
    }
    let place = faces[f].at(on);
    faces[face].outline().iter().copied().find(|&q| faces[face].at(q).distance(place) < 1e-4)
}

/// An anchor is on one face, so a line that goes on over a corner to another one becomes several. As few as can be. None if two places that
/// follow each other are on no face together.
fn runs(faces: &[Face], on: &[(usize, Vec2)]) -> Option<Vec<Run>> {
    let mut out: Vec<Run> = Vec::new();
    let mut from = 0;
    while out.is_empty() || from + 1 < on.len() {
        // Of those that go equally far the one that was clicked.
        let first = [on.get(from)?.0, on.get(from + 1).unwrap_or(&on[from]).0];
        let mut best: Option<Run> = None;
        for face in first.into_iter().chain(0..faces.len()) {
            let run: Vec<Vec2> = on[from..].iter().map_while(|&p| same_place(faces, p, face)).collect();
            if best.as_ref().is_none_or(|b| b.on.len() < run.len()) {
                best = Some(Run { face, from, on: run });
            }
        }
        let best = best.filter(|b| b.on.len() > 1 || on.len() == 1)?;
        from += best.on.len() - 1;
        out.push(best);
    }
    Some(out)
}

/// Another place in the picture.
fn click_picture(s: &mut State, at: Vec2) {
    let m = &mut s.matching;
    // Clicked again: that was meant.
    if !m.lines {
        m.at.clear();
    }
    // Two clicks at one place are no piece of a line.
    if m.at.last().is_none_or(|l| l.distance(at) > 0.1) {
        m.at.push(at);
    }
}

/// And on the model.
fn click_model(s: &mut State, on: (usize, Vec2)) {
    let Some(l) = &s.loaded else { return };
    let faces = &l.model.faces;
    let m = &mut s.matching;
    if !m.lines {
        m.on.clear();
    }
    let place = |(f, on): (usize, Vec2)| faces[f].at(on);
    if m.on.last().is_some_and(|&l| place(l).distance(place(on)) < 1e-3 * faces[on.0].size.max_element()) {
        return;
    }
    m.on.push(on);
    if runs(faces, &m.on).is_none() {
        m.on.pop();
        s.note = Some("No face has both this place and the one before it. A line goes on to another face over a corner of both.".into());
    }
}

/// What was done to a [`mark`].
struct Marked {
    to: Option<Pos2>,
    clicked: bool,
    away: bool,
}

/// Something round with a number to pull at.
fn mark(ui: &Ui, painter: &Painter, at: Pos2, color: Color32, name: &str, id: (usize, usize)) -> Marked {
    let r = ui.interact(Rect::from_center_size(at, vec2(16.0, 16.0)), ui.scope_id().with(("anchor", id)), Sense::click_and_drag());
    let wide = if r.hovered() || r.dragged() { 7.0 } else { 5.0 };
    painter.circle_stroke(at, wide, Stroke::new(3.5, Color32::BLACK));
    painter.circle_stroke(at, wide, Stroke::new(2.0, color));
    painter.circle_filled(at, 1.5, color);
    painter.text(at + vec2(8.0, -8.0), Align2::LEFT_BOTTOM, name, FontId::proportional(13.0), color);
    let to = r.dragged_by(egui::PointerButton::Primary).then(|| r.interact_pointer_pos()).flatten();
    Marked { to, clicked: r.clicked(), away: r.secondary_clicked() }
}

/// One of its places, and with the last two the anchor.
fn remove(s: &mut State, (n, end): (usize, usize)) {
    let k = s.picture;
    s.done();
    s.edit("remove anchor", |d| d.remove_anchor_end(k, n, end));
}

/// All ends of anchors that are at the same place as this one, on the model and in the picture: they stay together when one is moved.
fn together(m: &Model, k: usize, anchor: usize, end: usize) -> Vec<(usize, usize)> {
    let anchors = &m.pictures[k].anchors;
    let of = |i: usize, e: usize| (anchors[i].at[e], m.faces[anchors[i].face].at(anchors[i].on[e]));
    let (at, place) = of(anchor, end);
    let same = |&(i, e): &(usize, usize)| (i, e) == (anchor, end) || of(i, e).0.distance(at) < 0.05 && of(i, e).1.distance(place) < 1e-3;
    (0..anchors.len()).flat_map(|i| (0..anchors[i].at.len()).map(move |e| (i, e))).filter(same).collect()
}

/// The numbers of one end of an anchor: `end` of a line, or the only one.
fn end_of(k: usize, anchor: usize, key: &str, line: bool, end: usize) -> [Vec<Step>; 2] {
    [0, 1].map(|xy| {
        let mut path = path!["picture", k, "anchors", anchor, key].to_vec();
        if line {
            path.push(end.into());
        }
        path.push(xy.into());
        path
    })
}

/// A line through all of these that are to be seen.
fn through(painter: &Painter, places: &[Option<Pos2>], stroke: Stroke) {
    for p in places.windows(2) {
        if let [Some(a), Some(b)] = *p {
            painter.line_segment([a, b], stroke);
        }
    }
}

/// What was clicked so far, to be moved and taken away as well. Which one was moved where to, was clicked, or is to go.
fn pending(ui: &Ui, painter: &Painter, places: &[Option<Pos2>]) -> (Option<(usize, Pos2)>, Option<usize>, Option<usize>) {
    through(painter, places, Stroke::new(2.0, PENDING));
    let (mut moved, mut clicked, mut gone) = (None, None, None);
    for (i, at) in places.iter().enumerate().filter_map(|(i, at)| Some((i, (*at)?))) {
        let m = mark(ui, painter, at, PENDING, &(i + 1).to_string(), (usize::MAX, i));
        moved = moved.or(m.to.map(|to| (i, to)));
        clicked = clicked.or(m.clicked.then_some(i));
        gone = gone.or(m.away.then_some(i));
    }
    (moved, clicked, gone)
}

/// Where the picture lies on the screen, to be moved and made larger with the mouse.
pub struct Laid {
    middle: Pos2,
    /// Of what there is of it.
    center: Vec2,
    pub scale: f32,
    tall: f32,
}

impl Laid {
    /// `on`: only this part of it is to fill the room to begin with, from its upper left corner to its lower right one; then a double click
    /// does not bring it back there, as that may be two dabs with a brush.
    pub fn new(
        ui: &Ui,
        r: &egui::Response,
        m: &mut crate::state::Matching,
        image: &Image,
        filters: &Chain,
        tall: f32,
        on: Option<[Vec2; 2]>,
    ) -> Laid {
        let (rect, w, h) = (r.rect, image.w as f32, image.h as f32);
        // What there is of it, with a little around.
        let there = (0..image.px.len()).filter(|&i| image.px[i][3] > 0).map(|i| Vec2::new((i % image.w) as f32, (i / image.w) as f32));
        let there = there.map(|q| filters.forth(None, q + 0.5, w));
        let (least, most) = there.fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(a, b), q| (a.min(q), b.max(q)));
        let (least, most) = if least.x > most.x { (Vec2::ZERO, Vec2::new(w, h)) } else { (least - 6.0, most + 6.0) };
        let [least, most] = on.unwrap_or([least, most]);
        let (size, center) = ((most - least).max(Vec2::ONE), (least + most) / 2.0);
        let fits = (rect.width() / size.x).min(rect.height() / size.y / tall);
        if on.is_none() && r.double_clicked() {
            (m.zoom, m.shift) = (1.0, [0.0; 2]);
        }
        if let Some(at) = r.hover_pos() {
            let new = (m.zoom * (ui.input(|i| i.smooth_scroll_delta().y) * 0.004).exp()).clamp(0.1, 40.0);
            let from = at - rect.center() - egui::Vec2::from(m.shift);
            m.shift = (egui::Vec2::from(m.shift) - from * (new / m.zoom - 1.0)).into();
            m.zoom = new;
        }
        if r.dragged_by(egui::PointerButton::Secondary) || r.dragged_by(egui::PointerButton::Middle) {
            m.shift = (egui::Vec2::from(m.shift) + r.drag_delta()).into();
        }
        Laid { middle: rect.center() + egui::Vec2::from(m.shift), center, scale: fits * m.zoom, tall }
    }

    pub fn screen(&self, p: Vec2) -> Pos2 {
        self.middle + vec2(p.x - self.center.x, (p.y - self.center.y) * self.tall) * self.scale
    }

    pub fn back(&self, at: Pos2) -> Vec2 {
        Vec2::new((at.x - self.middle.x) / self.scale, (at.y - self.middle.y) / self.scale / self.tall) + self.center
    }
}

fn picture(ui: &mut Ui, s: &mut State, kind: &str) {
    let k = s.picture;
    let Some(id) = (if kind == "anchors" { paint::still(ui.ctx(), s) } else { paint::matched(ui.ctx(), s) }) else { return };
    let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let Some(l) = &s.loaded else { return };
    let (p, tall) = (&l.model.pictures[k], l.model.tall);
    let (w, h) = (p.image.w as f32, p.image.h as f32);
    let filters = if kind == "anchors" { p.filters.without_anchors() } else { p.filters.clone() };
    let v = Laid::new(ui, &r, &mut s.matching, &p.image, &filters, tall, None);
    let (screen, back) = (|p: Vec2| v.screen(p), |at: Pos2| v.back(at));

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
    if kind != "anchors" {
        // What is below the mouse, also on the model.
        let below = r.hover_pos().map(&back).and_then(|q| l.checks.as_ref()?.1.hits.get(q.x.floor() as i32, q.y.floor() as i32));
        let clicked = r.clicked().then(|| r.interact_pointer_pos()).flatten().map(file);
        let there = |q: &Vec2| q.x >= 0.0 && q.y >= 0.0 && q.x < w && q.y < h;
        let color = clicked
            .filter(there)
            .and_then(|q| Some(p.sheet(s.play.frame)?.get(q.x as usize, q.y as usize)))
            .filter(|c| matches!(kind, "key" | "flood") && c[3] > 0);
        let places: Vec<Pos2> = match flood(s) {
            Some((.., Start::Places(all))) => all.iter().map(|&p| screen(filters.forth(None, p.into(), w))).collect(),
            _ => Vec::new(),
        };
        for at in &places {
            painter.circle_filled(*at, 5.0, Color32::from_rgb(255, 220, 60));
            painter.circle_stroke(*at, 5.0, Stroke::new(1.0, Color32::BLACK));
        }
        s.pointing = below.map(|h| (h.face, h.on)).or(s.pointing);
        let away = r.secondary_clicked().then(|| r.interact_pointer_pos()).flatten();
        let away = away.and_then(|at| places.iter().position(|p| p.distance(at) < 8.0));
        if let (Some(n), Some((here, _, _, Start::Places(mut all)))) = (away, flood(s)) {
            all.remove(n);
            s.done();
            s.edit("flood", |d| put_places(d, &here, &all));
            return;
        }
        if kind == "flood" {
            if let Some((at, c)) = clicked.zip(color) {
                pour(s, at, c);
                return;
            }
        } else if let (Some(c), Some(n)) = (color, s.filter) {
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
    for &(.., at) in l.folds.iter().filter(|f| f.0 == k).flat_map(|f| &f.1.places) {
        painter.circle_filled(screen(filters.forth(None, at, w)), 2.5, FOLDED.gamma_multiply(0.6));
    }
    let far = distances(&l.model, k);
    let (mut gone, mut moved, mut clicked) = (None, None, None);
    for (i, anchor) in p.anchors.iter().enumerate() {
        let color = color_of(i);
        let drawn: Vec<Pos2> = anchor.at.iter().map(|&a| screen(filters.forth(None, a, w))).collect();
        let on = |on: &Vec2| p.view.place(l.model.faces[anchor.face].at(*on), anchor.face, *on).map(|q| screen(q.truncate()));
        let model: Vec<Option<Pos2>> = anchor.on.iter().map(on).collect();
        through(&painter, &drawn.iter().copied().map(Some).collect::<Vec<_>>(), Stroke::new(2.0, color));
        through(&painter, &model, Stroke::new(1.0, color));
        for (e, (at, to)) in drawn.iter().zip(&model).enumerate() {
            // Where the model has it.
            if let Some(to) = to {
                painter.line_segment([*at, *to], Stroke::new(1.5, Color32::from_rgb(255, 60, 60)));
                painter.line_segment([*to - vec2(5.0, 5.0), *to + vec2(5.0, 5.0)], Stroke::new(1.5, color));
                painter.line_segment([*to - vec2(5.0, -5.0), *to + vec2(5.0, -5.0)], Stroke::new(1.5, color));
            }
            // The number once, or a line with many corners is hidden by them.
            let name = far[i].map_or(format!("{}", i + 1), |d| format!("{}  {d:.1}", i + 1));
            let m = mark(ui, &painter, *at, color, if e == 0 { &name } else { "" }, (i, e));
            if let Some(to) = m.to {
                let all = together(&l.model, k, i, e).into_iter();
                let paths: Vec<_> = all.map(|(i, e)| end_of(k, i, "at", p.anchors[i].at.len() > 1, e)).collect();
                moved = Some((paths, file(to), format!("anchor {i} {e}")));
            }
            // Another anchor may begin where this one is.
            clicked = clicked.or(m.clicked.then(|| anchor.at[e]));
            gone = gone.or(m.away.then_some((i, e)));
        }
    }
    let places: Vec<Option<Pos2>> = s.matching.at.iter().map(|&a| Some(screen(filters.forth(None, a, w)))).collect();
    let (shifted, again, away) = pending(ui, &painter, &places);
    let shifted = shifted.map(|(n, to)| (n, file(to)));
    let clicked = again.map(|n| s.matching.at[n]).or(clicked).or(r.clicked().then(|| r.interact_pointer_pos()).flatten().map(file));
    if let Some((n, to)) = shifted {
        s.matching.at[n] = to;
    } else if let Some(n) = away {
        s.matching.at.remove(n);
    } else if let Some(at) = clicked {
        click_picture(s, at);
    }
    if let Some((all, to, what)) = moved {
        let to = [to.x, to.y].map(|v| f64::from((v * 10.0).round() / 10.0));
        s.edit(&what, |d| all.iter().flat_map(|paths| paths.iter().zip(to)).try_for_each(|(p, v)| d.set_number(p, v)));
    }
    if let Some(n) = gone {
        remove(s, n);
    }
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
    for &(f, on, _) in l.folds.iter().filter(|f| f.0 == k).flat_map(|f| &f.1.places).filter(|p| seen[p.0]) {
        if let Some(at) = place(f, on) {
            painter.circle_filled(at, 2.5, FOLDED.gamma_multiply(0.6));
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
    let (mut gone, mut moved, mut clicked) = (None, None, None);
    for (i, anchor) in l.model.pictures[k].anchors.iter().enumerate() {
        let ends: Vec<Option<Pos2>> = anchor.on.iter().map(|&on| place(anchor.face, on)).collect();
        let color = if seen[anchor.face] { color_of(i) } else { color_of(i).gamma_multiply(0.35) };
        through(&painter, &ends, Stroke::new(2.0, color));
        for (e, at) in ends.iter().enumerate().filter_map(|(e, at)| Some((e, (*at)?))) {
            let m = mark(ui, &painter, at, color, &if e == 0 { (i + 1).to_string() } else { String::new() }, (i, e));
            if let Some(to) = m.to.and_then(there) {
                // A line stays on its face, and with it all that is tied to the same place.
                let anchors = &l.model.pictures[k].anchors;
                let one = |(i, e): (usize, usize)| {
                    let line = anchors[i].on.len() > 1;
                    let (f, on) = if line { (anchors[i].face, same_place(faces, to, anchors[i].face)?) } else { to };
                    Some((i, faces[f].name.clone(), on / faces[f].size, line, e))
                };
                let all: Option<Vec<_>> = together(&l.model, k, i, e).into_iter().map(one).collect();
                moved = all.map(|all| (all, format!("place {i} {e}")));
            }
            clicked = clicked.or(m.clicked.then(|| (anchor.face, anchor.on[e])));
            gone = gone.or(m.away.then_some((i, e)));
        }
    }
    let hover = r.hover_pos().filter(|_| !r.dragged()).and_then(there);
    if let Some(at) = hover.and_then(|(f, on)| place(f, on)) {
        painter.circle_stroke(at, 4.0, Stroke::new(1.5, PENDING));
    }
    let places: Vec<Option<Pos2>> = s.matching.on.iter().map(|&(f, on)| place(f, on)).collect();
    let (shifted, again, away) = pending(ui, &painter, &places);
    let clicked = again.map(|n| s.matching.on[n]).or(clicked).or(r.clicked().then(|| r.interact_pointer_pos()).flatten().and_then(there));
    // Only to where the line still holds together, also without one of them.
    let changed = match (shifted.and_then(|(n, to)| Some((n, there(to)?))), away) {
        (Some((n, to)), _) => Some(s.matching.on.iter().enumerate().map(|(i, &on)| if i == n { to } else { on }).collect::<Vec<_>>()),
        (_, Some(n)) => Some(s.matching.on.iter().enumerate().filter(|(i, _)| *i != n).map(|(_, &on)| on).collect()),
        _ => None,
    };
    if let Some(on) = changed {
        if on.is_empty() || runs(faces, &on).is_some() {
            s.matching.on = on;
        }
    } else if let Some(on) = clicked {
        click_model(s, on);
    }
    if let Some((all, what)) = moved {
        s.edit(&what, |d| {
            all.into_iter().try_for_each(|(i, face, on, line, e)| {
                d.set(&path!["picture", k, "anchors", i, "face"], face)?;
                end_of(k, i, "on", line, e).iter().zip([on.x, on.y]).try_for_each(|(p, v)| d.set_number(p, v.into()))
            })
        });
    }
    if let Some(n) = gone {
        remove(s, n);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use impure::image::Image;

    #[test]
    fn a_line_over_a_corner_becomes_one_for_each_face() {
        let text =
            "[[part]]\nshape = { kind = \"block\", size = [1, 1, 1] }\n[[picture]]\nfile = \"a.png\"\nprojection = { kind = \"face\" }\n";
        let m = Model::new(impure_spec(text), |_| Ok(Image::new(8, 8, [9; 4]))).unwrap();
        let face = |n: &str| m.faces.iter().position(|f| f.name == n).unwrap();
        let (front, right) = (face("front"), face("right"));
        let at = |f: usize, x: f32, y: f32| (f, Vec2::new(x, y));
        let of = |on: &[(usize, Vec2)]| runs(&m.faces, on).map(|r| r.iter().map(|r| (r.face, r.from, r.on.len())).collect::<Vec<_>>());

        assert_eq!(of(&[at(front, 0.2, 0.2)]), Some(vec![(front, 0, 1)]));
        assert_eq!(of(&[at(front, 0.2, 0.2), at(front, 0.5, 0.2), at(front, 0.5, 0.7)]), Some(vec![(front, 0, 3)]));
        // The upper right corner of the front is the upper left one of the side. It is an end of both.
        let over = [at(front, 0.2, 0.2), at(front, 1.0, 0.0), at(right, 0.5, 0.5), at(right, 0.5, 0.9)];
        assert_eq!(of(&over), Some(vec![(front, 0, 2), (right, 1, 3)]));
        assert_eq!(runs(&m.faces, &over).unwrap()[1].on[0], Vec2::ZERO);
        // Clicked as the corner of the other face it is still one line on the front.
        assert_eq!(of(&[at(right, 0.0, 0.0), at(front, 0.5, 0.5)]), Some(vec![(front, 0, 2)]));
        assert_eq!(of(&[at(front, 0.2, 0.2), at(right, 0.5, 0.5)]), None);
    }

    fn impure_spec(text: &str) -> impure::model::Spec {
        toml::from_str(text).unwrap()
    }
}
