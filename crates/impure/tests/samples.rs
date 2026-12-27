//! The samples in the repository, which are made here and nowhere else, and the rule that nothing else gets in.
//!
//! After a change to a sample or to this file: `UPDATE_SAMPLES=1 cargo test -p impure --test samples`

use impure::check::misfit;
use impure::export::bake;
use impure::filter::Filter;
use impure::glam::{Vec2, Vec3};
use impure::image::{Image, Rgba};
use impure::look;
use impure::model::{Model, Spec};
use impure::object::Impure;
use impure::projection::{Projection, View};
use impure::raster::hits;
use impure::remap::{Source, remap};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const SAMPLES: [&str; 4] = ["cottage", "floor", "grass", "torch"];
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

/// Blades of grass of all heights, one before the other, and nothing between them. `seed`: another lot of them.
fn blades(seed: i32) -> Image {
    let mut image = Image::new(SIZE.0, SIZE.1, [0; 4]);
    let (w, h) = (SIZE.0 as i32, SIZE.1 as i32);
    for n in 0..90 {
        let r = |k: i32, most: u32| (any(n * 8 + k, seed) % most) as i32;
        let (foot, high, lean, light) = (r(0, SIZE.0 as u32), h * 2 / 5 + r(1, h as u32 / 2), r(2, 25) - 12, r(3, 60) - 20);
        for up in 0..high {
            let t = up as f32 / high as f32;
            let (x, wide) = (foot + (lean as f32 * t * t).round() as i32, ((1.0 - t) * 4.0).ceil() as i32);
            for x in x..x + wide {
                // What leans out on one side comes in on the other, so that one square joins the next.
                let shade = light + (t * 50.0) as i32;
                let [r, g, b] = [60, 100, 40].map(|c: i32| (c + shade).clamp(0, 255) as u8);
                image.px[((h - 1 - up) * w + x.rem_euclid(w)) as usize] = [r, g, b, 255];
            }
        }
    }
    image
}

/// A flame that leans over and stretches, the first of its four pictures being 1.
fn flame(step: i32) -> Image {
    let (w, h) = (32, 48);
    let turn = step as f32 / 4.0 * std::f32::consts::TAU;
    let high = 40.0 + 5.0 * turn.cos();
    Image::from_fn(w, h, |x, y| {
        // From its foot, 0, to its tip, 1.
        let up = (h as f32 - 0.5 - y as f32) / high;
        let middle = 16.0 + turn.sin() * 6.0 * up * up;
        let wide = 12.0 * (up + 0.12).sqrt() * (1.0 - up).max(0.0) * 1.3;
        let within = 1.0 - (x as f32 + 0.5 - middle).abs() / wide.max(0.01);
        match within * (1.2 - up) {
            v if within <= 0.0 || v <= 0.0 => [0; 4],
            v if v < 0.25 => [200, 60, 20, 255],
            v if v < 0.55 => [240, 140, 30, 255],
            _ => [255, 230, 120, 255],
        }
    })
}

/// Only the part with something on it, and where that is.
fn trimmed(m: &Image) -> ([usize; 2], Image) {
    let there = || (0..m.px.len()).filter(|&i| m.px[i][3] > 0).map(|i| (i % m.w, i / m.w));
    let (l, t) = (there().map(|p| p.0).min().unwrap(), there().map(|p| p.1).min().unwrap());
    let (r, b) = (there().map(|p| p.0).max().unwrap() + 1, there().map(|p| p.1).max().unwrap() + 1);
    ([l, t], Image::from_fn(r - l, b - t, |x, y| m.get(x + l, y + t)))
}

/// The pictures of a sample, drawn as its own models say.
fn drawn(name: &str) -> (Vec<Spec>, Vec<(PathBuf, Image)>) {
    let text = std::fs::read_to_string(root().join(format!("samples/{name}.toml"))).unwrap();
    let own = impure::object::models(&toml::from_str(&text).unwrap()).unwrap();
    let specs: Vec<Spec> = own.into_iter().map(|m| m.1.try_into().unwrap()).collect();
    let pictures = specs.iter().flat_map(drawn_as).collect();
    (specs, pictures)
}

fn drawn_as(spec: &Spec) -> Vec<(PathBuf, Image)> {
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
    let grass = |f: &Path| f.to_str()?.strip_prefix("grass-")?.strip_suffix(".png")?.parse::<i32>().ok();
    let one = |p: &impure::model::Picture| match grass(&p.file.clone()?) {
        Some(seed) => Some((p.file.clone()?, blades(seed))),
        None => Some(draw(p)),
    };
    let still = m.pictures.iter().filter(|p| p.frames.is_empty()).filter_map(one);
    let moving = m.pictures.iter().flat_map(|p| p.frames.iter().zip(1..)).map(|(f, step)| {
        let whole = flame(step);
        (f.file.clone(), if step == 3 { trimmed(&whole).1 } else { whole })
    });
    still.chain(moving).collect()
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
        // Demos for the README, fair use: what goes in there is chosen by hand.
        .filter(|f| !f.starts_with("docs/media/"))
        // A file may be gone but not yet for git.
        .filter(|f| std::fs::read(root().join(f)).is_ok_and(|d| d.contains(&0)))
        .collect();
    assert!(foreign.is_empty(), "art from games does not belong here, and samples are made by this file: {foreign:?}");
}

#[test]
fn the_cottage_comes_out_whole_and_its_ridge_is_found() {
    let (specs, pictures) = drawn("cottage");
    let spec = &specs[0];
    let load = |f: &Path| pictures.iter().find(|p| p.0 == f).map(|p| p.1.clone()).ok_or("no such picture".into());
    let m = Model::new(spec.clone(), load).unwrap();
    let r = remap(&m, None);
    for name in ["wall.front", "wall.right", "roof.front", "yard.top"] {
        let t = &r.textures[m.faces.iter().position(|f| f.name == name).unwrap()];
        assert!(t.share(|t| t.source == Source::Open) < 0.05, "{name}");
    }
    let at = |ridge: f32| {
        let mut s = spec.clone();
        s.parts[1].stretch.push(impure::geometry::Stretch { along: [0.0, 1.0, 0.0], by: ridge / 0.4, from: [0.0; 3] });
        misfit(&Model::new(s, load).unwrap())
    };
    let fits: Vec<f32> = [0.3, 0.35, 0.4, 0.45, 0.5].into_iter().map(at).collect();
    assert!((0..5).all(|i| i == 2 || fits[i] > fits[2]), "{fits:?}");
}

#[test]
fn from_each_quarter_the_floor_is_as_it_was_drawn() {
    let o = Impure::load(&root().join("samples/floor.toml"), None).unwrap();
    let r = [remap(&o.models[0], None)];
    let from = |yaw: f32| look::object(&o, &r, yaw, 30.0, true).unwrap();
    // The same to the last pixel, but for those at an edge that fall just here or there.
    let differ = |a: &Image, b: &Image| a.px.iter().zip(&b.px).filter(|(a, b)| a != b).count() as f32 / a.px.len() as f32;
    let first = from(20.0);
    for quarter in 1..4 {
        let far = differ(&first, &from(20.0 + 90.0 * quarter as f32));
        assert!(far < 0.002, "{quarter}: {far}");
    }
    assert!(differ(&first, &from(70.0)) > 0.02, "and it does change");
}

#[test]
fn grass_comes_and_goes_and_its_ground_stays() {
    let o = Impure::load(&root().join("samples/grass.toml"), None).unwrap();
    let much = |yaw: f32| o.shows.iter().map(|s| s.much([yaw, 10.0])).collect::<Vec<_>>();
    assert_eq!(much(0.0), [1.0, 1.0, 0.0, 0.0, 0.0]);
    assert_eq!(much(45.0), [1.0, 0.5, 0.5, 0.0, 0.0]);
    assert_eq!(much(-100.0), [1.0, 0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn the_torch_burns_and_its_post_stands_still() {
    let o = Impure::load(&root().join("samples/torch.toml"), None).unwrap();
    let flame_of = |m: &Model| m.pictures[0].frames.iter().map(|f| f.image.clone()).collect::<Vec<_>>();
    let whole: Vec<Image> = (1..=4).map(flame).collect();
    assert!(flame_of(&o.models[1]) == whole, "what was cut out is back in its place: it belongs at {:?}", trimmed(&whole[2]).0);
    assert_eq!((o.frames(), o.models[0].frames()), (4, 1));

    let burning = &o.animations[0];
    assert_eq!((burning.name.as_str(), burning.frames.as_slice()), ("burning", &[0, 1, 2, 3][..]));
    assert_eq!([0.0, 0.13, 0.49, 0.5].map(|s| burning.at(s)), [Some(0), Some(1), Some(3), Some(0)], "and again from the beginning");

    let all: Vec<_> = o.models.iter().map(|m| remap(m, None)).collect();
    for (k, drawn) in whole.iter().enumerate() {
        let now: Vec<_> = o.models.iter().zip(&all).map(|(m, r)| r.frame(m, k)).collect();
        assert!(now[1].textures[0].image() == *drawn, "frame {k}, pixel for pixel");
        assert!(now[0].textures.iter().zip(&all[0].textures).all(|(a, b)| a.image() == b.image()));
    }
}

/// Always through the same camera, however large the object is: what is cut to its content is smaller.
fn from_there(o: &Impure, r: &[impure::remap::Remap], [yaw, pitch]: [f32; 2]) -> Image {
    let (y, p) = (yaw.to_radians(), pitch.to_radians());
    let eye = Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos()) * 3.0 + Vec3::Y * 0.4;
    let camera = Projection::Camera { eye: eye.to_array(), to: [0.0, 0.4, 0.0], focal: 500.0, middle: [200.0, 150.0] };
    let view = View::new(&camera, 0.0, [0.0; 3], 1.0, |_| None).unwrap();
    let (scene, textures) = (o.scene(), r.iter().map(|r| r.textures.as_slice()).collect::<Vec<_>>());
    let hits = scene.seen(&textures, &view, [yaw, pitch], true, 400, 300);
    let color = |h: &impure::raster::Hit| {
        let of = scene.of[h.face];
        let t = &textures[of.model][of.face];
        t.px[t.texel(&scene.faces[h.face], h.on)].color
    };
    Image { w: 400, h: 300, px: hits.px.iter().map(|h| h.as_ref().map_or([0; 4], color)).collect() }
}

#[test]
fn what_is_baked_looks_the_same_and_baking_it_again_changes_nothing() {
    for name in SAMPLES {
        let o = Impure::load(&root().join(format!("samples/{name}.toml")), None).unwrap();
        let baked = bake(&o).unwrap();
        let done = baked.load().unwrap();
        assert_eq!((o.name.as_str(), o.frames(), &o.animations), (done.name.as_str(), done.frames(), &done.animations));
        assert_eq!(o.shows, done.shows);
        let again = bake(&done).unwrap();
        assert!(again.text == baked.text && again.pictures == baked.pictures && again.notes.is_empty(), "{name}: {:?}", again.notes);

        let all = |o: &Impure| o.models.iter().map(|m| remap(m, None)).collect::<Vec<_>>();
        let (r, q) = (all(&o), all(&done));
        for frame in 0..o.frames() {
            let now = |o: &Impure, r: &[impure::remap::Remap]| o.models.iter().zip(r).map(|(m, r)| r.frame(m, frame)).collect::<Vec<_>>();
            let (r, q) = (now(&o, &r), now(&done, &q));
            // Not where something is fading: there it is in a pattern of texels, and these are counted from another corner.
            for from in [[0.0, 10.0], [20.0, 30.0], [100.0, 5.0], [200.0, 60.0]] {
                let (a, b) = (from_there(&o, &r, from), from_there(&done, &q, from));
                assert!(a.px.iter().filter(|c| c[3] > 0).count() > 500, "{name}: there is something to see");
                let differ = a.px.iter().zip(&b.px).filter(|(a, b)| a != b).count() as f32 / a.px.len() as f32;
                let [yaw, pitch] = from;
                assert!(differ < 0.001, "{name}, frame {frame}, from {yaw} {pitch}: {differ}");
            }
        }
    }
}

/// What the samples are baked to, with the number of the revision that did so.
const BAKED: (u32, u64) = (3, 0xbf3f_d855_6632_1d52);

#[test]
fn whoever_changes_what_is_baked_says_so() {
    let mut sum = 0xcbf2_9ce4_8422_2325u64;
    let mut add = |bytes: &[u8]| bytes.iter().for_each(|b| sum = (sum ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
    for name in SAMPLES {
        let baked = bake(&Impure::load(&root().join(format!("samples/{name}.toml")), None).unwrap()).unwrap();
        // The first line has the version of the library.
        add(baked.text.split_once('\n').unwrap().1.as_bytes());
        for (file, image) in &baked.pictures {
            add(file.as_bytes());
            add(&[image.w, image.h].map(|v| v as u8));
            add(image.px.as_flattened());
        }
    }
    let now = (impure::export::REVISION, sum);
    assert!(
        now == BAKED,
        "the samples are baked to something else: is that meant? Then export::REVISION goes up by one, and BAKED here is ({}, {:#x})",
        now.0.max(BAKED.0 + 1),
        sum
    );
}

/// Whatever is in the folder, also what somebody adds: to be copied into a model it has to stand by itself.
#[test]
fn each_sample_of_a_shape_is_geometry_that_can_have_textures() {
    let mut count = 0;
    for file in std::fs::read_dir(root().join("samples/shapes")).unwrap().map(|f| f.unwrap().path()) {
        let text = std::fs::read_to_string(&file).unwrap();
        let name = file.file_stem().unwrap().to_str().unwrap().to_string();
        assert!(text.starts_with("# "), "{name}: the first line says what it is");
        let m = Impure::load(&file, None).unwrap().models.remove(0);
        assert_eq!(m.name, name);
        for part in toml::from_str::<toml::Table>(&text).unwrap()["model"][0]["part"].as_array().unwrap() {
            assert_eq!(part["shape"]["kind"].as_str(), Some("mesh"), "{name}");
        }
        let painted = format!(
            "{text}\n[[model.picture]]\nname = \"g\"\nmake = {{ kind = \"gradient\", from = [9, 9, 9], to = [200, 99, 9], size = [16, 16] }}\n\
             projection = {{ kind = \"face\" }}\n"
        );
        let baked = bake(&Impure::parse(&painted, &file, |_| Err("none".into())).unwrap()).unwrap();
        assert!(baked.pictures.len() == m.faces.len() && baked.notes.is_empty(), "{name}: {:?}", baked.notes);
        count += 1;
    }
    assert!(count >= 6);
}
