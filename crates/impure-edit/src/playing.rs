//! Pictures with several frames: playing them, in which order, and which picture is which frame.

use crate::state::State;
use eframe::egui::{self, DragValue, TextEdit, Ui};
use impure::edit::Value;
use impure::path;

/// Numbers as somebody types them, with anything between them. None if there is something else, or a 0: frames count from 1.
fn numbers(text: &str) -> Option<Vec<i64>> {
    let words = text.split(|c: char| c == ',' || c.is_whitespace()).filter(|w| !w.is_empty());
    words.map(|w| w.parse().ok().filter(|n| *n > 0)).collect()
}

/// A text that counts when one is done with it.
fn text(ui: &mut Ui, what: &str, now: &str, wide: f32) -> Option<String> {
    let id = ui.scope_id().with(("text", what));
    let mut typed = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| now.into());
    let r = ui.add(TextEdit::singleline(&mut typed).desired_width(wide));
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(id));
        return Some(typed).filter(|t| t != now);
    }
    if r.changed() {
        ui.data_mut(|d| d.insert_temp(id, typed));
    }
    None
}

/// Only there if something moves.
pub fn bar(ui: &mut Ui, s: &mut State) {
    if s.count == 0 {
        return;
    }
    ui.horizontal(|ui| {
        if ui.button(if s.play.on { "Stop" } else { "Play" }).on_hover_text("Space").clicked() {
            toggle(s);
        }
        for (name, by) in [("<", s.count - 1), (">", 1)] {
            if ui.button(name).on_hover_text("One frame on or back").clicked() {
                s.stop_at((s.play.frame + by) % s.count);
            }
        }
        ui.label(format!("frame {} of {}", s.play.frame + 1, s.count));
        ui.separator();
        let said = s.file_table.contains_key("animation");
        let k = s.play.animation;
        if let Some(a) = s.animations.get(k).cloned() {
            if s.animations.len() > 1 {
                let mut to = k;
                egui::ComboBox::from_id_salt("animation").selected_text(&a.name).show_ui(ui, |ui| {
                    for (n, a) in s.animations.iter().enumerate() {
                        ui.selectable_value(&mut to, n, &a.name);
                    }
                });
                if to != k {
                    (s.play.animation, s.play.seconds) = (to, 0.0);
                    return;
                }
            }
            ui.push_id(k, |ui| {
                if said {
                    ui.weak("name");
                    if let Some(name) = text(ui, "name", &a.name, 80.0).filter(|n| !n.trim().is_empty()) {
                        s.done();
                        s.edit_whole("animation name", |d| d.set(&path!["animation", k, "name"], name.trim()));
                    }
                }
                ui.weak("fps");
                let mut fps = a.fps;
                if ui.add(DragValue::new(&mut fps).speed(0.1).range(0.1..=120.0).max_decimals(2)).changed() {
                    s.edit_whole(&format!("fps {k}"), |d| {
                        if !said {
                            d.add_animation(&a.name)?;
                        }
                        d.put(&path!["animation", k], "fps", 8)?;
                        d.set_number(&path!["animation", k, "fps"], fps.into())
                    });
                }
                ui.weak("order")
                    .on_hover_text("Frames by their numbers, one after the other. The same again holds it for longer. Empty: all of them");
                let now = a.frames.iter().map(|f| (f + 1).to_string()).collect::<Vec<_>>().join(" ");
                if let Some(typed) = text(ui, "order", &now, 160.0) {
                    match numbers(&typed) {
                        Some(all) => {
                            s.done();
                            s.edit_whole("order", |d| {
                                if !said {
                                    d.add_animation(&a.name)?;
                                }
                                if all.is_empty() {
                                    return d.forget(&path!["animation", k], "frames");
                                }
                                d.put(&path!["animation", k], "frames", all.into_iter().collect::<Value>())
                            });
                        }
                        None => s.note = Some("The order is numbers of frames, from 1".into()),
                    }
                }
            });
        }
        if ui.small_button("+").on_hover_text("Another animation, with the same frames in another order").clicked() {
            let free = |n: &String| !said || s.animations.iter().all(|a| a.name != *n);
            let name = (1..).map(|n| format!("animation-{n}")).find(free).unwrap_or_default();
            s.done();
            s.edit_whole("add animation", |d| d.add_animation(&name).map(|_| ()));
            (s.play.animation, s.play.seconds) = (s.animations.len().saturating_sub(1), 0.0);
        }
        if said && ui.small_button("x").on_hover_text("Take this animation out; the frames stay").clicked() {
            s.done();
            s.edit_whole("remove animation", |d| d.remove_animation(k));
        }
    });
}

pub fn toggle(s: &mut State) {
    s.play.on = !s.play.on;
    // From the beginning, or it would jump to wherever it was.
    s.play.seconds = 0.0;
}

/// The frames of the chosen picture: in which order, and how far each is moved.
pub fn frames(ui: &mut Ui, s: &mut State) {
    let k = s.picture;
    let Some(spec) = s.table.get("picture").and_then(|p| p.get(k)).cloned() else { return };
    if let Some(all) = spec.get("frames").and_then(|f| f.as_array()) {
        for (n, f) in all.iter().enumerate() {
            let file = f.as_str().or_else(|| f.get("file")?.as_str()).unwrap_or_default();
            let part = |i: usize| f.get("at").and_then(|a| a.get(i)?.as_integer()).unwrap_or(0) as i32;
            let mut at = [part(0), part(1)];
            ui.horizontal(|ui| {
                let name = std::path::Path::new(file).file_stem().unwrap_or_default().to_string_lossy();
                let row = ui.selectable_label(s.play.frame == n, format!("{}  {name}", n + 1));
                if row.on_hover_text(file).clicked() {
                    s.stop_at(n);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_enabled(all.len() > 1, egui::Button::new("x").small()).on_hover_text("Take it out; its file stays").clicked()
                    {
                        s.done();
                        s.edit("remove frame", |d| d.remove_frame(k, n));
                    }
                    for (name, first, to, can) in
                        [("down", n, n + 1, n + 1 < all.len()), ("up", n.wrapping_sub(1), n.wrapping_sub(1), n > 0)]
                    {
                        if ui.add_enabled(can, egui::Button::new(name).small()).clicked() {
                            s.done();
                            s.edit("swap frames", |d| d.swap_frames(k, first));
                            s.stop_at(to);
                        }
                    }
                    let mut moved = false;
                    // From right to left.
                    for (i, what) in [(1, "y "), (0, "x ")] {
                        let r = ui.add(DragValue::new(&mut at[i]).prefix(what).speed(0.1).range(-16384..=16384));
                        moved |=
                            r.on_hover_text("So many pixels to the right and down, if it was cut out smaller or is a little off").changed();
                    }
                    if moved {
                        s.edit(&format!("move frame {n}"), |d| d.move_frame(k, n, at));
                        s.stop_at(n);
                    }
                });
            });
        }
    }
    if spec.get("make").is_none()
        && spec.get("model").is_none()
        && ui.button("Add frames").on_hover_text("More pictures that take turns with this one, in the same place").clicked()
    {
        let new = crate::adding::Adding::frames(s);
        s.adding = Some(new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use impure::image::Image;

    #[test]
    fn an_order_is_typed_as_one_likes() {
        assert_eq!(numbers("1 2,3,  2"), Some(vec![1, 2, 3, 2]));
        assert_eq!((numbers(" "), numbers("1 0"), numbers("1 b")), (Some(vec![]), None, None));
    }

    #[test]
    fn a_still_picture_begins_to_move_and_its_frames_are_put_in_order() {
        let dir = std::env::temp_dir().join(format!("impure-play-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, c) in [("a", [255, 0, 0, 255]), ("b", [0, 255, 0, 255]), ("c", [0, 0, 255, 255])] {
            Image::new(8, 8, c).save(&dir.join(format!("{name}.png"))).unwrap();
        }
        let file = dir.join("m.toml");
        let text = "format = 1\n\n[[model]]\nname = \"m\"\n\n[[model.part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"front\" }\n\n\
                    # mine\n[[model.picture]]\nfile = \"a.png\"\nprojection = { kind = \"face\" }\n";
        std::fs::write(&file, text).unwrap();
        let mut s = State::new(file, None);
        assert!(s.count == 0 && s.animations.is_empty());
        s.edit("add frames", |d| d.add_frames(0, &["b.png".into(), "c.png".into()]));
        assert!(s.error.is_none() && s.note.is_none(), "{:?} {:?}\n{}", s.error, s.note, s.text);
        assert_eq!((s.count, s.loaded.as_ref().unwrap().model.pictures[0].name.as_str()), (3, "a"), "called as before");
        assert!(s.text.contains("# mine"), "{}", s.text);

        let seen = |s: &mut State, frame: usize| {
            s.stop_at(frame);
            // At once, without anything in between, as a button does it.
            let (l, now) = s.shown().unwrap();
            assert_eq!(now, frame);
            l.textures(now)[0].px[0].color
        };
        assert_eq!([seen(&mut s, 0)[0], seen(&mut s, 1)[1], seen(&mut s, 2)[2]], [255; 3]);
        s.edit("swap", |d| d.swap_frames(0, 0));
        assert_eq!([seen(&mut s, 0)[1], seen(&mut s, 1)[0]], [255; 2]);
        s.edit("move", |d| d.move_frame(0, 0, [2, 0]));
        assert!(s.text.contains("{ file = \"b.png\", at = [2, 0] }") && seen(&mut s, 0)[3] == 0, "{}", s.text);
        s.edit("move back", |d| d.move_frame(0, 0, [0, 0]));
        s.edit("remove", |d| d.remove_frame(0, 1));
        assert!(s.count == 2 && s.text.contains("frames = [\n    \"b.png\",\n    \"c.png\",\n]"), "{}", s.text);

        // Played by the clock, and in another order.
        s.edit_whole("order", |d| {
            d.add_animation("walk")?;
            d.put(&path!["animation", 0], "frames", [2i64, 1].into_iter().collect::<Value>())
        });
        assert!(s.error.is_none(), "{:?}\n{}", s.error, s.text);
        toggle(&mut s);
        let frames: Vec<usize> = (0..4).map(|_| (s.advance(0.13), s.play.frame).1).collect();
        assert_eq!(frames, [0, 1, 0, 1]);
        s.edit_whole("no order", |d| d.remove_animation(0));
        assert!(!s.text.contains("animation") && s.error.is_none(), "{}", s.text);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
