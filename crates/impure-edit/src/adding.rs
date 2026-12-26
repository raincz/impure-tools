//! Choosing a picture for the model, and where it begins: near enough to be seen, for anchors and a fit to put it right.

use crate::floating::{Plane, side_of};
use crate::state::{Loaded, Orbit, State};
use eframe::egui::{self, Color32, ColorImage, RichText, TextureHandle, TextureOptions, vec2};
use impure::glam::{Quat, Vec2, Vec3};
use impure::image::Image;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// How a picture was drawn, as far as one can say by looking at it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    /// Like the picture that was chosen before.
    Alike,
    /// Floating beside the model.
    Plane,
    Steps,
    Camera,
    Isometric,
    /// Straight onto the chosen face.
    Face,
}

const KINDS: [(Drawn, &str, &str); 6] = [
    (
        Drawn::Plane,
        "Floating plane",
        "It floats beside the model, and its pixels go straight from there onto whatever they meet. Move and turn it as you like",
    ),
    (Drawn::Alike, "Like the chosen one", "The same law of perspective, from the same place"),
    (Drawn::Steps, "In steps", "As in dungeon crawlers: things are smaller by a fixed amount with each step away"),
    (Drawn::Camera, "Perspective", "A true one, for now from where the model is seen now"),
    (Drawn::Isometric, "Isometric", "Aslant from above, and nothing gets smaller"),
    (Drawn::Face, "Onto the face", "The whole picture on the whole of the chosen face"),
];

/// What several pictures are to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum As {
    Each,
    /// They take turns: one picture with as many frames.
    Frames,
    /// The same, after those the chosen picture has.
    More,
}

pub struct Adding {
    /// What becomes of them.
    are: As,
    /// The folder one is in.
    dir: PathBuf,
    /// As somebody types it.
    typed: String,
    /// What there is in it. None until somebody looked.
    there: Option<Folder>,
    search: String,
    chosen: Vec<PathBuf>,
    drawn: Drawn,
    small: HashMap<PathBuf, Option<(TextureHandle, [usize; 2])>>,
}

#[derive(Default)]
pub struct Folder {
    pub folders: Vec<PathBuf>,
    /// Those of the kind one looks for.
    pub files: Vec<PathBuf>,
}

impl Adding {
    /// Where one was last, or else where the model is.
    pub fn new(s: &State) -> Adding {
        Adding::at(s.browsed.clone().unwrap_or_else(|| whole(&s.art())), Vec::new())
    }

    /// The same, for more frames of the chosen picture.
    pub fn frames(s: &State) -> Adding {
        Adding { are: As::More, ..Adding::new(s) }
    }

    fn at(dir: PathBuf, chosen: Vec<PathBuf>) -> Adding {
        let typed = dir.display().to_string();
        Adding { are: As::Each, dir, typed, there: None, search: String::new(), chosen, drawn: Drawn::Plane, small: HashMap::new() }
    }

    fn go(&mut self, to: PathBuf) {
        (self.typed, self.dir, self.there) = (to.display().to_string(), to, None);
        self.search.clear();
    }
}

/// `kind`: what the names of the files end in.
pub fn look(dir: &Path, kind: &str) -> Folder {
    let mut out = Folder::default();
    let Ok(all) = std::fs::read_dir(dir) else { return out };
    for e in all.flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')) {
        let path = e.path();
        // Through anchors as well.
        if path.is_dir() {
            out.folders.push(path);
        } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case(kind)) {
            out.files.push(path);
        }
    }
    out.folders.sort();
    out.files.sort();
    out
}

/// The whole path of what may be given from here.
pub fn whole(p: &Path) -> PathBuf {
    let p = if p.as_os_str().is_empty() { Path::new(".") } else { p };
    p.canonicalize().unwrap_or_else(|_| p.into())
}

/// How to come to a file from a folder: so a model and its pictures can be moved together. As a whole path if they have nothing in common.
fn from_there(dir: &Path, file: &Path) -> PathBuf {
    let (dir, file) = (whole(dir), whole(file));
    let same = dir.components().zip(file.components()).take_while(|(a, b)| a == b).count();
    // The first one is only the root of all.
    if same < 2 || !dir.is_absolute() {
        return file;
    }
    let up = std::iter::repeat_n(std::path::Component::ParentDir, dir.components().count() - same);
    up.chain(file.components().skip(same)).collect()
}

/// Left, top, right and bottom of what is on it.
pub fn content(i: &Image) -> [usize; 4] {
    let there = || (0..i.px.len()).filter(|&k| i.px[k][3] > 0).map(|k| (k % i.w, k / i.w));
    let ends = |v: fn((usize, usize)) -> usize| Some((there().map(v).min()?, there().map(v).max()? + 1));
    match (ends(|p| p.0), ends(|p| p.1)) {
        (Some((l, r)), Some((t, b))) => [l, t, r, b],
        _ => [0, 0, i.w, i.h],
    }
}

pub fn show(ctx: &egui::Context, s: &mut State) {
    // Dropped on the window: chosen already.
    let mut dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| whole(f.path())).collect());
    // Those are shapes.
    dropped.retain(|f| f.extension().is_none_or(|x| !x.eq_ignore_ascii_case("toml")));
    // Nobody said in which order; so that 2 comes before 10.
    dropped.sort_by_key(|f| (f.as_os_str().len(), f.clone()));
    if let Some(dir) = dropped.first().and_then(|f| f.parent()).filter(|_| s.loaded.is_some()) {
        s.adding = Some(Adding::at(dir.into(), dropped.clone()));
    }
    let Some(mut a) = s.adding.take() else { return };
    let Some(l) = &s.loaded else { return };
    let some = !l.model.pictures.is_empty();
    if !some && a.drawn == Drawn::Alike {
        a.drawn = Drawn::Plane;
    }
    let face = l.model.faces[s.face].name.clone();
    // Not to one that is made here.
    let chosen = l.model.pictures.get(s.picture).filter(|p| p.file.is_some()).map(|p| p.name.clone());
    if chosen.is_none() && a.are == As::More {
        a.are = As::Frames;
    }
    let there = a.there.take().unwrap_or_else(|| look(&a.dir, "png"));
    let (mut open, mut add, mut go) = (true, false, None);
    egui::Window::new("Add pictures")
        .open(&mut open)
        .default_size([700.0, 600.0])
        .default_pos((ctx.content_rect().center() - vec2(330.0, 310.0)).max(egui::pos2(8.0, 30.0)))
        .collapsible(false)
        .max_height(ctx.content_rect().height() - 60.0)
        .max_width(ctx.content_rect().width() - 20.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let up = a.dir.parent().map(PathBuf::from);
                if ui.add_enabled(up.is_some(), egui::Button::new("Up")).clicked() {
                    go = up;
                }
                if ui.button("Model").on_hover_text("To the folder of the model").clicked() {
                    go = Some(whole(s.file.parent().unwrap_or(Path::new(""))));
                }
                let r = ui.add(egui::TextEdit::singleline(&mut a.typed).desired_width(ui.available_width() - 170.0));
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let to = whole(Path::new(a.typed.trim()));
                    if to.is_dir() {
                        go = Some(to);
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut a.search).hint_text("search here").desired_width(ui.available_width()));
            });
            let low = a.search.to_lowercase();
            let name = |f: &Path| f.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let fits = |f: &&PathBuf| name(f).to_lowercase().contains(&low);
            // At the bottom, whatever there is above: one must always be able to reach it.
            egui::Panel::bottom("what to do").show(ui, |ui| {
                ui.add_space(4.0);
                let names: Vec<String> = a.chosen.iter().map(|f| name(f)).collect();
                ui.label(match names.len() {
                    0 => RichText::new("Click the pictures to add, as many as you like").weak(),
                    1..=6 => RichText::new(names.join(", ")).strong(),
                    n => RichText::new(format!("{n} pictures")).strong(),
                });
                if names.len() > 1 || a.are == As::More {
                    ui.horizontal_wrapped(|ui| {
                        ui.weak("they are");
                        ui.selectable_value(&mut a.are, As::Each, "Different pictures");
                        ui.selectable_value(&mut a.are, As::Frames, "Frames of one")
                            .on_hover_text("They take turns, in the order they were clicked");
                        if let Some(name) = &chosen {
                            ui.selectable_value(&mut a.are, As::More, format!("More frames of {name}"));
                        }
                    });
                }
                let more = a.are == As::More;
                ui.add_enabled_ui(!more, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.weak("put on as");
                        for (kind, name, what) in KINDS {
                            // Never broken: rather all of it on the next line.
                            let button = egui::Button::selectable(a.drawn == kind, name).wrap_mode(egui::TextWrapMode::Extend);
                            if ui.add_enabled(some || kind != Drawn::Alike, button).on_hover_text(what).clicked() {
                                a.drawn = kind;
                            }
                        }
                    })
                });
                ui.weak(match a.drawn {
                    _ if more => "They lie exactly as the frames it has.".to_string(),
                    Drawn::Plane => "It begins before the side of the model you look at.".to_string(),
                    Drawn::Face => format!("On the whole of {face}, and on nothing else."),
                    _ => format!("It begins about where {face} is, and lands on all that it sees. Points say better where it belongs."),
                });
                let button = if names.len() > 1 { format!("Add {}", names.len()) } else { "Add".into() };
                add = ui.add_enabled(!names.is_empty(), egui::Button::new(button)).clicked();
            });
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for f in there.folders.iter().filter(fits) {
                        if ui.button(format!("{}/", name(f))).clicked() {
                            go = Some(f.clone());
                        }
                    }
                });
                if there.files.is_empty() {
                    ui.weak("No PNG file in this folder.");
                }
                ui.horizontal_wrapped(|ui| {
                    for f in there.files.iter().filter(fits) {
                        if thumb(ui, f, &mut a.small, a.chosen.contains(f), 92.0) {
                            // Again: not this one after all.
                            match a.chosen.iter().position(|c| c == f) {
                                Some(i) => drop(a.chosen.remove(i)),
                                None => a.chosen.push(f.clone()),
                            }
                        }
                    }
                });
            });
        });
    a.there = Some(there);
    if let Some(to) = go {
        a.go(to);
    }
    s.browsed = Some(a.dir.clone());
    if !add {
        s.adding = Some(a).filter(|_| open);
        return;
    }
    let art = s.art();
    let mut wrong = Vec::new();
    if a.are != As::Each && (a.chosen.len() > 1 || a.are == As::More) {
        // All or none, or their order would not be the one that was meant.
        let images: Vec<_> = a.chosen.iter().map(|f| Image::load(f)).collect();
        wrong.extend(images.iter().filter_map(|i| i.as_ref().err().map(|e| e.to_string())));
        if wrong.is_empty() {
            let files: Vec<PathBuf> = a.chosen.iter().map(|f| from_there(&art, f)).collect();
            match images.into_iter().next() {
                Some(Ok(first)) if a.are == As::Frames => put_frames(s, &files, &first, a.drawn),
                _ => more_frames(s, &files),
            }
            a.chosen.clear();
        }
    } else {
        for file in std::mem::take(&mut a.chosen) {
            match Image::load(&file) {
                Ok(image) => put(s, &from_there(&art, &file), &image, a.drawn),
                Err(e) => {
                    wrong.push(e.to_string());
                    a.chosen.push(file);
                }
            }
        }
    }
    if !wrong.is_empty() {
        s.note = Some(wrong.join("; "));
        s.adding = Some(a);
    }
}

/// One of the pictures, small. Whether it was clicked.
fn thumb(
    ui: &mut egui::Ui,
    file: &Path,
    small: &mut HashMap<PathBuf, Option<(TextureHandle, [usize; 2])>>,
    chosen: bool,
    side: f32,
) -> bool {
    let made = small.entry(file.to_path_buf()).or_insert_with(|| {
        let i = Image::load(file).ok()?;
        // Only what is on it: many are a small thing on a large empty page.
        let [l, t, r, b] = content(&i);
        let px = (t..b).flat_map(|y| (l..r).map(move |x| (x, y))).map(|(x, y)| i.get(x, y));
        let px = px.map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])).collect();
        let size = [r - l, b - t];
        Some((ui.ctx().load_texture(file.to_string_lossy(), ColorImage::new(size, px), TextureOptions::NEAREST), size))
    });
    let (rect, r) = ui.allocate_exact_size(vec2(side, side + 14.0), egui::Sense::click());
    let around = if chosen { ui.visuals().selection.bg_fill } else { Color32::from_gray(if r.hovered() { 60 } else { 45 }) };
    ui.painter().rect_filled(rect, 3.0, around);
    if let Some((t, [w, h])) = made {
        let scale = ((side - 8.0) / *w as f32).min((side - 8.0) / *h as f32);
        let at = egui::Rect::from_center_size(rect.center() - vec2(0.0, 7.0), vec2(*w as f32, *h as f32) * scale);
        let all = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(t.id(), at, all, Color32::WHITE);
    }
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    let short: String = name.chars().take(15).collect();
    let at = rect.center_bottom() - vec2(0.0, 2.0);
    ui.painter().text(at, egui::Align2::CENTER_BOTTOM, short, egui::FontId::proportional(11.0), Color32::LIGHT_GRAY);
    r.on_hover_text(file.display().to_string()).clicked()
}

/// Paths in a model have the same strokes everywhere.
fn written(file: &Path) -> String {
    file.to_string_lossy().replace('\\', "/")
}

fn more_frames(s: &mut State, files: &[PathBuf]) {
    let (k, files) = (s.picture, files.iter().map(|f| written(f)).collect::<Vec<_>>());
    s.done();
    s.edit("add frames", |d| d.add_frames(k, &files));
}

/// One picture that has all of these, one after the other. `first`: what is in the first of them.
fn put_frames(s: &mut State, files: &[PathBuf], first: &Image, drawn: Drawn) {
    let before = s.loaded.as_ref().map_or(0, |l| l.model.pictures.len());
    put(s, &files[0], first, drawn);
    if s.loaded.as_ref().is_some_and(|l| l.model.pictures.len() > before) {
        more_frames(s, &files[1..]);
    }
}

/// Into the model, chosen, and beside it for the first anchors.
pub fn put(s: &mut State, file: &Path, image: &Image, drawn: Drawn) {
    let Some(l) = &s.loaded else { return };
    let last = l.model.pictures.len();
    let stem = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let taken = |n: &str| l.model.pictures.iter().any(|p| p.name == n);
    let name = std::iter::once(stem.clone()).chain((2..).map(|k| format!("{stem}-{k}"))).find(|n| !taken(n)).unwrap_or_default();
    let said = if name == stem { String::new() } else { format!("name = {name:?}\n") };
    let alike = s.table.get("picture").and_then(|p| p.get(s.picture)).filter(|_| drawn == Drawn::Alike);
    let how = match alike.and_then(|p| Some((p, p.get("projection")?))) {
        Some((p, projection)) => {
            let more = ["turn", "at"].iter().filter_map(|k| Some(format!("{k} = {}\n", p.get(k)?)));
            more.collect::<String>() + &format!("projection = {projection}\n")
        }
        None => begin(l, s.face, &s.orbit, image, drawn),
    };
    let path = written(file);
    s.done();
    s.edit("add picture", |d| d.add_picture(&format!("{said}file = {path:?}\n{how}")).map(|_| ()));
    if s.loaded.as_ref().is_some_and(|l| l.model.pictures.len() > last) {
        (s.picture, s.filter) = (last, None);
        s.flat = false;
        s.float = true;
        match drawn {
            Drawn::Plane => crate::floating::step_back(s),
            Drawn::Face => {}
            // Where these were drawn from is only a guess, and points say it better.
            _ => s.open_anchors(true),
        }
    }
}

/// Turn, place and projection so that the chosen face lies about where there is something in the picture, and as large.
fn begin(l: &Loaded, face: usize, orbit: &Orbit, image: &Image, drawn: Drawn) -> String {
    let f = &l.model.faces[face];
    let [left, top, right, bottom] = content(image).map(|v| v as f32);
    let (wide, middle) = (right - left, Vec2::new((left + right) / 2.0, (top + bottom) / 2.0));
    let n = f.normal();
    // By quarters: what stands is mostly drawn from one of its sides.
    let turn = if n.y.abs() > 0.7 { 0.0 } else { (-n.x.atan2(n.z).to_degrees() / 90.0).round() * 90.0 + 0.0 };
    let center = Quat::from_rotation_y(f32::to_radians(turn)) * f.at(f.size / 2.0);
    let pixels = wide / f.size.x.max(1e-3);
    let all = || l.model.faces.iter().flat_map(|f| f.corners.iter().copied());
    let (least, most) = (all().fold(Vec3::INFINITY, Vec3::min), all().fold(Vec3::NEG_INFINITY, Vec3::max));
    let (whole, heart) = (least.distance(most).max(1e-3), (least + most) / 2.0);
    let r = |v: f32| (v * 1e3).round() / 1e3 + 0.0;
    match drawn {
        Drawn::Plane | Drawn::Alike => {
            let [turn, tilt] = side_of(orbit.yaw, orbit.pitch);
            let plane = Plane::before(&l.model, turn, tilt, content(image), [image.w, image.h]);
            format!("projection = {}\n", plane.text())
        }
        Drawn::Steps => format!(
            "turn = {turn}\nat = {:?}\nprojection = {{ kind = \"steps\", sizes = [{}, {}], between = \"perspective\", middle = {:?}, eye = {} }}\n",
            [r(-center.x), 0.0, r(-center.z)],
            r(pixels),
            r(pixels * 0.65),
            [r(middle.x), r(middle.y)],
            r(center.y)
        ),
        Drawn::Camera => {
            let eye = orbit.to + orbit.axes()[2] * orbit.away;
            let focal = wide / (whole * 0.8) * eye.distance(heart);
            let (eye, to) = (eye.to_array().map(r), heart.to_array().map(r));
            let middle = [r(middle.x), r(middle.y)];
            format!("projection = {{ kind = \"camera\", eye = {eye:?}, to = {to:?}, focal = {}, middle = {middle:?} }}\n", r(focal))
        }
        Drawn::Isometric => {
            let p = wide / (whole * 1.1);
            let (x, y, z) = (Vec2::new(p * 0.7, p * 0.35), Vec2::new(0.0, -p * 0.8), Vec2::new(-p * 0.7, p * 0.35));
            let origin = middle - x * heart.x - y * heart.y - z * heart.z;
            let [o, x, y, z] = [origin, x, y, z].map(|v| [r(v.x), r(v.y)]);
            format!("projection = {{ kind = \"linear\", origin = {o:?}, x = {x:?}, y = {y:?}, z = {z:?} }}\n")
        }
        Drawn::Face => format!("projection = {{ kind = \"face\" }}\nturn = 0\nshows = [{:?}]\n", f.name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use impure::remap::Source;

    #[test]
    fn a_model_is_made_from_nothing_and_every_kind_of_picture_is_seen_at_once() {
        let dir = std::env::temp_dir().join(format!("impure-new-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("art/more")).unwrap();
        // A small thing on a large page.
        let image =
            Image::from_fn(100, 80, |x, y| if (30..70).contains(&x) && (20..60).contains(&y) { [200, 100, 50, 255] } else { [0; 4] });
        image.save(&dir.join("art/more/thing.png")).unwrap();
        let file = dir.join("new.toml");
        let mut s = State::new(file.clone(), Some(dir.join("art")));
        assert!(s.new && s.loaded.is_none() && s.error.is_none(), "{:?}", s.error);

        s.edit("shape", |d| d.add_part("name = \"block\"\nshape = { kind = \"block\", size = [1.0, 1.0, 1.0] }\n").map(|_| ()));
        s.reset_view();
        assert!(s.loaded.is_some() && s.error.is_none());
        let art = look(&s.art(), "png");
        assert!(art.files.is_empty() && art.folders == [dir.join("art/more")]);
        let found = look(&art.folders[0], "png").files;
        assert_eq!(found, [dir.join("art/more/thing.png")]);
        let found = [from_there(&s.art(), &found[0])];
        assert_eq!(found, [PathBuf::from("more/thing.png")]);
        for (k, (drawn, ..)) in KINDS.into_iter().filter(|k| k.0 != Drawn::Alike).chain([KINDS[1]]).enumerate() {
            put(&mut s, &found[0], &image, drawn);
            let l = s.loaded.as_ref().unwrap();
            assert!(s.error.is_none() && s.picture == k && l.model.pictures.len() == k + 1, "{drawn:?} {:?} {:?}", s.error, s.note);
            let shown: f32 = l.remap.textures.iter().map(|t| t.scores[k].shows).fold(0.0, f32::max);
            // Onto a face goes the whole page, of which the thing is a fifth; and the last one is like that.
            assert!(shown > if matches!(drawn, Drawn::Face | Drawn::Alike) { 0.15 } else { 0.5 }, "{drawn:?}: {shown}\n{}", s.text);
        }
        assert_eq!(s.loaded.as_ref().unwrap().model.pictures[1].name, "thing-2", "none is called like another");
        // Straight on, it is on the face just as it is.
        let t = &s.loaded.as_ref().unwrap().remap.textures[0];
        assert!(t.share(|t| t.source == Source::Open) == 0.0);

        // And away again, down to none, and back.
        let all = s.text.clone();
        for left in (0..KINDS.len()).rev() {
            s.picture = left / 2;
            s.remove_picture();
            let l = s.loaded.as_ref().unwrap();
            assert!(s.error.is_none() && l.model.pictures.len() == left && s.picture <= left.saturating_sub(1), "{:?}", s.error);
        }
        assert!(!s.text.contains("[[model.picture]]"), "{}", s.text);
        for _ in 0..KINDS.len() {
            s.undo(false);
        }
        assert_eq!(s.text, all);

        s.save(false);
        assert!(!s.new && !s.changed());
        let again = State::new(file, Some(dir.join("art")));
        assert_eq!(again.loaded.unwrap().model.pictures.len(), KINDS.len());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_picture_is_found_from_the_model() {
        let dir = whole(&std::env::temp_dir()).join(format!("impure-from-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("models/deep")).unwrap();
        std::fs::create_dir_all(dir.join("art")).unwrap();
        let file = dir.join("art/a.png");
        std::fs::write(&file, "").unwrap();
        assert_eq!(from_there(&dir.join("art"), &file), Path::new("a.png"));
        assert_eq!(from_there(&dir.join("models/deep"), &file), Path::new("../../art/a.png"));
        assert_eq!(from_there(&dir.join("models"), &dir.join("models/../art/a.png")), Path::new("../art/a.png"));
        assert_eq!(whole(&dir.join("models/deep").join("../../art/a.png")), file);
        // Nothing in common: only the whole path leads there.
        assert_eq!(from_there(Path::new("/usr"), &file), file);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
