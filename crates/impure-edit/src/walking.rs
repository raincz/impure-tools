//! Standing in an impure as in the game it is for: going on by the movements of the file, over a floor without end, holding any moment of
//! them, and looking around where no game ever stands.

use crate::ground::Look;
use crate::paint::{self, color_of};
use crate::state::{Object, State};
use eframe::egui::{self, Color32, ComboBox, Key, Rect, Sense, Slider, Ui, pos2, vec2};
use impure::glam::{Quat, Vec3, vec3};
use impure::object::{Movement, Show, Way, angles, steps, ways};

/// What one does, the word files usually have for it, and the keys.
const DOES: [(&str, &str, [Key; 2]); 6] = [
    ("Ahead", "ahead", [Key::W, Key::ArrowUp]),
    ("Back", "back", [Key::S, Key::ArrowDown]),
    ("To the left", "left", [Key::A, Key::A]),
    ("To the right", "right", [Key::D, Key::D]),
    ("Turn left", "turn-left", [Key::Q, Key::ArrowLeft]),
    ("Turn right", "turn-right", [Key::E, Key::ArrowRight]),
];
/// Which of them each is in a mirror.
const OTHER: [usize; 6] = [0, 1, 3, 2, 5, 4];

/// How far one is from where the eye belongs, on purpose. Degrees to the right and up, and the rest in units of the model.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Off {
    pub turned: f32,
    pub up: f32,
    pub ahead: f32,
    pub aside: f32,
    pub higher: f32,
}

/// Where the eye belongs: on its spot, and which way it looks there, in degrees to the left.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Eye {
    at: Vec3,
    yaw: f32,
    /// The file says it: the textures are made for it.
    said: bool,
}

/// All that decides what one sees, but for the file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    pub look: Look,
    pub over: bool,
    /// The number of the movement among the words of the file.
    word: usize,
    pub part: f32,
    /// So far one sees.
    pub far: f32,
}

pub struct Walk {
    pub on: bool,
    /// How the spot one is on lies from where one began. Never turned over by itself.
    spot: Way,
    /// Whether all of the object is, on this spot. That and the spot are what a game keeps.
    over: bool,
    pub off: Off,
    /// The movement that is chosen, by the word for what one sees, and how much of it is done: 0 if one stands.
    word: String,
    part: f32,
    /// It goes on by itself.
    pub plays: bool,
    /// How long a movement takes.
    seconds: f32,
    /// What was pressed meanwhile.
    next: Option<usize>,
    /// Another word than the usual one for something one [does](DOES); an empty one is none.
    tied: [Option<String>; 6],
    shows_keys: bool,
    /// What was seen last.
    before: Option<Seen>,
    /// How many seconds it took to draw a pixel.
    pub took: f32,
}

impl Default for Walk {
    fn default() -> Walk {
        Walk {
            on: false,
            spot: Way::HERE,
            over: false,
            off: Off::default(),
            word: String::new(),
            part: 0.0,
            plays: false,
            seconds: 0.6,
            next: None,
            tied: Default::default(),
            shows_keys: false,
            before: None,
            took: 0.0,
        }
    }
}

impl Walk {
    /// All of it as it lies on this spot.
    fn shown(&self, shows: &[Show]) -> Vec<Show> {
        shows.iter().map(|s| if self.over { s.mirrored() } else { s.clone() }).collect()
    }

    /// The word for what one does, if the file has one.
    fn word_of(&self, shows: &[Show], does: usize) -> Option<String> {
        let word = self.tied[does].as_deref().unwrap_or(DOES[does].1);
        steps(shows).contains(&word).then(|| word.into())
    }

    /// The word of the file for the chosen movement: on a spot that is turned over it is that for the other side.
    pub fn said(&self, shows: &[Show]) -> String {
        let is = |k: &usize| self.word_of(shows, *k).as_ref() == Some(&self.word);
        let other = (0..6).find(is).filter(|_| self.over).and_then(|k| self.word_of(shows, OTHER[k]));
        other.unwrap_or_else(|| self.word.clone())
    }

    /// Where the chosen movement leads, by what the file says about it: there the next spot lies as this one does here. Nowhere if what is
    /// there only goes over into something else.
    fn leads(&self, shows: &[Show]) -> Way {
        ways(&self.shown(shows), &self.said(shows)).first().map_or(Way::HERE, |w| w.1)
    }

    /// Something is to be done. If it is under way or held, it goes on from there, and anything else has to wait or begins anew.
    fn press(&mut self, shows: &[Show], does: usize) {
        let Some(word) = self.word_of(shows, does) else { return };
        if self.plays {
            self.next = Some(does);
            return;
        }
        if word != self.word || self.part >= 1.0 {
            if self.part >= 1.0 {
                self.arrive(shows);
            }
            self.part = 0.0;
        }
        (self.word, self.plays) = (word, true);
    }

    /// It is done: one stands on the next spot, and all begins anew.
    fn arrive(&mut self, shows: &[Show]) {
        let way = self.leads(shows);
        self.over ^= way.mirror;
        let spot = Way { mirror: false, ..way }.then(self.spot);
        // Many small mistakes would become a large one.
        let round = |v: f32| (v * 1e4).round() / 1e4;
        self.spot = Way { turn: round(level(spot.turn)), at: spot.at.to_array().map(round).into(), mirror: false };
        self.part = 0.0;
    }

    /// So much later. `held`: what one still holds a key for.
    fn advance(&mut self, shows: &[Show], seconds: f32, held: Option<usize>) {
        if !self.plays {
            return;
        }
        self.part += seconds / self.seconds;
        while self.part >= 1.0 {
            let more = self.part - 1.0;
            self.arrive(shows);
            let next = self.next.take().or(held).and_then(|k| self.word_of(shows, k));
            let Some(word) = next else {
                self.plays = false;
                return;
            };
            // Without a jump into the next one, but never past all of it.
            (self.word, self.part) = (word, more.min(0.9));
        }
    }

    /// The word may be gone from the file, or there was none yet.
    fn check(&mut self, shows: &[Show]) {
        let words = steps(shows);
        if !words.contains(&self.word.as_str()) {
            let usual = (0..6).find_map(|k| self.word_of(shows, k));
            self.word = usual.or(words.first().map(|w| w.to_string())).unwrap_or_default();
            (self.part, self.plays, self.next) = (0.0, false, None);
        }
    }

    /// `eye`: where it belongs, as long as nothing is turned over.
    fn seen(&self, shows: &[Show], eye: Eye) -> Seen {
        let way = self.leads(shows);
        let part = self.part.clamp(0.0, 1.0);
        let (from, to) = (eye.on(self.over), eye.on(self.over != way.mirror));
        let (now, off) = (along(way, part), self.off);
        let yaw = from.yaw + level(to.yaw - from.yaw) * part;
        let aside = Quat::from_rotation_y(yaw.to_radians()) * vec3(off.aside, off.higher, -off.ahead);
        let look = Look { eye: now.place(from.at.lerp(to.at, part) + aside), yaw: now.turn + yaw - off.turned, pitch: off.up };
        let word = steps(shows).iter().position(|w| *w == self.said(shows)).unwrap_or(0);
        // As far as there is something each way, whichever way one goes from here.
        let far = square(shows).map_or(1e6, |s| s * crate::state::STEPS as f32 / 2.0);
        Seen { look, over: self.over, word, part, far }
    }

    /// Where one is, from where one began: to the right, up and back, and turned to the left.
    fn stands(&self, shows: &[Show]) -> (Vec3, f32) {
        // Turning around the middle of a square one stays on it.
        let middle = steps(shows).iter().flat_map(|w| ways(&self.shown(shows), w)).find_map(|w| middle(w.1)).unwrap_or(Vec3::ZERO);
        (self.spot.place(middle) - middle, self.spot.turn)
    }
}

impl Eye {
    fn on(self, over: bool) -> Eye {
        if over { Eye { at: vec3(-self.at.x, self.at.y, self.at.z), yaw: -self.yaw, ..self } } else { self }
    }

    /// How far a look is from it, and how many degrees around and up. `spot`: where it is.
    fn away(self, look: Look, spot: Way) -> [f32; 3] {
        let at = Way { mirror: false, ..spot }.place(self.at);
        [look.eye.distance(at), level(look.yaw - self.yaw - spot.turn).abs(), look.pitch.abs()]
    }
}

/// From -180 to 180.
fn level(angle: f32) -> f32 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}

/// How long the shortest step is that does not turn.
fn square(shows: &[Show]) -> Option<f32> {
    let all = steps(shows).into_iter().flat_map(|w| ways(shows, w)).filter(|w| level(w.1.turn) == 0.0);
    all.map(|w| w.1.at.length()).filter(|l| *l > 0.0).min_by(f32::total_cmp)
}

/// What stays where it is if one only turns. None: no turn.
fn middle(way: Way) -> Option<Vec3> {
    let (sin, cos) = way.turn.to_radians().sin_cos();
    let much = 2.0 * (1.0 - cos);
    (much > 1e-6).then(|| vec3((1.0 - cos) * way.at.x + sin * way.at.z, 0.0, (1.0 - cos) * way.at.z - sin * way.at.x) / much)
}

/// So much of the way, as somebody goes it: straight on, or around the middle of the turn and slowly at both ends.
fn along(way: Way, part: f32) -> Way {
    let way = Way { mirror: false, turn: level(way.turn), ..way };
    let Some(middle) = middle(way) else { return Way { turn: 0.0, at: way.at * part, ..way } };
    let turned = Way { turn: way.turn * part * part * (3.0 - 2.0 * part), ..Way::HERE };
    Way { at: middle - turned.place(middle) + Vec3::Y * way.at.y * part, ..turned }
}

/// Where the eye belongs: where the file has the one its textures are made for, or else about where somebody would stand.
fn eye(o: &Object) -> Eye {
    let own = || o.shows.iter().filter(|s| s.step.is_none());
    for s in own() {
        let how = o.model(s.model).and_then(|m| m.straighten).filter(|h| h.one_eye());
        if let Some(at) = how.and_then(|h| h.eye_at) {
            let way = Way { mirror: s.mirror, turn: s.turn, at: s.at };
            return Eye { at: way.place(Vec3::from(at) * s.size), yaw: s.turn, said: true };
        }
    }
    let faces = || o.scene.faces.iter().zip(&o.scene.of).filter(|(_, p)| o.shows[p.show].step.is_none()).map(|(f, _)| f);
    let corners = || faces().flat_map(|f| f.corners.iter().copied());
    let (least, most) = (corners().fold(Vec3::INFINITY, Vec3::min), corners().fold(Vec3::NEG_INFINITY, Vec3::max));
    if !least.is_finite() || !most.is_finite() {
        return Eye { at: vec3(0.0, 0.4, 0.0), yaw: 0.0, said: false };
    }
    // Above a floor, below a ceiling, half way between both.
    let unit = square(&o.shows).unwrap_or((most - least).max_element() / 4.0);
    let up = if most.y - least.y > 0.2 * unit { 0.0 } else { 0.4 * unit * faces().map(|f| f.normal().y).sum::<f32>().signum() };
    Eye { at: vec3((least.x + most.x) / 2.0, (least.y + most.y) / 2.0 + up, most.z), yaw: 0.0, said: false }
}

/// Whether the file has movements to go by.
pub fn possible(s: &mut State) -> bool {
    s.whole().is_some_and(|o| !steps(&o.shows).is_empty())
}

pub fn switch(ui: &mut Ui, s: &mut State) {
    if possible(s) {
        ui.toggle_value(&mut s.walk.on, "Walk")
            .on_hover_text("Stand in it as in the game: step and turn, hold any moment of that, and look around");
    }
}

/// What is pressed, and what is held.
fn keys(ui: &Ui, s: &mut State, shows: &[Show]) -> Option<usize> {
    let ctx = ui.ctx();
    if s.closing || ctx.text_edit_focused() {
        return None;
    }
    let does = |key: Key| DOES.iter().position(|d| d.2.contains(&key));
    let mut pressed = Vec::new();
    ctx.input_mut(|i| {
        i.events.retain(|e| match e {
            // One that is held comes again and again, but counts once.
            egui::Event::Key { key, pressed: true, repeat, modifiers, .. } if modifiers.is_none() && does(*key).is_some() => {
                pressed.extend(does(*key).filter(|_| !repeat));
                false
            }
            _ => true,
        })
    });
    if !pressed.is_empty() {
        // Or arrows would go to a slider that was used last.
        ctx.memory_mut(|m| m.focused().into_iter().for_each(|id| m.surrender_focus(id)));
    }
    pressed.into_iter().for_each(|k| s.walk.press(shows, k));
    ctx.input(|i| (0..6).find(|&k| i.modifiers.is_none() && DOES[k].2.iter().any(|key| i.key_down(*key))))
}

pub fn show(ui: &mut Ui, s: &mut State) {
    let Some(o) = s.whole() else { return };
    let (shows, eye) = (o.shows.clone(), eye(o));
    s.walk.check(&shows);
    let held = keys(ui, s, &shows);
    s.walk.advance(&shows, ui.input(|i| i.stable_dt).min(0.5), held);
    egui::Panel::bottom("walking").show(ui, |ui| controls(ui, s, &shows, eye));
    egui::CentralPanel::default().show(ui, |ui| view(ui, s, &shows, eye));
}

fn view(ui: &mut Ui, s: &mut State, shows: &[Show], eye: Eye) {
    let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    let points = [rect.width(), rect.height()];
    if r.dragged() {
        // What the mouse is on goes with it.
        let by = r.drag_delta() * (1.0 / (points[0].min(points[1]) * 1.4)).to_degrees();
        let off = &mut s.walk.off;
        (off.turned, off.up) = (level(off.turned - by.x), (off.up + by.y).clamp(-89.0, 89.0));
    }
    let seen = s.walk.seen(shows, eye);
    let moves = s.walk.plays || s.walk.before.is_some_and(|b| b != seen);
    s.walk.before = Some(seen);
    let fine = ui.ctx().pixels_per_point().min(1600.0 / rect.width().max(1.0));
    let coarse = if moves { coarse(s.walk.took, points[0] * points[1] * fine * fine) } else { 1.0 };
    let size = points.map(|v| ((v * fine / coarse) as usize).max(1));
    if moves {
        // Once more when it stands, as finely as it can be.
        ui.ctx().request_repaint();
    }
    if let Some(id) = paint::walk(ui.ctx(), s, seen, size) {
        ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// How many times as large pixels are to be drawn while something moves, so that there are about 30 pictures in a second.
fn coarse(took: f32, pixels: f32) -> f32 {
    (took * pixels * 30.0).sqrt().ceil().clamp(1.0, 4.0)
}

/// How far something is, in words. `[distance, degrees around, degrees up or down]`.
fn far([far, around, up]: [f32; 3]) -> String {
    format!("{far:.2} away, {around:.0}° around, {up:.0}° up or down")
}

fn controls(ui: &mut Ui, s: &mut State, shows: &[Show], eye: Eye) {
    ui.add_space(4.0);
    movement(ui, &mut s.walk, shows);
    ui.horizontal_wrapped(|ui| {
        let reach = square(shows).unwrap_or(1.0);
        let off = &mut s.walk.off;
        for (name, what, v, range, unit) in [
            ("look right", "Below 0 to the left", &mut off.turned, 180.0, "°"),
            ("up", "Below 0 down", &mut off.up, 89.0, "°"),
            ("eye ahead", "So far ahead of where it belongs, without a step", &mut off.ahead, 2.0 * reach, ""),
            ("right", "Below 0 to the left", &mut off.aside, 2.0 * reach, ""),
            ("higher", "Above where it belongs, or below", &mut off.higher, reach, ""),
        ] {
            ui.label(name).on_hover_text(what);
            ui.spacing_mut().slider_width = 70.0;
            // Not rounded: slow movements of the mouse would be lost.
            let decimals = if unit.is_empty() { 2 } else { 1 };
            let text = move |v: f64, _: std::ops::RangeInclusive<usize>| format!("{:.decimals$}", v + 0.0);
            ui.add(Slider::new(v, -range..=range).suffix(unit).custom_formatter(text)).on_hover_text(what);
        }
        let what = "To where the eye belongs on this spot, looking level";
        if ui.add_enabled(*off != Off::default(), egui::Button::new("Back to its place")).on_hover_text(what).clicked() {
            *off = Off::default();
        }
    });
    let w = &mut s.walk;
    let (seen, way) = (w.seen(shows, eye), w.leads(shows));
    let place = if eye.said { "the place the textures were made for" } else { "where one would stand (the file has no eye)" };
    let from = eye.on(w.over).away(seen.look, Way::HERE);
    ui.horizontal_wrapped(|ui| {
        let text = if from.iter().all(|v| *v < 1e-3) { format!("At {place}.") } else { format!("From {place}: {}", far(from)) };
        ui.label(text);
        if seen.part > 0.0 {
            ui.label(format!("From that of the next spot: {}", far(eye.on(w.over != way.mirror).away(seen.look, way))));
        }
    });
    let (at, turn) = w.stands(shows);
    let side = |v: f32, more: &str, less: &str| format!("{} {}", round(v.abs()), if v < 0.0 { less } else { more });
    let up = if at.y.abs() > 1e-3 { format!(", {}", side(at.y, "up", "down")) } else { String::new() };
    ui.horizontal_wrapped(|ui| {
        ui.label(format!(
            "The spot: {}, {}{up} from where one began, turned {}°{}",
            side(-at.z, "ahead", "back"),
            side(at.x, "to the right", "to the left"),
            round(turn.abs()),
            if turn.abs() < 1e-3 {
                ""
            } else if turn > 0.0 {
                " to the left"
            } else {
                " to the right"
            }
        ));
        let over = if w.over { "It is turned over: all is drawn mirrored." } else { "It is not turned over." };
        ui.label(over).on_hover_text("A game keeps that as one yes or no. It changes with each movement that says mirror");
        let said = w.said(shows);
        if said != w.word {
            ui.label(format!("So the word for {} is {said}.", w.word));
        }
        let all = ways(&w.shown(shows), &said);
        if all.iter().any(|o| o.1.mirror != way.mirror) {
            ui.label("Not all of it is turned over by this movement: that needs two files, or some of it jumps at the end.");
        }
        if ui.small_button("Begin anew").on_hover_text("To the first spot, as it lies in the file").clicked() {
            (w.spot, w.over, w.part, w.plays, w.next) = (Way::HERE, false, 0.0, false, None);
        }
    });
    entries(ui, s, seen);
    ui.add_space(4.0);
}

fn round(v: f32) -> f32 {
    // An empty one is -0 otherwise.
    (v * 100.0).round() / 100.0 + 0.0
}

/// Which movement, how much of it is done, and how long it takes.
fn movement(ui: &mut Ui, w: &mut Walk, shows: &[Show]) {
    ui.horizontal(|ui| {
        let mut word = w.word.clone();
        ComboBox::from_id_salt("movement").selected_text(&word).show_ui(ui, |ui| {
            for one in steps(shows) {
                ui.selectable_value(&mut word, one.into(), one);
            }
        });
        if word != w.word {
            (w.word, w.part, w.plays, w.next) = (word, 0.0, false, None);
        }
        ui.spacing_mut().slider_width = (ui.available_width() - 390.0).max(80.0);
        let what = "How much of the movement is done. Pull at it to hold any moment";
        // Not rounded, or it would take that for a change while it goes on by itself.
        let slider = Slider::new(&mut w.part, 0.0..=1.0).custom_formatter(|v, _| format!("{v:.3}"));
        if ui.add(slider).on_hover_text(what).changed() {
            (w.plays, w.next) = (false, None);
        }
        if ui.add_enabled(!w.plays, egui::Button::new("Go on")).on_hover_text("From here to the next spot").clicked() {
            w.plays = true;
        }
        ui.add(egui::DragValue::new(&mut w.seconds).range(0.1..=30.0).speed(0.02).max_decimals(2).suffix(" s"))
            .on_hover_text("How long a movement takes");
        ui.toggle_value(&mut w.shows_keys, "Keys").on_hover_text("Which word of the file belongs to which key");
    });
    if !w.shows_keys {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for (k, (name, usual, keys)) in DOES.iter().enumerate() {
            let names = if keys[0] == keys[1] { &keys[..1] } else { &keys[..] };
            ui.label(*name).on_hover_text(names.iter().map(|k| k.name()).collect::<Vec<_>>().join(", "));
            let now = w.word_of(shows, k);
            ComboBox::from_id_salt(("key", k)).width(80.0).selected_text(now.as_deref().unwrap_or("nothing")).show_ui(ui, |ui| {
                for one in steps(shows) {
                    if ui.selectable_label(now.as_deref() == Some(one), one).clicked() {
                        w.tied[k] = Some(one.into()).filter(|o| o != usual);
                    }
                }
                if ui.selectable_label(now.is_none(), "nothing").clicked() {
                    w.tied[k] = Some(String::new());
                }
            });
        }
    });
}

/// How much is there of each entry that has to do with it, on the floor that goes on as one sees it, and how many of its faces take turns with others.
fn entries(ui: &mut Ui, s: &mut State, seen: Seen) {
    let Some(o) = s.object.as_mut() else { return };
    o.go_on(seen.over);
    let (shows, word) = (&o.shows, s.walk.said(&o.shows));
    let step = Some(Movement { word: &word, part: seen.part }).filter(|s| s.part > 0.0);
    let much = o.endless(seen.over).much_during(angles(seen.look.eye), step);
    let places = o.scene.places();
    // Those of the file only, which come first; what goes on beyond them goes likewise.
    let of = |n: usize| o.scene.of.iter().zip(&much).zip(places).filter(move |((p, _), _)| p.show == n);
    let goes = |at: usize| (0..places.len()).any(|k| places[k] == at && shows[o.scene.of[k].show].step.is_none());
    egui::Grid::new("entries").num_columns(3).show(ui, |ui| {
        for (n, a) in shows.iter().enumerate().filter(|(_, a)| a.step.as_ref().is_none_or(|s| *s == word)) {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                ui.painter().rect_filled(dot, 2.0, color_of(n));
                let name = &s.names[a.model];
                ui.label(a.step.as_ref().map_or(name.clone(), |w| format!("{name}, {w}")));
            });
            ui.label(amounts(of(n).map(|((_, m), _)| *m)));
            if a.step.is_some() {
                let on = of(n).filter(|(_, at)| goes(**at)).count();
                ui.weak(format!("{on} of {} faces come where another one goes", of(n).count())).on_hover_text(
                    "Those that do not are beyond the edge of what the file has. Here it goes on there, so they take turns as well. \
                     In a game they do so if it lays the floor on, with Scene::endless. If there are none, turn or at may be wrong",
                );
            }
            ui.end_row();
        }
    });
}

/// Such as "40 % of 15 faces, 100 % of 5".
fn amounts(all: impl Iterator<Item = f32>) -> String {
    let mut out: Vec<(i32, usize)> = Vec::new();
    for m in all.map(|m| (m * 100.0).round() as i32) {
        match out.iter_mut().find(|o| o.0 == m) {
            Some(o) => o.1 += 1,
            None => out.push((m, 1)),
        }
    }
    match out[..] {
        [] => String::new(),
        [(m, _)] => format!("{m} %"),
        _ => out.iter().map(|(m, count)| format!("{m} % of {count}")).collect::<Vec<_>>().join(", "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::Ground;
    use impure::object::mixed;
    use impure::projection::{Projection, View};

    /// Two rows of three squares, red on the left and green on the right, every other one the other way round, as a floor made for one eye.
    const FLOOR: &str = "format = 1
[[show]]
model = \"floor\"
[[show]]
model = \"floor\"
step = \"ahead\"
at = [0, 0, -1]
mirror = true
[[show]]
model = \"floor\"
step = \"left\"
at = [-1, 0, 0]
[[show]]
model = \"floor\"
step = \"right\"
at = [1, 0, 0]
[[show]]
model = \"floor\"
step = \"turn-left\"
turn = 90
at = [-0.5, 0, 0.5]
mirror = true
[[show]]
model = \"floor\"
step = \"turn-right\"
turn = -90
at = [0.5, 0, 0.5]
mirror = true
[[show]]
model = \"floor\"
step = \"slide\"
at = [0, 0, -2]
[[model]]
name = \"floor\"
density = 16
straighten = { eye = [0, 0.4, 1.5], focal = 60 }
[[model.part]]
shape = { kind = \"mesh\", points = [[-1.5, 0, 1], [-0.5, 0, 1], [0.5, 0, 1], [1.5, 0, 1], [-1.5, 0, 0], [-0.5, 0, 0], [0.5, 0, 0], [1.5, 0, 0],
[-1.5, 0, -1], [-0.5, 0, -1], [0.5, 0, -1], [1.5, 0, -1]], faces = [
{ name = \"0.l\", polygons = [[0, 1, 5, 4]] }, { name = \"0.m\", polygons = [[1, 2, 6, 5]] }, { name = \"0.r\", polygons = [[2, 3, 7, 6]] },
{ name = \"1.l\", polygons = [[4, 5, 9, 8]] }, { name = \"1.m\", polygons = [[5, 6, 10, 9]] }, { name = \"1.r\", polygons = [[6, 7, 11, 10]] }] }
[[model.picture]]
name = \"red\"
make = { kind = \"gradient\", from = [200, 0, 0], to = [200, 0, 0], size = [8, 16] }
projection = { kind = \"flat\", pixels = 16, origin = [8, 16], from = \"above\" }
shows = [\"1.m\"]
[[model.picture]]
name = \"green\"
weight = 0.001
make = { kind = \"gradient\", from = [0, 200, 0], to = [0, 200, 0], size = [64, 64] }
projection = { kind = \"flat\", pixels = 16, origin = [32, 32], from = \"above\" }
";

    fn open(name: &str, text: &str) -> (State, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("impure-walk-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("m.toml"), text).unwrap();
        let mut s = State::new(dir.join("m.toml"), None);
        assert!(s.error.is_none() && possible(&mut s), "{:?}", s.error);
        s.walk.on = true;
        (s, dir)
    }

    fn shows(s: &mut State) -> Vec<Show> {
        let shows = s.whole().unwrap().shows.clone();
        s.walk.check(&shows);
        shows
    }

    #[test]
    fn a_way_around_a_square_ends_where_it_began() {
        let (mut s, dir) = open("round", FLOOR);
        let (all, eye) = (shows(&mut s), eye(s.whole().unwrap()));
        assert!(eye.said && eye.at == vec3(0.0, 0.4, 1.5));
        let w = &mut s.walk;
        let go = |w: &mut Walk, does: usize| {
            w.press(&all, does);
            w.advance(&all, 0.61, None);
            assert!(!w.plays && w.part == 0.0);
            let (at, turn) = w.stands(&all);
            ([at.x.round(), at.z.round()], turn, w.over)
        };
        // Each step ahead and each turn turns it over, one aside does not.
        assert_eq!(go(w, 0), ([0.0, -1.0], 0.0, true));
        assert_eq!(go(w, 4), ([0.0, -1.0], 90.0, false));
        assert_eq!(go(w, 0), ([-1.0, -1.0], 90.0, true));
        assert_eq!(go(w, 2), ([-1.0, 0.0], 90.0, true), "to the left also where left is right");
        assert_eq!(go(w, 3), ([-1.0, -1.0], 90.0, true));
        assert_eq!(go(w, 4), ([-1.0, -1.0], -180.0, false));
        assert_eq!(go(w, 5), ([-1.0, -1.0], 90.0, true));
        // Nobody has said how to go back.
        w.press(&all, 1);
        assert!(!w.plays);
        assert_eq!(w.seen(&all, eye).look, Look { eye: eye.at, yaw: 0.0, pitch: 0.0 }, "each spot is as the first one");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn any_moment_is_held_and_keys_wait_for_each_other() {
        let (mut s, dir) = open("held", FLOOR);
        let (all, eye) = (shows(&mut s), eye(s.whole().unwrap()));
        let w = &mut s.walk;
        (w.word, w.part) = ("ahead".into(), 0.25);
        let near = |a: [f32; 3], b: [f32; 3]| assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3), "{a:?} {b:?}");
        let look = w.seen(&all, eye).look;
        near(eye.away(look, Way::HERE), [0.25, 0.0, 0.0]);
        near(eye.away(look, w.leads(&all)), [0.75, 0.0, 0.0]);
        // Around the middle of the square, one step before the eye.
        (w.word, w.part) = ("turn-left".into(), 0.5);
        let look = w.seen(&all, eye).look;
        near(look.eye.to_array(), [0.5f32.sqrt(), 0.4, 0.5 + 0.5f32.sqrt()]);
        near(eye.away(look, Way::HERE), [2.0 * 22.5f32.to_radians().sin(), 45.0, 0.0]);
        near(eye.away(look, w.leads(&all)), [2.0 * 22.5f32.to_radians().sin(), 45.0, 0.0]);
        w.off = Off { turned: 30.0, up: -10.0, ahead: 0.5, ..Off::default() };
        w.part = 0.0;
        near(eye.away(w.seen(&all, eye).look, Way::HERE), [0.5, 30.0, 10.0]);
        // The same key goes on from there, another one begins anew.
        w.part = 0.5;
        w.press(&all, 4);
        assert!(w.plays && w.part == 0.5);
        w.press(&all, 0);
        w.advance(&all, 0.33, None);
        assert!(w.plays && w.word == "ahead" && (w.part - 0.05).abs() < 1e-3, "{}", w.part);
        w.advance(&all, 0.6, Some(3));
        assert!(w.plays && w.word == "right", "a key that is held");
        w.advance(&all, 0.6, None);
        assert!(!w.plays && w.part == 0.0);
        // A word that is none of the usual ones is tied to a key.
        w.tied[1] = Some("slide".into());
        let from = w.stands(&all).0;
        w.press(&all, 1);
        w.advance(&all, 1.0, None);
        assert!((from.distance(w.stands(&all).0) - 2.0).abs() < 1e-3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn what_the_file_says_anew_is_seen_while_one_walks() {
        let (mut s, dir) = open("anew", FLOOR);
        let all = shows(&mut s);
        (s.walk.word, s.walk.part) = ("slide".into(), 0.5);
        s.edit_whole("at", |d| d.set_number(&impure::path!["show", 6, "at", 2], -3.0));
        let new = shows(&mut s);
        assert!(s.walk.leads(&all).at.z == -2.0 && s.walk.leads(&new).at.z == -3.0 && s.walk.part == 0.5);
        s.edit_whole("gone", |d| d.remove_show(6));
        shows(&mut s);
        assert!(s.walk.word == "ahead" && s.walk.part == 0.0, "{}", s.walk.word);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_sees_the_same_as_the_library_draws() {
        let (mut s, dir) = open("same", FLOOR);
        shows(&mut s);
        for over in [false, true] {
            s.object.as_mut().unwrap().go_on(over);
        }
        let o = s.object.as_ref().unwrap();
        let textures = o.textures(0);
        let [w, h] = [120, 90];
        let looks = [
            Look { eye: vec3(0.0, 0.4, 1.5), yaw: 0.0, pitch: 0.0 },
            Look { eye: vec3(0.7, 0.4, 1.2), yaw: 45.0, pitch: -20.0 },
            Look { eye: vec3(-0.3, 1.1, 0.2), yaw: -130.0, pitch: -50.0 },
        ];
        for (n, look) in looks.into_iter().enumerate() {
            for (word, part) in [("ahead", 0.0), ("ahead", 0.5), ("turn-left", 0.4)] {
                let scene = o.endless(n == 1);
                let step = Some(Movement { word, part }).filter(|_| part > 0.0);
                let ahead = look.axes()[2];
                let camera = Projection::Camera {
                    eye: look.eye.to_array(),
                    to: (look.eye + ahead).to_array(),
                    focal: 100.0,
                    middle: [w as f32 / 2.0, h as f32 / 2.0],
                };
                let view = View::new(&camera, 0.0, [0.0; 3], 1.0, |_| None).unwrap();
                let color = |face: usize, on| {
                    let t = &textures[scene.of[face].model][scene.of[face].face];
                    t.px[t.texel(&scene.faces[face], on)].color
                };
                let slow = mixed(&scene.blend_during(&textures, &view, [0.0, 0.0], step, true, w, h), |h| Some(color(h.face, h.on)));
                let pictures = scene.pictures([0.0, 0.0], step);
                let ground = Ground { faces: &scene.faces, pictures: &pictures, look, focal: 100.0, size: [w, h], far: 1e6 };
                let quick = ground.draw(|_, _| true, |n| scene.of[n].show, color);
                assert!(quick.iter().filter(|c| c[3] == 255).count() > w * h / 3, "{n} {word}");
                let differ = quick.iter().zip(&slow).filter(|(a, b)| a.iter().zip(b.iter()).any(|(a, b)| a.abs_diff(*b) > 3)).count();
                // A few at the edges of colours and at the horizon.
                assert!(differ < w * h / 50, "{n} {word} {part}: {differ} of {}", w * h);
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn slow_ones_draw_coarser_while_something_moves() {
        assert_eq!([0.0, 1e-8, 1e-7, 1.0].map(|took| coarse(took, 700_000.0)), [1.0, 1.0, 2.0, 4.0]);
    }

    #[test]
    fn amounts_are_told_once_for_all_that_have_the_same() {
        assert_eq!(amounts([1.0, 1.0].into_iter()), "100 %");
        assert_eq!(amounts([1.0, 0.4, 0.4].into_iter()), "100 % of 1, 40 % of 2");
    }
}
