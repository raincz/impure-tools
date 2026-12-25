//! The file that describes a model, and all of it loaded. `docs/format.md` explains it to who writes one.

use crate::Result;
use crate::geometry::{Face, Shape};
use crate::image::{Image, Rgba};
use crate::projection::{Projection, View};
use glam::{Quat, Vec2, Vec3};
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    #[serde(default)]
    pub name: String,
    /// How many times as high as wide a pixel is, in the pictures and in the textures.
    #[serde(default = "one")]
    pub tall: f32,
    /// Texels to a unit of space, across. Without it each face gets as many as its finest picture has.
    pub density: Option<f32>,
    #[serde(default)]
    pub pick: Pick,
    #[serde(default, rename = "part")]
    pub parts: Vec<Part>,
    #[serde(default, rename = "picture")]
    pub pictures: Vec<PictureSpec>,
    #[serde(default, rename = "face")]
    pub faces: Vec<FaceSpec>,
    #[serde(default, rename = "patch")]
    pub patches: Vec<PatchSpec>,
}

fn one() -> f32 {
    1.0
}

/// When a picture may take texels from one that shows them as well.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pick {
    /// By so much more dense it must be there.
    pub margin: f32,
    /// And win by at least such a part of the face in one piece.
    pub patch: f32,
    /// Less dense than this is as good as not there.
    pub least: f32,
}

impl Default for Pick {
    fn default() -> Pick {
        Pick { margin: 0.25, patch: 0.05, least: 0.05 }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// Its faces are called `name.face`, or only `face` without one.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub at: [f32; 3],
    /// In degrees around the upright axis.
    #[serde(default)]
    pub turn: f32,
    pub shape: Shape,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureSpec {
    /// The file's name without its ending, if there is none.
    pub name: Option<String>,
    pub file: PathBuf,
    pub projection: Projection,
    /// Where the model stands in this picture: first turned, in degrees around the upright axis, then moved.
    #[serde(default)]
    pub at: [f32; 3],
    #[serde(default)]
    pub turn: f32,
    /// The picture is the mirror image of what it shows, and is turned back first.
    #[serde(default)]
    pub mirror: bool,
    /// Left, top, right, bottom of what there is of the picture. Beyond it nothing is known; within it see-through means that nothing is there.
    pub window: Option<[usize; 4]>,
    /// A piece cut out by itself: where it is see-through it says nothing, instead of that nothing is there.
    #[serde(default)]
    pub piece: bool,
    /// The same kind of rectangles where it must not be used.
    #[serde(default)]
    pub never: Vec<[usize; 4]>,
    /// Only these faces, though more would be in it. Names may end in `*`.
    pub shows: Option<Vec<String>>,
    /// Its density counts so many times.
    #[serde(default = "one")]
    pub weight: f32,
    /// Its colours times this, to make it as bright as the others.
    #[serde(default = "ones")]
    pub gain: [f32; 3],
    /// Where what is drawn does not lie where it belongs on a face.
    #[serde(default)]
    pub align: Vec<AlignSpec>,
    /// Not used at all.
    #[serde(default)]
    pub off: bool,
}

/// A stretch along one direction of a face's texture. Places go from 0 to 1, from left to right or from the top down.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlignSpec {
    pub face: String,
    pub along: Along,
    /// Each: where the projection puts something, and where it belongs. Between two of them it is stretched evenly. The ends stay where they
    /// are, if nothing else is said.
    pub pairs: Vec<[f32; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Along {
    Right,
    Down,
}

/// Ready to be used, in space instead of from 0 to 1.
#[derive(Debug, Clone)]
struct Stretch {
    face: usize,
    along: Along,
    pairs: Vec<[f32; 2]>,
}

impl Stretch {
    fn new(faces: &[Face], a: &AlignSpec) -> Result<Vec<Stretch>> {
        let mut pairs = a.pairs.clone();
        if pairs.first().is_none_or(|p| p[0] > 0.0 && p[1] > 0.0) {
            pairs.insert(0, [0.0; 2]);
        }
        if pairs.last().is_none_or(|p| p[0] < 1.0 && p[1] < 1.0) {
            pairs.push([1.0; 2]);
        }
        if pairs.len() < 2 || pairs.windows(2).any(|w| (0..2).any(|k| w[1][k] - w[0][k] < 1e-5 || !w[1][k].is_finite())) {
            return Err(format!("align {}: both places have to grow from pair to pair", a.face).into());
        }
        let one = |face: usize| {
            let long = if a.along == Along::Right { faces[face].size.x } else { faces[face].size.y };
            Stretch { face, along: a.along, pairs: pairs.iter().map(|p| p.map(|v| v * long)).collect() }
        };
        Ok(named(faces, &a.face)?.into_iter().map(one).collect())
    }

    /// From the place `from` in each pair to the other one.
    fn moved(&self, on: Vec2, from: usize) -> Vec2 {
        let v = if self.along == Along::Right { on.x } else { on.y };
        let last = self.pairs.len() - 2;
        let k = self.pairs.iter().skip(1).position(|p| v < p[from]).unwrap_or(last).min(last);
        let (a, b) = (self.pairs[k], self.pairs[k + 1]);
        let to = a[1 - from] + (v - a[from]) / (b[from] - a[from]) * (b[1 - from] - a[1 - from]);
        if self.along == Along::Right { Vec2::new(to, on.y) } else { Vec2::new(on.x, to) }
    }
}

fn ones() -> [f32; 3] {
    [1.0; 3]
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceSpec {
    /// May end in `*`: all faces that begin like that.
    pub name: String,
    pub density: Option<f32>,
    /// The picture to begin with, whatever its density.
    pub base: Option<String>,
    /// Only these pictures.
    pub from: Option<Vec<String>>,
    /// What to do about texels no picture shows, one way after the other. Without any they stay open.
    #[serde(default)]
    pub fill: Vec<Fill>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    /// As the nearest texel that is known.
    Nearest,
    /// As so many texels to the right and down, or as many times that as it takes: for what repeats, or goes on along a line.
    Step([i32; 2]),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchSpec {
    pub face: String,
    pub file: PathBuf,
    /// [`Texture::made_for`](crate::remap::Texture::made_for) when it was painted.
    pub made_for: String,
}

pub struct Picture {
    pub name: String,
    pub file: PathBuf,
    pub image: Image,
    pub view: View,
    pub window: [usize; 4],
    pub piece: bool,
    pub never: Vec<[usize; 4]>,
    /// The numbers of the faces it is for, if not all.
    pub shows: Option<Vec<usize>>,
    pub weight: f32,
    pub gain: [f32; 3],
    align: Vec<Stretch>,
    pub off: bool,
}

impl Picture {
    /// Where a point of a face is in the picture, and how far away. What was said of its alignment counts.
    pub fn place(&self, faces: &[Face], face: usize, on: Vec2) -> Option<Vec3> {
        let on = self.drawn(face, on);
        self.view.place(faces[face].at(on), face, on)
    }

    /// For a place on a face the one the projection has there.
    pub fn drawn(&self, face: usize, on: Vec2) -> Vec2 {
        self.align.iter().filter(|a| a.face == face).fold(on, |on, a| a.moved(on, 1))
    }

    /// The other way round: for a place where the projection has something the one it belongs to.
    pub fn belongs(&self, face: usize, on: Vec2) -> Vec2 {
        self.align.iter().rev().filter(|a| a.face == face).fold(on, |on, a| a.moved(on, 0))
    }

    /// The colour there. None beyond what there is of the picture, or where it must not be used.
    pub fn at(&self, x: i32, y: i32) -> Option<Rgba> {
        let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
        let within = |r: &[usize; 4]| (r[0]..r[2]).contains(&x) && (r[1]..r[3]).contains(&y);
        let color = (within(&self.window) && !self.never.iter().any(within)).then(|| self.image.get(x, y))?;
        (color[3] > 0 || !self.piece).then_some(color)
    }
}

/// What is said about a face, all entries that name it taken together.
#[derive(Debug, Clone, Default)]
pub struct Wish {
    pub density: Option<f32>,
    pub base: Option<usize>,
    pub from: Option<Vec<usize>>,
    pub fill: Vec<Fill>,
}

pub struct Patch {
    pub face: usize,
    pub file: PathBuf,
    pub image: Image,
    pub made_for: String,
}

pub struct Model {
    pub name: String,
    pub tall: f32,
    pub pick: Pick,
    pub faces: Vec<Face>,
    /// One for each face.
    pub wishes: Vec<Wish>,
    pub pictures: Vec<Picture>,
    pub patches: Vec<Patch>,
}

impl Model {
    /// `art`: the folder the pictures and patches are in; that of the file itself if None.
    pub fn load(file: &Path, art: Option<&Path>) -> Result<Model> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let spec: Spec = toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        let art = art.or(file.parent()).unwrap_or(Path::new("")).to_path_buf();
        let mut model = Model::new(spec, |f| Image::load(&art.join(f)))?;
        if model.name.is_empty() {
            model.name = file.file_stem().unwrap_or_default().to_string_lossy().into();
        }
        Ok(model)
    }

    pub fn new(spec: Spec, picture: impl Fn(&Path) -> Result<Image>) -> Result<Model> {
        let positive = |v: f32, what: &str| if v > 0.0 && v.is_finite() { Ok(()) } else { Err(format!("{what} must be more than 0")) };
        positive(spec.tall, "tall")?;
        let mut faces: Vec<Face> = Vec::new();
        for p in &spec.parts {
            let turn = Quat::from_rotation_y(p.turn.to_radians());
            for (name, form) in p.shape.faces() {
                let name = if p.name.is_empty() { name } else { format!("{}.{name}", p.name) };
                if faces.iter().any(|f| f.name == name) {
                    return Err(format!("two faces are called {name}; give the parts names").into());
                }
                if name.contains(['/', '\\']) || name.starts_with('.') {
                    return Err(format!("{name}: faces become files, so there can be no / in a name, nor a dot at its beginning").into());
                }
                faces.push(Face::new(name, form.turned(turn, p.at.into()))?);
            }
        }
        if faces.is_empty() {
            return Err("the model has no part".into());
        }

        let mut pictures: Vec<Picture> = Vec::new();
        for p in spec.pictures {
            let name = p.name.unwrap_or_else(|| p.file.file_stem().unwrap_or_default().to_string_lossy().into());
            if pictures.iter().any(|q| q.name == name) {
                return Err(format!("two pictures are called {name}").into());
            }
            let corners = |n: &str| -> Option<(usize, Vec<Vec2>)> {
                let k = faces.iter().position(|f| f.name == n)?;
                Some((k, faces[k].outline().to_vec()))
            };
            let view = View::new(&p.projection, p.turn, p.at, spec.tall, corners).map_err(|e| format!("picture {name}: {e}"))?;
            positive(p.weight, "weight")?;
            p.gain.into_iter().try_for_each(|g| positive(g, "gain"))?;
            let mut image = picture(&p.file)?;
            if p.mirror {
                image.px.chunks_mut(image.w).for_each(|row| row.reverse());
            }
            let shows = p.shows.map(|of| of.iter().map(|n| named(&faces, n)).collect::<Result<Vec<_>>>()).transpose()?.map(|n| n.concat());
            let align = p.align.iter().map(|a| Stretch::new(&faces, a)).collect::<Result<Vec<_>>>();
            let align = align.map_err(|e| format!("picture {name}: {e}"))?.concat();
            let window = p.window.unwrap_or([0, 0, image.w, image.h]);
            let window = [window[0], window[1], window[2].min(image.w), window[3].min(image.h)];
            pictures.push(Picture {
                name,
                file: p.file,
                image,
                view,
                window,
                piece: p.piece,
                never: p.never,
                shows,
                weight: p.weight,
                gain: p.gain,
                align,
                off: p.off,
            });
        }
        // Their numbers must fit into a byte, with some left for other things.
        if pictures.len() > 200 {
            return Err("more than 200 pictures".into());
        }

        let number = |n: &String| pictures.iter().position(|p| p.name == *n).ok_or_else(|| format!("there is no picture {n}"));
        let mut wishes = vec![Wish { density: spec.density, ..Wish::default() }; faces.len()];
        for s in &spec.faces {
            for n in named(&faces, &s.name)? {
                let w = &mut wishes[n];
                w.density = s.density.or(w.density);
                if let Some(b) = &s.base {
                    w.base = Some(number(b)?);
                }
                if let Some(from) = &s.from {
                    w.from = Some(from.iter().map(number).collect::<std::result::Result<_, _>>()?);
                }
                if !s.fill.is_empty() {
                    w.fill.clone_from(&s.fill);
                }
            }
        }
        wishes.iter().filter_map(|w| w.density).try_for_each(|d| positive(d, "density"))?;

        let mut patches = Vec::new();
        for p in spec.patches {
            let face = faces.iter().position(|f| f.name == p.face).ok_or_else(|| format!("patch: there is no face {}", p.face))?;
            patches.push(Patch { face, image: picture(&p.file)?, file: p.file, made_for: p.made_for });
        }
        Ok(Model { name: spec.name, tall: spec.tall, pick: spec.pick, faces, wishes, pictures, patches })
    }
}

/// The numbers of the faces of that name, which may end in `*`.
fn named(faces: &[Face], name: &str) -> Result<Vec<usize>> {
    let is = |f: &Face| name.strip_suffix('*').map_or(f.name == name, |begin| f.name.starts_with(begin));
    let of: Vec<usize> = (0..faces.len()).filter(|&n| is(&faces[n])).collect();
    if of.is_empty() { Err(format!("there is no face {name}").into()) } else { Ok(of) }
}
