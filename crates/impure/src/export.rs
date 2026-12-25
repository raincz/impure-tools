//! The results as files: a texture for each face, where its texels are from, and the mesh.

use crate::Result;
use crate::geometry::Face;
use crate::image::{Image, save_numbers};
use crate::model::Model;
use crate::object::{Animation, FORMAT, Impure, Show, VERSION};
use crate::relief::nearest;
use crate::remap::{Remap, Source, Texel, Texture, lost};
use glam::{Vec2, Vec3, vec2};
use serde_json::json;
use std::fmt::Write;
use std::path::Path;

/// Numbers in `NAME.source.png`: pictures count from 1, in the order of the list in `model.json`.
pub const OUTSIDE: u8 = 255;
pub const PATCH: u8 = 254;
pub const FILLED: u8 = 253;
pub const OPEN: u8 = 0;

/// What of a texture is written: left, top, width, height, in texels. All of it, but of a sheet only where something is, and one texel
/// around for smoothing.
pub fn part(f: &Face, t: &Texture) -> [usize; 4] {
    let there = || (0..t.px.len()).filter(|&i| t.px[i].color[3] > 0).map(|i| (i % t.w, i / t.w));
    let ends = |v: &dyn Fn((usize, usize)) -> usize, most: usize| {
        let (least, last) = (there().map(v).min()?, there().map(v).max()?);
        let from = least.saturating_sub(1);
        Some((from, (last + 2).min(most) - from))
    };
    match (ends(&|p| p.0, t.w), ends(&|p| p.1, t.h)) {
        (Some((x, w)), Some((y, h))) if f.sheet => [x, y, w, h],
        _ => [0, 0, t.w, t.h],
    }
}

/// The corners of what is written of a face, in space and on its picture from 0 to 1.
fn corners(f: &Face, t: &Texture) -> (Vec<Vec3>, Vec<Vec2>) {
    let whole = vec2(t.w as f32, t.h as f32);
    let [x, y, w, h] = part(f, t).map(|v| v as f32);
    if [w, h] == whole.to_array() {
        return (f.corners.clone(), f.outline().iter().map(|&p| p / f.size).collect());
    }
    // A sheet is a rectangle, and so is a part of it.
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

/// Into a folder, which is made if it is not there. Files of the same names are written over, others left alone.
pub fn export(m: &Model, r: &Remap, to: &Path) -> Result<()> {
    with_frames(m, r, m.frames(), to)
}

/// `count`: how many frames there are. The model may have fewer.
fn with_frames(m: &Model, r: &Remap, count: usize, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    // For each face that does, its file in each frame. The same picture is written only once.
    let mut steps: Vec<Vec<(String, Image)>> = vec![Vec::new(); m.faces.len()];
    for k in 0..count {
        for (n, t) in r.frame(m, k).textures.iter().enumerate().filter(|(_, t)| t.same.is_none() && t.moves(m)) {
            let image = t.image();
            let old = steps[n].iter().find(|s| s.1 == image).map(|s| s.0.clone());
            let name = &m.faces[n].name;
            let file = old.unwrap_or_else(|| if k == 0 { format!("{name}.png") } else { format!("{name}.frame{}.png", k + 1) });
            steps[n].push((file, image));
        }
    }
    let mut faces = Vec::new();
    for (n, (f, t)) in m.faces.iter().zip(&r.textures).enumerate() {
        // One texture for all that have the same.
        let of = t.same.map_or(&f.name, |n| &m.faces[n].name);
        let file = |end: &str| format!("{of}{end}.png");
        let part = part(f, t);
        let [_, _, w, h] = part;
        let source = |t: &Texel| match t.source {
            Source::Outside => OUTSIDE,
            Source::Open => OPEN,
            Source::Picture(p) => p as u8 + 1,
            Source::Filled => FILLED,
            Source::Patch => PATCH,
        };
        if t.same.is_none() {
            let save = |image: &Image, file: &str| bled(Image { w, h, px: cut(&image.px, t.w, part) }).save(&to.join(file));
            if steps[n].is_empty() {
                save(&t.image(), &file(""))?;
            }
            for (k, (file, image)) in steps[n].iter().enumerate() {
                if steps[n][..k].iter().all(|s| s.0 != *file) {
                    save(image, file)?;
                }
            }
            let sources: Vec<u8> = t.px.iter().map(source).collect();
            save_numbers(&to.join(file(".source")), w, h, &cut(&sources, t.w, part))?;
            let dense: Vec<u8> = t.px.iter().map(|t| (t.density * 100.0).round().min(255.0) as u8).collect();
            save_numbers(&to.join(file(".density")), w, h, &cut(&dense, t.w, part))?;
        }
        let lost = lost(m, t, n);
        let pictures: Vec<_> = (m.pictures.iter().zip(&t.scores).zip(&lost))
            .filter(|((_, s), _)| s.shows > 0.0)
            .map(|((p, s), l)| json!({ "picture": p.name, "shows": s.shows, "worth": s.worth, "used": s.used, "lost": l }))
            .collect();
        let (corners, uv) = corners(f, t);
        faces.push(json!({
            "name": f.name,
            "texture": file(""),
            // One for each frame. Empty if it is the same in all of them.
            "frames": steps[t.same.unwrap_or(n)].iter().map(|s| &s.0).collect::<Vec<_>>(),
            "size": [w, h],
            // One of a stack, to be seen from its front only.
            "sheet": f.sheet,
            // Where this part is in the whole of it, which is what a patch is painted for.
            "part_of": { "at": [part[0], part[1]], "size": [t.w, t.h] },
            "corners": corners.iter().map(|c| c.to_array()).collect::<Vec<_>>(),
            "uv": uv.iter().map(|p| p.to_array()).collect::<Vec<_>>(),
            // Corners by their numbers, for what is bent or has a corner that goes inwards.
            "triangles": triangles(f),
            "made_for": t.made_for,
            "open": t.share(|t| t.source == Source::Open),
            // By a picture that was made here.
            "made_up": t.share(|t| matches!(t.source, Source::Picture(p) if m.pictures[p].file.is_none())),
            "filled": t.share(|t| t.source == Source::Filled),
            "patched": t.share(|t| t.source == Source::Patch),
            "density": t.mean_density(),
            "pictures": pictures,
        }));
    }
    let pictures: Vec<_> = m.pictures.iter().map(|p| &p.name).collect();
    let made: Vec<_> = m.pictures.iter().filter(|p| p.file.is_none()).map(|p| &p.name).collect();
    let all = json!({ "name": m.name, "tall": m.tall, "pictures": pictures, "made_up": made, "faces": faces, "warnings": r.warnings });
    write(&to.join("model.json"), serde_json::to_string_pretty(&all)? + "\n")
}

/// A whole object: each of its models into a folder of its own, as [`export`] does it, and `impure.json`, which says what is shown from where.
/// `r`: for each model.
pub fn object(o: &Impure, r: &[Remap], to: &Path, with_mesh: bool) -> Result<()> {
    let folder = |m: &Model| to.join(&m.name);
    for (m, r) in o.models.iter().zip(r) {
        with_frames(m, r, o.frames(), &folder(m))?;
        if with_mesh {
            mesh(m, r, &folder(m))?;
        }
    }
    let show = |s: &Show| {
        json!({
            "model": o.models[s.model].name, "around": s.around, "above": s.above, "fade": s.fade,
            "mirror": s.mirror, "turn": s.turn, "at": s.at.to_array(),
        })
    };
    let models: Vec<&String> = o.models.iter().map(|m| &m.name).collect();
    // Numbers as in the file, from 1.
    let play = |a: &Animation| json!({ "name": a.name, "fps": a.fps, "frames": a.frames.iter().map(|f| f + 1).collect::<Vec<_>>() });
    let all = json!({
        "format": FORMAT, "made_with": VERSION, "name": o.name, "models": models, "shows": o.shows.iter().map(show).collect::<Vec<_>>(),
        "frames": o.frames(), "animations": o.animations.iter().map(play).collect::<Vec<_>>(),
    });
    write(&to.join("impure.json"), serde_json::to_string_pretty(&all)? + "\n")
}

/// See-through pixels in the colour of the nearest one that is not. One does not see it, but smoothing an edge takes some of it.
fn bled(mut image: Image) -> Image {
    let there: Vec<bool> = image.px.iter().map(|c| c[3] > 0).collect();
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

/// `model.obj` and `model.mtl` beside the textures, for any program that shows meshes.
pub fn mesh(m: &Model, r: &Remap, to: &Path) -> Result<()> {
    let (mut obj, mut mtl) = (String::from("mtllib model.mtl\n"), String::new());
    let mut n = 1;
    for (f, t) in m.faces.iter().zip(&r.textures) {
        let (corners, uv) = corners(f, t);
        // Names with spaces end at the first one there.
        let name = f.name.replace(char::is_whitespace, "_");
        writeln!(mtl, "newmtl {name}\nKd 1 1 1\nillum 0\nmap_Kd {}.png\n", t.same.map_or(&f.name, |n| &m.faces[n].name))?;
        for c in &corners {
            writeln!(obj, "v {} {} {}", c.x, c.y, c.z)?;
        }
        for p in &uv {
            writeln!(obj, "vt {} {}", p.x, 1.0 - p.y)?;
        }
        writeln!(obj, "o {name}\nusemtl {name}")?;
        for [a, b, c] in triangles(f).into_iter().map(|t| t.map(|i| n + i)) {
            writeln!(obj, "f {a}/{a} {b}/{b} {c}/{c}")?;
        }
        n += corners.len();
    }
    write(&to.join("model.obj"), obj)?;
    write(&to.join("model.mtl"), mtl)
}

fn write(path: &Path, text: String) -> Result<()> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()).into())
}
