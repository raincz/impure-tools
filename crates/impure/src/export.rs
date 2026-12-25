//! The results as files: a texture for each face, where its texels are from, and the mesh.

use crate::Result;
use crate::geometry::Face;
use crate::image::save_numbers;
use crate::model::Model;
use crate::remap::{Remap, Source};
use glam::Vec2;
use serde_json::json;
use std::fmt::Write;
use std::path::Path;

/// Numbers in `NAME.source.png`: pictures count from 1, in the order of the list in `model.json`.
pub const OUTSIDE: u8 = 255;
pub const PATCH: u8 = 254;
pub const FILLED: u8 = 253;
pub const OPEN: u8 = 0;

/// Into a folder, which is made if it is not there. Files of the same names are written over, others left alone.
pub fn export(m: &Model, r: &Remap, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut faces = Vec::new();
    for (f, t) in m.faces.iter().zip(&r.textures) {
        let file = |end: &str| format!("{}{end}.png", f.name);
        t.image().save(&to.join(file("")))?;
        let sources: Vec<u8> =
            t.px.iter()
                .map(|t| match t.source {
                    Source::Outside => OUTSIDE,
                    Source::Open => OPEN,
                    Source::Picture(p) => p as u8 + 1,
                    Source::Filled => FILLED,
                    Source::Patch => PATCH,
                })
                .collect();
        save_numbers(&to.join(file(".source")), t.w, t.h, &sources)?;
        let dense: Vec<u8> = t.px.iter().map(|t| (t.density * 100.0).round().min(255.0) as u8).collect();
        save_numbers(&to.join(file(".density")), t.w, t.h, &dense)?;
        let pictures: Vec<_> = (m.pictures.iter().zip(&t.scores))
            .filter(|(_, s)| s.shows > 0.0)
            .map(|(p, s)| json!({ "picture": p.name, "shows": s.shows, "worth": s.worth, "used": s.used }))
            .collect();
        faces.push(json!({
            "name": f.name,
            "texture": file(""),
            "size": [t.w, t.h],
            "corners": f.corners.iter().map(|c| c.to_array()).collect::<Vec<_>>(),
            "uv": f.outline().iter().map(|p| (*p / f.size).to_array()).collect::<Vec<_>>(),
            // Corners by their numbers, for what is bent or has a corner that goes inwards.
            "triangles": triangles(f),
            "made_for": t.made_for,
            "open": t.share(|t| t.source == Source::Open),
            "filled": t.share(|t| t.source == Source::Filled),
            "patched": t.share(|t| t.source == Source::Patch),
            "density": t.mean_density(),
            "pictures": pictures,
        }));
    }
    let pictures: Vec<_> = m.pictures.iter().map(|p| &p.name).collect();
    let all = json!({ "name": m.name, "tall": m.tall, "pictures": pictures, "faces": faces, "warnings": r.warnings });
    write(&to.join("model.json"), serde_json::to_string_pretty(&all)? + "\n")
}

/// The triangles of a face, by the numbers of its corners.
fn triangles(f: &Face) -> Vec<[usize; 3]> {
    let number = |p: Vec2| f.outline().iter().position(|&q| q == p).unwrap_or(0);
    f.triangles.iter().map(|t| t.map(number)).collect()
}

/// `model.obj` and `model.mtl` beside the textures, for any program that shows meshes.
pub fn mesh(m: &Model, to: &Path) -> Result<()> {
    let (mut obj, mut mtl) = (String::from("mtllib model.mtl\n"), String::new());
    let mut n = 1;
    for f in &m.faces {
        // Names with spaces end at the first one there.
        let name = f.name.replace(char::is_whitespace, "_");
        writeln!(mtl, "newmtl {name}\nKd 1 1 1\nillum 0\nmap_Kd {}.png\n", f.name)?;
        for c in &f.corners {
            writeln!(obj, "v {} {} {}", c.x, c.y, c.z)?;
        }
        for p in f.outline() {
            let p = *p / f.size;
            writeln!(obj, "vt {} {}", p.x, 1.0 - p.y)?;
        }
        writeln!(obj, "o {name}\nusemtl {name}")?;
        for [a, b, c] in triangles(f).into_iter().map(|t| t.map(|i| n + i)) {
            writeln!(obj, "f {a}/{a} {b}/{b} {c}/{c}")?;
        }
        n += f.corners.len();
    }
    write(&to.join("model.obj"), obj)?;
    write(&to.join("model.mtl"), mtl)
}

fn write(path: &Path, text: String) -> Result<()> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()).into())
}
