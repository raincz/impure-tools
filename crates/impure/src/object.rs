//! An **impure**: one object made of several models, and what says which of them is shown from where. Each [model](crate::model) is complete
//! in itself and knows nothing of the others. The object only wires them together: some are always there, some take turns, some join others.
//!
//! The angle is always that between the front of the object, which looks along +z, and who looks at it. What a game takes for that, where
//! the player stands or which way they look, and which way it turns the object, is its own business; [`angles`] and [`Show::much`] are all
//! it needs.
//!
//! Very often there is only one model, shown from everywhere, and then nothing needs to be said about that.

use crate::Result;
use crate::cutout::Source;
use crate::geometry::Face;
use crate::image::{Image, Rgba};
use crate::model::{Model, Spec};
use crate::projection::View;
use crate::raster::{Hit, Hits, hits_in_order, hits_of};
use crate::remap::Texture;
use crate::step::Near;
pub use crate::step::{DURING, Late, Movement, Way, comes, ways};
use glam::{Quat, Vec2, Vec3};
use serde::Deserialize;
use std::path::Path;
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
    step: Option<String>,
    during: Option<[f32; 2]>,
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
    /// It is there only during a [`Movement`] of that name, as what is there for the next spot. None: it is there where one stands.
    pub step: Option<String>,
    /// From which part of the movement to which it comes. None: [`DURING`], but for [late](Late) faces.
    pub during: Option<[f32; 2]>,
}

impl Show {
    /// From everywhere, as it is.
    pub fn always(model: usize) -> Show {
        Show {
            model,
            around: all_around(),
            above: any_height(),
            fade: 0.0,
            size: 1.0,
            mirror: false,
            turn: 0.0,
            at: Vec3::ZERO,
            step: None,
            during: None,
        }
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
        if s.step.as_ref().is_some_and(|w| w.trim().is_empty()) {
            return Err("step needs the word a game has for that movement".into());
        }
        if s.during.is_some() && s.step.is_none() {
            return Err("during is about a movement, so it needs a step".into());
        }
        s.during.map_or(Ok(()), crate::step::check)?;
        Ok(Show {
            model,
            around: [a, b],
            above: [low, high],
            fade: s.fade,
            size: s.size,
            mirror: s.mirror,
            turn: s.turn,
            at: s.at.into(),
            step: s.step,
            during: s.during,
        })
    }

    /// How much of it is seen from there, from 0 to 1, while one stands. Of two that follow each other with the same `fade` it is 1 together.
    /// 0 for what is only there during a step: [`Scene::much_during`].
    pub fn much(&self, from: [f32; 2]) -> f32 {
        if self.step.is_some() { 0.0 } else { much(self.around, self.above, self.fade, from) }
    }

    /// The same as in a mirror that stands from front to back, for a spot where all of the object is turned over.
    pub fn mirrored(&self) -> Show {
        let [a, b] = self.around;
        let at = Vec3::new(-self.at.x, self.at.y, self.at.z);
        Show { around: [-b, -a], mirror: !self.mirror, turn: -self.turn, at, ..self.clone() }
    }
}

/// [`Show::much`] for who keeps these numbers in a way of their own.
pub fn much(around: [f32; 2], above: [f32; 2], fade: f32, from: [f32; 2]) -> f32 {
    let [along, high] = turns(around, above, fade, from);
    along.much * high.much
}

/// The words of all movements something is there for, each once. Any word will do in a file, so this is how to find one that no game says.
pub fn steps(shows: &[Show]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for word in shows.iter().filter_map(|s| s.step.as_deref()) {
        if !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

/// How much of something is there by one of its two ranges, and which end of that is near: whether it comes there or goes.
#[derive(Clone, Copy)]
struct Turn {
    much: f32,
    comes: bool,
}

impl Turn {
    /// Its share of the way from 0 to 1. What goes has the beginning and what comes the end, so that these two never meet.
    fn share(self) -> [f32; 2] {
        if self.comes { [1.0 - self.much, 1.0] } else { [0.0, self.much] }
    }
}

/// Around, and how high. No range is narrower than its fade, so only one of its ends is near.
fn turns([a, b]: [f32; 2], [low, high]: [f32; 2], fade: f32, [around, above]: [f32; 2]) -> [Turn; 2] {
    let along = if b - a >= 360.0 {
        Turn { much: 1.0, comes: false }
    } else if fade == 0.0 {
        // Where one ends the next begins, and never both.
        Turn { much: f32::from((around - a).rem_euclid(360.0) < b - a), comes: false }
    } else {
        let off = (around - (a + b) / 2.0 + 180.0).rem_euclid(360.0) - 180.0;
        Turn { much: (((b - a) / 2.0 - off.abs()) / fade + 0.5).clamp(0.0, 1.0), comes: off < 0.0 }
    };
    // Beyond straight up and down there is nothing to come from.
    let end = |inside: f32, pole: bool| match (pole, fade == 0.0) {
        (true, _) => 1.0,
        (_, true) => f32::from(inside >= 0.0),
        _ => (inside / fade + 0.5).clamp(0.0, 1.0),
    };
    let below = if fade == 0.0 && high < 90.0 { f32::from(above < high) } else { end(high - above, high >= 90.0) };
    let over = end(above - low, low <= -90.0);
    [along, Turn { much: over * below, comes: over < below }]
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
        if let (Some(tall), false) = (file.get("tall"), m.contains_key("tall")) {
            m.insert("tall".into(), tall.clone());
        }
        if let Some(resolved) = file.get("resolved") {
            m.insert("resolved".into(), resolved.clone());
        }
        out.push((name, m));
    }
    Ok(out)
}

/// Which model a picture means by `model`, and which face of it, if that is said.
pub(crate) fn named<'a>(names: &[impl AsRef<str>], said: &'a str) -> Option<(usize, Option<&'a str>)> {
    let whole = names.iter().position(|m| m.as_ref() == said).map(|n| (n, None));
    // Names of both may have dots in them: the longest one of a model that fits.
    let face = |(n, m): (usize, &_)| Some((n, Some(said.strip_prefix(AsRef::<str>::as_ref(m))?.strip_prefix('.')?)));
    whole.or_else(|| names.iter().enumerate().filter_map(face).max_by_key(|(n, _)| names[*n].as_ref().len()))
}

fn meant<'a>(all: &[(String, Table)], said: &'a str) -> Option<(usize, Option<&'a str>)> {
    named(&all.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), said)
}

/// The models one of them takes pictures from, and those these take theirs from, by their numbers: each only after all it needs itself.
/// `all`: the [models] of a file.
pub fn sources(all: &[(String, Table)], n: usize) -> Result<Vec<usize>> {
    fn more(all: &[(String, Table)], way: &mut Vec<usize>, out: &mut Vec<usize>) -> Result<()> {
        let n = way[way.len() - 1];
        let name = |n: usize| all[n].0.as_str();
        for p in all[n].1.get("picture").and_then(Value::as_array).into_iter().flatten() {
            let Some(said) = p.get("model").and_then(Value::as_str) else { continue };
            let Some((k, _)) = meant(all, said) else {
                let picture = p.get("name").and_then(Value::as_str).unwrap_or(said);
                return Err(format!("model {}: picture {picture}: there is no model {said}", name(n)).into());
            };
            if let Some(from) = way.iter().position(|&w| w == k) {
                let round: Vec<&str> = way[from..].iter().chain([&k]).map(|&n| name(n)).collect();
                return Err(
                    format!("model {}: its pictures go round in a circle, each from the next: {}", name(k), round.join(", ")).into()
                );
            }
            if !out.contains(&k) {
                way.push(k);
                more(all, way, out)?;
                way.pop();
                out.push(k);
            }
        }
        Ok(())
    }
    if n >= all.len() {
        return Err(format!("there is no model {n}").into());
    }
    let mut out = Vec::new();
    more(all, &mut vec![n], &mut out)?;
    Ok(out)
}

/// Makes the models of a file. One that others take pictures from is resolved once, however often they do, and for as long as this is kept: for
/// who makes a model again and again while something is changed.
#[derive(Default)]
pub struct Cutouts {
    /// Each with all that was said of it and of those it needs itself: if any of that is changed, it is made anew.
    known: Vec<(Vec<(String, Table)>, Source)>,
}

impl Cutouts {
    /// One of the [models] of a file, by its number. `picture`: see [`Impure::parse`]. If a picture is not what it was, begin with a new
    /// one of these.
    pub fn model(&mut self, all: &[(String, Table)], n: usize, mut picture: impl FnMut(&Path) -> Result<Image>) -> Result<Model> {
        for k in sources(all, n)? {
            if self.known(all, k).is_none() {
                let made = self.make(all, k, &mut picture)?;
                let said = with_sources(all, k)?;
                self.known.retain(|s| s.0.last().is_some_and(|m| m.0 != all[k].0));
                self.known.push((said, Source::new(made)));
            }
        }
        match self.known(all, n) {
            Some(s) => Ok(s.model.clone()),
            None => self.make(all, n, &mut picture),
        }
    }

    fn known(&mut self, all: &[(String, Table)], n: usize) -> Option<&mut Source> {
        let said = with_sources(all, n).ok()?;
        self.known.iter_mut().find(|s| s.0 == said).map(|s| &mut s.1)
    }

    /// `n`: all it needs is known.
    fn make(&mut self, all: &[(String, Table)], n: usize, picture: &mut dyn FnMut(&Path) -> Result<Image>) -> Result<Model> {
        let cutout = |said: &str| {
            let found = meant(all, said).and_then(|(k, face)| Some((self.known(all, k)?, face)));
            let (source, face) = found.ok_or_else(|| format!("there is no model {said}"))?;
            source.cutout(face)
        };
        let spec = all[n].1.clone().try_into::<Spec>().map_err(|e| e.message().to_string());
        let made = spec.map_err(Into::into).and_then(|s| Model::with(s, picture, cutout));
        made.map_err(|e| format!("model {}: {e}", all[n].0).into())
    }
}

/// A model with all it needs, itself last: the same as long as nothing of these is changed.
pub fn with_sources(all: &[(String, Table)], n: usize) -> Result<Vec<(String, Table)>> {
    Ok(sources(all, n)?.into_iter().chain([n]).map(|k| all[k].clone()).collect())
}

/// What is shown, in its order. If nothing is said about that, all models are, from everywhere.
pub fn shows(file: &Table) -> Result<Vec<Show>> {
    let names: Vec<String> = models(file)?.into_iter().map(|m| m.0).collect();
    let Some(all) = file.get("show") else { return Ok((0..names.len()).map(Show::always).collect()) };
    let specs: Vec<ShowSpec> = all.clone().try_into().map_err(|e: toml::de::Error| format!("show: {}", e.message()))?;
    let one = |(n, s): (usize, ShowSpec)| Show::new(s, &names).map_err(|e| format!("show {}: {e}", n + 1).into());
    specs.into_iter().enumerate().map(one).collect()
}

/// What was the matter with a file, for who has to tell one from the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It cannot be read, or is not written as such a file has to be.
    File,
    /// A picture could not be had: whoever was asked for it said so.
    Picture,
    /// What it says does not go together, such as a picture for a face that is not there.
    Model,
}

/// Why there is no [`Impure`]. As text it is one line; with `{:#}` a mistake in how it is written is shown in its place, over several.
#[derive(Debug, Clone)]
pub struct Trouble {
    pub kind: Kind,
    file: String,
    line: String,
    whole: String,
}

impl Trouble {
    /// The same line without the file, for who names that already.
    pub fn message(&self) -> &str {
        self.line.strip_prefix(&self.file).and_then(|l| l.strip_prefix(": ")).unwrap_or(&self.line)
    }

    pub(crate) fn new(kind: Kind, file: &Path, text: &str, e: crate::Error) -> Trouble {
        let whole = format!("{}: {e}", file.display());
        let line = match e.downcast_ref::<toml::de::Error>() {
            Some(e) => {
                let at = e.span().and_then(|s| text.get(..s.start)).map(|before| before.matches('\n').count() + 1);
                format!("{}: {}{}", file.display(), at.map_or(String::new(), |n| format!("line {n}: ")), e.message())
            }
            None => whole.clone(),
        };
        Trouble { kind, file: file.display().to_string(), line: line.lines().map(str::trim).collect::<Vec<_>>().join(" "), whole }
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(if f.alternate() { &self.whole } else { &self.line })
    }
}

impl std::error::Error for Trouble {}

#[derive(Clone)]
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
    pub fn load(file: &Path, art: Option<&Path>) -> std::result::Result<Impure, Trouble> {
        let text = std::fs::read_to_string(file).map_err(|e| Trouble::new(Kind::File, file, "", e.into()))?;
        let art = art.or(file.parent()).unwrap_or(Path::new("")).to_path_buf();
        Impure::parse(&text, file, |f| Image::load(&art.join(f)))
    }

    /// `picture`: gives each picture, and is asked for it by its path just as it is written in the text.
    pub fn parse(text: &str, file: &Path, mut picture: impl FnMut(&Path) -> Result<Image>) -> std::result::Result<Impure, Trouble> {
        let table = read(text).map_err(|e| Trouble::new(Kind::File, file, text, e))?;
        // Whatever is said about it afterwards, that was the cause.
        let mut missing = false;
        let picture = |f: &Path| picture(f).inspect_err(|_| missing = true);
        let made = Impure::made(&table, file, picture);
        made.map_err(|e| Trouble::new(if missing { Kind::Picture } else { Kind::Model }, file, text, e))
    }

    fn made(table: &Table, file: &Path, mut picture: impl FnMut(&Path) -> Result<Image>) -> Result<Impure> {
        let stem = || file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let name = table.get("name").and_then(Value::as_str).map_or_else(stem, String::from);
        let shows = shows(table)?;
        let own = models(table)?;
        let mut cutouts = Cutouts::default();
        let models = (0..own.len()).map(|n| cutouts.model(&own, n, &mut picture)).collect::<Result<Vec<_>>>()?;
        let frames = models.iter().map(Model::frames).max().unwrap_or(1);
        let animations = animations(table, frames)?;
        Ok(Impure { name, models, shows, animations })
    }

    pub fn scene(&self) -> Scene {
        self.scene_with(&self.shows)
    }

    /// As it is on a spot that is turned over: all of it as in a mirror. Left is right there, so for a step to the left the word for one to the
    /// right has to be given.
    pub fn scene_mirrored(&self) -> Scene {
        self.scene_with(&self.shows.iter().map(Show::mirrored).collect::<Vec<_>>())
    }

    /// The same models placed in another way, such as all of them mirrored.
    pub fn scene_with(&self, shows: &[Show]) -> Scene {
        Scene::new(&self.models.iter().collect::<Vec<_>>(), shows)
    }
}

/// All faces of an object in their places, to be looked at.
#[derive(Clone)]
pub struct Scene {
    pub faces: Vec<Face>,
    /// For each of them, by their numbers: what is shown, and which model and face that is.
    pub of: Vec<Part>,
    shows: Vec<Show>,
    /// For each face the time it has of its own, and the number of its place. Empty if there are no steps.
    late: Vec<Option<[f32; 2]>>,
    places: Vec<usize>,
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
        let (mut late, mut places) = (Vec::new(), Vec::new());
        if shows.iter().any(|s| s.step.is_some()) {
            let own = |p: &Part| models[p.model].late.as_ref().filter(|l| l.faces.contains(&p.face)).map(|l| l.during);
            (late, places) = (of.iter().map(own).collect(), crate::step::places(&faces));
        }
        Scene { faces, of, shows: shows.to_vec(), late, places }
    }

    /// The same going on beyond its edge, such as a floor on which one can walk without end: each movement that only moves, and does not turn,
    /// tells how what is there goes on from one spot to the next, and so it is laid again and again, as many times as `steps` says. Only where
    /// nothing is yet, by the shortest way, and without what is [`Late`], which belongs to the spot. What comes during a movement goes on
    /// likewise. The faces that were there keep their numbers, and all others come after them.
    pub fn endless(&self, steps: usize) -> Scene {
        let mut out = self.clone();
        let words = self::steps(&self.shows);
        let ways: Vec<_> = words.iter().flat_map(|w| ways(&self.shows, w)).collect();
        let middle = |f: &Face| f.corners.iter().sum::<Vec3>() / f.corners.len() as f32;
        // Also not where another one lies in part, or a step that is too short would pile them up.
        let reach = |f: &Face| 0.49 * f.size.min_element();
        let most = self.faces.iter().map(reach).fold(0.0, f32::max);
        for (show, _) in self.shows.iter().enumerate().filter(|(_, s)| s.step.is_none()) {
            let goes = || ways.iter().filter(|w| w.0[0] == show);
            let level = goes().map(|w| w.1).filter(|w| w.turn.rem_euclid(360.0) == 0.0 && w.at != Vec3::ZERO);
            let moves: Vec<Way> = level.flat_map(|w| [w, w.back()]).collect();
            let faces: Vec<usize> = (0..self.of.len()).filter(|&n| self.of[n].show == show && self.late.get(n) == Some(&None)).collect();
            let mut taken = Near::new(most);
            for (f, _) in self.faces.iter().zip(&self.of).filter(|(_, p)| self.shows[p.show].step.is_none()) {
                taken.put(middle(f), f.normal());
            }
            // All spots there are, the nearest first. Short steps beside long ones make many thousands.
            let mut spots = vec![(0, Way::HERE)];
            let same = |m: &Way| 0.01 * m.at.length();
            let mut known = Near::new(moves.iter().map(same).fold(0.0, f32::max));
            known.put(Vec3::ZERO, ());
            let mut k = 0;
            while k < spots.len() {
                let (far, spot) = spots[k];
                k += 1;
                for m in moves.iter().filter(|_| far < steps) {
                    let next = spot.then(*m);
                    if !known.around(next.at, same(m)).any(|s| s.0.distance(next.at) < same(m)) {
                        known.put(next.at, ());
                        spots.push((far + 1, next));
                    }
                }
                for &n in &faces {
                    let f = self.faces[n].placed(spot.mirror, spot.quat(), spot.at);
                    let (at, out_of, near) = (middle(&f), f.normal(), reach(&f));
                    if taken.around(at, near).any(|t| t.0.distance(at) < near && t.1.dot(out_of) > 0.9) {
                        continue;
                    }
                    taken.put(at, out_of);
                    let there = goes().map(|([_, to], way)| (*to, f.placed(way.mirror, way.quat(), way.at)));
                    let there: Vec<_> = there.chain([(show, f.clone())]).collect();
                    for (show, f) in there {
                        out.faces.push(f);
                        out.of.push(Part { show, ..self.of[n] });
                        out.late.push(None);
                    }
                }
            }
        }
        if !words.is_empty() {
            out.places = crate::step::places(&out.faces);
        }
        out
    }

    /// For each face the number of its place, if anything is said about steps: faces with the same one have the same corners and look the same
    /// way. During a step those that go and those that come there take turns, and what is alone in its place is there as a whole. With this and
    /// [`comes`] a game can do that by itself.
    pub fn places(&self) -> &[usize] {
        &self.places
    }

    /// How much of each face is there from these [`angles`], from 0 to 1.
    pub fn much(&self, from: [f32; 2]) -> Vec<f32> {
        let shows: Vec<f32> = self.shows.iter().map(|s| s.much(from)).collect();
        self.of.iter().map(|p| shows[p.show]).collect()
    }

    /// The same while one moves on. Of faces in the same place where one goes and one comes it is 1 together.
    pub fn much_during(&self, from: [f32; 2], step: Option<Movement>) -> Vec<f32> {
        let Some(step) = step else { return self.much(from) };
        let mut out = vec![0.0; self.of.len()];
        for (weight, shown) in self.states(from, Some(step)) {
            for ((much, p), comes) in out.iter_mut().zip(&self.of).zip(self.coming(&shown, step)) {
                *much += weight * f32::from(shown[p.show]) * comes;
            }
        }
        out
    }

    /// Of what is shown, how much of each face is there by the movement alone.
    fn coming(&self, shown: &[bool], step: Movement) -> Vec<f32> {
        /// One that goes and one that comes, if there are such, each with a time of its own, if it has one.
        #[derive(Clone, Default)]
        struct Place {
            ends: [Option<Option<[f32; 2]>>; 2],
            during: Option<[f32; 2]>,
        }
        let mut all = vec![Place::default(); self.places.len()];
        for ((p, &at), late) in self.of.iter().zip(&self.places).zip(&self.late).filter(|((p, _), _)| shown[p.show]) {
            let (s, place) = (&self.shows[p.show], &mut all[at]);
            let end = &mut place.ends[usize::from(s.step.is_some())];
            *end = Some(end.flatten().or(*late));
            place.during = place.during.or(s.during);
        }
        let one = |n: usize| {
            let Place { ends: [Some(goes), Some(comes)], during } = all[*self.places.get(n)?] else { return None };
            let much = crate::step::comes(step.part.clamp(0.0, 1.0), during, [goes, comes]);
            Some(if self.shows[self.of[n].show].step.is_some() { much } else { 1.0 - much })
        };
        (0..self.of.len()).map(|n| one(n).unwrap_or(1.0)).collect()
    }

    /// What is there while something fades: several states, each with its weight, 1 together. In each a model is there or not, and never two
    /// that take turns, nor neither of them. So a mixture of finished pictures of these has nothing shining through from behind. `step`: what
    /// goes and what comes are both in it.
    fn states(&self, from: [f32; 2], step: Option<Movement>) -> Vec<(f32, Vec<bool>)> {
        // Less than that nobody sees.
        const LEAST: f32 = 1e-3;
        let turned = |s: &Show| match (&s.step, step) {
            (Some(own), now) if now.is_none_or(|now| now.word != own) => [Turn { much: 0.0, comes: false }; 2],
            _ => turns(s.around, s.above, s.fade, from),
        };
        let turns: Vec<[Turn; 2]> = self.shows.iter().map(turned).collect();
        let steps = |k: usize| {
            let seen = turns.iter().filter(|t| t.iter().all(|t| t.much > LEAST));
            let mut at: Vec<f32> = seen.flat_map(|t| t[k].share()).filter(|v| (LEAST..=1.0 - LEAST).contains(v)).chain([0.0]).collect();
            at.sort_by(f32::total_cmp);
            at.dedup_by(|b, a| *b - *a < LEAST);
            at.push(1.0);
            at.windows(2).map(|w| ((w[0] + w[1]) / 2.0, w[1] - w[0])).collect::<Vec<_>>()
        };
        let mut out: Vec<(f32, Vec<bool>)> = Vec::new();
        for (around, wide) in steps(0) {
            for (above, high) in steps(1) {
                let within = |t: Turn, at: f32| t.share()[0] <= at && at < t.share()[1];
                let there: Vec<bool> = turns.iter().map(|t| within(t[0], around) && within(t[1], above)).collect();
                match out.iter_mut().find(|o| o.1 == there) {
                    Some(o) => o.0 += wide * high,
                    None => out.push((wide * high, there)),
                }
            }
        }
        out
    }

    /// What one sees of it, to be [`mixed`]: one picture, or while something fades one for each state it is between, with its weight. For
    /// `textures` and `clear` see [`seen`](Scene::seen).
    pub fn blend(&self, textures: &[&[Texture]], view: &View, from: [f32; 2], clear: bool, w: usize, h: usize) -> Vec<(f32, Hits)> {
        self.blend_during(textures, view, from, None, clear, w, h)
    }

    /// The same while one moves on.
    #[allow(clippy::too_many_arguments)]
    pub fn blend_during(
        &self,
        textures: &[&[Texture]],
        view: &View,
        from: [f32; 2],
        step: Option<Movement>,
        clear: bool,
        w: usize,
        h: usize,
    ) -> Vec<(f32, Hits)> {
        let one = |(weight, shown): (f32, Vec<bool>)| {
            let there = |n: usize, on: Vec2| self.solid(textures, clear, n, on);
            (weight, hits_of(&self.faces, view, [w, h, 1], |n| shown[n], there, |n| self.of[n].show))
        };
        self.pictures(from, step).into_iter().map(one).collect()
    }

    /// For who draws in a way of their own what [`blend_during`](Scene::blend_during) draws: the pictures to be mixed, each with its weight, 1
    /// together, and for every face whether it is in it. While one moves on, in each of them a place has either what goes or what comes.
    pub fn pictures(&self, from: [f32; 2], step: Option<Movement>) -> Vec<(f32, Vec<bool>)> {
        let faces = |shown: &[bool]| self.of.iter().map(|p| shown[p.show]).collect::<Vec<_>>();
        let states = self.states(from, step);
        let Some(step) = step else { return states.into_iter().map(|(weight, shown)| (weight, faces(&shown))).collect() };
        let mut out = Vec::new();
        for (weight, shown) in states {
            let (faces, much) = (faces(&shown), self.coming(&shown, step));
            let is_new = |n: usize| self.shows[self.of[n].show].step.is_some();
            // What comes has the beginning of the way from 0 to 1, and what goes the end. So they take turns where one place does.
            let ends = (0..faces.len()).filter(|&n| faces[n] && is_new(n)).map(|n| much[n]);
            let mut at: Vec<f32> = ends.filter(|m| *m > 0.0 && *m < 1.0).chain([0.0, 1.0]).collect();
            at.sort_by(f32::total_cmp);
            at.dedup();
            for w in at.windows(2) {
                let middle = (w[0] + w[1]) / 2.0;
                let there = |n: usize| faces[n] && if is_new(n) { middle < much[n] } else { middle > 1.0 - much[n] };
                out.push((weight * (w[1] - w[0]), (0..faces.len()).map(there).collect()));
            }
        }
        out
    }

    fn solid(&self, textures: &[&[Texture]], clear: bool, n: usize, on: Vec2) -> bool {
        let (p, f) = (self.of[n], &self.faces[n]);
        let t = &textures[p.model][p.face];
        let i = t.texel(f, on);
        if clear { t.px[i].color[3] > 0 } else { t.there(f, i) }
    }

    /// The same as a single picture, for who can see only one thing in each place: what is only partly there has holes in a pattern. Two
    /// textures that lie differently have different holes, so [`blend`](Scene::blend) looks better. `textures`: those of each model. `clear`: one looks through
    /// whatever has nothing on it, as in a game, and not only through sheets.
    pub fn seen(&self, textures: &[&[Texture]], view: &View, from: [f32; 2], clear: bool, w: usize, h: usize) -> Hits {
        let much = self.much(from);
        let there = |n: usize, on: Vec2| {
            let (p, f) = (self.of[n], &self.faces[n]);
            let t = &textures[p.model][p.face];
            let i = t.texel(f, on);
            (much[n] >= 1.0 || through(much[n], i % t.w, i / t.w, p.show % 2 == 1)) && self.solid(textures, clear, n, on)
        };
        hits_in_order(&self.faces, view, w, h, 1, there, |n| self.of[n].show)
    }
}

/// The picture of a [`blend`](Scene::blend). `color` is that of a place, None where nothing is; how opaque a pixel is says how much of it is
/// not the background.
pub fn mixed(blend: &[(f32, Hits)], color: impl Fn(&Hit) -> Option<Rgba>) -> Vec<Rgba> {
    let one = |i: usize| {
        let (mut sum, mut there) = ([0.0; 3], 0.0);
        for (weight, hits) in blend {
            if let Some(c) = hits.px[i].as_ref().and_then(&color) {
                let much = weight * f32::from(c[3]) / 255.0;
                (0..3).for_each(|k| sum[k] += much * f32::from(c[k]));
                there += much;
            }
        }
        if there <= 0.0 {
            return [0; 4];
        }
        let [r, g, b] = sum.map(|v| (v / there).round() as u8);
        [r, g, b, (there * 255.0).round() as u8]
    };
    (0..blend.first().map_or(0, |b| b.1.px.len())).map(one).collect()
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

    fn bare(shows: Vec<Show>) -> Scene {
        Scene { faces: Vec::new(), of: Vec::new(), shows, late: Vec::new(), places: Vec::new() }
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
    fn what_fades_is_mixed_to_a_whole() {
        // Four quarters, each once for low and once for high, over something that is always there.
        let mut shows = vec![Show::always(0)];
        for k in 0..4 {
            let m = k as f32 * 90.0;
            shows.extend([[-90.0, 40.0], [40.0, 90.0]].map(|above| show([m - 45.0, m + 45.0], above, 20.0)));
        }
        let scene = bare(shows);
        for from in (-180..180).flat_map(|a| [0.0, 33.0, 40.0, 45.5, 80.0].map(|h| [a as f32 + 0.3, h])) {
            let states = scene.states(from, None);
            assert!((states.iter().map(|s| s.0).sum::<f32>() - 1.0).abs() < 1e-3);
            assert!(states.iter().all(|s| s.1[0] && s.1[1..].iter().filter(|t| **t).count() == 1), "{from:?}: {states:?}");
            for (n, s) in scene.shows.iter().enumerate() {
                let much: f32 = states.iter().filter(|t| t.1[n]).map(|t| t.0).sum();
                assert!((much - s.much(from)).abs() < 5e-3, "{from:?}, {n}: {much}");
            }
        }
        assert_eq!(
            (scene.states([0.0, 0.0], None).len(), scene.states([45.0, 0.0], None).len(), scene.states([45.0, 40.0], None).len()),
            (1, 2, 4)
        );
    }

    #[test]
    fn fades_that_do_not_fit_together_are_still_one_picture() {
        let shows = vec![show([-90.0, 0.0], [-90.0, 90.0], 20.0), show([0.0, 90.0], [-90.0, 90.0], 10.0)];
        let scene = bare(shows);
        let weights = |around: f32| {
            let states = scene.states([around, 0.0], None);
            let of = |there: [bool; 2]| states.iter().filter(|s| s.1 == there).map(|s| s.0).sum::<f32>();
            [of([true, false]), of([true, true]), of([false, true]), of([false, false])]
        };
        // Too little: the background has the rest. Too much: both are there for as long as they overlap.
        for (around, is) in [(-5.0, [0.75, 0.0, 0.0, 0.25]), (2.5, [0.25, 0.125, 0.625, 0.0]), (5.0, [0.0, 0.25, 0.75, 0.0])] {
            let now = weights(around);
            assert!(now.iter().zip(is).all(|(a, b)| (a - b).abs() < 1e-3), "{around}: {now:?}");
        }
    }

    #[test]
    fn two_colours_are_mixed_and_nothing_stays_nothing() {
        let hits = |face: Option<usize>| Hits { w: 1, h: 1, px: vec![face.map(|face| Hit { face, on: Vec2::ZERO, away: 1.0 })] };
        let color = |h: &Hit| Some([[200, 0, 0, 255], [0, 100, 0, 255]][h.face]);
        assert_eq!(mixed(&[(0.5, hits(Some(0))), (0.5, hits(Some(1)))], color), [[100, 50, 0, 255]]);
        assert_eq!(mixed(&[(0.4, hits(Some(0))), (0.6, hits(None))], color), [[200, 0, 0, 102]]);
        assert_eq!(mixed(&[(1.0, hits(None))], color), [[0; 4]]);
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
