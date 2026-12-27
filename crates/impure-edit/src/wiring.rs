//! How the models of a file are wired together: which of them is shown from where, and in what order.

use crate::paint::{self, color_of};
use crate::state::State;
use crate::ui::turn;
use eframe::egui::{self, Color32, DragValue, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use impure::edit::{Document, Step, Value};
use impure::object::{Show, between, shows};
use impure::path;

/// The whole and each of its models, to go to.
pub fn tabs(ui: &mut Ui, s: &mut State) {
    if s.names.is_empty() {
        return;
    }
    let mut to = None;
    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(s.whole, "Impure").on_hover_text("All models together, and which of them is shown from where").clicked() {
            to = Some(None);
        }
        ui.separator();
        for (n, name) in s.names.iter().enumerate() {
            if ui.selectable_label(!s.whole && s.model == n, name).on_hover_text("To change this model").clicked() {
                to = Some(Some(n));
            }
        }
        if ui.small_button("+").on_hover_text("Another model").clicked() {
            to = Some(Some(usize::MAX));
        }
    });
    match to {
        Some(Some(usize::MAX)) => add(s),
        Some(to) => s.go(to),
        None => {}
    }
}

/// Another model, which is shown from everywhere until somebody says otherwise.
fn add(s: &mut State) {
    let name = (1..).map(|k| format!("model-{k}")).find(|n| !s.names.contains(n)).unwrap_or_default();
    let said = s.file_table.contains_key("show");
    s.done();
    s.edit_whole("add model", |d| {
        d.add_model(&name)?;
        // Where nothing is said all are shown anyway.
        if said { d.add_show(&name).map(|_| ()) } else { Ok(()) }
    });
    s.go(Some(s.names.len().saturating_sub(1)));
}

pub fn show(ui: &mut Ui, s: &mut State) {
    let width = ui.available_width();
    egui::Panel::left("wiring").default_size(width * 0.32).show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let all = shows(&s.file_table).unwrap_or_default();
            dial(ui, s, &all);
            list(ui, s, &all);
            ui.separator();
            models(ui, s);
        });
    });
    if s.walk.on && crate::walking::possible(s) {
        crate::walking::show(ui, s);
        return;
    }
    egui::CentralPanel::default().show(ui, |ui| view(ui, s));
}

fn view(ui: &mut Ui, s: &mut State) {
    let (rect, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    if r.double_clicked() {
        s.reset_view();
    }
    let (_, size) = turn(ui, &r, s);
    let Some(id) = paint::whole(ui.ctx(), s, size) else {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No model has a shape yet",
            egui::FontId::proportional(15.0),
            Color32::GRAY,
        );
        return;
    };
    ui.painter().image(id, rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let text = format!("from {:.0} around, {:.0} above", level(s.orbit.yaw), s.orbit.pitch);
    ui.painter().text(
        rect.left_top() + vec2(12.0, 10.0),
        egui::Align2::LEFT_TOP,
        text,
        egui::FontId::proportional(13.0),
        Color32::LIGHT_GRAY,
    );
}

/// From -180 to 180.
fn level(angle: f32) -> f32 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}

/// From above: the object in the middle, its front below, around it from where each is seen, and where one is now. Click to go there.
fn dial(ui: &mut Ui, s: &mut State, all: &[Show]) {
    // Those that are there at the same time lie one outside the other.
    let mut rings: Vec<usize> = Vec::new();
    let meets = |a: &Show, b: &Show| {
        let begins = |a: &Show, b: &Show| (b.around[0] - a.around[0] + 1e-3).rem_euclid(360.0) < a.around[1] - a.around[0];
        begins(a, b) || begins(b, a)
    };
    for (n, a) in all.iter().enumerate() {
        // What is only there during a movement is none of them.
        let free = |r: &usize| !(0..n).any(|k| all[k].step.is_none() && rings[k] == *r && meets(a, &all[k]));
        rings.push(if a.step.is_some() { 0 } else { (0..).find(free).unwrap_or(0) });
    }
    let outer = 34.0 + rings.iter().max().map_or(0.0, |m| *m as f32 * 9.0);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0 * outer + 44.0), Sense::click_and_drag());
    let (middle, painter) = (rect.center(), ui.painter_at(rect));
    let at = |angle: f32, far: f32| middle + vec2(angle.to_radians().sin(), angle.to_radians().cos()) * far;
    if let Some(p) = r.interact_pointer_pos() {
        let d = p - middle;
        s.orbit.yaw = d.x.atan2(d.y).to_degrees();
    }
    painter.rect_stroke(Rect::from_center_size(middle, vec2(16.0, 16.0)), 2.0, Stroke::new(1.0, Color32::GRAY), egui::StrokeKind::Middle);
    for (n, a) in all.iter().enumerate().filter(|(_, a)| a.step.is_none()) {
        let far = 26.0 + rings[n] as f32 * 9.0;
        let wide = if n == s.show { 6.0 } else { 3.0 };
        let steps = ((a.around[1] - a.around[0]) / 5.0).ceil().max(1.0);
        // A little short, so that one sees where one ends and the next begins.
        let gap = if a.around[1] - a.around[0] < 359.0 { 1.5 } else { 0.0 };
        let on = |k: f32| at((a.around[0] + gap) + (a.around[1] - a.around[0] - 2.0 * gap) * k / steps, far);
        let line: Vec<Pos2> = (0..=steps as usize).map(|k| on(k as f32)).collect();
        painter.add(egui::Shape::line(line, Stroke::new(wide, color_of(n))));
    }
    painter.line_segment([at(s.orbit.yaw, 12.0), at(s.orbit.yaw, outer + 4.0)], Stroke::new(1.5, Color32::WHITE));
    painter.circle_filled(at(s.orbit.yaw, outer + 6.0), 4.0, Color32::WHITE);
    for (angle, name) in [(0.0, "front"), (90.0, "right"), (180.0, "back"), (270.0, "left")] {
        painter.text(at(angle, outer + 15.0), egui::Align2::CENTER_CENTER, name, egui::FontId::proportional(11.0), Color32::GRAY);
    }
    r.on_hover_text("From above. Click or drag to look from there");
}

type Edit = Box<dyn FnOnce(&mut Document) -> impure::Result<()>>;

fn put(d: &mut Document, n: usize, key: &str, values: &[f32]) -> impure::Result<()> {
    let here = path!["show", n];
    let nothing = if let [_] = values { Value::from(0) } else { Value::Array(values.iter().map(|_| 0).collect()) };
    d.put(&here, key, nothing)?;
    for (i, v) in values.iter().enumerate() {
        let mut path: Vec<Step> = here.iter().cloned().chain([key.into()]).collect();
        if values.len() > 1 {
            path.push(i.into());
        }
        d.set_number(&path, f64::from(*v))?;
    }
    Ok(())
}

/// A range that is not as wide as its fade takes less of that.
fn put_range(d: &mut Document, n: usize, key: &str, to: [f32; 2], fade: f32) -> impure::Result<()> {
    put(d, n, key, &to)?;
    if fade > to[1] - to[0] { put(d, n, "fade", &[to[1] - to[0]]) } else { Ok(()) }
}

/// Two angles, from one to the other. Any may be typed, in any order; pulled with the mouse they do not pass each other. `limits`: not around
/// in a circle, but from here to there at most.
fn range(ui: &mut Ui, now: [f32; 2], fade: f32, limits: Option<[f32; 2]>) -> Option<[f32; 2]> {
    let (mut new, mut out, least) = (now, None, fade.max(1.0));
    for end in 0..2 {
        if end == 1 {
            ui.weak("to");
        }
        // Not before it is typed to its end: half of a number is another one.
        let r = ui.add(DragValue::new(&mut new[end]).speed(0.5).max_decimals(2).update_while_editing(false));
        if !r.changed() {
            continue;
        }
        out = if r.dragged() {
            let far = if end == 0 { [now[1] - 360.0, now[1] - least] } else { [now[0] + least, now[0] + 360.0] };
            let [low, high] = limits.map_or(far, |l| [far[0].max(l[0]), far[1].min(l[1])]);
            new[end] = new[end].max(low).min(high);
            Some(new)
        } else {
            typed(now, end, new[end], limits)
        };
    }
    out.filter(|o| *o != now)
}

/// What is meant if one end of a range is typed anew. None: nothing sensible.
fn typed(now: [f32; 2], end: usize, to: f32, limits: Option<[f32; 2]>) -> Option<[f32; 2]> {
    let wide = now[1] - now[0];
    let new = match (end, limits) {
        // The beginning beyond the end: the other number is still to come, so all of it moves on.
        (0, None) if to >= now[1] || now[1] - to > 360.0 => [to, to + wide],
        (0, None) => [to, now[1]],
        (_, None) if to - now[0] > 360.0 => between([now[0], now[0] + (to - now[0]).rem_euclid(360.0)]),
        (_, None) => between([now[0], to]),
        (0, Some([low, high])) if to >= now[1] => [to.clamp(low, high), (to + wide).min(high)],
        (0, Some([low, _])) => [to.max(low), now[1]],
        (_, Some([low, high])) => {
            let to = to.clamp(low, high);
            [to.min(now[0]), to.max(now[0])]
        }
    };
    (new[1] - new[0] >= 0.01).then_some(new)
}

/// What is shown, one after the other.
fn list(ui: &mut Ui, s: &mut State, all: &[Show]) {
    ui.horizontal(|ui| {
        ui.strong("Shown");
        ui.weak("where two lie in the same place, the later one is on top");
    });
    if !s.file_table.contains_key("show") {
        ui.weak("Nothing is said about it, so all models are, from everywhere.");
        if ui.button("Say what is shown from where").clicked() {
            let names = s.names.clone();
            s.done();
            s.edit_whole("shows", |d| names.iter().try_for_each(|n| d.add_show(n).map(|_| ())));
        }
        return;
    }
    let from = [s.orbit.yaw, s.orbit.pitch];
    for (n, a) in all.iter().enumerate() {
        ui.push_id(n, |ui| one(ui, s, n, a, all.len(), from));
    }
    ui.menu_button("Show a model", |ui| {
        for name in s.names.clone() {
            if ui.button(&name).clicked() {
                s.done();
                s.edit_whole("add show", |d| d.add_show(&name).map(|_| ()));
                s.show = all.len();
                ui.close();
            }
        }
    });
}

fn one(ui: &mut Ui, s: &mut State, n: usize, a: &Show, count: usize, from: [f32; 2]) {
    let frame = egui::Frame::group(ui.style()).stroke(Stroke::new(1.0, if s.show == n { color_of(n) } else { Color32::from_gray(60) }));
    let mut new = a.clone();
    let mut change: Option<(&str, Edit)> = None;
    let mut goes = None;
    let fade = a.fade;
    let r = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            // Filled as far as it is there from here.
            let (dot, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
            ui.painter().circle_stroke(dot.center(), 5.0, Stroke::new(1.5, color_of(n)));
            ui.painter().circle_filled(dot.center(), 5.0 * a.much(from).sqrt(), color_of(n));
            egui::ComboBox::from_id_salt("model").selected_text(&s.names[a.model]).show_ui(ui, |ui| {
                for name in &s.names {
                    if ui.selectable_label(*name == s.names[a.model], name).clicked() {
                        let name = name.clone();
                        change = Some(("show model", Box::new(move |d| d.set(&path!["show", n, "model"], name))));
                    }
                }
            });
            if let Some(word) = &a.step {
                ui.label(word).on_hover_text("There only during this movement: how it lies for the next spot");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("x").on_hover_text("Show it here no more; the model stays").clicked() {
                    change = Some(("remove show", Box::new(move |d| d.remove_show(n))));
                }
                for (name, first, to, can) in [("down", n, n + 1, n + 1 < count), ("up", n.wrapping_sub(1), n.wrapping_sub(1), n > 0)] {
                    if ui.add_enabled(can, egui::Button::new(name).small()).clicked() {
                        change = Some(("swap shows", Box::new(move |d| d.swap_shows(first))));
                        goes = Some(to);
                    }
                }
                ui.menu_button("repeat", |ui| {
                    let what = "The same model turned over and seen from the opposite side: from the left what this is from the right";
                    if ui.button("mirrored, on the other side").on_hover_text(what).clicked() {
                        change = Some(("mirror show", Box::new(move |d| d.mirror_show(n).map(|_| ()))));
                        ui.close();
                    }
                    for times in [2, 4, 8] {
                        if ui
                            .button(format!("{times} times around"))
                            .on_hover_text("Each turned further, and seen from its own side only")
                            .clicked()
                        {
                            change = Some(("repeat", Box::new(move |d| d.repeat_show(n, times))));
                            ui.close();
                        }
                    }
                });
            });
        });
        let number = |ui: &mut Ui, v: &mut f32, speed: f64, range: std::ops::RangeInclusive<f32>| {
            ui.add(DragValue::new(v).speed(speed).range(range).max_decimals(2)).changed()
        };
        ui.horizontal(|ui| {
            let words = if a.around[1] - a.around[0] < 360.0 { "sides from" } else { "only from some sides" };
            let mut limited = a.around[1] - a.around[0] < 360.0;
            if ui.checkbox(&mut limited, words).on_hover_text("Around it: 0 the front, 90 right, 180 back, -90 or 270 left").changed() {
                change = Some(if limited {
                    ("around", Box::new(move |d| put(d, n, "around", &[-45.0, 45.0])))
                } else {
                    ("around", Box::new(move |d| d.forget(&path!["show", n], "around")))
                });
            }
            if a.around[1] - a.around[0] < 360.0
                && let Some(to) = range(ui, a.around, a.fade, None)
            {
                change = Some(("around", Box::new(move |d| put_range(d, n, "around", to, fade))));
            }
            // What is always there neither comes nor goes.
            let always = a.around[1] - a.around[0] >= 360.0 && a.above[1] - a.above[0] >= 180.0;
            if !always {
                ui.weak("fade").on_hover_text("So many degrees it takes to come or go, half of them on each side of an end");
            }
            let most = (a.around[1] - a.around[0]).min(a.above[1] - a.above[0]);
            if !always {
                let r = ui.add(DragValue::new(&mut new.fade).speed(0.2).range(0.0..=most).max_decimals(2).suffix("°"));
                if r.changed() {
                    let to = new.fade;
                    change = Some(("fade", Box::new(move |d| put(d, n, "fade", &[to]))));
                }
                if a.fade > 0.0 {
                    ui.weak(format!("±{}°", (a.fade * 50.0).round() / 100.0)).on_hover_text("On each side of where the range ends");
                }
            }
        });
        // How high one looks from matters seldom, and is easily taken for the other angle.
        let some = a.above[1] - a.above[0] < 180.0;
        if s.show == n || some {
            ui.horizontal(|ui| {
                let mut limited = some;
                let words = if some { "heights from" } else { "only from some heights" };
                let what = "How far one looks down on it: 0 level, 90 straight from above, -90 straight from below. No more than that";
                if ui.checkbox(&mut limited, words).on_hover_text(what).changed() {
                    change = Some(if limited {
                        ("above", Box::new(move |d| put_range(d, n, "above", [-30.0, 30.0], fade)))
                    } else {
                        ("above", Box::new(move |d| d.forget(&path!["show", n], "above")))
                    });
                }
                if some {
                    if let Some(to) = range(ui, a.above, a.fade, Some([-90.0, 90.0])) {
                        change = Some(("above", Box::new(move |d| put_range(d, n, "above", to, fade))));
                    }
                    ui.weak("90 is straight above");
                }
            });
        }
        if s.show == n {
            ui.horizontal(|ui| {
                ui.weak("size");
                if number(ui, &mut new.size, 0.005, 0.01..=1e3) {
                    let to = new.size;
                    change = Some(("size", Box::new(move |d| put(d, n, "size", &[to]))));
                }
                ui.weak("turned");
                if number(ui, &mut new.turn, 0.5, -360.0..=360.0) {
                    let to = new.turn;
                    change = Some(("turn", Box::new(move |d| put(d, n, "turn", &[to]))));
                }
                ui.weak("at");
                let mut at = new.at.to_array();
                // Not one after the other with ||, or those behind the first are not drawn.
                if at.iter_mut().fold(false, |moved, v| number(ui, v, 0.005, -1e4..=1e4) | moved) {
                    change = Some(("at", Box::new(move |d| put(d, n, "at", &at))));
                }
                if ui.checkbox(&mut new.mirror, "mirrored").changed() {
                    let to = new.mirror;
                    change = Some(("mirror", Box::new(move |d| d.put(&path!["show", n], "mirror", to))));
                }
            });
        }
    });
    let pressed = ui.input(|i| i.pointer.primary_pressed()) && r.response.contains_pointer();
    if pressed {
        s.show = n;
    }
    // It stays chosen where it goes.
    if let Some(to) = goes {
        s.show = to;
    }
    if let Some((what, change)) = change {
        s.edit_whole(&format!("{what} {n}"), change);
    }
}

/// All models there are, shown or not.
fn models(ui: &mut Ui, s: &mut State) {
    ui.strong("Models");
    let all = s.names.clone();
    for (n, name) in all.iter().enumerate() {
        ui.push_id(name, |ui| {
            ui.horizontal(|ui| {
                let id = ui.scope_id().with("name");
                let mut new = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| name.clone());
                let r = ui.add(egui::TextEdit::singleline(&mut new).desired_width(120.0));
                if r.lost_focus() {
                    ui.data_mut(|d| d.remove::<String>(id));
                    if new != *name {
                        s.done();
                        s.edit_whole("rename", |d| d.rename_model(n, new.trim()));
                    }
                } else if r.changed() {
                    ui.data_mut(|d| d.insert_temp(id, new));
                }
                if ui.button("Change it").clicked() {
                    s.go(Some(n));
                }
                let what = "The same once more under another name, to change its picture for example. It is shown as this one is";
                if ui.button("Duplicate").on_hover_text(what).clicked() {
                    s.done();
                    s.edit_whole("duplicate model", |d| d.duplicate_model(n).map(|_| ()));
                    // Its entry is what one wants to change next.
                    let new = shows(&s.file_table).ok().and_then(|all| all.iter().position(|a| a.model == n + 1));
                    s.show = new.unwrap_or(s.show);
                }
                if ui
                    .add_enabled(all.len() > 1, egui::Button::new("x").small())
                    .on_hover_text("Out of the file, and wherever it is shown")
                    .clicked()
                {
                    s.done();
                    s.edit_whole("remove model", |d| d.remove_model(n));
                }
            });
        });
    }
    if ui.button("Add a model").clicked() {
        add(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use impure::image::Image;

    #[test]
    fn angles_may_be_typed_in_any_order() {
        // One after the other, as somebody types them: the beginning, then the end.
        let enter = |from: f32, to: f32| typed(typed([-45.0, 45.0], 0, from, None).unwrap(), 1, to, None).unwrap();
        assert_eq!(enter(-22.5, 22.5), [-22.5, 22.5]);
        assert_eq!(enter(-22.5, -67.5), [-67.5, -22.5]);
        for k in 1..8 {
            let middle = k as f32 * 45.0;
            assert_eq!(enter(middle - 22.5, middle + 22.5), [middle - 22.5, middle + 22.5]);
            let [a, b] = enter(-middle + 22.5, -middle - 22.5);
            assert_eq!((b - a, (a - (-middle - 22.5)).rem_euclid(360.0)), (45.0, 0.0), "{k}");
        }
        assert_eq!(enter(135.0, -135.0), [135.0, 225.0]);
        assert_eq!(typed([-45.0, 45.0], 1, -45.0, None), None);
        let above = Some([-90.0, 90.0]);
        assert_eq!(typed([20.0, 40.0], 1, 0.0, above), Some([0.0, 20.0]));
        assert_eq!(typed([20.0, 40.0], 0, 60.0, above), Some([60.0, 80.0]));
        assert_eq!((typed([20.0, 40.0], 1, 200.0, above), typed([20.0, 40.0], 0, 90.0, above)), (Some([20.0, 90.0]), None));
    }

    #[test]
    fn each_of_several_models_is_changed_by_itself() {
        let dir = std::env::temp_dir().join(format!("impure-wiring-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Image::new(8, 8, [9, 9, 9, 255]).save(&dir.join("a.png")).unwrap();
        let file = dir.join("thing.toml");
        let text = "# Mine.\nformat = 1\n[[model]]\nname = \"box\"\n\n[[model.part]]\nshape = { kind = \"block\", size = [1, 1, 1] }\n\n[[model.picture]]\nfile = \"a.png\"\nprojection = { kind = \"face\" }\n";
        std::fs::write(&file, text).unwrap();
        let mut s = State::new(file.clone(), None);
        assert!(!s.whole && s.names == ["box"], "a single model is what one wants to change");
        assert_eq!(s.whole().unwrap().scene.faces.len(), 6);

        // Another one, still empty: nothing to complain about, and nothing of the first one is shown for it.
        add(&mut s);
        assert!(!s.whole && s.model == 1 && s.loaded.is_none() && s.error.is_none(), "{:?}", s.error);
        s.edit("shape", |d| d.add_part("shape = { kind = \"plane\", size = [2, 1], facing = \"front\" }\n").map(|_| ()));
        s.edit("tall", |d| d.set_number(&path!["part", 0, "shape", "size", 1], 3.0));
        assert_eq!(s.loaded.as_ref().unwrap().model.faces[0].size.y, 3.0);
        assert_eq!(s.whole().unwrap().scene.faces.len(), 7);

        // Back to the first: it is as it was. Its own numbers begin with it.
        s.go(Some(0));
        assert_eq!((s.loaded.as_ref().unwrap().model.faces.len(), s.loaded.as_ref().unwrap().model.pictures.len()), (6, 1));
        s.edit("size", |d| d.set_number(&path!["part", 0, "shape", "size", 0], 4.0));
        assert!(s.text.contains("size = [4, 1, 1]") && s.text.contains("size = [2, 3]"), "{}", s.text);

        // The wiring, and all of it undone.
        s.go(None);
        s.edit_whole("shows", |d| ["box", "model-1"].iter().try_for_each(|n| d.add_show(n).map(|_| ())));
        s.edit_whole("around", |d| put(d, 1, "around", &[-30.0, 30.5]));
        s.done();
        s.edit_whole("repeat", |d| d.repeat_show(0, 4));
        assert_eq!(s.whole().unwrap().scene.faces.len(), 4 * 6 + 1, "{}", s.text);
        s.save(false);
        assert_eq!(State::new(file, None).whole().unwrap().scene.faces.len(), 25);
        while s.can_undo()[0] {
            s.undo(false);
        }
        assert!(s.text == text && s.names == ["box"] && s.loaded.is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
