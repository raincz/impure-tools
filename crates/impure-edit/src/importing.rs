//! Shapes out of other files, such as the samples: found by hand, as nobody knows where these are on somebody's computer. What is chosen is
//! copied into the model, and from then on has nothing to do with the file it was in.

use crate::adding::{Folder, look, whole};
use crate::state::State;
use eframe::egui::{self, vec2};
use std::path::{Path, PathBuf};

pub struct Importing {
    dir: PathBuf,
    /// As somebody types it.
    typed: String,
    /// What there is in it, and what each file says of itself. None until somebody looked.
    there: Option<(Folder, Vec<String>)>,
}

impl Importing {
    /// Where one was last, or else where the model is.
    pub fn new(s: &State) -> Importing {
        Importing::at(s.shapes.clone().unwrap_or_else(|| whole(s.file.parent().unwrap_or(Path::new("")))))
    }

    fn at(dir: PathBuf) -> Importing {
        Importing { typed: dir.display().to_string(), dir, there: None }
    }
}

/// The comment a file begins with.
fn about(file: &Path) -> String {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let lines = text.lines().map_while(|l| l.strip_prefix('#')).map(str::trim);
    lines.collect::<Vec<_>>().join(" ")
}

pub fn show(ctx: &egui::Context, s: &mut State) {
    let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| whole(f.path())).collect());
    for f in dropped.iter().filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("toml"))) {
        import(s, f);
    }
    let Some(mut a) = s.importing.take() else { return };
    let (folder, texts) = a.there.take().unwrap_or_else(|| {
        let folder = look(&a.dir, "toml");
        let texts = folder.files.iter().map(|f| about(f)).collect();
        (folder, texts)
    });
    let (mut open, mut go, mut chosen) = (true, None, None);
    egui::Window::new("Add a shape from a file")
        .open(&mut open)
        .default_size([620.0, 460.0])
        .default_pos((ctx.content_rect().center() - vec2(310.0, 230.0)).max(egui::pos2(8.0, 30.0)))
        .collapsible(false)
        .max_height(ctx.content_rect().height() - 60.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let up = a.dir.parent().map(PathBuf::from);
                if ui.add_enabled(up.is_some(), egui::Button::new("Up")).clicked() {
                    go = up;
                }
                if ui.button("Model").on_hover_text("To the folder of the model").clicked() {
                    go = Some(whole(s.file.parent().unwrap_or(Path::new(""))));
                }
                let r = ui.add(egui::TextEdit::singleline(&mut a.typed).desired_width(ui.available_width()));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let to = whole(Path::new(a.typed.trim()));
                    if to.is_dir() {
                        go = Some(to);
                    } else if to.is_file() {
                        chosen = Some(to);
                    }
                }
            });
            ui.weak("Its shape is copied into this model, without its pictures. The library has some in samples/shapes");
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for f in &folder.folders {
                        if ui.button(format!("{}/", f.file_name().unwrap_or_default().to_string_lossy())).clicked() {
                            go = Some(f.clone());
                        }
                    }
                });
                if folder.files.is_empty() {
                    ui.weak("No TOML file in this folder.");
                }
                for (f, text) in folder.files.iter().zip(&texts) {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(f.file_stem().unwrap_or_default().to_string_lossy()).clicked() {
                            chosen = Some(f.clone());
                        }
                        ui.weak(text);
                    });
                }
            });
        });
    a.there = Some((folder, texts));
    if let Some(to) = go {
        a = Importing::at(to);
    }
    s.shapes = Some(a.dir.clone());
    // It stays open where that did not work.
    let done = chosen.is_some_and(|f| import(s, &f));
    s.importing = Some(a).filter(|_| open && !done);
}

/// All parts of the model in that file. Whether it worked; if not it is said why.
fn import(s: &mut State, file: &Path) -> bool {
    let before = s.text.clone();
    let mut names = Vec::new();
    s.done();
    match std::fs::read_to_string(file) {
        Ok(text) => s.edit("import shape", |d| {
            names = d.add_parts_of(&text)?;
            Ok(())
        }),
        Err(e) => s.note = Some(e.to_string()),
    }
    if s.text == before {
        let why = s.note.take().unwrap_or_default();
        s.note = Some(format!("{}: {why}", file.display()));
        return false;
    }
    // The new one, and all of it to be seen.
    let is_new = |n: &str| names.first().is_some_and(|p| n.strip_prefix(p.as_str()).is_some_and(|r| r.starts_with('.')));
    s.face = s.loaded.as_ref().and_then(|l| l.model.faces.iter().position(|f| is_new(&f.name))).unwrap_or(s.face);
    s.reset_view();
    s.note = Some(format!("Added {}", names.join(", ")));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_model_begins_with_shapes_from_files() {
        let samples = whole(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/shapes"));
        let there = look(&samples, "toml").files;
        assert!(there.len() >= 6 && about(&samples.join("arch.toml")).starts_with("A wall"));
        let mut s = State::new(std::env::temp_dir().join(format!("impure-import-{}/new.toml", std::process::id())), None);
        assert!(s.empty());
        for name in ["arch", "block", "arch"] {
            assert!(import(&mut s, &samples.join(format!("{name}.toml"))), "{:?}", s.note);
            assert!(s.error.is_none(), "{:?}", s.error);
        }
        let l = s.loaded.as_ref().unwrap();
        let has = |n: &str| l.model.faces.iter().any(|f| f.name == n);
        assert!(has("arch.lining") && has("block.top") && has("arch-2.lining") && l.model.built_in.is_empty(), "{}", s.text);
        assert!(l.model.faces[s.face].name.starts_with("arch-2."), "the last one is chosen");
        // Each can be taken back by itself, and what does not work leaves all as it was.
        s.undo(false);
        assert!(!s.text.contains("arch-2"));
        let before = s.text.clone();
        assert!(!import(&mut s, &samples.join("nothing.toml")) && s.text == before && s.note.as_ref().unwrap().contains("nothing.toml"));
    }
}
