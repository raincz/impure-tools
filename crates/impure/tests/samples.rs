//! The samples in the repository, which are made here and nowhere else, and the rule that nothing else gets in.
//!
//! After a change to a sample or to this file: `UPDATE_SAMPLES=1 cargo test -p impure --test samples`

use impure::check::misfit;
use impure::filter::Filter;
use impure::glam::Vec2;
use impure::image::{Image, Rgba};
use impure::model::{Model, Spec};
use impure::raster::hits;
use impure::remap::{Source, remap};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const SAMPLES: [&str; 1] = ["cottage"];
const SIZE: (usize, usize) = (160, 120);

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn any(x: i32, y: i32) -> u32 {
    let mut v = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    v = (v ^ v >> 15).wrapping_mul(0x2c1b_3c6d);
    v ^ v >> 13
}

/// Rows of stones, each with a shade of its own, and dark joints between them.
fn stones(on: Vec2, size: Vec2, color: [i32; 3], joint: f32) -> Rgba {
    let row = (on.y / size.y).floor();
    let x = on.x / size.x + if row as i32 % 2 == 0 { 0.0 } else { 0.5 };
    let shade = if x.fract() * size.x < joint || (on.y / size.y).fract() * size.y < joint {
        -60
    } else {
        (any(x.floor() as i32, row as i32) % 50) as i32 - 25
    };
    let [r, g, b] = color.map(|c| (c + shade).clamp(0, 255) as u8);
    [r, g, b, 255]
}

fn paint(face: &str, on: Vec2) -> Rgba {
    if face.starts_with("wall") {
        stones(on, Vec2::new(0.16, 0.1), [170, 120, 90], 0.014)
    } else if face.contains("-roof-") {
        stones(on, Vec2::new(0.1, 0.1), [150, 70, 60], 0.014)
    } else if face.starts_with("roof") {
        stones(on, Vec2::new(0.09, 2.0), [190, 160, 100], 0.014)
    } else {
        stones(on, Vec2::new(0.25, 0.25), [90, 130, 70], 0.02)
    }
}

/// The pictures of a sample, drawn as its own model says.
fn drawn(name: &str) -> (Spec, Vec<(PathBuf, Image)>) {
    let text = std::fs::read_to_string(root().join(format!("samples/{name}.toml"))).unwrap();
    let spec: Spec = toml::from_str(&text).unwrap();
    let m = Model::new(spec.clone(), |_| Ok(Image::new(SIZE.0, SIZE.1, [0; 4]))).unwrap();
    // As dark as its filters will make it bright again.
    let gain = |p: &impure::model::Picture| {
        let of = spec.pictures.iter().find(|s| s.file == p.file).into_iter().flat_map(|s| &s.filters);
        let gains = of.filter_map(|f| if let Filter::Gain { color } = &f.kind { Some(*color) } else { None });
        gains.fold([1.0; 3], |a, b| [a[0] * b[0], a[1] * b[1], a[2] * b[2]])
    };
    let draw = |p: &impure::model::Picture| {
        let seen = hits(&m.faces, &p.view, SIZE.0, SIZE.1, 1);
        let image = Image::from_fn(SIZE.0, SIZE.1, |x, y| {
            match (p.look(None, Vec2::new(x as f32 + 0.5, y as f32 + 0.5)), seen.get(x as i32, y as i32)) {
                (Some(_), Some(h)) => {
                    let [r, g, b, a] = paint(&m.faces[h.face].name, h.on);
                    let dark = |c: u8, k: usize| (f32::from(c) / gain(p)[k]).round() as u8;
                    [dark(r, 0), dark(g, 1), dark(b, 2), a]
                }
                _ => [0; 4],
            }
        });
        (p.file.clone().unwrap(), image)
    };
    let pictures = m.pictures.iter().map(draw).collect();
    (spec, pictures)
}

#[test]
fn the_pictures_are_those_our_own_code_makes() {
    for (file, image) in SAMPLES.iter().flat_map(|s| drawn(s).1) {
        let path = root().join("samples").join(file);
        if std::env::var_os("UPDATE_SAMPLES").is_some() {
            image.save(&path).unwrap();
        }
        assert!(Image::load(&path).unwrap() == image, "{} is not what the code makes", path.display());
    }
}

#[test]
fn nothing_else_that_is_no_text_gets_into_the_repository() {
    // What is there and what would be added: all that git does not ignore.
    let list = Command::new("git").arg("-C").arg(root()).args(["ls-files", "-z", "-co", "--exclude-standard"]).output();
    let Some(list) = list.ok().filter(|l| l.status.success()) else {
        return eprintln!("no git here, nothing to look through");
    };
    let ours: BTreeSet<PathBuf> = SAMPLES.iter().flat_map(|s| drawn(s).1).map(|(f, _)| Path::new("samples").join(f)).collect();
    let files = String::from_utf8(list.stdout).unwrap();
    let foreign: Vec<&str> = (files.split('\0').filter(|f| !f.is_empty() && !ours.contains(Path::new(f))))
        // A file may be gone but not yet for git.
        .filter(|f| std::fs::read(root().join(f)).is_ok_and(|d| d.contains(&0)))
        .collect();
    assert!(foreign.is_empty(), "art from games belongs into private/, samples are made by this file: {foreign:?}");
}

#[test]
fn the_cottage_comes_out_whole_and_its_ridge_is_found() {
    let (spec, pictures) = drawn("cottage");
    let load = |f: &Path| pictures.iter().find(|p| p.0 == f).map(|p| p.1.clone()).ok_or("no such picture".into());
    let m = Model::new(spec.clone(), load).unwrap();
    let r = remap(&m, None);
    for name in ["wall.front", "wall.right", "roof.front", "yard.top"] {
        let t = &r.textures[m.faces.iter().position(|f| f.name == name).unwrap()];
        assert!(t.share(|t| t.source == Source::Open) < 0.05, "{name}");
    }
    let at = |ridge: f32| {
        let mut s = spec.clone();
        let impure::geometry::Shape::CrossGable { ridge: r, .. } = &mut s.parts[1].shape else { panic!("the roof") };
        *r = ridge;
        misfit(&Model::new(s, load).unwrap())
    };
    let fits: Vec<f32> = [0.3, 0.35, 0.4, 0.45, 0.5].into_iter().map(at).collect();
    assert!((0..5).all(|i| i == 2 || fits[i] > fits[2]), "{fits:?}");
}
