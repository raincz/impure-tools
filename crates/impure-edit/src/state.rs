//! What is looked at, and how.

use impure::check::Check;
use impure::edit::Document;
use impure::geometry::Face;
use impure::glam::{Vec2, Vec3, vec3};
use impure::image::Image;
use impure::judge::{Folds, folds};
use impure::model::Model;
use impure::object::{self, Animation, Scene, Show};
use impure::projection::{Projection, View};
use impure::remap::{Remap, Sight, lost, remap, seen};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

/// What the faces show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colors {
    Texture,
    /// By the picture a texel is from.
    Source,
    Density,
}

/// What is shown of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// As it is in the file.
    File,
    /// As its filters leave it.
    Picture,
    /// The model, drawn as this picture was.
    Model,
    Difference,
    /// The model as the other pictures alone make it, and how that differs.
    Others,
    OthersDifference,
}

/// What goes on while places are tied together.
#[derive(Default)]
pub struct Matching {
    /// Lines instead of points.
    pub lines: bool,
    /// Clicked so far for the next anchor, of a line one after the other: on the model, a face and the place on it, and in the file of this picture.
    pub on: Vec<(usize, Vec2)>,
    pub at: Vec<Vec2>,
    pub picture: usize,
    /// Which numbers a fit may change, by their names; the usual ones if None.
    pub knobs: Option<Vec<String>>,
    /// It may not try other kinds of projection.
    pub same_kind: bool,
    /// Of the picture: how many times as large as fits, and how far moved.
    pub zoom: f32,
    pub shift: [f32; 2],
}

impl Matching {
    /// What was clicked for an anchor that is not finished.
    pub fn forget(&mut self) {
        (self.on, self.at) = (Vec::new(), Vec::new());
    }
}

/// What is played, and which frame is shown now.
#[derive(Default)]
pub struct Play {
    pub on: bool,
    /// By its number.
    pub animation: usize,
    /// Since it began.
    pub seconds: f32,
    /// The first one is 0.
    pub frame: usize,
}

/// The textures in each frame, made when somebody wants to see them.
#[derive(Default)]
pub struct Frames(Vec<Option<Remap>>);

impl Frames {
    fn ready(&mut self, m: &Model, all: &Remap, frame: usize) {
        if !m.moves() {
            return;
        }
        if self.0.len() <= frame {
            self.0.resize_with(frame + 1, || None);
        }
        self.0[frame].get_or_insert_with(|| all.frame(m, frame));
    }

    /// What stands still is always the same.
    fn get<'a>(&'a self, all: &'a Remap, frame: usize) -> &'a Remap {
        self.0.get(frame).and_then(Option::as_ref).unwrap_or(all)
    }
}

/// All that is said of a model, and of those it takes pictures from.
type Said = Vec<(String, toml::Table)>;

/// All that decides what a model is, but for its pictures. If it goes round in a circle, which is an error, only itself.
fn known_by(all: &[(String, toml::Table)], n: usize) -> Said {
    object::with_sources(all, n).unwrap_or_else(|_| all.get(n).cloned().into_iter().collect())
}

/// Something is being dragged on a face.
pub struct Drag {
    pub picture: usize,
    /// Which may be a neighbour of the one that is shown.
    pub face: usize,
    pub from: Vec2,
    pub to: Vec2,
    /// The file before it began.
    pub before: String,
}

pub struct Loaded {
    pub model: Model,
    pub sight: Sight,
    /// All frames together, if there are several.
    pub remap: Remap,
    frames: Frames,
    /// How much is lost of each picture on the face with this number.
    pub lost: Option<(usize, Vec<f32>)>,
    /// Of the chosen picture: with all pictures, and without itself, if somebody wants to know.
    pub checks: Option<(usize, Check, Option<Check>)>,
    /// Where the chosen picture is folded over by its anchors.
    pub folds: Option<(usize, Folds)>,
}

/// Turns around a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    /// Around and up, in degrees.
    pub yaw: f32,
    pub pitch: f32,
    pub away: f32,
    pub to: Vec3,
}

impl Orbit {
    /// From where one sees all of the model.
    fn of(faces: &[Face]) -> Orbit {
        let all = || faces.iter().flat_map(|f| f.corners.iter().copied());
        let (least, most) = (all().fold(Vec3::INFINITY, Vec3::min), all().fold(Vec3::NEG_INFINITY, Vec3::max));
        Orbit { yaw: 30.0, pitch: 20.0, away: least.distance(most) * 1.6, to: (least + most) / 2.0 }
    }

    pub fn axes(&self) -> [Vec3; 3] {
        let (yaw, pitch) = (self.yaw.to_radians(), self.pitch.to_radians());
        let back = vec3(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos());
        let right = vec3(yaw.cos(), 0.0, -yaw.sin());
        [right, back.cross(right), back]
    }

    /// For a picture of that size.
    pub fn view(&self, w: usize, h: usize) -> impure::Result<View> {
        let camera = Projection::Camera {
            eye: (self.to + self.axes()[2] * self.away).to_array(),
            to: self.to.to_array(),
            focal: self.focal(w.min(h)),
            middle: [w as f32 / 2.0, h as f32 / 2.0],
        };
        View::new(&camera, 0.0, [0.0; 3], 1.0, |_| None)
    }

    /// `least`: how wide or high it is, whichever is less.
    pub fn focal(&self, least: usize) -> f32 {
        least as f32 * 1.4
    }
}

type Made = (Model, Remap, Frames);

/// All models of the file, wired together. Those that cannot be built yet are left out.
pub struct Object {
    version: usize,
    /// Which of them were read with these pictures.
    art: usize,
    models: Vec<(Said, Option<Made>)>,
    pub scene: Scene,
    /// How they are shown, and all of it going on without end for who walks on it: as it is, and as in a mirror.
    pub shows: Vec<Show>,
    endless: [Option<Scene>; 2],
}

/// So many steps it goes on each way.
pub const STEPS: usize = 16;

/// Something in place of each model that is not there, as nobody asks for it. None if there is none at all.
fn there(models: &[(Said, Option<Made>)]) -> Option<Vec<&Model>> {
    let first = models.iter().find_map(|m| m.1.as_ref())?;
    Some(models.iter().map(|m| &m.1.as_ref().unwrap_or(first).0).collect())
}

impl Object {
    /// Made when somebody walks.
    pub fn go_on(&mut self, over: bool) {
        if let (None, Some(models)) = (&self.endless[usize::from(over)], there(&self.models)) {
            let shows: Vec<Show> = self.shows.iter().map(|s| if over { s.mirrored() } else { s.clone() }).collect();
            self.endless[usize::from(over)] = Some(Scene::new(&models, &shows).endless(STEPS));
        }
    }

    /// After [`go_on`](Object::go_on).
    pub fn endless(&self, over: bool) -> &Scene {
        self.endless[usize::from(over)].as_ref().unwrap_or(&self.scene)
    }

    /// By its number in the file, if it can be built.
    pub fn model(&self, n: usize) -> Option<&Model> {
        self.models.get(n)?.1.as_ref().map(|m| &m.0)
    }

    /// Before that frame is looked at.
    pub fn ready(&mut self, frame: usize) {
        self.models.iter_mut().filter_map(|m| m.1.as_mut()).for_each(|(m, all, each)| each.ready(m, all, frame));
    }

    /// The textures of each model in that frame.
    pub fn textures(&self, frame: usize) -> Vec<&[impure::remap::Texture]> {
        self.models.iter().map(|m| m.1.as_ref().map_or(&[][..], |(_, all, each)| &each.get(all, frame).textures)).collect()
    }
}

pub struct State {
    pub file: PathBuf,
    art: Option<PathBuf>,
    pub loaded: Option<Loaded>,
    /// The file as it is here, perhaps not saved yet.
    pub text: String,
    /// All of it to read values from, and what it says of the model that is being worked on.
    pub file_table: toml::Table,
    pub table: toml::Table,
    /// The models of the file by their names.
    pub names: Vec<String>,
    /// The one that is being worked on.
    pub model: usize,
    /// Not one of them, but how they are wired together. And what of that is chosen.
    pub whole: bool,
    pub show: usize,
    pub object: Option<Object>,
    /// What can be played, and how many frames the picture with the most has.
    pub animations: Vec<Animation>,
    pub count: usize,
    pub play: Play,
    /// As it was when last read or saved.
    saved: String,
    undo: Vec<String>,
    redo: Vec<String>,
    /// What is being changed. All changes to one thing until the mouse is let go are undone at once.
    editing: Option<String>,
    /// Somebody else changed the file while there are changes here.
    pub conflict: bool,
    /// Wants to close, but there are changes.
    pub closing: bool,
    /// It may close, whatever is not saved.
    pub discard: bool,
    /// Why the model as it is now cannot be shown. What was there before stays.
    pub error: Option<String>,
    /// Something to say once.
    pub note: Option<String>,
    /// Counts up with every new model, so that pictures made of an old one are known as such.
    pub version: usize,
    pub picture: usize,
    pub face: usize,
    /// The filter of the chosen picture that is being edited, which then has the middle for itself.
    pub filter: Option<usize>,
    pub colors: Colors,
    pub seams: bool,
    pub edges: bool,
    /// Of all models together only what is on them: nothing where they are empty.
    pub clear: bool,
    /// Standing in the whole, and going on by its movements.
    pub walk: crate::walking::Walk,
    /// Textures with their neighbours folded flat around them.
    pub unfold: bool,
    pub side: Side,
    /// The chosen face large and unfolded, with its neighbours, to drag what is drawn in the wrong place.
    pub flat: bool,
    pub orbit: Orbit,
    /// Of the large face: how many times as large as fits, and how far moved.
    pub zoom: f32,
    pub shift: [f32; 2],
    pub drag: Option<Drag>,
    pub matching: Matching,
    pub brush: crate::masking::Brush,
    /// Show the chosen picture floating, if it does.
    pub float: bool,
    /// While it is turned: how far the mouse has gone, before angles catch.
    pub turning: Option<[f32; 2]>,
    /// What of a picture is not empty: for a version of the model and a picture of it.
    pub content: Option<(usize, usize, [usize; 4])>,
    /// The file is not there yet.
    pub new: bool,
    /// The folder pictures were last chosen from.
    pub browsed: Option<PathBuf>,
    /// Choosing a picture to add.
    pub adding: Option<crate::adding::Adding>,
    /// Choosing a file to take a shape from, and the folder one was last in for that.
    pub importing: Option<crate::importing::Importing>,
    pub shapes: Option<PathBuf>,
    /// What the mouse was on in the last frame, and what it is on in this one: a face, and the place on it.
    pub pointed: Option<(usize, Vec2)>,
    pub pointing: Option<(usize, Vec2)>,
    pub cache: crate::paint::Cache,
    images: HashMap<PathBuf, Image>,
    /// What models have of each other.
    cutouts: object::Cutouts,
    /// Counts up whenever they are read again.
    fresh: usize,
    /// What the model that is being worked on was last made of.
    built: Option<(Said, usize)>,
    looked: Instant,
    stamps: Vec<Option<SystemTime>>,
}

impl State {
    pub fn new(file: PathBuf, art: Option<PathBuf>) -> State {
        let mut s = State {
            file,
            art,
            loaded: None,
            text: String::new(),
            file_table: toml::Table::new(),
            table: toml::Table::new(),
            names: Vec::new(),
            model: 0,
            whole: false,
            show: 0,
            object: None,
            animations: Vec::new(),
            count: 0,
            play: Play::default(),
            saved: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            editing: None,
            conflict: false,
            closing: false,
            discard: false,
            error: None,
            note: None,
            version: 0,
            picture: 0,
            face: 0,
            filter: None,
            colors: Colors::Texture,
            seams: false,
            edges: true,
            clear: false,
            walk: Default::default(),
            unfold: false,
            side: Side::Picture,
            flat: false,
            orbit: Orbit { yaw: 0.0, pitch: 0.0, away: 1.0, to: Vec3::ZERO },
            zoom: 1.0,
            shift: [0.0; 2],
            drag: None,
            matching: Matching { zoom: 1.0, ..Matching::default() },
            brush: Default::default(),
            float: true,
            turning: None,
            content: None,
            new: false,
            browsed: None,
            adding: None,
            importing: None,
            shapes: None,
            pointed: None,
            pointing: None,
            cache: Default::default(),
            images: HashMap::new(),
            cutouts: Default::default(),
            fresh: 0,
            built: None,
            looked: Instant::now(),
            stamps: Vec::new(),
        };
        s.read();
        // With a single model there is nothing to wire.
        if s.names.len() > 1 || s.file_table.contains_key("show") {
            s.go(None);
        }
        s
    }

    /// The file and its pictures, from the disk.
    fn read(&mut self) {
        // Before reading: what changes meanwhile is read again.
        self.stamps = self.now();
        self.forget_images();
        match std::fs::read_to_string(&self.file) {
            Ok(text) => {
                if text != self.text {
                    (self.undo, self.redo, self.editing, self.filter, self.drag) = (Vec::new(), Vec::new(), None, None, None);
                }
                (self.saved, self.text, self.conflict) = (text.clone(), text, false);
                self.build();
                // Now it is known which pictures belong to it.
                self.stamps = self.now();
            }
            // A new one: it begins empty, and is there when it is saved.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && self.loaded.is_none() => {
                let stem = self.file.file_stem().unwrap_or_default().to_string_lossy();
                let name: String = stem.chars().filter(|c| ![':', '.', '\\'].contains(c)).collect();
                self.text =
                    format!("format = {}\n\n[[model]]\nname = {:?}\n", object::FORMAT, if name.is_empty() { "model" } else { &name });
                // Nothing that would have to be saved.
                (self.saved, self.new) = (self.text.clone(), true);
                self.build();
            }
            Err(e) => self.error = Some(format!("{}: {e}", self.file.display())),
        }
    }

    /// To read them again when they are needed, and all that was made of them.
    fn forget_images(&mut self) {
        self.images.clear();
        self.cutouts = Default::default();
        self.fresh += 1;
    }

    /// The folder paths in the model begin in.
    pub fn art(&self) -> PathBuf {
        self.art.as_deref().or(self.file.parent()).unwrap_or(Path::new("")).to_path_buf()
    }

    /// The model out of the text.
    fn build(&mut self) {
        let read = || -> impure::Result<_> {
            let t = object::read(&self.text).map_err(|e| format!("{}: {e}", self.file.display()))?;
            let own = object::models(&t)?;
            let count = own.iter().flat_map(|m| m.1.get("picture")?.as_array()).flatten().filter_map(|p| p.get("frames")?.as_array());
            let count = count.map(Vec::len).max().unwrap_or(0);
            Ok((own, object::shows(&t)?, (object::animations(&t, count)?, count), t))
        };
        let own = match read() {
            Ok((own, shows, (animations, count), t)) => {
                (self.animations, self.count) = (animations, count);
                self.play.animation = self.play.animation.min(self.animations.len().saturating_sub(1));
                self.play.frame = self.play.frame.min(count.saturating_sub(1));
                self.names = own.iter().map(|m| m.0.clone()).collect();
                self.model = self.model.min(own.len().saturating_sub(1));
                self.show = self.show.min(shows.len().saturating_sub(1));
                self.table = own.get(self.model).map(|m| m.1.clone()).unwrap_or_default();
                self.file_table = t;
                own
            }
            Err(e) => {
                self.error = Some(e.to_string());
                return;
            }
        };
        // Only the wiring has changed.
        let now = (known_by(&own, self.model), self.fresh);
        if self.loaded.is_some() && self.built.as_ref() == Some(&now) {
            self.error = None;
            self.version += 1;
            return;
        }
        self.built = Some(now);
        let art = self.art.as_deref().or(self.file.parent()).unwrap_or(Path::new("")).to_path_buf();
        let images = &mut self.images;
        let mut load = |f: &Path| -> impure::Result<Image> {
            if !images.contains_key(f) {
                images.insert(f.into(), Image::load(&art.join(f))?);
            }
            Ok(images[f].clone())
        };
        match self.cutouts.model(&own, self.model, &mut load) {
            Ok(model) => {
                let sight = Sight::new(&model);
                let remap = sight.remap(&model, None);
                if self.loaded.is_none() {
                    self.orbit = Orbit::of(&model.faces);
                }
                // The same picture and face again, if they are still there.
                if let Some(old) = &self.loaded {
                    let (p, f) = (old.model.pictures.get(self.picture), &old.model.faces[self.face]);
                    self.picture = p.and_then(|p| model.pictures.iter().position(|q| q.name == p.name)).unwrap_or(0);
                    self.face = model.faces.iter().position(|g| g.name == f.name).unwrap_or(0);
                    if model.faces.len() != old.model.faces.len() {
                        self.pointed = None;
                    }
                }
                self.loaded = Some(Loaded { model, sight, remap, frames: Frames::default(), lost: None, checks: None, folds: None });
                self.error = None;
                self.version += 1;
            }
            // Of a new one that is still empty there is nothing to complain about.
            Err(e) => {
                self.error = Some(e.to_string()).filter(|_| !self.empty());
                if self.empty() {
                    self.loaded = None;
                    self.version += 1;
                }
            }
        }
    }

    /// A model without anything in it yet.
    pub fn empty(&self) -> bool {
        !self.names.is_empty() && !self.table.contains_key("part")
    }

    /// The text as it was once, to change what it says of the model that is being worked on.
    pub fn document(&self, text: &str) -> impure::Result<Document> {
        Document::of(text, Some(self.model))
    }

    /// To one of the models, or to how they are wired together.
    pub fn go(&mut self, to: Option<usize>) {
        self.leave();
        self.done();
        (self.adding, self.importing) = (None, None);
        self.matching.forget();
        (self.pointed, self.pointing) = (None, None);
        self.whole = to.is_none();
        if let Some(n) = to.filter(|&n| n != self.model || self.loaded.is_none()) {
            (self.model, self.picture, self.face, self.loaded) = (n, 0, 0, None);
            self.build();
        }
        self.reset_view();
    }

    /// All models together, built anew where something has changed.
    pub fn whole(&mut self) -> Option<&Object> {
        if self.object.as_ref().is_some_and(|o| o.version == self.version) {
            return self.object.as_ref();
        }
        let (own, shows) = (object::models(&self.file_table).ok()?, object::shows(&self.file_table).ok()?);
        let mut old = self.object.take().filter(|o| o.art == self.fresh).map(|o| o.models).unwrap_or_default();
        let (art, count) = (self.art(), self.images.len());
        let images = &mut self.images;
        let mut models = Vec::new();
        for k in 0..own.len() {
            // One of them changes at a time; the others are still right, unless they have pictures from it.
            let said = known_by(&own, k);
            // What is only a picture for others is not seen here.
            let seen = shows.iter().any(|s| s.model == k);
            if let Some(n) = old.iter().position(|o| o.0 == said && (o.1.is_some() || !seen)) {
                models.push(old.swap_remove(n));
                continue;
            }
            if !seen {
                models.push((said, None));
                continue;
            }
            let load = |f: &Path| -> impure::Result<Image> {
                if !images.contains_key(f) {
                    images.insert(f.into(), Image::load(&art.join(f))?);
                }
                Ok(images[f].clone())
            };
            let made = self.cutouts.model(&own, k, load).ok().map(|m| {
                let r = remap(&m, None);
                (m, r, Frames::default())
            });
            models.push((said, made));
        }
        let shows: Vec<Show> = shows.into_iter().filter(|s| models[s.model].1.is_some()).collect();
        let scene = Scene::new(&there(&models)?, &shows);
        self.object = Some(Object { version: self.version, art: self.fresh, models, scene, shows, endless: [None, None] });
        if self.images.len() != count {
            self.stamps = self.now();
        }
        self.object.as_ref()
    }

    fn now(&self) -> Vec<Option<SystemTime>> {
        let art = self.art.as_deref().or(self.file.parent()).unwrap_or(Path::new(""));
        let m = self.loaded.iter().map(|l| &l.model);
        let files = m.flat_map(|m| m.pictures.iter().flat_map(|p| p.files()).chain(m.patches.iter().map(|p| &p.file))).map(|f| art.join(f));
        // Those of the other models as well.
        let mut others: Vec<PathBuf> = self.images.keys().map(|f| art.join(f)).collect();
        others.sort();
        std::iter::once(self.file.clone()).chain(files).chain(others).map(|f| f.metadata().and_then(|m| m.modified()).ok()).collect()
    }

    /// Twice a second at most.
    pub fn look_for_changes(&mut self) {
        if self.looked.elapsed().as_millis() < 450 {
            return;
        }
        self.looked = Instant::now();
        let changed = self.now() != self.stamps;
        if !self.changed() {
            // A picture may have been read half written, or not be there yet: while something is wrong, try again.
            if changed || self.error.is_some() {
                self.read();
            }
        } else if changed {
            self.stamps = self.now();
            // One that was never saved is not there, and nobody has changed it.
            let same = match std::fs::read_to_string(&self.file) {
                Ok(t) => t == self.saved,
                Err(e) => self.new && e.kind() == std::io::ErrorKind::NotFound,
            };
            if same {
                // Only pictures.
                self.forget_images();
                self.build();
            } else {
                self.conflict = true;
            }
        }
    }

    /// There is something to save.
    pub fn changed(&self) -> bool {
        self.text != self.saved
    }

    /// Change the text. `what` stands for the thing that is changed.
    pub fn edit(&mut self, what: &str, change: impl FnOnce(&mut Document) -> impure::Result<()>) {
        let made = self.document(&self.text).and_then(|mut d| change(&mut d).map(|()| d.text()));
        match made {
            // The same number in another model is another thing.
            Ok(text) => self.put(&format!("{what} {}", self.model), text),
            Err(e) => self.note = Some(e.to_string()),
        }
    }

    /// The same for what is said of all models together.
    pub fn edit_whole(&mut self, what: &str, change: impl FnOnce(&mut Document) -> impure::Result<()>) {
        match Document::new(&self.text).and_then(|mut d| change(&mut d).map(|()| d.text())) {
            Ok(text) => self.put(what, text),
            Err(e) => self.note = Some(e.to_string()),
        }
    }

    /// The same with the whole text.
    pub fn put(&mut self, what: &str, text: String) {
        if text == self.text {
            return;
        }
        let before = std::mem::replace(&mut self.text, text);
        if self.editing.as_deref() != Some(what) {
            self.undo.push(before);
        }
        self.editing = Some(what.into());
        self.redo.clear();
        self.note = None;
        self.build();
    }

    /// The chosen picture once more, which is then the chosen one. As [`Document::duplicate`] does it.
    pub fn duplicate(&mut self, mirrored: Option<(f64, &[Face])>) {
        let before = self.text.clone();
        let k = self.picture;
        self.done();
        self.edit("duplicate", |d| d.duplicate(k, mirrored).map(|_| ()));
        if self.text != before {
            (self.picture, self.filter) = (k + 1, None);
        }
    }

    /// The chosen picture, from the model. The one that takes its place is then the chosen one.
    pub fn remove_picture(&mut self) {
        let k = self.picture;
        self.done();
        self.edit("remove picture", |d| d.remove_picture(k));
        let left = self.loaded.as_ref().map_or(0, |l| l.model.pictures.len());
        (self.picture, self.filter) = (k.min(left.saturating_sub(1)), None);
    }

    /// The mouse was let go: the next change is one of its own.
    pub fn done(&mut self) {
        self.editing = None;
    }

    pub fn can_undo(&self) -> [bool; 2] {
        [!self.undo.is_empty(), !self.redo.is_empty()]
    }

    /// Or `again`: take back what was undone.
    pub fn undo(&mut self, again: bool) {
        let (from, to) = if again { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some(text) = from.pop() else { return };
        to.push(std::mem::replace(&mut self.text, text));
        (self.editing, self.drag) = (None, None);
        self.build();
        let filters = self.filters(self.picture);
        self.filter = self.filter.filter(|&f| f < filters);
    }

    /// `over`: also if somebody else changed the file.
    pub fn save(&mut self, over: bool) {
        if self.error.is_some() {
            self.note = Some("Not saved: the model as it is now cannot be loaded.".into());
            return;
        }
        if !over && std::fs::read_to_string(&self.file).is_ok_and(|t| t != self.saved) {
            self.conflict = true;
            return;
        }
        match std::fs::write(&self.file, &self.text) {
            Ok(()) => {
                (self.saved, self.conflict) = (self.text.clone(), false);
                self.stamps = self.now();
                self.new = false;
                self.note = Some("Saved.".into());
            }
            Err(e) => self.note = Some(format!("Not saved: {}: {e}", self.file.display())),
        }
    }

    /// Whether the window may be closed now. If not, it is asked what to do about the changes.
    pub fn may_close(&mut self) -> bool {
        self.closing = self.changed() && !self.discard;
        !self.closing
    }

    /// Forget what was changed here.
    pub fn take_file(&mut self) {
        self.read();
    }

    /// To the frame that is to be seen now, so much later than last time.
    pub fn advance(&mut self, seconds: f32) {
        if self.count == 0 {
            (self.play.on, self.play.frame) = (false, 0);
        }
        if self.play.on
            && let Some(a) = self.animations.get(self.play.animation)
        {
            self.play.seconds += seconds;
            self.play.frame = a.at(self.play.seconds).unwrap_or(0);
        }
    }

    /// The model that is being worked on, with its textures in the frame that is shown now, and which one that is: 0 if nothing moves.
    pub fn shown(&mut self) -> Option<(&Loaded, usize)> {
        let l = self.loaded.as_mut()?;
        let frame = if l.model.moves() { self.play.frame } else { 0 };
        // Only here: a button may have changed it a moment ago.
        l.frames.ready(&l.model, &l.remap, frame);
        Some((l, frame))
    }

    /// Stop, and go on to another frame: one of the picture's own, whatever is played.
    pub fn stop_at(&mut self, frame: usize) {
        (self.play.on, self.play.frame) = (false, frame);
    }

    /// What kind of filter is being edited.
    pub fn editing(&self) -> Option<String> {
        let f = self.table.get("picture")?.get(self.picture)?.get("filters")?.get(self.filter?)?;
        f.get("kind")?.as_str().map(String::from)
    }

    /// Back to the whole model.
    pub fn leave(&mut self) {
        (self.filter, self.flat, self.drag) = (None, false, None);
    }

    /// To the points of the chosen picture, with a filter for them if there is none. `off`: which is not to bend it yet.
    pub fn open_anchors(&mut self, off: bool) {
        let k = self.picture;
        let all = self.table.get("picture").and_then(|p| p.get(k)?.get("filters")?.as_array()).cloned().unwrap_or_default();
        let there = all.iter().position(|f| f.get("kind").and_then(|k| k.as_str()) == Some("anchors"));
        if there.is_none() {
            let text = if off { "{ kind = \"anchors\", reach = 0, off = true }" } else { "{ kind = \"anchors\", reach = 0 }" };
            self.done();
            self.edit("anchors", |d| d.add_filter(k, text).map(|_| ()));
        }
        (self.filter, self.flat) = (there.or(self.filters(k).checked_sub(1)), false);
    }

    pub fn filters(&self, picture: usize) -> usize {
        self.table.get("picture").and_then(|p| p.get(picture)?.get("filters")?.as_array().map(Vec::len)).unwrap_or(0)
    }

    pub fn reset_view(&mut self) {
        if self.whole {
            self.walk.off = Default::default();
            if let Some(o) = self.whole().filter(|o| !o.scene.faces.is_empty()) {
                self.orbit = Orbit::of(&o.scene.faces);
            }
        } else if let Some(l) = &self.loaded {
            self.orbit = Orbit::of(&l.model.faces);
        }
        (self.zoom, self.shift) = (1.0, [0.0; 2]);
        (self.matching.zoom, self.matching.shift) = (1.0, [0.0; 2]);
    }
}

impl Loaded {
    /// The textures in that frame.
    pub fn textures(&self, frame: usize) -> &[impure::remap::Texture] {
        &self.frames.get(&self.remap, frame).textures
    }

    pub fn lost(&mut self, face: usize) {
        if self.lost.as_ref().is_none_or(|l| l.0 != face) {
            self.lost = Some((face, lost(&self.model, &self.remap.textures[face], face)));
        }
    }

    pub fn folds(&mut self, picture: usize) -> &Folds {
        if self.folds.as_ref().is_some_and(|f| f.0 != picture) {
            self.folds = None;
        }
        let (m, r) = (&self.model, &self.remap);
        &self
            .folds
            .get_or_insert_with(|| {
                let p = &m.pictures[picture];
                // Found anew with every pull at a point, so not every pixel.
                (picture, folds(m, picture, &seen(m, &r.textures, &p.view, p.image.w, p.image.h), 6000))
            })
            .1
    }

    /// `others`: also what the others make of it.
    pub fn check(&mut self, picture: usize, others: bool) {
        if self.checks.as_ref().is_none_or(|c| c.0 != picture) {
            self.checks = None;
        }
        let (m, s, r) = (&self.model, &self.sight, &self.remap);
        let c = self.checks.get_or_insert_with(|| (picture, Check::new(m, r, &m.pictures[picture]), None));
        if others && c.2.is_none() {
            c.2 = Some(Check::by_the_others(m, s, picture));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use impure::image::Image;
    use std::time::Duration;

    #[test]
    fn a_changed_file_is_shown_anew_and_a_broken_one_leaves_what_was_there() {
        let dir = std::env::temp_dir().join(format!("impure-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, art) = (dir.join("m.toml"), dir.join("a.png"));
        let text = |w: u32| {
            format!(
                "format = 1\n[[model]]\nname = \"m\"\n[[model.part]]\nshape = {{ kind = \"plane\", size = [{w}, 1], facing = \"front\" }}\n\
                 [[model.picture]]\nfile = \"a.png\"\nprojection = {{ kind = \"flat\", pixels = 8, origin = [4, 4] }}"
            )
        };
        std::fs::write(&file, text(1)).unwrap();
        Image::new(8, 8, [9, 9, 9, 255]).save(&art).unwrap();
        let mut s = State::new(file.clone(), None);
        // Every change gets a time of its own, whatever the file system rounds to.
        let mut later = 0;
        let mut look = |s: &mut State, changed: &Path| {
            later += 10;
            let f = std::fs::File::options().append(true).open(changed).unwrap();
            f.set_modified(SystemTime::now() + Duration::from_secs(later)).unwrap();
            s.looked = Instant::now().checked_sub(Duration::from_secs(1)).unwrap();
            s.look_for_changes();
        };
        let wide = |s: &State| s.loaded.as_ref().unwrap().remap.textures[0].w;
        assert_eq!((s.version, wide(&s)), (1, 8));

        std::fs::write(&file, text(2)).unwrap();
        look(&mut s, &file);
        assert_eq!((s.version, wide(&s)), (2, 16));

        std::fs::write(&file, "nonsense").unwrap();
        look(&mut s, &file);
        assert!(s.error.is_some() && s.version == 2 && wide(&s) == 16);

        std::fs::write(&file, text(1)).unwrap();
        look(&mut s, &file);
        assert!(s.error.is_none() && s.version == 3 && wide(&s) == 8);

        Image::new(8, 8, [7, 7, 7, 255]).save(&art).unwrap();
        look(&mut s, &art);
        assert_eq!((s.version, s.loaded.as_ref().unwrap().remap.textures[0].px[0].color), (4, [7, 7, 7, 255]), "pictures too");
        s.looked = Instant::now().checked_sub(Duration::from_secs(1)).unwrap();
        s.look_for_changes();
        assert_eq!(s.version, 4, "nothing changed, nothing done");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn who_changes_a_model_sees_it_in_those_that_have_pictures_from_it() {
        let dir = std::env::temp_dir().join(format!("impure-cut-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("m.toml");
        let one = |name: &str, picture: &str| {
            format!(
                "[[model]]\nname = \"{name}\"\n[[model.part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"up\" }}\n\
                 [[model.picture]]\n{picture}\nprojection = {{ kind = \"face\" }}\n"
            )
        };
        let make = "name = \"p\"\nmake = { kind = \"gradient\", from = [9, 9, 9], to = [9, 9, 9], size = [8, 8] }";
        let text = format!("format = 1\n[[show]]\nmodel = \"floor\"\n{}{}", one("floor", "model = \"tile\""), one("tile", make));
        std::fs::write(&file, text).unwrap();
        let mut s = State::new(file, None);
        let color = |s: &mut State| s.whole().unwrap().textures(0)[0][0].px[0].color;
        assert_eq!((color(&mut s), &s.error), ([9, 9, 9, 255], &None));
        s.go(Some(1));
        s.edit("color", |d| d.set_number(&impure::path!["picture", 0, "make", "from", 0], 99.0));
        s.edit("color", |d| d.set_number(&impure::path!["picture", 0, "make", "to", 0], 99.0));
        assert_eq!(color(&mut s), [99, 9, 9, 255], "all together");
        s.go(Some(0));
        assert_eq!(s.loaded.as_ref().unwrap().remap.textures[0].px[0].color, [99, 9, 9, 255], "and by itself");
        s.edit_whole("rename", |d| d.rename_model(1, "stone"));
        assert!(s.error.is_none() && s.text.contains("model = \"stone\""), "{:?}", s.error);
        s.edit("wrong", |d| d.set(&impure::path!["picture", 0, "model"], "floor"));
        assert!(s.error.as_ref().is_some_and(|e| e.contains("circle")), "{:?}", s.error);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn changes_are_undone_saved_and_never_lost_to_somebody_elses() {
        let dir = std::env::temp_dir().join(format!("impure-edit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("m.toml");
        let text = "# mine\nformat = 1\n[[model]]\nname = \"m\"\n[[model.part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"front\" } # wide\n";
        std::fs::write(&file, text).unwrap();
        let mut s = State::new(file.clone(), None);
        let on_disk = || std::fs::read_to_string(&file).unwrap();
        let wide = |s: &mut State, to: f64| s.edit("width", |d| d.set_number(&impure::path!["part", 0, "shape", "size", 0], to));

        // One drag of the mouse, one step back.
        wide(&mut s, 2.0);
        wide(&mut s, 3.0);
        s.done();
        wide(&mut s, 4.0);
        assert_eq!(s.loaded.as_ref().unwrap().model.faces[0].size.x, 4.0);
        assert!(s.changed() && on_disk() == text);
        s.undo(false);
        assert_eq!(s.text, text.replace("[1, 1]", "[3, 1]"));
        s.undo(false);
        assert!(!s.changed() && s.can_undo() == [false, true]);
        s.undo(true);

        s.save(false);
        assert_eq!(on_disk(), text.replace("[1, 1]", "[3, 1]"), "with its comments");
        assert!(!s.changed());

        // Somebody else writes the file while there are changes here.
        s.done();
        wide(&mut s, 5.0);
        std::fs::write(&file, text.replace("[1, 1]", "[9, 1]")).unwrap();
        s.save(false);
        assert!(s.conflict && on_disk().contains("[9, 1]") && s.text.contains("[5, 1]"), "neither is lost");
        s.save(true);
        assert!(!s.conflict && on_disk().contains("[5, 1]"));

        // What cannot be loaded is not saved.
        s.done();
        wide(&mut s, 0.0);
        assert!(s.error.is_some());
        s.save(false);
        assert!(s.changed() && on_disk().contains("[5, 1]"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_new_model_is_not_taken_for_one_that_somebody_changed() {
        let dir = std::env::temp_dir().join(format!("impure-fresh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Image::new(8, 8, [9, 9, 9, 255]).save(&dir.join("a.png")).unwrap();
        let mut s = State::new(dir.join("new.toml"), None);
        s.edit("shape", |d| d.add_part("shape = { kind = \"block\", size = [1, 1, 1] }\n").map(|_| ()));
        s.edit("picture", |d| d.add_picture("file = \"a.png\"\nprojection = { kind = \"face\" }\n").map(|_| ()));
        let look = |s: &mut State| {
            s.looked = Instant::now().checked_sub(Duration::from_secs(1)).unwrap();
            s.look_for_changes();
        };
        look(&mut s);
        assert!(!s.conflict && s.changed() && s.loaded.as_ref().unwrap().model.pictures.len() == 1);
        // But if there is one all of a sudden, it is somebody else's.
        std::fs::write(&s.file, "# theirs").unwrap();
        s.save(false);
        assert!(s.conflict && std::fs::read_to_string(&s.file).unwrap() == "# theirs");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_new_model_one_does_not_want_can_be_left_without_a_trace() {
        let dir = std::env::temp_dir().join(format!("impure-leave-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = State::new(dir.join("new.toml"), None);
        assert!(s.may_close(), "nothing was done yet");
        s.edit("shape", |d| d.add_part("shape = { kind = \"block\", size = [1, 1, 1] }\n").map(|_| ()));
        assert!(!s.may_close() && s.closing);
        s.discard = true;
        assert!(s.may_close() && !s.closing && s.error.is_none() && !s.file.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
