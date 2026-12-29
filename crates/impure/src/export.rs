//! The finished thing: an impure whose pictures are its textures, and the mesh.

use crate::Result;
use crate::cutout::Cutout;
use crate::geometry::Face;
use crate::image::Image;
use crate::judge::unseen;
use crate::mesh::Mesh;
use crate::model::{Glance, Model};
use crate::object::{FORMAT, Impure, Kind, Show, Trouble, VERSION};
use crate::relief::nearest;
use crate::remap::{Remap, Source, Texture, drawn, remap, remap_each};
use crate::straighten::Straighten;
use glam::{Vec2, Vec3, vec2};
use std::collections::HashMap;
use std::fmt::Write;
use std::path::Path;

/// What of a texture is written: left, top, width, height, in texels. All of it, but of a sheet only where something is, and one texel
/// around for smoothing. One that is no rectangle stays whole, as a part of it would have another outline.
pub fn part(f: &Face, t: &Texture) -> [usize; 4] {
    let there = || (0..t.px.len()).filter(|&i| t.px[i].color[3] > 0).map(|i| (i % t.w, i / t.w));
    let ends = |v: &dyn Fn((usize, usize)) -> usize, most: usize| {
        let (least, last) = (there().map(v).min()?, there().map(v).max()?);
        let from = least.saturating_sub(1);
        Some((from, (last + 2).min(most) - from))
    };
    match (ends(&|p| p.0, t.w), ends(&|p| p.1, t.h)) {
        (Some((x, w)), Some((y, h))) if f.sheet && f.is_rectangle() => [x, y, w, h],
        _ => [0, 0, t.w, t.h],
    }
}

/// The corners of what is written of a face, in space and on its picture from 0 to 1.
fn corners(f: &Face, t: &Texture, part: [usize; 4]) -> (Vec<Vec3>, Vec<Vec2>) {
    let whole = vec2(t.w as f32, t.h as f32);
    let [x, y, w, h] = part.map(|v| v as f32);
    if [w, h] == whole.to_array() && !f.overhang {
        return (f.corners.clone(), f.outline().iter().map(|&p| p / f.size).collect());
    }
    // Only of a rectangle there is a part, which is one as well.
    let uv = [vec2(0.0, 1.0), vec2(1.0, 1.0), vec2(1.0, 0.0), vec2(0.0, 0.0)];
    (uv.iter().map(|&p| f.at((vec2(x, y) + p * vec2(w, h)) / whole * f.size)).collect(), uv.into())
}

fn cut<T: Copy>(px: &[T], wide: usize, [x, y, w, h]: [usize; 4]) -> Vec<T> {
    (y..y + h).flat_map(|v| px[v * wide + x..][..w].iter().copied()).collect()
}

/// A picture as large as the texture again, out of one as large as what was written of it.
pub fn whole(f: &Face, t: &Texture, edited: Image) -> Image {
    let [x, y, w, h] = part(f, t);
    if (edited.w, edited.h) != (w, h) || (w, h) == (t.w, t.h) {
        return edited;
    }
    let mut all = t.image();
    (0..h).for_each(|v| all.px[(y + v) * t.w + x..][..w].copy_from_slice(&edited.px[v * w..][..w]));
    all
}

/// A finished impure: what [`bake`] made, not written anywhere yet. All of its files lie in one folder.
pub struct Baked {
    /// The file that describes it, an impure like any other.
    pub text: String,
    /// Its pictures, with their paths as they are in the text.
    pub pictures: Vec<(String, Image)>,
    /// What one should know, such as faces that were left out as nothing is on them.
    pub notes: Vec<Note>,
}

/// Something about a face that may be meant, or a mistake: that is for who bakes it to say. As text it is one line.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub model: String,
    /// Or the part, if it is about its shape.
    pub face: String,
    pub what: Remark,
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Remark {
    /// Nothing is on it, so it was left out.
    LeftOut,
    /// Such a part of it, from 0 to 1, is open, as no picture shows it. Not what is [empty as it is meant](crate::remap::Source::Empty), and
    /// nothing is said of sheets.
    Open(f32),
    /// Such a part of it was filled from other texels.
    Filled(f32),
    /// This picture is said to be for it, by `shows` or `from`, and gives nothing: what it has there instead, see
    /// [`judge::unseen`](crate::judge::unseen).
    Unseen(String, Glance),
    /// A patch that does not fit any more, in words.
    Patch(String),
    /// The shape of this part is of a kind that is built in, and those will go: `impure own` keeps it as geometry of the model's own.
    BuiltIn(&'static str),
    /// `overhang` was said of it and does nothing, as it fills its texture, or is bent.
    NoOverhang,
    /// The model, or its `straighten`, has pixels so many times as high as wide, which hardly any game has.
    Tall(f32),
    /// A hole in a model that nothing shows, and that is only there for the pictures others take from it. Whatever of that is still a hole where
    /// it is seen is said of those once more. So this is none by itself.
    Within(Box<Remark>),
}

/// So many times as high as wide pixels are in games, with room to spare: 1.2 on many old screens, 2 on tiles seen from aside.
const USUAL: std::ops::RangeInclusive<f32> = 0.4..=2.5;

impl Remark {
    /// Whether one could look through it where a surface was meant, be it all of a face or a part of it.
    pub fn is_hole(&self) -> bool {
        matches!(self, Remark::LeftOut | Remark::Open(_))
    }

    /// Whether it is less than one would see: a texel or two at an edge.
    pub fn is_little(&self) -> bool {
        match self {
            Remark::Open(part) | Remark::Filled(part) => *part < 0.001,
            Remark::Within(what) => what.is_little(),
            _ => false,
        }
    }
}

impl std::fmt::Display for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Note { model, face, what } = self;
        write!(f, "{model}: ")?;
        match what {
            Remark::LeftOut => write!(f, "nothing is on {face}, left out"),
            Remark::Open(part) => write!(f, "{:.1} % of {face} is open, no picture shows it", part * 100.0),
            Remark::Filled(part) => write!(f, "{:.1} % of {face} is filled from what is beside it", part * 100.0),
            Remark::Unseen(picture, why) => write!(f, "{picture} is meant for {face}, but {why}"),
            Remark::Patch(text) => write!(f, "{text}"),
            Remark::NoOverhang => {
                write!(
                    f,
                    "overhang does nothing for {face}: only a flat face that does not fill its texture has something to stand out into"
                )
            }
            Remark::Tall(tall) => write!(
                f,
                "tall = {tall} makes pixels {:.1} times as {}, which hardly any game has. Is that meant?",
                tall.max(1.0 / tall),
                if *tall > 1.0 { "high as wide" } else { "wide as high" }
            ),
            Remark::Within(what) => {
                let what = match &**what {
                    Remark::Open(part) => format!("{:.1} % of {face} is open", part * 100.0),
                    Remark::LeftOut => format!("nothing is on {face}"),
                    _ => Note { model: String::new(), face: face.clone(), what: (**what).clone() }.to_string(),
                };
                write!(f, "{what}. Only other models have pictures from it, so it matters only if these are open as well")
            }
            Remark::BuiltIn(kind) => {
                let part = if face.is_empty() { "a part" } else { face };
                write!(
                    f,
                    "the shape of {part} is a built-in {kind}, and these will go. `impure own` keeps it as geometry of the model's own"
                )
            }
        }
    }
}

/// What [`bake`] makes, to be used at once.
pub struct Resolved {
    /// Each picture is the finished texture of the faces it shows: [`Model::picture_of`].
    pub impure: Impure,
    pub notes: Vec<Note>,
}

/// For a game that keeps it its own way: the same as what is written by [`bake`], and read again.
pub fn resolve(o: &Impure) -> std::result::Result<Resolved, Trouble> {
    let trouble = |e| Trouble::new(Kind::Model, Path::new(&o.name), "", e);
    let baked = bake(o).map_err(trouble)?;
    Ok(Resolved { impure: baked.load().map_err(trouble)?, notes: baked.notes })
}

/// The same object straightened in several ways, instead of the one its models say themselves, such as for all
/// [places](Straighten::places) in a view. What does not depend on that is done only once.
pub fn resolve_each(o: &Impure, ways: &[Straighten]) -> std::result::Result<Vec<Resolved>, Trouble> {
    let trouble = |e| Trouble::new(Kind::Model, Path::new(&o.name), "", e);
    let one = |b: Baked| Ok(Resolved { impure: b.load().map_err(trouble)?, notes: b.notes });
    bake_each(o, ways).map_err(trouble)?.into_iter().map(one).collect()
}

/// Goes up whenever [`bake`] makes something else of the same file and pictures, be it only one texel. Who keeps what was baked makes it anew
/// when this is another number than it was then. A test makes sure that it is not forgotten, as far as the samples show a change.
pub const REVISION: u32 = 4;

/// What the file is called in its folder.
pub const FILE: &str = "impure.toml";

impl Baked {
    /// Into a folder, which is made if it is not there. Files of the same names are written over, others left alone.
    pub fn save(&self, to: &Path) -> Result<()> {
        for (file, image) in &self.pictures {
            let file = to.join(file);
            let dir = file.parent().unwrap_or(to);
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            image.save(&file)?;
        }
        // Last of all: when it is there, so is everything it speaks of.
        write(&to.join(FILE), self.text.clone())
    }

    /// The same as if it were saved and read again.
    pub fn load(&self) -> Result<Impure> {
        let picture = |f: &Path| self.pictures.iter().find(|p| Path::new(&p.0) == f).map(|p| p.1.clone());
        Ok(Impure::parse(&self.text, Path::new(FILE), |f| picture(f).ok_or_else(|| format!("there is no {}", f.display()).into()))?)
    }
}

/// All that has to be found out, found out: an impure that looks the same, but consists of nothing but faces where they are in the end, each
/// with a picture that is its texture. What it was made from is no longer needed. To bake it again changes nothing.
///
/// A model that nothing shows, and that is there only for the pictures others take from it, is left out: these have it in their textures.
pub fn bake(o: &Impure) -> Result<Baked> {
    baked(o, &o.models.iter().enumerate().map(|(n, m)| (!is_source(o, n)).then(|| remap(m, None))).collect::<Vec<_>>())
}

/// Whether a model is only there for others.
fn is_source(o: &Impure, n: usize) -> bool {
    o.shows.iter().all(|s| s.model != n) && cut_from(o, n).is_some()
}

/// What one of the others has of it, if any has a picture from it.
fn cut_from(o: &Impure, n: usize) -> Option<&Cutout> {
    let all = o.models.iter().flat_map(|m| &m.pictures).filter_map(|p| p.cutout.as_deref());
    all.into_iter().find(|c| c.of == o.models[n].name)
}

/// [`bake`] for [`resolve_each`].
pub fn bake_each(o: &Impure, ways: &[Straighten]) -> Result<Vec<Baked>> {
    let shown: Vec<bool> = (0..o.models.len()).map(|n| !is_source(o, n)).collect();
    for (m, _) in o.models.iter().zip(&shown).filter(|(_, shown)| **shown) {
        ways.iter().try_for_each(|w| m.fits(w)).map_err(|e| format!("model {}: straighten: {e}", m.name))?;
    }
    let mut models: Vec<_> = o.models.iter().zip(&shown).map(|(m, shown)| shown.then(|| remap_each(m, ways).into_iter())).collect();
    ways.iter().map(|_| baked(o, &models.iter_mut().map(|m| m.as_mut().and_then(Iterator::next)).collect::<Vec<_>>())).collect()
}

/// `done`: for each of its models, but for those that are only there for others.
fn baked(o: &Impure, done: &[Option<Remap>]) -> Result<Baked> {
    let mut out = Baked { text: String::new(), pictures: Vec::new(), notes: Vec::new() };
    let mut models = String::new();
    let mut there = Vec::new();
    for (n, (m, r)) in o.models.iter().zip(done).enumerate() {
        // It becomes a folder, and without it that would be the root of all.
        if m.name.is_empty() {
            return Err("a model needs a name to be baked".into());
        }
        let Some(r) = r else {
            // What may be a mistake in it is one in all that have a picture of it.
            let within =
                |n: &Note| if n.what.is_hole() { Note { what: Remark::Within(Box::new(n.what.clone())), ..n.clone() } } else { n.clone() };
            out.notes.extend(cut_from(o, n).iter().flat_map(|c| c.notes.iter().map(within)));
            there.push(false);
            continue;
        };
        let text = resolved(m, r, o.frames(), &mut out)?;
        there.push(text.is_some());
        models += &text.unwrap_or_default();
    }
    let shows: Vec<&Show> = o.shows.iter().filter(|s| there[s.model]).collect();
    if shows.is_empty() {
        return Err("no picture is on anything that is shown, so nothing would be left".into());
    }
    let t = &mut out.text;
    writeln!(
        t,
        "# Made by impure {VERSION}, revision {REVISION}, and not to be changed by hand: it is made anew from what it was made of."
    )?;
    writeln!(t, "format = {FORMAT}\nname = {}\nresolved = true", quoted(&o.name))?;
    for a in &o.animations {
        // Numbers as in any file, from 1.
        let frames: Vec<usize> = a.frames.iter().map(|f| f + 1).collect();
        writeln!(t, "\n[[animation]]\nname = {}\nfps = {:?}\nframes = {frames:?}", quoted(&a.name), a.fps)?;
    }
    // Without a word all are shown, always.
    let all = (0..o.models.len()).filter(|&n| there[n]).map(Show::always);
    if !all.eq(shows.iter().map(|s| (*s).clone())) {
        for s in shows {
            let usual = Show::always(s.model);
            writeln!(t, "\n[[show]]\nmodel = {}", quoted(&o.models[s.model].name))?;
            for (name, now, usual) in [("around", s.around, usual.around), ("above", s.above, usual.above)] {
                if now != usual {
                    writeln!(t, "{name} = {now:?}")?;
                }
            }
            for (name, now, usual) in [("fade", s.fade, 0.0), ("size", s.size, 1.0), ("turn", s.turn, 0.0)] {
                if now != usual {
                    writeln!(t, "{name} = {now:?}")?;
                }
            }
            if s.mirror {
                writeln!(t, "mirror = true")?;
            }
            if s.at != Vec3::ZERO {
                writeln!(t, "at = {:?}", s.at.to_array())?;
            }
            if let Some(word) = &s.step {
                writeln!(t, "step = {}", quoted(word))?;
            }
            if let Some(during) = s.during {
                writeln!(t, "during = {during:?}")?;
            }
        }
    }
    *t += &models;
    Ok(out)
}

/// Faces that nothing is on, and all others.
fn parted(m: &Model, r: &Remap) -> (Vec<usize>, Vec<usize>) {
    (0..m.faces.len()).partition(|&n| r.textures[n].px.iter().all(|t| t.color[3] == 0))
}

/// What is said of a model that does nothing, or is hardly meant.
pub fn odd(m: &Model) -> Vec<Note> {
    if m.resolved {
        return Vec::new();
    }
    let note = |face: &str, what: Remark| Note { model: m.name.clone(), face: face.into(), what };
    let tall = [Some(m.tall), m.straighten.filter(|s| !s.off).and_then(|s| s.tall)];
    let tall = tall.into_iter().flatten().filter(|t| !USUAL.contains(t)).map(|t| note("", Remark::Tall(t)));
    let over = m.faces.iter().zip(&m.wishes).filter(|(f, w)| w.overhang && !f.overhang).map(|(f, _)| note(&f.name, Remark::NoOverhang));
    tall.chain(over).collect()
}

/// What there is to say about a model.
pub(crate) fn remarks(m: &Model, r: &Remap) -> Vec<Note> {
    let mut out = Vec::new();
    let mut note = |face: usize, what: Remark| out.push(Note { model: m.name.clone(), face: m.faces[face].name.clone(), what });
    for (face, w) in &r.warnings {
        note(*face, Remark::Patch(w.clone()));
    }
    for (k, face, why) in unseen(m, r) {
        note(face, Remark::Unseen(m.pictures[k].name.clone(), why));
    }
    let (gone, faces) = parted(m, r);
    gone.iter().for_each(|&n| note(n, Remark::LeftOut));
    // What is finished cannot tell any more what was meant.
    for &n in faces.iter().filter(|&&n| !m.resolved && r.textures[n].same.is_none()) {
        let [open, filled] = r.textures[n].shares([Source::Open, Source::Filled]);
        for (part, what) in [(open, Remark::Open as fn(f32) -> Remark), (filled, Remark::Filled)] {
            if part > 0.0 && !(m.faces[n].sheet && what(part) == Remark::Open(part)) {
                note(n, what(part));
            }
        }
    }
    out.extend(odd(m));
    out.extend(m.built_in.iter().map(|(p, kind)| Note { model: m.name.clone(), face: p.clone(), what: Remark::BuiltIn(kind) }));
    out
}

/// One of the models as text; its pictures are added to what there is. None if nothing is on it. `count`: how many frames there are in all.
fn resolved(m: &Model, r: &Remap, count: usize, out: &mut Baked) -> Result<Option<String>> {
    out.notes.extend(remarks(m, r));
    let steps: Vec<Remap> = (0..if m.moves() { count } else { 0 }).map(|k| r.frame(m, k)).collect();
    // Faces that have the same texture share its picture; but of a sheet only a part is kept.
    let own = |n: usize| r.textures[n].same.filter(|&of| m.faces[of].see_through() == m.faces[n].see_through()).unwrap_or(n);
    let faces = parted(m, r).1;
    if faces.is_empty() {
        return Ok(None);
    }
    let mut t = format!("\n[[model]]\nname = {}\n", quoted(&m.name));
    if m.tall != 1.0 {
        writeln!(t, "tall = {:?}", m.tall)?;
    }
    if let Some(late) = &m.late {
        let names: Vec<String> = faces.iter().filter(|n| late.faces.contains(n)).map(|&n| quoted(&m.faces[n].name)).collect();
        if !names.is_empty() {
            writeln!(t, "late = {{ faces = [{}], during = {:?} }}", names.join(", "), late.during)?;
        }
    }
    // What is finished was cut already, or was to stay whole.
    let part = |f: &Face, x: &Texture| if m.resolved { [0, 0, x.w, x.h] } else { part(f, x) };
    let (mut mesh, mut numbers) = (Mesh::default(), HashMap::new());
    for &n in &faces {
        let (f, x) = (&m.faces[n], &r.textures[n]);
        let part = f.is_flat().then(|| {
            let (corners, uv) = corners(f, x, part(f, x));
            let [_, _, w, h] = part(f, x).map(|v| v as f32);
            let size = f.size * vec2(w / x.w as f32, h / x.h as f32);
            (corners, uv.iter().map(|&q| q * size).collect())
        });
        mesh.add(f, part, &mut numbers);
    }
    writeln!(t, "\n[[model.part]]\nshape = {}", mesh.text())?;
    for &n in faces.iter().filter(|&&n| own(n) == n) {
        let (name, x) = (&m.faces[n].name, &r.textures[n]);
        let part = part(&m.faces[n], x);
        let picture = |x: &Texture| bled(Image { w: part[2], h: part[3], px: cut(&x.image().px, x.w, part) });
        let shows: Vec<String> = faces.iter().filter(|&&k| own(k) == n).map(|&k| quoted(&m.faces[k].name)).collect();
        writeln!(t, "\n[[model.picture]]\nname = {}", quoted(name))?;
        if x.moves(m) {
            // One that looks like an earlier one is that one.
            let mut files: Vec<(String, Image)> = Vec::new();
            writeln!(t, "frames = [")?;
            for (k, step) in steps.iter().enumerate() {
                let image = picture(&step.textures[n]);
                let old = files.iter().find(|f| f.1 == image).map(|f| f.0.clone());
                let file = old.unwrap_or_else(|| {
                    let end = if k == 0 { String::new() } else { format!(".frame{}", k + 1) };
                    files.push((format!("{}/{name}{end}.png", m.name), image));
                    files[files.len() - 1].0.clone()
                });
                writeln!(t, "    {},", quoted(&file))?;
            }
            writeln!(t, "]")?;
            out.pictures.append(&mut files);
        } else {
            let file = format!("{}/{name}.png", m.name);
            writeln!(t, "file = {}", quoted(&file))?;
            out.pictures.push((file, picture(x)));
        }
        writeln!(t, "projection = {{ kind = \"face\" }}\nshows = [{}]", shows.join(", "))?;
        if let Some(d) = drawn(m, n, x) {
            writeln!(t, "drawn = {{ across = {:?}, down = {:?} }}", d.across, d.down)?;
        }
    }
    Ok(Some(t))
}

fn quoted(s: &str) -> String {
    toml::Value::from(s).to_string()
}

/// See-through pixels in the colour of the nearest one that is not. One does not see it, but smoothing an edge takes some of it.
fn bled(mut image: Image) -> Image {
    let there: Vec<bool> = image.px.iter().map(|c| c[3] > 0).collect();
    if there.iter().all(|&t| t) {
        return image;
    }
    let from = nearest(image.w, image.h, &there);
    for i in (0..there.len()).filter(|&i| !there[i]) {
        if let Some(&[r, g, b, _]) = image.px.get(from[i]) {
            image.px[i] = [r, g, b, 0];
        }
    }
    image
}

/// The triangles of a face, by the numbers of its corners.
fn triangles(f: &Face) -> Vec<[usize; 3]> {
    let number = |p: Vec2| f.outline().iter().position(|&q| q == p).unwrap_or(0);
    f.triangles.iter().map(|t| t.map(number)).collect()
}

/// `MODEL.obj` and `MODEL.mtl` beside [what was baked](Baked::save), for any program that shows meshes: each model by itself, and of what
/// moves the first frame.
pub fn mesh(o: &Impure, to: &Path) -> Result<()> {
    for m in &o.models {
        let (mut obj, mut mtl) = (format!("mtllib {}.mtl\n", m.name), String::new());
        let mut n = 1;
        for (k, f) in m.faces.iter().enumerate() {
            let of = m.pictures.iter().find(|p| p.shows.as_ref().is_some_and(|s| s.contains(&k)));
            let Some(file) = of.and_then(|p| p.file.as_ref()) else { continue };
            // Names with spaces end at the first one there.
            let name = f.name.replace(char::is_whitespace, "_");
            writeln!(mtl, "newmtl {name}\nKd 1 1 1\nillum 0\nmap_Kd {}\n", file.display())?;
            for c in &f.corners {
                writeln!(obj, "v {} {} {}", c.x, c.y, c.z)?;
            }
            for p in f.outline().iter().map(|&p| p / f.size) {
                writeln!(obj, "vt {} {}", p.x, 1.0 - p.y)?;
            }
            writeln!(obj, "o {name}\nusemtl {name}")?;
            for [a, b, c] in triangles(f).into_iter().map(|t| t.map(|i| n + i)) {
                writeln!(obj, "f {a}/{a} {b}/{b} {c}/{c}")?;
            }
            n += f.corners.len();
        }
        write(&to.join(format!("{}.obj", m.name)), obj)?;
        write(&to.join(format!("{}.mtl", m.name)), mtl)?;
    }
    Ok(())
}

fn write(path: &Path, text: String) -> Result<()> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()).into())
}
