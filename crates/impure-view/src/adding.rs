//! Choosing a picture for the model, and where it begins: near enough to be seen, for links and a fit to put it right.

use crate::state::{Large, Loaded, Orbit, State};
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
    Flat,
    Steps,
    Camera,
    Isometric,
    /// Straight onto the chosen face.
    Face,
}

const KINDS: [(Drawn, &str, &str); 6] = [
    (Drawn::Alike, "Like the chosen one", "The same law of perspective, from the same place"),
    (Drawn::Flat, "Straight on", "Without perspective, as the chosen face is seen from before it"),
    (Drawn::Steps, "In steps", "As in dungeon crawlers: things are smaller by a fixed amount with each step away"),
    (Drawn::Camera, "Perspective", "A true one, for now from where the model is seen now"),
    (Drawn::Isometric, "Isometric", "Aslant from above, and nothing gets smaller"),
    (Drawn::Face, "Onto the face", "The whole picture on the whole of the chosen face"),
];

pub struct Adding {
    /// What there is in the folder, by its path from there. None until somebody looked.
    files: Option<Vec<PathBuf>>,
    search: String,
    chosen: Option<PathBuf>,
    drawn: Drawn,
    small: HashMap<PathBuf, Option<(TextureHandle, [usize; 2])>>,
}

impl Default for Adding {
    fn default() -> Adding {
        Adding { files: None, search: String::new(), chosen: None, drawn: Drawn::Alike, small: HashMap::new() }
    }
}

/// So deep and so many, or somebody's whole disk is searched.
const DEEP: usize = 5;
const MOST: usize = 5000;

fn look(dir: &Path, from: &Path, deep: usize, out: &mut Vec<PathBuf>) {
    let Ok(all) = std::fs::read_dir(dir) else { return };
    for e in all.flatten() {
        let (path, name) = (e.path(), e.file_name());
        if name.to_string_lossy().starts_with('.') || out.len() >= MOST {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() && deep > 0 => look(&path, from, deep - 1, out),
            Ok(t) if !t.is_dir() && path.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) => {
                out.extend(path.strip_prefix(from).ok().map(PathBuf::from));
            }
            _ => {}
        }
    }
}

/// Left, top, right and bottom of what is on it.
fn content(i: &Image) -> [usize; 4] {
    let there = || (0..i.px.len()).filter(|&k| i.px[k][3] > 0).map(|k| (k % i.w, k / i.w));
    let ends = |v: fn((usize, usize)) -> usize| Some((there().map(v).min()?, there().map(v).max()? + 1));
    match (ends(|p| p.0), ends(|p| p.1)) {
        (Some((l, r)), Some((t, b))) => [l, t, r, b],
        _ => [0, 0, i.w, i.h],
    }
}

pub fn show(ctx: &egui::Context, s: &mut State) {
    // Dropped on the window: chosen already.
    let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
    if let Some(path) = dropped.filter(|_| s.loaded.is_some()) {
        let art = s.art();
        let of = |p: &Path| p.canonicalize().unwrap_or(p.into());
        let within = of(&path).strip_prefix(of(&art)).map(PathBuf::from);
        s.adding = Some(Adding { chosen: Some(within.unwrap_or(path)), ..Adding::default() });
    }
    let Some(mut a) = s.adding.take() else { return };
    let art = s.art();
    let files = a.files.get_or_insert_with(|| {
        let mut out = Vec::new();
        look(&art, &art, DEEP, &mut out);
        out.sort();
        out
    });
    let Some(l) = &s.loaded else { return };
    let some = !l.model.pictures.is_empty();
    if !some && a.drawn == Drawn::Alike {
        a.drawn = Drawn::Flat;
    }
    let face = l.model.faces[s.face].name.clone();
    let (mut open, mut add) = (true, false);
    egui::Window::new("Add picture")
        .open(&mut open)
        .default_size([560.0, 560.0])
        .default_pos(ctx.content_rect().center() - vec2(380.0, 290.0))
        .collapsible(false)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.weak("search");
                ui.text_edit_singleline(&mut a.search);
                ui.weak(format!("in {}", art.display()));
            });
            let low = a.search.to_lowercase();
            let found: Vec<&PathBuf> = files.iter().filter(|f| f.to_string_lossy().to_lowercase().contains(&low)).collect();
            if files.is_empty() {
                ui.label("There is no PNG file in this folder. Start the viewer with --art FOLDER, or drop a file on the window.");
            }
            const SIDE: f32 = 92.0;
            let columns = ((ui.available_width() / (SIDE + 8.0)) as usize).max(1);
            let rows = found.len().div_ceil(columns);
            egui::ScrollArea::vertical().max_height(ui.available_height() - 150.0).auto_shrink([false, false]).show_rows(
                ui,
                SIDE + 20.0,
                rows,
                |ui, range| {
                    for row in range {
                        ui.horizontal(|ui| {
                            for f in found.iter().skip(row * columns).take(columns) {
                                if thumb(ui, &art, f, &mut a.small, a.chosen.as_ref() == Some(*f), SIDE) {
                                    a.chosen = Some((*f).clone());
                                }
                            }
                        });
                    }
                },
            );
            ui.separator();
            ui.label(match &a.chosen {
                Some(f) => RichText::new(f.display().to_string()).strong(),
                None => RichText::new("Choose a picture").weak(),
            });
            ui.horizontal_wrapped(|ui| {
                ui.weak("drawn");
                for (kind, name, what) in KINDS {
                    ui.add_enabled_ui(some || kind != Drawn::Alike, |ui| ui.selectable_value(&mut a.drawn, kind, name).on_hover_text(what));
                }
            });
            ui.weak(format!(
                "It begins at the chosen face, {face}. A guess is enough: links and a fit put it right, and all can be changed."
            ));
            add = ui.add_enabled(a.chosen.is_some(), egui::Button::new("Add")).clicked();
        });
    if !add {
        if open {
            s.adding = Some(a);
        }
        return;
    }
    let Some(file) = &a.chosen else { return };
    match Image::load(&art.join(file)) {
        Ok(image) => {
            put(s, file, &image, a.drawn);
        }
        Err(e) => {
            s.note = Some(e.to_string());
            s.adding = Some(a);
        }
    }
}

/// One of the pictures, small. Whether it was clicked.
fn thumb(
    ui: &mut egui::Ui,
    art: &Path,
    file: &PathBuf,
    small: &mut HashMap<PathBuf, Option<(TextureHandle, [usize; 2])>>,
    chosen: bool,
    side: f32,
) -> bool {
    let made = small.entry(file.clone()).or_insert_with(|| {
        let i = Image::load(&art.join(file)).ok()?;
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

/// Into the model, chosen, and beside it for the first links.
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
    // Paths in a model have the same strokes everywhere.
    let path = file.to_string_lossy().replace('\\', "/");
    s.done();
    s.edit("add picture", |d| d.add_picture(&format!("{said}file = {path:?}\n{how}")).map(|_| ()));
    if s.loaded.as_ref().is_some_and(|l| l.model.pictures.len() > last) {
        (s.picture, s.filter) = (last, None);
        s.large = if drawn == Drawn::Face { s.large } else { Large::Match };
    }
}

/// Turn, place and projection so that the chosen face lies about where there is something in the picture, and as large.
fn begin(l: &Loaded, face: usize, orbit: &Orbit, image: &Image, drawn: Drawn) -> String {
    let (f, tall) = (&l.model.faces[face], l.model.tall);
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
        Drawn::Flat | Drawn::Alike => {
            let (from, up) = if n.y > 0.7 {
                (", from = \"above\"", -center.z)
            } else if n.y < -0.7 {
                (", from = \"below\"", center.z)
            } else {
                ("", center.y)
            };
            let origin = [r(middle.x - center.x * pixels), r(middle.y + up * pixels / tall)];
            format!("turn = {turn}\nprojection = {{ kind = \"flat\", pixels = {}, origin = {origin:?}{from} }}\n", r(pixels))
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
        let mut found = Vec::new();
        look(&s.art(), &s.art(), DEEP, &mut found);
        assert_eq!(found, [PathBuf::from("more/thing.png")]);
        for (k, (drawn, ..)) in KINDS.into_iter().filter(|k| k.0 != Drawn::Alike).chain([KINDS[0]]).enumerate() {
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
        assert!(!s.text.contains("[[picture]]"), "{}", s.text);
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
    fn a_picture_straight_on_lies_right_on_every_side() {
        let dir = std::env::temp_dir().join(format!("impure-side-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let image = Image::from_fn(40, 20, |x, y| [x as u8 * 6, y as u8 * 12, 100, 255]);
        image.save(&dir.join("a.png")).unwrap();
        let mut s = State::new(dir.join("new.toml"), None);
        s.edit("shape", |d| d.add_part("at = [3, 1, -2]\nshape = { kind = \"block\", size = [2, 1, 2] }\n").map(|_| ()));
        for face in 0..6 {
            s.face = face;
            put(&mut s, Path::new("a.png"), &image, Drawn::Flat);
            let l = s.loaded.as_ref().unwrap();
            let (f, p) = (&l.model.faces[face], &l.model.pictures[face]);
            let at = |on: Vec2| p.place(&l.model.faces, face, on * f.size).unwrap().truncate();
            assert!(
                at(Vec2::ZERO).x.abs() < 0.1 && (at(Vec2::ONE).x - 40.0).abs() < 0.1,
                "{}: {} {}",
                f.name,
                at(Vec2::ZERO),
                at(Vec2::ONE)
            );
            assert!((at(Vec2::splat(0.5)).y - 10.0).abs() < 0.1 && at(Vec2::ONE).y > at(Vec2::ZERO).y, "{}", f.name);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
