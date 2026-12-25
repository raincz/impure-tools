//! What is looked at, and how.

use impure::check::Check;
use impure::glam::{Vec2, Vec3, vec3};
use impure::model::Model;
use impure::projection::{Projection, View};
use impure::remap::{Remap, Sight};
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
    Picture,
    /// The model, drawn as this picture was.
    Model,
    Difference,
    /// The model as the other pictures alone make it, and how that differs.
    Others,
    OthersDifference,
}

pub struct Loaded {
    pub model: Model,
    pub sight: Sight,
    pub remap: Remap,
    /// Of the chosen picture: with all pictures, and without itself.
    pub checks: Option<(usize, [Check; 2])>,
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
    fn of(m: &Model) -> Orbit {
        let all = || m.faces.iter().flat_map(|f| f.corners.iter().copied());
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
            focal: self.focal(h),
            middle: [w as f32 / 2.0, h as f32 / 2.0],
        };
        View::new(&camera, 0.0, [0.0; 3], 1.0, |_| None)
    }

    pub fn focal(&self, h: usize) -> f32 {
        h as f32 * 1.4
    }
}

pub struct State {
    pub file: PathBuf,
    art: Option<PathBuf>,
    pub loaded: Option<Loaded>,
    /// Why the file as it is now cannot be shown. What was there before stays.
    pub error: Option<String>,
    /// Counts up with every new model, so that pictures made of an old one are known as such.
    pub version: usize,
    pub picture: usize,
    pub face: usize,
    pub colors: Colors,
    pub seams: bool,
    pub edges: bool,
    /// Textures with their neighbours folded flat around them.
    pub unfold: bool,
    pub side: Side,
    pub orbit: Orbit,
    /// What the mouse was on in the last frame, and what it is on in this one: a face, and the place on it.
    pub pointed: Option<(usize, Vec2)>,
    pub pointing: Option<(usize, Vec2)>,
    pub cache: crate::paint::Cache,
    looked: Instant,
    stamps: Vec<Option<SystemTime>>,
}

impl State {
    pub fn new(file: PathBuf, art: Option<PathBuf>) -> State {
        let mut s = State {
            file,
            art,
            loaded: None,
            error: None,
            version: 0,
            picture: 0,
            face: 0,
            colors: Colors::Texture,
            seams: false,
            edges: true,
            unfold: false,
            side: Side::Picture,
            orbit: Orbit { yaw: 0.0, pitch: 0.0, away: 1.0, to: Vec3::ZERO },
            pointed: None,
            pointing: None,
            cache: Default::default(),
            looked: Instant::now(),
            stamps: Vec::new(),
        };
        s.load();
        s
    }

    fn load(&mut self) {
        // Before reading: what changes meanwhile is read again.
        self.stamps = self.now();
        match Model::load(&self.file, self.art.as_deref()) {
            Ok(model) => {
                let sight = Sight::new(&model);
                let remap = sight.remap(&model, None);
                if self.loaded.is_none() {
                    self.orbit = Orbit::of(&model);
                }
                // The same picture and face again, if they are still there.
                if let Some(old) = &self.loaded {
                    let (p, f) = (old.model.pictures.get(self.picture), &old.model.faces[self.face]);
                    self.picture = p.and_then(|p| model.pictures.iter().position(|q| q.name == p.name)).unwrap_or(0);
                    self.face = model.faces.iter().position(|g| g.name == f.name).unwrap_or(0);
                }
                self.loaded = Some(Loaded { model, sight, remap, checks: None });
                (self.error, self.pointed) = (None, None);
                self.version += 1;
                // Now it is known which pictures belong to it.
                self.stamps = self.now();
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn now(&self) -> Vec<Option<SystemTime>> {
        let art = self.art.as_deref().or(self.file.parent()).unwrap_or(Path::new(""));
        let m = self.loaded.iter().map(|l| &l.model);
        let files = m.flat_map(|m| m.pictures.iter().map(|p| &p.file).chain(m.patches.iter().map(|p| &p.file))).map(|f| art.join(f));
        std::iter::once(self.file.clone()).chain(files).map(|f| f.metadata().and_then(|m| m.modified()).ok()).collect()
    }

    /// Twice a second at most.
    pub fn look_for_changes(&mut self) {
        if self.looked.elapsed().as_millis() < 450 {
            return;
        }
        self.looked = Instant::now();
        // A picture may have been read half written, or not be there yet: while something is wrong, try again.
        if self.error.is_some() || self.now() != self.stamps {
            self.load();
        }
    }

    pub fn reset_view(&mut self) {
        if let Some(l) = &self.loaded {
            self.orbit = Orbit::of(&l.model);
        }
    }
}

impl Loaded {
    pub fn check(&mut self, picture: usize) -> &[Check; 2] {
        if self.checks.as_ref().is_none_or(|c| c.0 != picture) {
            self.checks = None;
        }
        let (m, s, r) = (&self.model, &self.sight, &self.remap);
        &self.checks.get_or_insert_with(|| (picture, [Check::new(m, r, &m.pictures[picture]), Check::by_the_others(m, s, picture)])).1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use impure::image::Image;
    use std::time::Duration;

    #[test]
    fn a_changed_file_is_shown_anew_and_a_broken_one_leaves_what_was_there() {
        let dir = std::env::temp_dir().join(format!("impure-view-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, art) = (dir.join("m.toml"), dir.join("a.png"));
        let text = |w: u32| {
            format!(
                "[[part]]\nshape = {{ kind = \"plane\", size = [{w}, 1], facing = \"front\" }}\n\
                 [[picture]]\nfile = \"a.png\"\nprojection = {{ kind = \"flat\", pixels = 8, origin = [4, 4] }}"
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
}
