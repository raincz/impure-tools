//! The file that describes a model, and all of it loaded. `docs/format.md` explains it to who writes one.

use crate::Result;
use crate::filter::{Chain, FilterSpec};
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

/// A picture that is not from a file.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Make {
    /// From one colour at its upper edge to another at its lower one. `steps`: in so many bands, as pixel art has them; 0: smooth.
    Gradient {
        from: [f32; 3],
        to: [f32; 3],
        size: [usize; 2],
        #[serde(default)]
        steps: usize,
    },
}

impl Make {
    fn image(&self) -> Result<Image> {
        let Make::Gradient { from, to, size: [w, h], steps } = self;
        if !(1..=4096).contains(w) || !(1..=4096).contains(h) {
            return Err("its size must be from 1 to 4096".into());
        }
        let color = |y: usize| {
            let at = (y as f32 + 0.5) / *h as f32;
            // The first band is of the first colour, and the last one of the last.
            let t = if *steps > 1 { (at * *steps as f32).floor() / (*steps - 1) as f32 } else { at };
            let one = |i: usize| (from[i] + (to[i] - from[i]) * t).round().clamp(0.0, 255.0) as u8;
            [one(0), one(1), one(2), 255]
        };
        Ok(Image::from_fn(*w, *h, |_, y| color(y)))
    }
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
    pub file: Option<PathBuf>,
    /// Instead of a file: a picture that is made here. It is known as made up wherever it is used.
    pub make: Option<Make>,
    pub projection: Projection,
    /// Where the model stands in this picture: first turned, in degrees around the upright axis, then moved.
    #[serde(default)]
    pub at: [f32; 3],
    #[serde(default)]
    pub turn: f32,
    /// What is done to it before it is used, one after the other.
    #[serde(default)]
    pub filters: Vec<FilterSpec>,
    /// A piece cut out by itself: where it is see-through it says nothing, instead of that nothing is there.
    #[serde(default)]
    pub piece: bool,
    /// Only these faces, though more would be in it. Names may end in `*`.
    pub shows: Option<Vec<String>>,
    /// Its density counts so many times before it is compared with that of others. Far more than 1: it takes all it shows. 0: only where no
    /// other picture shows anything.
    #[serde(default = "one")]
    pub weight: f32,
    /// Places on the model tied to places in the picture.
    #[serde(default)]
    pub links: Vec<LinkSpec>,
    /// Not used at all.
    #[serde(default)]
    pub off: bool,
}

/// A point, or a line by its two ends and all corners between them.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum Spot {
    Point([f32; 2]),
    Line(Vec<[f32; 2]>),
}

impl Spot {
    fn points(&self) -> Vec<Vec2> {
        match self {
            Spot::Point(p) => vec![(*p).into()],
            Spot::Line(l) => l.iter().map(|&p| p.into()).collect(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkSpec {
    pub face: String,
    /// On its texture, from 0 to 1, from the upper left corner.
    pub on: Spot,
    /// In the picture's file, in pixels.
    pub at: Spot,
}

/// Ready to be used: `on` is measured in space.
#[derive(Debug, Clone)]
pub struct Link {
    pub face: usize,
    pub on: Vec<Vec2>,
    pub at: Vec<Vec2>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceSpec {
    /// May end in `*`: all faces that begin like that.
    pub name: String,
    pub density: Option<f32>,
    /// The texture of that face is this one's as well. It has to be as large.
    pub same: Option<String>,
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
    /// None if it is made here.
    pub file: Option<PathBuf>,
    pub image: Image,
    pub view: View,
    pub filters: Chain,
    pub piece: bool,
    /// The numbers of the faces it is for, if not all.
    pub shows: Option<Vec<usize>>,
    pub weight: f32,
    pub links: Vec<Link>,
    pub off: bool,
}

impl Picture {
    /// Where each link ends in the picture without the help of the [links filter](crate::filter::Filter::Links): the ends in the picture,
    /// and those on the model. None if one of these cannot be in it.
    pub fn ends(&self, faces: &[Face]) -> Vec<Option<(Vec<Vec2>, Vec<Vec2>)>> {
        let plain = self.filters.without_links();
        self.links.iter().map(|l| l.ends(&plain, &self.view, faces, self.image.w as f32)).collect()
    }

    /// Where a point of a face is in the picture as its filters leave it, and how far away.
    pub fn place(&self, faces: &[Face], face: usize, on: Vec2) -> Option<Vec3> {
        self.view.place(faces[face].at(on), face, on)
    }

    /// The pixel of the file that ends up at a place of the filtered picture, and its colour there; see-through if nothing is there. None
    /// where nothing is known. Some filters are for some faces only.
    pub fn look(&self, face: Option<usize>, p: Vec2) -> Option<([usize; 2], Rgba)> {
        self.filters.look(&self.image, face, p).filter(|(_, c)| c[3] > 0 || !self.piece)
    }

    /// Where in the file a place of the filtered picture is from.
    pub fn back(&self, face: usize, p: Vec2) -> Vec2 {
        self.filters.back(Some(face), p, self.image.w as f32)
    }

    /// Where a place of the file ends up in the filtered picture.
    pub fn forth(&self, face: usize, p: Vec2) -> Vec2 {
        self.filters.forth(Some(face), p, self.image.w as f32)
    }

    /// The picture as its filters leave it, as large as it was.
    pub fn filtered(&self) -> Image {
        let at = |x: usize, y: usize| self.look(None, Vec2::new(x as f32 + 0.5, y as f32 + 0.5));
        Image::from_fn(self.image.w, self.image.h, |x, y| at(x, y).map_or([0; 4], |l| l.1))
    }
}

impl Link {
    pub(crate) fn new(faces: &[Face], l: &LinkSpec) -> Result<Link> {
        let [face] = named(faces, &l.face)?[..] else { return Err(format!("a link to {}, which are several", l.face).into()) };
        let (on, at) = (l.on.points(), l.at.points());
        if on.len() != at.len() {
            return Err(format!("a link on {} ties {} places to {}", l.face, on.len(), at.len()).into());
        }
        if matches!(l.on, Spot::Line(_)) != matches!(l.at, Spot::Line(_)) || matches!(l.at, Spot::Line(_)) && at.len() < 2 {
            return Err(format!("a link on {}: a line needs two ends, on both sides", l.face).into());
        }
        let short = |p: &[Vec2], least: f32| p.windows(2).any(|p| p[0].distance(p[1]) < least);
        if short(&at, 1e-3) || short(&on, 1e-6) {
            return Err(format!("a link on {}: a line without a length", l.face).into());
        }
        Ok(Link { face, on: on.into_iter().map(|p| p * faces[face].size).collect(), at })
    }

    pub(crate) fn ends(&self, filters: &Chain, view: &View, faces: &[Face], wide: f32) -> Option<(Vec<Vec2>, Vec<Vec2>)> {
        let drawn = self.at.iter().map(|&p| filters.forth(None, p, wide)).collect();
        let model = self.on.iter().map(|&on| view.place(faces[self.face].at(on), self.face, on).map(|p| p.truncate()));
        Some((drawn, model.collect::<Option<Vec<_>>>()?))
    }
}

/// How far the ends of a link are apart. Of a line only how far the model's lies beside the drawn one: how long that was drawn says nothing.
/// With corners each piece of it is a line of its own, so there are two for each, and a corner counts for both it belongs to.
pub fn apart(drawn: &[Vec2], model: &[Vec2]) -> Vec<Vec2> {
    if let ([d], [m]) = (drawn, model) {
        return vec![*m - *d];
    }
    let piece = |(d, m): (&[Vec2], &[Vec2])| {
        let across = (d[1] - d[0]).normalize_or_zero().perp();
        [m[0], m[1]].map(|p| across * (p - d[0]).dot(across))
    };
    drawn.windows(2).zip(model.windows(2)).flat_map(piece).collect()
}

/// The faces of all parts.
pub(crate) fn faces_of(parts: &[Part]) -> Result<Vec<Face>> {
    let mut faces: Vec<Face> = Vec::new();
    for p in parts {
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
    if faces.is_empty() { Err("the model has no part".into()) } else { Ok(faces) }
}

/// How a picture of that size sees the model.
pub(crate) fn view_of(p: &PictureSpec, faces: &[Face], tall: f32, [w, h]: [usize; 2]) -> Result<View> {
    let corners = |n: &str| -> Option<(usize, Vec<Vec2>)> {
        let k = faces.iter().position(|f| f.name == n)?;
        Some((k, faces[k].outline().to_vec()))
    };
    match p.projection {
        Projection::Face {} => View::on_faces(faces, w, h, p.turn),
        Projection::Plane { .. } => View::on_plane(&p.projection, p.turn, p.at, tall, w, h),
        _ => View::new(&p.projection, p.turn, p.at, tall, corners),
    }
}

/// What is said about a face, all entries that name it taken together.
#[derive(Debug, Clone, Default)]
pub struct Wish {
    pub density: Option<f32>,
    pub same: Option<usize>,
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
        let art = art.or(file.parent()).unwrap_or(Path::new("")).to_path_buf();
        Model::parse(&text, file, |f| Image::load(&art.join(f)))
    }

    /// Out of the text of a file that may not be written yet. The model is called like the file, if the text does not say otherwise.
    pub fn parse(text: &str, file: &Path, picture: impl FnMut(&Path) -> Result<Image>) -> Result<Model> {
        let spec: Spec = toml::from_str(text).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut model = Model::new(spec, picture)?;
        if model.name.is_empty() {
            model.name = file.file_stem().unwrap_or_default().to_string_lossy().into();
        }
        Ok(model)
    }

    /// Out of what a file says about one of its models.
    pub fn of(t: toml::Table, picture: impl FnMut(&Path) -> Result<Image>) -> Result<Model> {
        Model::new(t.try_into::<Spec>().map_err(|e| e.message().to_string())?, picture)
    }

    pub fn new(spec: Spec, mut picture: impl FnMut(&Path) -> Result<Image>) -> Result<Model> {
        let positive = |v: f32, what: &str| if v > 0.0 && v.is_finite() { Ok(()) } else { Err(format!("{what} must be more than 0")) };
        positive(spec.tall, "tall")?;
        let faces = faces_of(&spec.parts)?;
        let mut pictures: Vec<Picture> = Vec::new();
        for p in spec.pictures {
            let stem = p.file.as_deref().and_then(Path::file_stem).map(|f| f.to_string_lossy().into_owned());
            let name = p.name.clone().or(stem).ok_or("a picture that is made here needs a name")?;
            if pictures.iter().any(|q| q.name == name) {
                return Err(format!("two pictures are called {name}").into());
            }
            let image = match (&p.file, &p.make) {
                (Some(f), None) => picture(f)?,
                (None, Some(m)) => m.image().map_err(|e| format!("picture {name}: {e}"))?,
                _ => return Err(format!("picture {name}: either a file, or make").into()),
            };
            let view = view_of(&p, &faces, spec.tall, [image.w, image.h]).map_err(|e| format!("picture {name}: {e}"))?;
            if !(p.weight >= 0.0 && p.weight.is_finite()) {
                return Err(format!("picture {name}: weight must be 0 or more").into());
            }
            let mut filters = Chain::new(&p.filters, |n| named(&faces, n)).map_err(|e| format!("picture {name}: {e}"))?;
            let shows = p.shows.map(|of| of.iter().map(|n| named(&faces, n)).collect::<Result<Vec<_>>>()).transpose()?.map(|n| n.concat());
            let links =
                p.links.iter().map(|l| Link::new(&faces, l)).collect::<Result<Vec<_>>>().map_err(|e| format!("picture {name}: {e}"))?;
            // What the model says goes, so the picture has to come there.
            let to = |l: &Link| {
                l.on.iter().map(|&on| Some(view.place(faces[l.face].at(on), l.face, on)?.truncate())).collect::<Option<Vec<_>>>()
            };
            let pulls: Vec<_> = links.iter().filter_map(|l| Some((l.at.clone(), to(l)?))).collect();
            filters.link(&pulls, image.w as f32);
            pictures.push(Picture { name, file: p.file, image, view, filters, piece: p.piece, shows, weight: p.weight, links, off: p.off });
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
                if let Some(of) = &s.same {
                    let [of] = named(&faces, of)?[..] else { return Err(format!("{}: same as {of}, which are several", s.name).into()) };
                    w.same = Some(of).filter(|&of| of != n);
                }
                if let Some(from) = &s.from {
                    w.from = Some(from.iter().map(number).collect::<std::result::Result<_, _>>()?);
                }
                if !s.fill.is_empty() {
                    w.fill.clone_from(&s.fill);
                }
            }
        }
        for (f, w) in faces.iter().zip(&wishes) {
            let Some(of) = w.same else { continue };
            let other = &faces[of];
            if wishes[of].same.is_some() {
                return Err(format!("{}: same as {}, which is itself the same as another", f.name, other.name).into());
            }
            if (f.size - other.size).abs().max_element() > 0.01 * f.size.max_element() {
                return Err(format!("{}: same as {}, but they are not of the same size", f.name, other.name).into());
            }
        }
        wishes.iter().filter_map(|w| w.density).try_for_each(|d| positive(d, "density"))?;

        let mut patches = Vec::new();
        for p in spec.patches {
            let face = faces.iter().position(|f| f.name == p.face).ok_or_else(|| format!("patch: there is no face {}", p.face))?;
            if wishes[face].same.is_some() {
                return Err(format!("patch: {} has its texture from another face; paint that one", p.face).into());
            }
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
