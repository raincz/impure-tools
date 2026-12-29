//! The file that describes a model, and all of it loaded. `docs/format.md` explains it to who writes one.

use crate::Result;
use crate::cutout::{Art, Cutout};
use crate::filter::{Chain, FilterSpec, flooded};
use crate::geometry::{Face, Shape, Stretch};
use crate::image::{Image, Rgba};
use crate::projection::{Projection, View, axes};
use crate::step::Late;
use crate::straighten::Straighten;
use glam::{Mat3, Quat, Vec2, Vec3};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    /// Nothing is left to be found out: each picture is the finished texture of the faces it shows.
    #[serde(default)]
    pub resolved: bool,
    #[serde(default)]
    pub pick: Pick,
    /// The finished textures in a raster of their own, with square texels.
    pub straighten: Option<Straighten>,
    /// Faces that come at a time of their own while who looks at it moves on.
    pub late: Option<LateSpec>,
    #[serde(default, rename = "part")]
    pub parts: Vec<Part>,
    #[serde(default, rename = "picture")]
    pub pictures: Vec<PictureSpec>,
    #[serde(default, rename = "face")]
    pub faces: Vec<FaceSpec>,
    #[serde(default, rename = "patch")]
    pub patches: Vec<PatchSpec>,
}

/// See [`Late`].
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LateSpec {
    /// Names may end in `*`.
    pub faces: Vec<String>,
    pub during: [f32; 2],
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
    /// So much denser it must be somewhere, as a part of what is there: 0.25 is a quarter more.
    pub margin: f32,
    /// In one piece of at least such a part of the face. It then takes all around that where it is denser at all.
    pub patch: f32,
    /// With less than this part of the pixels the finest picture of the face has to a unit, in the worse direction, it is as good as not there.
    pub least: f32,
    /// Where one picture takes over from another they fade over into each other, so far, in units of space. 0: a cut.
    pub fade: f32,
    /// The coarser one of them gets the fine grain of the other, so much of what is missing: 0 none, 1 all of it.
    pub grain: f32,
}

impl Default for Pick {
    fn default() -> Pick {
        Pick { margin: 0.25, patch: 0.05, least: 0.05, fade: 0.0, grain: 0.0 }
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
    /// How it stands, in degrees, around `at`: `turn` around the upright axis, so that its front looks to the right at 90; `tilt` raises that
    /// look, straight up at 90; `roll` turns it in itself, against the clock. As for a picture that [floats](Projection::Plane).
    #[serde(default)]
    pub turn: f32,
    #[serde(default)]
    pub tilt: f32,
    #[serde(default)]
    pub roll: f32,
    pub shape: Shape,
    /// Done to the shape one after the other, before it is put in its place.
    #[serde(default)]
    pub stretch: Vec<Stretch>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureSpec {
    /// The file's name without its ending, if there is none.
    pub name: Option<String>,
    pub file: Option<PathBuf>,
    /// Instead of a file: several, one for each step of an [animation](crate::object::Animation). All else that is said holds for each.
    pub frames: Option<Vec<FrameSpec>>,
    /// Instead of a file: a picture that is made here. It is known as made up wherever it is used.
    pub make: Option<Make>,
    /// Instead of a file: the finished texture of another model of the same file, by its name; of one with several faces `model.face`.
    pub model: Option<String>,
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
    /// It shows more than the model, such as a whole view of which the model is one tile: what is drawn beside it is no fault of the shape.
    #[serde(default)]
    pub scene: bool,
    /// Only these faces, though more would be in it. Names may end in `*`.
    pub shows: Option<Vec<String>>,
    /// Its density counts so many times before it is compared with that of others. Far more than 1: it takes all it shows. 0: only where no
    /// other picture shows anything.
    #[serde(default = "one")]
    pub weight: f32,
    /// Straightened into a projection, what it shows is never lost, however thin it gets: a pixel that has some of it has at least so much of its
    /// colour. 1: all of it. 0, if nothing is said: it is as any other.
    #[serde(default)]
    pub keep: f32,
    /// Of a finished texture: how large the pixels it was made of are on it.
    pub drawn: Option<Drawn>,
    /// Places on the model tied to places in the picture.
    #[serde(default)]
    pub anchors: Vec<AnchorSpec>,
    /// Sheets that hide in this picture what is behind them, wherever something is on them. Names may end in `*`.
    #[serde(default)]
    pub hides: Vec<String>,
    /// Not used at all.
    #[serde(default)]
    pub off: bool,
}

/// How many texels of a finished texture one pixel of the art takes up, across and down: each the least, the mean and the most. Where that is
/// much more than 1 a texture seen aslant shows its drawn pixels aslant as well, and a renderer may want to straighten them.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drawn {
    pub across: [f32; 3],
    pub down: [f32; 3],
}

/// One picture of several that take turns in the same place.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum FrameSpec {
    File(PathBuf),
    /// One that was cut out smaller, or is a little off: `at` is where its upper left corner belongs, in pixels.
    Moved(MovedSpec),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MovedSpec {
    pub file: PathBuf,
    #[serde(default)]
    pub at: [i32; 2],
}

impl FrameSpec {
    fn parts(&self) -> (&Path, [i32; 2]) {
        match self {
            FrameSpec::File(f) => (f, [0, 0]),
            FrameSpec::Moved(m) => (&m.file, m.at),
        }
    }
}

/// Ready to be used: as large as all others of its picture, and in its place.
#[derive(Debug, Clone)]
pub struct Frame {
    pub file: PathBuf,
    pub image: Image,
}

/// All of them on sheets of one size, which begins at 0, 0. It is as large as the largest of them, and larger only if something would be cut
/// off: or moving one a little would change how all of them lie on the model.
fn frames(specs: &[FrameSpec], picture: &mut impl FnMut(&Path) -> Result<Image>) -> Result<Vec<Frame>> {
    let read = |s: &FrameSpec| {
        let (file, at) = s.parts();
        // Far more than any picture is large, and far less than what no longer can be added.
        if at.iter().any(|v| v.abs() > 16384) {
            return Err(format!("{}: it cannot be moved that far", file.display()).into());
        }
        Ok((file.to_path_buf(), at, picture(file)?))
    };
    let all = specs.iter().map(read).collect::<Result<Vec<_>>>()?;
    let end =
        |m: &Image, i: usize| (0..m.px.len()).filter(|&k| m.px[k][3] > 0).map(|k| [k % m.w, k / m.w][i] as i32 + 1).max().unwrap_or(0);
    let most = |i: usize| all.iter().map(|(_, at, m)| (at[i] + end(m, i)).max([m.w, m.h][i] as i32)).max().unwrap_or(1).max(1) as usize;
    let (w, h) = (most(0), most(1));
    let put = |(file, [x, y], m): (PathBuf, [i32; 2], Image)| {
        if [x, y] == [0, 0] && (m.w, m.h) == (w, h) {
            return Frame { file, image: m };
        }
        let of = |v: usize, by: i32, most: usize| usize::try_from(v as i32 - by).ok().filter(|&v| v < most);
        let image = Image::from_fn(w, h, |px, py| match (of(px, x, m.w), of(py, y, m.h)) {
            (Some(x), Some(y)) => m.get(x, y),
            _ => [0; 4],
        });
        Frame { file, image }
    };
    Ok(all.into_iter().map(put).collect())
}

/// Each pixel from the first of them that has it.
fn together(frames: &[Frame]) -> Image {
    let mut all = frames[0].image.clone();
    for (i, c) in all.px.iter_mut().enumerate().filter(|(_, c)| c[3] == 0) {
        *c = frames.iter().map(|f| f.image.px[i]).find(|c| c[3] > 0).unwrap_or(*c);
    }
    all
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
pub struct AnchorSpec {
    pub face: String,
    /// On its texture, from 0 to 1, from the upper left corner.
    pub on: Spot,
    /// In the picture's file, in pixels.
    pub at: Spot,
}

/// Ready to be used: `on` is measured in space.
#[derive(Debug, Clone)]
pub struct Anchor {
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
    /// What its main picture shows as empty stays so, whatever others have there.
    pub open: Option<bool>,
    /// Texels are never cut at the edge of the face: each belongs to it whole, or not at all, as its picture has something there or not. So
    /// what was drawn over the edge is kept, and beside each other such faces fit like the art did.
    pub overhang: Option<bool>,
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

#[derive(Clone)]
pub struct Picture {
    pub name: String,
    /// None if it is made here, or from another model. Of several frames the first.
    pub file: Option<PathBuf>,
    /// If it is the texture of another model: what is known of the art that is made of.
    pub cutout: Option<Arc<Cutout>>,
    /// Of several frames all together, each pixel from the first that has it: how the picture lies on the model is the same for all.
    pub image: Image,
    /// Empty if it stands still. Then it is there all the time; otherwise only as long as it has frames.
    pub frames: Vec<Frame>,
    pub view: View,
    pub filters: Chain,
    pub piece: bool,
    pub scene: bool,
    /// The numbers of the faces it is for, if not all.
    pub shows: Option<Vec<usize>>,
    pub weight: f32,
    /// How much of its colour is left where it is thinner than a pixel. See [`PictureSpec::keep`].
    pub keep: f32,
    /// Only of what is [resolved](Model::resolved), where it is known.
    pub drawn: Option<Drawn>,
    pub anchors: Vec<Anchor>,
    /// The numbers of the sheets that hide something in it.
    pub hides: Vec<usize>,
    /// It is another one [folded](Projection::Fold) around an edge.
    pub fold: bool,
    pub off: bool,
}

/// What a picture has for a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glance {
    There,
    /// It is in the picture, and see-through.
    Empty,
    /// It is not in the picture, or a filter took it away.
    Beyond,
    /// The face is seen from its other side there, or from its edge.
    Behind,
}

impl Picture {
    /// Whether nobody drew it: it was [made](Make) here.
    pub fn made(&self) -> bool {
        self.file.is_none() && self.cutout.is_none()
    }

    /// Whether one of its pixels was drawn, and not made up here: neither it nor what was cut out with it.
    pub(crate) fn is_drawn(&self, pixel: [usize; 2]) -> bool {
        self.file.is_some() || self.art(pixel).is_some_and(|a| a.drawn)
    }

    /// Of a cutout, what is behind one of its pixels.
    pub(crate) fn art(&self, pixel: [usize; 2]) -> Option<&Art> {
        self.cutout.as_ref()?.art(pixel)
    }

    /// Which pixel of the art one of its pixels is: another name for it, that several of a cutout may share.
    pub(crate) fn drawn_pixel(&self, pixel: [usize; 2]) -> [usize; 2] {
        self.art(pixel).map_or(pixel, |a| [a.pixel, usize::MAX])
    }

    /// How much of the colour of a pixel is left at least: as this picture says it, or the one it was cut out of.
    pub(crate) fn keeps(&self, pixel: [usize; 2]) -> f32 {
        self.art(pixel).map_or(self.keep, |a| a.keep.max(self.keep))
    }

    /// Whether one can learn from it how good the shape is: it was drawn of the thing, and is in use.
    pub fn tells(&self) -> bool {
        !self.off && self.file.is_some() && !self.fold
    }

    /// Where each anchor ends in the picture without the help of the [anchors filter](crate::filter::Filter::Anchors): the ends in the picture,
    /// and those on the model. None if one of these cannot be in it.
    pub fn ends(&self, faces: &[Face]) -> Vec<Option<(Vec<Vec2>, Vec<Vec2>)>> {
        let plain = self.filters.without_anchors();
        self.anchors.iter().map(|l| l.ends(&plain, &self.view, faces, self.image.w as f32)).collect()
    }

    /// Where a point of a face is in the picture as its filters leave it, and how far away.
    pub fn place(&self, faces: &[Face], face: usize, on: Vec2) -> Option<Vec3> {
        self.view.place(faces[face].at(on), face, on)
    }

    /// Whether something of a face is in it, and from outside. What may hide it does not count.
    fn sees(&self, faces: &[Face], face: usize) -> bool {
        const PLACES: usize = 8;
        let (f, step) = (&faces[face], faces[face].size / 256.0);
        (0..PLACES * PLACES).any(|i| {
            let on = Vec2::new((i % PLACES) as f32 + 0.5, (i / PLACES) as f32 + 0.5) / PLACES as f32 * f.size;
            f.has(on, Vec2::ZERO) && matches!(self.sight(faces, face, on, step), Glance::There | Glance::Empty)
        })
    }

    /// What it has for a place on a face, if nothing hides that. `step`: how far beside it one looks, to see which way it is turned.
    pub fn sight(&self, faces: &[Face], face: usize, on: Vec2, step: Vec2) -> Glance {
        let place = |x: f32, y: f32| self.place(faces, face, on + Vec2::new(x, y) * step).map(|p| p.truncate());
        let (Some(at), Some(a), Some(b), Some(c), Some(d)) =
            (place(0.0, 0.0), place(-0.5, 0.0), place(0.5, 0.0), place(0.0, -0.5), place(0.0, 0.5))
        else {
            return Glance::Beyond;
        };
        if (b - a).perp_dot(d - c) <= 0.0 {
            return Glance::Behind;
        }
        match self.look(Some(face), at) {
            Some((_, c)) if c[3] > 0 => Glance::There,
            Some(_) => Glance::Empty,
            None => Glance::Beyond,
        }
    }

    /// The pixel of the file that ends up at a place of the filtered picture, and its colour there; see-through if nothing is there. None
    /// where nothing is known. Some filters are for some faces only.
    pub fn look(&self, face: Option<usize>, p: Vec2) -> Option<([usize; 2], Rgba)> {
        let found = if self.frames.is_empty() {
            self.filters.look(&self.image, face, p)
        } else {
            // Only after the filters one knows what is see-through.
            self.filters.look_first(&self.frames.iter().map(|f| &f.image).collect::<Vec<_>>(), face, p)
        };
        found.filter(|(_, c)| c[3] > 0 || !self.piece)
    }

    /// Its colour at a place of the filtered picture in one of its frames, the first being 0. See-through beyond the last one.
    pub fn color(&self, frame: usize, face: Option<usize>, p: Vec2) -> Rgba {
        self.sheet(frame).and_then(|i| self.filters.look(i, face, p)).map_or([0; 4], |l| l.1)
    }

    /// The file's own pixels in one of its frames. None beyond the last one.
    pub fn sheet(&self, frame: usize) -> Option<&Image> {
        if self.frames.is_empty() { Some(&self.image) } else { self.frames.get(frame).map(|f| &f.image) }
    }

    /// All files it is from.
    pub fn files(&self) -> impl Iterator<Item = &PathBuf> {
        let one = self.file.iter().filter(|_| self.frames.is_empty());
        one.chain(self.frames.iter().map(|f| &f.file)).chain(self.filters.files())
    }

    /// Where in the file a place of the filtered picture is from.
    pub fn back(&self, face: usize, p: Vec2) -> Vec2 {
        self.filters.back(Some(face), p, self.image.w as f32)
    }

    /// Where a place of the file ends up in the filtered picture.
    pub fn forth(&self, face: usize, p: Vec2) -> Vec2 {
        self.filters.forth(Some(face), p, self.image.w as f32)
    }

    /// Whether a mask is meant for just this face.
    pub fn is_masked(&self, face: usize) -> bool {
        self.filters
            .filters
            .iter()
            .any(|(f, of)| matches!(f, crate::filter::Filter::Mask { .. }) && of.as_ref().is_some_and(|of| of[..] == [face]))
    }

    /// The picture as its filters leave it, as large as it was.
    pub fn filtered(&self) -> Image {
        let at = |x: usize, y: usize| self.look(None, Vec2::new(x as f32 + 0.5, y as f32 + 0.5));
        Image::from_fn(self.image.w, self.image.h, |x, y| at(x, y).map_or([0; 4], |l| l.1))
    }
}

impl Anchor {
    pub(crate) fn new(faces: &[Face], l: &AnchorSpec) -> Result<Anchor> {
        let [face] = named(faces, &l.face)?[..] else { return Err(format!("an anchor to {}, which are several", l.face).into()) };
        let (on, at) = (l.on.points(), l.at.points());
        if on.len() != at.len() {
            return Err(format!("an anchor on {} ties {} places to {}", l.face, on.len(), at.len()).into());
        }
        if matches!(l.on, Spot::Line(_)) != matches!(l.at, Spot::Line(_)) || matches!(l.at, Spot::Line(_)) && at.len() < 2 {
            return Err(format!("an anchor on {}: a line needs two ends, on both sides", l.face).into());
        }
        let short = |p: &[Vec2], least: f32| p.windows(2).any(|p| p[0].distance(p[1]) < least);
        if short(&at, 1e-3) || short(&on, 1e-6) {
            return Err(format!("an anchor on {}: a line without a length", l.face).into());
        }
        Ok(Anchor { face, on: on.into_iter().map(|p| p * faces[face].size).collect(), at })
    }

    pub(crate) fn ends(&self, filters: &Chain, view: &View, faces: &[Face], wide: f32) -> Option<(Vec<Vec2>, Vec<Vec2>)> {
        let drawn = self.at.iter().map(|&p| filters.forth(None, p, wide)).collect();
        let model = self.on.iter().map(|&on| view.place(faces[self.face].at(on), self.face, on).map(|p| p.truncate()));
        Some((drawn, model.collect::<Option<Vec<_>>>()?))
    }
}

/// How far the ends of an anchor are apart. Of a line only how far the model's lies beside the drawn one: how long that was drawn says nothing.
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
        let [right, up, front] = axes(p.turn, p.tilt, p.roll);
        let turn = Quat::from_mat3(&Mat3::from_cols(right, up, front));
        for (name, form) in p.shape.stretched(&p.stretch)? {
            let name = if p.name.is_empty() { name } else { format!("{}.{name}", p.name) };
            if faces.iter().any(|f| f.name == name) {
                return Err(format!("two faces are called {name}; give the parts names").into());
            }
            if name.contains(['/', '\\']) || name.starts_with('.') {
                return Err(format!("{name}: faces become files, so there can be no / in a name, nor a dot at its beginning").into());
            }
            // Its texture is made for the shape as it is, and turned with it.
            faces.push(Face::new(name, form)?.placed(false, turn, p.at.into()));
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

/// A picture that lies on a face once more, folded around an edge of it. `pictures`: all that are not folded.
fn folded(
    p: PictureSpec,
    name: String,
    faces: &[Face],
    pictures: &[Picture],
    picture: impl FnMut(&Path) -> Result<Image>,
) -> Result<Picture> {
    let Projection::Fold { of, edge } = &p.projection else { return Err("this is no fold".into()) };
    if p.frames.is_some()
        || p.make.is_some()
        || p.model.is_some()
        || !p.anchors.is_empty()
        || !p.hides.is_empty()
        || p.turn != 0.0
        || p.at != [0.0; 3]
    {
        return Err("a fold is as the picture it is folded from: only file, shows, filters and weight can be said of it".into());
    }
    if p.filters.iter().any(|f| matches!(f.kind, crate::filter::Filter::Anchors { .. })) {
        return Err("a fold has no anchors of its own; those of the picture it is folded from hold for it as well".into());
    }
    if p.filters.iter().any(|f| matches!(f.kind, crate::filter::Filter::Flood { .. })) {
        return Err("a flood belongs to the picture it is folded from".into());
    }
    let mut sources = named(faces, of)?;
    let not = sources.clone();
    let lies = |q: &Picture, n: usize| q.shows.as_ref().is_none_or(|s| s.contains(&n)) && q.sees(faces, n);
    let on = |q: &&Picture| {
        let said = p.file.as_ref().map_or(!q.off, |f| q.file.as_ref() == Some(f) || q.frames.iter().any(|x| x.file == *f));
        said && !q.made() && sources.iter().any(|&n| lies(q, n))
    };
    let from: Vec<&Picture> = pictures.iter().filter(on).collect();
    let q = match from[..] {
        [] => return Err(format!("folded from {of}, but there is no such picture on that").into()),
        [q] => q,
        // The first one of the same file: others are copies for other sides.
        [q, ..] if p.file.is_some() => q,
        _ => {
            let names: Vec<&str> = from.iter().map(|q| q.name.as_str()).collect();
            return Err(
                format!("folded from {of}, but several pictures are on that: say with `file` which one of {}", names.join(", ")).into()
            );
        }
    };
    sources.retain(|&n| lies(q, n));
    if sources.iter().any(|&n| !q.filters.same(sources[0], n)) {
        return Err(format!("{} has filters for some of {of} only: fold each of these by itself", q.name).into());
    }
    let (view, meet) =
        View::folded(&q.view, faces, &sources, *edge, &not, q.image.w as f32).map_err(|e| format!("folded from {of}: {e}"))?;
    let onto = match &p.shows {
        Some(s) => s.iter().map(|n| named(faces, n)).collect::<Result<Vec<_>>>()?.concat(),
        None => meet.clone(),
    };
    if let Some(&far) = onto.iter().find(|k| !meet.contains(k)) {
        return Err(format!("{} does not meet {of} there", faces[far].name).into());
    }
    let mut more = Chain::new(&p.filters, |n| named(faces, n))?;
    more.read([q.image.w, q.image.h], picture)?;
    Ok(Picture {
        name,
        file: q.file.clone(),
        cutout: q.cutout.clone(),
        image: q.image.clone(),
        frames: q.frames.clone(),
        view,
        filters: q.filters.folded(sources[0], more),
        piece: p.piece || q.piece,
        scene: true,
        shows: Some(onto),
        weight: p.weight,
        keep: p.keep,
        drawn: p.drawn,
        anchors: Vec::new(),
        hides: Vec::new(),
        fold: true,
        off: p.off,
    })
}

/// What is said about a face, all entries that name it taken together.
#[derive(Debug, Clone, Default)]
pub struct Wish {
    pub density: Option<f32>,
    pub same: Option<usize>,
    pub from: Option<Vec<usize>>,
    pub open: bool,
    /// See [`Face::overhang`], which a rectangle does not have, whatever is wished.
    pub overhang: bool,
    pub fill: Vec<Fill>,
}

#[derive(Clone)]
pub struct Patch {
    pub face: usize,
    pub file: PathBuf,
    pub image: Image,
    pub made_for: String,
}

#[derive(Clone)]
pub struct Model {
    pub name: String,
    /// Each picture is the finished texture of the faces it shows.
    pub resolved: bool,
    pub tall: f32,
    pub pick: Pick,
    pub straighten: Option<Straighten>,
    pub late: Option<Late>,
    /// Parts whose shape is a [built-in one](Shape::built_in): the name of the part, and the kind.
    pub built_in: Vec<(String, &'static str)>,
    pub faces: Vec<Face>,
    /// One for each face.
    pub wishes: Vec<Wish>,
    pub pictures: Vec<Picture>,
    pub patches: Vec<Patch>,
}

impl Glance {
    /// Why a picture has nothing for a face, if this is what it has there.
    fn why(self) -> &'static str {
        match self {
            Glance::Behind => "its projection sees that from behind: a sign is wrong, or it has to be mirrored",
            Glance::Beyond => "that is not in the picture, or a filter takes it away",
            Glance::Empty => "the picture is see-through there",
            Glance::There => "something else hides that, or it is seen from its edge",
        }
    }
}

impl std::fmt::Display for Glance {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.why())
    }
}

impl Model {
    /// The picture that is the texture of a face, in what is [resolved](Model::resolved).
    pub fn picture_of(&self, face: usize) -> Option<&Picture> {
        self.pictures.iter().find(|p| !p.off && p.shows.as_ref().is_none_or(|s| s.contains(&face)))
    }

    /// How many frames it has: as many as that of its pictures with the most, or 1 if all stand still.
    pub fn frames(&self) -> usize {
        self.pictures.iter().filter(|p| !p.off).map(|p| p.frames.len()).max().unwrap_or(0).max(1)
    }

    /// Out of what a file says about one of its models.
    pub fn of(t: toml::Table, picture: impl FnMut(&Path) -> Result<Image>) -> Result<Model> {
        Model::new(t.try_into::<Spec>().map_err(|e| e.message().to_string())?, picture)
    }

    /// Whether any of its pictures has frames.
    pub fn moves(&self) -> bool {
        self.pictures.iter().any(|p| !p.off && !p.frames.is_empty())
    }

    /// One that stands by itself. If it has pictures from other models, [`Cutouts`](crate::object::Cutouts) makes it.
    pub fn new(spec: Spec, picture: impl FnMut(&Path) -> Result<Image>) -> Result<Model> {
        Model::with(spec, picture, |of| Err(format!("it is from {of}, another model, and here is only this one").into()))
    }

    /// `cutout`: gives the texture of another model, as a picture names it.
    pub(crate) fn with(
        spec: Spec,
        mut picture: impl FnMut(&Path) -> Result<Image>,
        mut cutout: impl FnMut(&str) -> Result<(Image, Arc<Cutout>)>,
    ) -> Result<Model> {
        let positive = |v: f32, what: &str| if v > 0.0 && v.is_finite() { Ok(()) } else { Err(format!("{what} must be more than 0")) };
        positive(spec.tall, "tall")?;
        if spec.pictures.iter().any(|p| !(0.0..=1.0).contains(&p.keep)) {
            return Err("keep of a picture must be from 0 to 1".into());
        }
        if !(spec.pick.fade >= 0.0 && spec.pick.fade.is_finite() && (0.0..=4.0).contains(&spec.pick.grain)) {
            return Err("pick: fade must be at least 0, and grain from 0 to 4".into());
        }
        if spec.resolved {
            finished(&spec)?;
        } else if spec.pictures.iter().any(|p| p.drawn.is_some()) {
            return Err("drawn is only said of finished textures, in a file that is resolved".into());
        }
        let mut faces = faces_of(&spec.parts)?;
        let built_in = spec.parts.iter().filter_map(|p| Some((p.name.clone(), p.shape.built_in()?))).collect();
        let mut pictures: Vec<Picture> = Vec::new();
        let (mut names, mut folds) = (Vec::new(), Vec::new());
        for (n, p) in spec.pictures.into_iter().enumerate() {
            let stem = p.file.as_deref().and_then(Path::file_stem).map(|f| f.to_string_lossy().into_owned());
            let name = p.name.clone().or(stem).or(p.model.clone()).ok_or("a picture without a file of its own needs a name")?;
            if names.contains(&name) {
                return Err(format!("two pictures are called {name}").into());
            }
            names.push(name.clone());
            if !(p.weight >= 0.0 && p.weight.is_finite()) {
                return Err(format!("picture {name}: weight must be 0 or more").into());
            }
            if matches!(p.projection, Projection::Fold { .. }) {
                folds.push((n, name, p));
                continue;
            }
            let (mut moving, mut cut) = (Vec::new(), None);
            let image = match (&p.file, &p.frames, &p.make, &p.model) {
                (Some(f), None, None, None) => flooded(&p.filters, picture(f)?),
                (None, Some(f), None, None) if !f.is_empty() => {
                    moving = frames(f, &mut |f: &Path| Ok(flooded(&p.filters, picture(f)?))).map_err(|e| format!("picture {name}: {e}"))?;
                    together(&moving)
                }
                (None, None, Some(m), None) => m.image().map_err(|e| format!("picture {name}: {e}"))?,
                (None, None, None, Some(of)) => {
                    let (image, from) = cutout(of).map_err(|e| format!("picture {name}: {e}"))?;
                    cut = Some(from);
                    flooded(&p.filters, image)
                }
                _ => return Err(format!("picture {name}: either a file, or frames, or make, or model").into()),
            };
            let view = view_of(&p, &faces, spec.tall, [image.w, image.h]).map_err(|e| format!("picture {name}: {e}"))?;
            let mut filters = Chain::new(&p.filters, |n| named(&faces, n)).map_err(|e| format!("picture {name}: {e}"))?;
            filters.read([image.w, image.h], &mut picture).map_err(|e| format!("picture {name}: {e}"))?;
            let hides =
                p.hides.iter().map(|n| named(&faces, n)).collect::<Result<Vec<_>>>().map_err(|e| format!("picture {name}: {e}"))?.concat();
            if let Some(&solid) = hides.iter().find(|&&n| !faces[n].sheet) {
                return Err(format!("picture {name}: {} is no sheet, and hides what is behind it anyway", faces[solid].name).into());
            }
            let shows = p.shows.map(|of| of.iter().map(|n| named(&faces, n)).collect::<Result<Vec<_>>>()).transpose()?.map(|n| n.concat());
            let anchors =
                p.anchors.iter().map(|l| Anchor::new(&faces, l)).collect::<Result<Vec<_>>>().map_err(|e| format!("picture {name}: {e}"))?;
            // What the model says goes, so the picture has to come there.
            let to = |l: &Anchor| {
                l.on.iter().map(|&on| Some(view.place(faces[l.face].at(on), l.face, on)?.truncate())).collect::<Option<Vec<_>>>()
            };
            let pulls: Vec<_> = anchors.iter().filter_map(|l| Some((l.at.clone(), to(l)?))).collect();
            filters.anchor(&pulls, image.w as f32);
            pictures.push(Picture {
                name,
                file: p.file.or(moving.first().map(|f| f.file.clone())),
                cutout: cut,
                image,
                frames: moving,
                view,
                filters,
                piece: p.piece,
                scene: p.scene,
                shows,
                weight: p.weight,
                keep: p.keep,
                drawn: p.drawn,
                anchors,
                hides,
                fold: false,
                off: p.off,
            });
        }
        // They may come before what they are folded from, and stay in their places.
        let one = |(n, name, p): (usize, String, PictureSpec)| {
            let made = folded(p, name.clone(), &faces, &pictures, &mut picture);
            Ok((n, made.map_err(|e| format!("picture {name}: {e}"))?))
        };
        for (n, p) in folds.into_iter().map(one).collect::<Result<Vec<_>>>()? {
            pictures.insert(n, p);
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
                w.open = s.open.unwrap_or(w.open);
                w.overhang = s.overhang.unwrap_or(w.overhang);
                if !s.fill.is_empty() {
                    w.fill.clone_from(&s.fill);
                }
            }
        }
        faces = faces.into_iter().zip(&wishes).map(|(f, w)| if w.overhang { f.overhanging() } else { f }).collect();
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

        let late = |l: LateSpec| {
            crate::step::check(l.during)?;
            Ok(Late { faces: l.faces.iter().map(|n| named(&faces, n)).collect::<Result<Vec<_>>>()?.concat(), during: l.during })
        };
        let late = spec.late.map(late).transpose().map_err(|e: crate::Error| format!("late: {e}"))?;

        let mut patches = Vec::new();
        for p in spec.patches {
            let face = faces.iter().position(|f| f.name == p.face).ok_or_else(|| format!("patch: there is no face {}", p.face))?;
            if wishes[face].same.is_some() {
                return Err(format!("patch: {} has its texture from another face; paint that one", p.face).into());
            }
            patches.push(Patch { face, image: picture(&p.file)?, file: p.file, made_for: p.made_for });
        }
        let made = Model {
            name: spec.name,
            resolved: spec.resolved,
            tall: spec.tall,
            pick: spec.pick,
            straighten: spec.straighten,
            late,
            built_in,
            faces,
            wishes,
            pictures,
            patches,
        };
        made.straighten.map_or(Ok(()), |s| made.fits(&s)).map_err(|e| format!("straighten: {e}"))?;
        Ok(made)
    }

    /// Whether it can be straightened like that.
    pub(crate) fn fits(&self, how: &Straighten) -> std::result::Result<(), String> {
        how.check()?;
        let level = |f: &&Face| f.is_level() && how.eye_at.is_some_and(|at| how.one_eye() && (f.at(Vec2::ZERO).y - at[1]).abs() < 1e-3);
        if let Some(f) = self.faces.iter().find(level) {
            return Err(format!("the eye is just as high as {}, so nothing is seen of it: the second number says how high it is", f.name));
        }
        let two = |n: usize| self.wishes[n].same.filter(|_| how.one_eye() && self.faces[n].is_level()).map(|of| [n, of]);
        match (0..self.faces.len()).find_map(two) {
            Some(two) => {
                let [a, b] = two.map(|n| self.faces[n].name.as_str());
                Err(format!(
                    "{a} is the same as {b}, but one eye sees each of them from another place: give both the same pictures instead"
                ))
            }
            None => Ok(()),
        }
    }
}

/// Whoever says that nothing is left to be found out is taken at their word, so what would then be passed over must not be there.
fn finished(spec: &Spec) -> Result<()> {
    let wrong = |what: &str| Err(format!("{what}, but the file is resolved: change what it was made from, or take that word out").into());
    if !spec.patches.is_empty() || !spec.faces.is_empty() || spec.straighten.is_some() {
        return wrong("there are patches or wishes for faces");
    }
    for p in &spec.pictures {
        let plain = matches!(p.projection, Projection::Face {})
            && p.turn == 0.0
            && p.filters.is_empty()
            && p.hides.is_empty()
            && !p.off
            && p.make.is_none()
            && p.model.is_none();
        if !plain || p.shows.is_none() {
            return wrong(&format!("picture {} is not simply the texture of its faces", p.name.as_deref().unwrap_or_default()));
        }
    }
    Ok(())
}

/// The numbers of the faces of that name, which may end in `*`.
fn named(faces: &[Face], name: &str) -> Result<Vec<usize>> {
    let is = |f: &Face| name.strip_suffix('*').map_or(f.name == name, |begin| f.name.starts_with(begin));
    let of: Vec<usize> = (0..faces.len()).filter(|&n| is(&faces[n])).collect();
    if of.is_empty() { Err(format!("there is no face {name}").into()) } else { Ok(of) }
}
