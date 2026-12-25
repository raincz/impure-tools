//! An **impure**: one object made of several models, and what says which of them is shown from where. Each [model](crate::model) is complete
//! in itself and knows nothing of the others. The object only wires them together: some are always there, some take turns, some join others.
//!
//! The angle is always that between the front of the object, which looks along +z, and who looks at it. What a game takes for that, where
//! the player stands or which way they look, and which way it turns the object, is its own business; [`angles`] and [`Show::much`] are all
//! it needs.
//!
//! Very often there is only one model, shown from everywhere, and then nothing needs to be said about that.

use crate::Result;
use crate::geometry::Face;
use crate::image::Image;
use crate::model::{Model, Spec};
use crate::projection::View;
use crate::raster::{Hits, hits_in_order};
use crate::remap::Texture;
use glam::{Quat, Vec2, Vec3};
use serde::Deserialize;
use std::path::{Component, Path, PathBuf};
use toml::{Table, Value};

/// A whole file, only to find what is wrong in it, and in which line.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct FileSpec {
    format: u32,
    name: Option<String>,
    tall: Option<f32>,
    resolved: Option<bool>,
    #[serde(default)]
    show: Vec<ShowSpec>,
    #[serde(default)]
    animation: Vec<AnimationSpec>,
    #[serde(default)]
    model: Vec<Spec>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnimationSpec {
    name: String,
    #[serde(default = "usual_fps")]
    fps: f32,
    /// Counted from 1. All in their order if left out.
    frames: Option<Vec<usize>>,
}

fn usual_fps() -> f32 {
    8.0
}

/// As it is written in a file.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ShowSpec {
    model: String,
    #[serde(default = "all_around")]
    around: [f32; 2],
    #[serde(default = "any_height")]
    above: [f32; 2],
    #[serde(default)]
    fade: f32,
    #[serde(default = "as_it_is")]
    size: f32,
    #[serde(default)]
    mirror: bool,
    #[serde(default)]
    turn: f32,
    #[serde(default)]
    at: [f32; 3],
}

fn as_it_is() -> f32 {
    1.0
}

fn all_around() -> [f32; 2] {
    [-180.0, 180.0]
}

fn any_height() -> [f32; 2] {
    [-90.0, 90.0]
}

/// The range between two angles around something, from the smaller to the larger. If the second one is the smaller, the shorter way round is
/// meant: -22.5 and -67.5 are what lies between these, and 135 and -135 what is behind.
pub fn between([a, b]: [f32; 2]) -> [f32; 2] {
    if b >= a {
        return [a, b];
    }
    let on = (b - a).rem_euclid(360.0);
    if on <= 180.0 { [a, a + on] } else { [b, b + 360.0 - on] }
}

/// One model as a part of the object: from where it is seen, and how it stands in it. The same model may be shown several times.
#[derive(Debug, Clone, PartialEq)]
pub struct Show {
    /// By its number.
    pub model: usize,
    /// From where to where it is seen, in degrees around the upright axis: 0 is before the front, 90 on the right, 180 behind.
    pub around: [f32; 2],
    /// And from how far above: 0 is level, 90 straight down onto it.
    pub above: [f32; 2],
    /// So many degrees it takes to come or go, half of them on each side of an end of its range. 0: at once.
    pub fade: f32,
    /// So many times as large, from its own origin.
    pub size: f32,
    /// After that turned over, left and right, then turned around the upright axis, in degrees, then moved.
    pub mirror: bool,
    pub turn: f32,
    pub at: Vec3,
}

impl Show {
    /// From everywhere, as it is.
    pub fn always(model: usize) -> Show {
        Show { model, around: all_around(), above: any_height(), fade: 0.0, size: 1.0, mirror: false, turn: 0.0, at: Vec3::ZERO }
    }

    fn new(s: ShowSpec, names: &[String]) -> std::result::Result<Show, String> {
        let model = names.iter().position(|n| *n == s.model).ok_or_else(|| format!("there is no model {}", s.model))?;
        let ([a, b], [c, d]) = (between(s.around), s.above);
        let [low, high] = [c.min(d), c.max(d)];
        if !(a.is_finite() && b.is_finite() && b > a && b - a <= 360.0) {
            return Err("around needs two different angles, once around at most".into());
        }
        if !(low >= -90.0 && high <= 90.0 && low < high) {
            return Err("above needs two different angles within -90 and 90".into());
        }
        let least = (b - a).min(high - low);
        if !(0.0..=least).contains(&s.fade) {
            return Err(format!("fade must be from 0 to {least}, as wide as its range"));
        }
        if !(s.size > 0.0 && s.size.is_finite()) {
            return Err("size must be more than 0".into());
        }
        Ok(Show { model, around: [a, b], above: [low, high], fade: s.fade, size: s.size, mirror: s.mirror, turn: s.turn, at: s.at.into() })
    }

    /// How much of it is seen from there, from 0 to 1. Of two that follow each other with the same `fade` it is 1 together.
    pub fn much(&self, [around, above]: [f32; 2]) -> f32 {
        let ([a, b], [low, high]) = (self.around, self.above);
        let along = if b - a >= 360.0 {
            1.0
        } else if self.fade == 0.0 {
            // Where one ends the next begins, and never both.
            f32::from((around - a).rem_euclid(360.0) < b - a)
        } else {
            let middle = (a + b) / 2.0;
            let off = ((around - middle + 180.0).rem_euclid(360.0) - 180.0).abs();
            (((b - a) / 2.0 - off) / self.fade + 0.5).clamp(0.0, 1.0)
        };
        // Beyond straight up and down there is nothing to come from.
        let end = |inside: f32, pole: bool| match (pole, self.fade == 0.0) {
            (true, _) => 1.0,
            (_, true) => f32::from(inside >= 0.0),
            _ => (inside / self.fade + 0.5).clamp(0.0, 1.0),
        };
        let below = if self.fade == 0.0 && high < 90.0 { f32::from(above < high) } else { end(high - above, high >= 90.0) };
        along * end(above - low, low <= -90.0) * below
    }
}

/// A sequence of frames that is played over and over, by all models of an object in step.
#[derive(Debug, Clone, PartialEq)]
pub struct Animation {
    pub name: String,
    pub fps: f32,
    /// The first frame is 0 here. A model that has no such frame shows nothing of its pictures with frames then.
    pub frames: Vec<usize>,
}

impl Animation {
    /// The frame that is shown after so many seconds. None if there is none at all.
    pub fn at(&self, seconds: f32) -> Option<usize> {
        let step = (f64::from(seconds.max(0.0)) * f64::from(self.fps)) as usize;
        self.frames.get(step % self.frames.len().max(1)).copied()
    }
}

/// What can be played. If nothing is said about that, it is all `frames` there are, one after the other; nothing if there is only one.
pub fn animations(file: &Table, frames: usize) -> Result<Vec<Animation>> {
    let all = || (0..frames).collect::<Vec<_>>();
    let Some(said) = file.get("animation") else {
        let one = Animation { name: "all".into(), fps: usual_fps(), frames: all() };
        return Ok(Some(one).filter(|_| frames > 1).into_iter().collect());
    };
    let specs: Vec<AnimationSpec> = said.clone().try_into().map_err(|e: toml::de::Error| format!("animation: {}", e.message()))?;
    let mut out: Vec<Animation> = Vec::new();
    for s in specs {
        if out.iter().any(|a| a.name == s.name) {
            return Err(format!("two animations are called {}", s.name).into());
        }
        if !(s.fps > 0.0 && s.fps.is_finite()) {
            return Err(format!("animation {}: fps must be more than 0", s.name).into());
        }
        let numbers = s.frames.map(|f| f.into_iter().map(|n| n.checked_sub(1)).collect::<Option<Vec<_>>>());
        let frames = numbers.unwrap_or_else(|| Some(all())).ok_or_else(|| format!("animation {}: frames count from 1", s.name))?;
        out.push(Animation { name: s.name, fps: s.fps, frames });
    }
    Ok(out)
}

/// The format of files that is written here. It counts up only when an older file would be read wrongly or not at all; what is merely added
/// leaves it as it is. That of the library follows its own [version](VERSION).
pub const FORMAT: i64 = 1;

/// The version of this library.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What a file says. The error tells the line, where that is known.
pub fn read(text: &str) -> Result<Table> {
    let file: Table = toml::from_str(text)?;
    // First of all, as nothing else can be relied on.
    match file.get("format").map(Value::as_integer) {
        Some(Some(FORMAT)) => {}
        Some(Some(n)) if n > FORMAT => {
            return Err(format!("it is of format {n}, and impure {VERSION} knows only up to {FORMAT}: a newer one is needed").into());
        }
        Some(_) => return Err("there is no such format".into()),
        None => return Err(format!("it does not say its format: `format = {FORMAT}` belongs at its top").into()),
    }
    if let Some(k) = ["part", "picture", "face", "patch", "density", "pick"].into_iter().find(|k| file.contains_key(*k)) {
        return Err(format!("{k} is said of a model: it belongs below a [[model]] with a name, as [[model.part]] and so on").into());
    }
    toml::from_str::<FileSpec>(text)?;
    Ok(file)
}

/// The text of a file by its path as it is written in another one, which is `file`.
pub fn beside(file: &Path) -> impl Fn(&Path) -> Result<String> {
    let folder = file.parent().unwrap_or(Path::new("")).to_path_buf();
    move |f| {
        let f = folder.join(f);
        std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()).into())
    }
}

/// `arch.toml:arch`: the file, and which of its models.
fn parts(from: &str) -> (&str, Option<&str>) {
    from.rsplit_once(':').map_or((from, None), |(file, name)| (file, Some(name)))
}

/// Other files a file has models from, with their paths as they are written there.
pub fn others(file: &Table) -> Vec<PathBuf> {
    let all = file.get("model").and_then(Value::as_array).into_iter().flatten();
    all.filter_map(|m| m.get("from")?.as_str()).map(|f| parts(f).0.into()).collect()
}

/// A file as if all models it has from others were written in it. `other`: the text of such a file.
pub fn fetch(file: &Table, mut other: impl FnMut(&Path) -> Result<String>) -> Result<Table> {
    let mut file = file.clone();
    for m in file.get_mut("model").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_table_mut) {
        let Some(from) = m.get("from").and_then(Value::as_str).map(String::from) else { continue };
        let name = m.get("name").cloned().unwrap_or(Value::String(String::new()));
        let wrong = |what: String| format!("model {}: from {from}: {what}", name.as_str().unwrap_or_default());
        if let Some(more) = m.keys().find(|k| !["name", "from"].contains(&k.as_str())) {
            return Err(wrong(format!("it is taken as it is, so there can be no {more} here")).into());
        }
        let (path, which) = parts(&from);
        let text = other(Path::new(path)).map_err(|e| wrong(e.to_string()))?;
        let mut all = read(&text).and_then(|t| models(&t)).map_err(|e| wrong(e.to_string()))?;
        let n = match which {
            Some(w) => all.iter().position(|a| a.0 == w).ok_or_else(|| wrong(format!("there is no model {w}")))?,
            None if all.len() == 1 => 0,
            None => return Err(wrong("there are several, so say which: FILE.toml:NAME".into()).into()),
        };
        let mut new = all.swap_remove(n).1;
        if new.contains_key("from") {
            return Err(wrong("it is there from another file again; name that one".into()).into());
        }
        moved(&mut new, Path::new(path).parent().unwrap_or(Path::new("")));
        new.insert("name".into(), name);
        // What this file says of all its models is not about that one.
        new.entry("tall").or_insert(Value::Float(1.0));
        *m = new;
    }
    Ok(file)
}

/// All paths in a model begin where its own file is, which is in that folder.
fn moved(model: &mut Table, folder: &Path) {
    let change = |v: Option<&mut Value>| {
        if let Some(Value::String(f)) = v {
            let mut out = PathBuf::new();
            for c in folder.join(&f).components() {
                // As short as it can be: some ask for files by exactly this name.
                match c {
                    Component::CurDir => {}
                    Component::ParentDir if matches!(out.components().next_back(), Some(Component::Normal(_))) => drop(out.pop()),
                    c => out.push(c),
                }
            }
            *f = out.to_string_lossy().into_owned();
        }
    };
    let list = |t: &mut Table, key: &str| t.get_mut(key).and_then(Value::as_array_mut).map(std::mem::take).unwrap_or_default();
    let mut pictures = list(model, "picture");
    for p in pictures.iter_mut().filter_map(Value::as_table_mut) {
        change(p.get_mut("file"));
        for f in p.get_mut("frames").and_then(Value::as_array_mut).into_iter().flatten() {
            if f.is_table() { change(f.get_mut("file")) } else { change(Some(f)) }
        }
        for f in p.get_mut("filters").and_then(Value::as_array_mut).into_iter().flatten() {
            change(f.get_mut("file"));
        }
    }
    let mut patches = list(model, "patch");
    patches.iter_mut().for_each(|p| change(p.get_mut("file")));
    for (key, all) in [("picture", pictures), ("patch", patches)] {
        if !all.is_empty() {
            model.insert(key.into(), Value::Array(all));
        }
    }
}

/// The models of a file, each with its name and all that is said of it.
pub fn models(file: &Table) -> Result<Vec<(String, Table)>> {
    let all = file.get("model").ok_or("there is no [[model]] in it")?;
    let mut out: Vec<(String, Table)> = Vec::new();
    for m in all.as_array().ok_or("the models are written as [[model]]")? {
        let mut m = m.as_table().cloned().ok_or("the models are written as [[model]]")?;
        let name = m.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
        // It becomes a folder, and stands behind a colon on the command line.
        if name.is_empty() || name.contains(['/', '\\', ':']) || name.starts_with('.') {
            return Err(format!("{name:?}: every model needs a name, without / or : in it").into());
        }
        if out.iter().any(|o| o.0 == name) {
            return Err(format!("two models are called {name}").into());
        }
        if let (Some(tall), false) = (file.get("tall"), m.contains_key("tall") || m.contains_key("from")) {
            m.insert("tall".into(), tall.clone());
        }
        if let Some(resolved) = file.get("resolved") {
            m.insert("resolved".into(), resolved.clone());
        }
        out.push((name, m));
    }
    Ok(out)
}

/// What is shown, in its order. If nothing is said about that, all models are, from everywhere.
pub fn shows(file: &Table) -> Result<Vec<Show>> {
    let names: Vec<String> = models(file)?.into_iter().map(|m| m.0).collect();
    let Some(all) = file.get("show") else { return Ok((0..names.len()).map(Show::always).collect()) };
    let specs: Vec<ShowSpec> = all.clone().try_into().map_err(|e: toml::de::Error| format!("show: {}", e.message()))?;
    let one = |(n, s): (usize, ShowSpec)| Show::new(s, &names).map_err(|e| format!("show {}: {e}", n + 1).into());
    specs.into_iter().enumerate().map(one).collect()
}

pub struct Impure {
    pub name: String,
    pub models: Vec<Model>,
    /// Later ones lie on top of earlier ones where both are in the same place; everywhere else the nearer one is seen.
    pub shows: Vec<Show>,
    pub animations: Vec<Animation>,
}

impl Impure {
    /// Of one model alone, shown from everywhere.
    pub fn of(model: Model) -> Impure {
        let frames = if model.moves() { model.frames() } else { 0 };
        let animations = animations(&Table::new(), frames).unwrap_or_default();
        Impure { name: model.name.clone(), models: vec![model], shows: vec![Show::always(0)], animations }
    }

    /// Nothing is left to be found out: its pictures are the finished textures. As [`bake`](crate::export::bake) makes it.
    pub fn resolved(&self) -> bool {
        self.models.iter().all(|m| m.resolved)
    }

    /// As many as the model with the most has.
    pub fn frames(&self) -> usize {
        self.models.iter().map(Model::frames).max().unwrap_or(1)
    }

    /// `art`: the folder the pictures are in; that of the file itself if None.
    pub fn load(file: &Path, art: Option<&Path>) -> Result<Impure> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let art = art.or(file.parent()).unwrap_or(Path::new("")).to_path_buf();
        Impure::parse_with(&text, file, beside(file), |f| Image::load(&art.join(f)))
    }

    /// `picture`: gives each picture by its path as it is in the text. For a file that needs no other one.
    pub fn parse(text: &str, file: &Path, picture: impl FnMut(&Path) -> Result<Image>) -> Result<Impure> {
        Impure::parse_with(text, file, |_| Err("another file, and nobody who gives it: see `Impure::parse_with`".into()), picture)
    }

    /// The same, and `other` gives the text of each file it has models from.
    pub fn parse_with(
        text: &str,
        file: &Path,
        other: impl FnMut(&Path) -> Result<String>,
        mut picture: impl FnMut(&Path) -> Result<Image>,
    ) -> Result<Impure> {
        let table = read(text).and_then(|t| fetch(&t, other)).map_err(|e| format!("{}: {e}", file.display()))?;
        let stem = || file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let name = table.get("name").and_then(Value::as_str).map_or_else(stem, String::from);
        let shows = shows(&table)?;
        let own = models(&table)?;
        let mut models = Vec::new();
        for (name, t) in own {
            models.push(Model::of(t, &mut picture).map_err(|e| format!("model {name}: {e}"))?);
        }
        let frames = models.iter().map(Model::frames).max().unwrap_or(1);
        let animations = animations(&table, frames)?;
        Ok(Impure { name, models, shows, animations })
    }

    pub fn scene(&self) -> Scene {
        Scene::new(&self.models.iter().collect::<Vec<_>>(), &self.shows)
    }
}

/// All faces of an object in their places, to be looked at.
pub struct Scene {
    pub faces: Vec<Face>,
    /// For each of them, by their numbers: what is shown, and which model and face that is.
    pub of: Vec<Part>,
    shows: Vec<Show>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub show: usize,
    pub model: usize,
    pub face: usize,
}

impl Scene {
    pub fn new(models: &[&Model], shows: &[Show]) -> Scene {
        let (mut faces, mut of) = (Vec::new(), Vec::new());
        for (show, s) in shows.iter().enumerate() {
            let turn = Quat::from_rotation_y(s.turn.to_radians());
            for (face, f) in models[s.model].faces.iter().enumerate() {
                faces.push(f.clone().sized(s.size).placed(s.mirror, turn, s.at));
                of.push(Part { show, model: s.model, face });
            }
        }
        Scene { faces, of, shows: shows.to_vec() }
    }

    /// How much of each face is there from these [`angles`], from 0 to 1.
    pub fn much(&self, from: [f32; 2]) -> Vec<f32> {
        let shows: Vec<f32> = self.shows.iter().map(|s| s.much(from)).collect();
        self.of.iter().map(|p| shows[p.show]).collect()
    }

    /// What one sees of it. `textures`: those of each model. What is only partly there has holes in a pattern. `clear`: one looks through
    /// whatever has nothing on it, as in a game, and not only through sheets.
    pub fn seen(&self, textures: &[&[Texture]], view: &View, from: [f32; 2], clear: bool, w: usize, h: usize) -> Hits {
        let much = self.much(from);
        let there = |n: usize, on: Vec2| {
            let (p, f) = (self.of[n], &self.faces[n]);
            let t = &textures[p.model][p.face];
            let i = t.texel(f, on);
            (much[n] >= 1.0 || through(much[n], i % t.w, i / t.w, p.show % 2 == 1)) && (!clear && !f.sheet || t.px[i].color[3] > 0)
        };
        hits_in_order(&self.faces, view, w, h, 1, there, |n| self.of[n].show)
    }
}

/// From where one looks at something, as `around` and `above`: `to` is the way from it to the eye, in its own space. For what goes by the
/// way one looks, and not by where one stands, that is the opposite of that way.
pub fn angles(to: Vec3) -> [f32; 2] {
    let level = to.x.hypot(to.z);
    [to.x.atan2(to.z).to_degrees(), to.y.atan2(level).to_degrees()]
}

/// Whether a texel of something that is only partly there is to be seen: a pattern that lets as many through. `odd`: the other way round,
/// so that two that take turns fill each other's gaps.
pub fn through(much: f32, x: usize, y: usize, odd: bool) -> bool {
    const ORDER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let at = (f32::from(ORDER[y % 4][x % 4]) + 0.5) / 16.0;
    if odd { 1.0 - at < much } else { at < much }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(around: [f32; 2], above: [f32; 2], fade: f32) -> Show {
        Show { around, above, fade, ..Show::always(0) }
    }

    #[test]
    fn of_eight_sides_there_is_always_exactly_one() {
        for fade in [0.0, 10.0, 45.0] {
            let all: Vec<Show> = (0..8).map(|k| k as f32 * 45.0).map(|m| show([m - 22.5, m + 22.5], [-90.0, 90.0], fade)).collect();
            for at in (-720..720).map(|a| a as f32 / 2.0 + 0.1) {
                let much: Vec<f32> = all.iter().map(|v| v.much([at, 20.0])).collect();
                assert!((much.iter().sum::<f32>() - 1.0).abs() < 1e-3, "{fade} {at}: {much:?}");
                assert!(much.iter().filter(|m| **m > 0.0).count() <= if fade == 0.0 { 1 } else { 2 });
            }
        }
        let behind = show([135.0, 225.0], [-90.0, 90.0], 0.0);
        assert_eq!([180.0, -180.0, -140.0, 0.0, 134.0].map(|a| behind.much([a, 0.0])), [1.0, 1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn it_matters_how_far_above_one_is() {
        let (low, high) = (show([-180.0, 180.0], [-90.0, 50.0], 10.0), show([-180.0, 180.0], [50.0, 90.0], 10.0));
        assert_eq!((low.much([10.0, 90.0]), high.much([10.0, 90.0]), low.much([10.0, -90.0])), (0.0, 1.0, 1.0));
        assert!((low.much([0.0, 48.0]) - 0.7).abs() < 1e-4 && (high.much([0.0, 48.0]) - 0.3).abs() < 1e-4);
        let (low, high) = (show([-180.0, 180.0], [-90.0, 50.0], 0.0), show([-180.0, 180.0], [50.0, 90.0], 0.0));
        assert_eq!((low.much([0.0, 50.0]), high.much([0.0, 50.0])), (0.0, 1.0));
    }

    #[test]
    fn angles_are_those_from_the_front() {
        let near = |to: [f32; 3], a: [f32; 2]| assert!((0..2).all(|i| (angles(to.into())[i] - a[i]).abs() < 1e-3), "{to:?}");
        near([0.0, 0.0, 3.0], [0.0, 0.0]);
        near([2.0, 0.0, 0.0], [90.0, 0.0]);
        near([-1.0, 2f32.sqrt(), 1.0], [-45.0, 45.0]);
    }

    #[test]
    fn two_that_take_turns_leave_no_gap() {
        for much in [0.0, 0.2, 0.5, 0.81, 1.0] {
            let both = (0..16).filter(|i| through(much, i % 4, i / 4, false) == through(1.0 - much, i % 4, i / 4, true)).count();
            assert_eq!(both, 0, "{much}");
        }
    }

    #[test]
    fn a_file_says_what_is_shown() {
        let said = |t: &str| read(&format!("format = 1\n{t}")).and_then(|t| shows(&t));
        // Without anything about it, all of them, always.
        assert_eq!(said("[[model]]\nname = \"a\"\n[[model]]\nname = \"b\"").unwrap(), [Show::always(0), Show::always(1)]);
        let b = "tall = 1.2\n[[show]]\nmodel = \"b\"\nturn = 90\naround = [45, 135]\n[[model]]\nname = \"a\"\n[[model]]\nname = \"b\"\ntall = 1";
        assert_eq!(said(b).unwrap(), [Show { model: 1, turn: 90.0, around: [45.0, 135.0], ..Show::always(1) }]);
        let own = models(&toml::from_str(b).unwrap()).unwrap();
        assert_eq!(
            (own[0].1["tall"].as_float(), own[1].1["tall"].as_integer()),
            (Some(1.2), Some(1)),
            "common to all, unless it has its own"
        );
        let one = "[[model]]\nname = \"a\"\n[[show]]\nmodel = \"a\"\n";
        let range = |t: &str| said(&format!("{one}{t}")).map(|s| (s[0].around, s[0].above)).unwrap();
        assert_eq!(range("around = [-22.5, -67.5]").0, [-67.5, -22.5]);
        assert_eq!(range("around = [135, -135]").0, [135.0, 225.0], "behind it, and not all the rest");
        assert_eq!(range("around = [-135, 135]").0, [-135.0, 135.0], "in this order it is what it says");
        assert_eq!(range("above = [60, 20]").1, [20.0, 60.0]);
        for wrong in ["around = [90, 90]", "around = [0, 400]", "fade = -1", "above = [0, 100]", "colour = 1"] {
            assert!(said(&format!("{one}{wrong}")).is_err(), "{wrong}");
        }
        for wrong in [
            "[[show]]\nmodel = \"a\"",
            "[[model]]\nname = \"a\"\n[[show]]\nmodel = \"b\"",
            "[[model]]\nname = \"a\"\n[[part]]\nname = \"b\"",
            "[[model]]",
            "[[model]]\nname = \"a:b\"",
            "[[model]]\nname = \"a\"\n[[model]]\nname = \"a\"",
        ] {
            assert!(said(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn what_is_wrong_in_a_file_is_told_with_its_line() {
        let error = |t: &str| read(&format!("format = 1\n{t}")).unwrap_err().to_string();
        assert!(error("name = \"a\"\n[[part]]\nname = \"b\"\n").contains("[[model.part]]"));
        let wrong = "[[model]]\nname = \"a\"\n[[model.part]]\nshape = { kind = \"block\", size = [1, 1, 1] }\nturnn = 3\n";
        assert!(error(wrong).contains("line 6") && error(wrong).contains("turnn"), "{}", error(wrong));
        assert!(error("[[show]]\nmodel = \"a\"\naroud = [0, 1]\n").contains("line 4"));
        assert!(models(&read("format = 1\nname = \"a\"").unwrap()).is_err());
        // Whatever else may be in it.
        let format = |t: &str| read(t).unwrap_err().to_string();
        assert!(format("format = 2\nnew = 3").contains("newer") && format("name = \"a\"").contains("format = 1"));
        assert!(format("format = \"one\"").contains("no such") && format("format = 0").contains("no such"));
    }
}
