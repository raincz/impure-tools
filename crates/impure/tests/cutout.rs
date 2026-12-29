//! Models that are pictures of other models, and a floor of many squares that one eye sees.

use impure::edit::Document;
use impure::export::{Remark, bake, bake_each, resolve, resolve_each};
use impure::glam::{Vec2, vec2};
use impure::image::{Image, Rgba};
use impure::model::Model;
use impure::object::{Cutouts, Impure, models, read};
use impure::remap::{Source, drawn, remap};
use impure::straighten::Straighten;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::Path;

fn numbered(w: usize, h: usize) -> Image {
    Image::from_fn(w, h, |x, y| [x as u8, y as u8, (x * 7 + y * 13) as u8, 255])
}

fn load(text: &str) -> Result<Impure, String> {
    Impure::parse(text, Path::new("a.toml"), |_| Ok(numbered(208, 135))).map_err(|e| e.to_string())
}

/// The square right ahead in a picture of a floor in perspective, with a joint across it that is thinner than a pixel further away.
const TILE: &str = "[[model]]\nname = \"tile\"\ndensity = 480\n\
    [[model.part]]\nshape = { kind = \"mesh\", points = [[-0.5, 0, 0], [0.5, 0, 0], [0.5, 0, -1], [-0.5, 0, -1]], \
    faces = [{ name = \"top\", polygons = [[0, 1, 2, 3]] }] }\n\
    [[model.picture]]\nfile = \"p\"\nscene = true\n\
    projection = { kind = \"steps\", sizes = [170, 102], between = \"perspective\", middle = [104, 68], eye = 0.39 }\n\
    [[model.picture]]\nname = \"joint\"\nweight = 9999\nkeep = 0.4\n\
    make = { kind = \"gradient\", from = [0, 0, 0], to = [0, 0, 0], size = [480, 4] }\n\
    projection = { kind = \"flat\", pixels = 480, origin = [240, 200], from = \"above\" }\n";

/// So many squares ahead, from the one that one stands on, and to each side; the eye is before z = 0. `up`: how high they lie, a ceiling if that
/// is above the eye. Every other one is mirrored.
fn grid(ahead: i32, side: i32, up: f32, more: &str) -> String {
    let (mut points, mut faces, mut shows) = (String::new(), String::new(), [Vec::new(), Vec::new()]);
    let all = (0..=ahead).flat_map(|a| (-side..=side).map(move |s| (a, s)));
    for (n, (a, s)) in all.enumerate() {
        let (l, r, near, far) = (s as f32 - 0.5, s as f32 + 0.5, 1 - a, -a);
        points += &format!("[{l:?}, {up}, {near}], [{r:?}, {up}, {near}], [{r:?}, {up}, {far}], [{l:?}, {up}, {far}], ");
        let of = [0, 1, 2, 3].map(|k| 4 * n + if up > 0.39 { 3 - k } else { k });
        faces += &format!("{{ name = \"{a}.{s}\", polygons = [{of:?}] }}, ");
        shows[(a + s).rem_euclid(2) as usize].push(format!("{a}.{s}"));
    }
    format!(
        "[[model]]\nname = \"floor\"\n{more}\n[[model.part]]\nshape = {{ kind = \"mesh\", points = [{points}], faces = [{faces}] }}\n\
         [[model.picture]]\nmodel = \"tile\"\nprojection = {{ kind = \"face\" }}\nshows = {:?}\n\
         [[model.picture]]\nname = \"over\"\nmodel = \"tile\"\nprojection = {{ kind = \"face\" }}\nfilters = [{{ kind = \"mirror\" }}]\nshows = {:?}\n",
        shows[0], shows[1]
    )
}

const TOP: &str = "format = 1\ntall = 1.2\n[[show]]\nmodel = \"floor\"\n";
const EYE: &str = "straighten = { eye = [0, 0.39, 1], focal = 200, fine = 3 }";

fn texture<'a>(o: &'a Impure, face: &str) -> &'a Image {
    &o.models[0].pictures.iter().find(|p| p.name == face).unwrap().image
}

/// Where a place of the model is on the screen, in pixels of it.
fn on_screen(p: impure::glam::Vec3, eye: [f32; 3], focal: f32) -> Option<Vec2> {
    let away = eye[2] - p.z;
    (away > 1e-3).then(|| vec2(p.x - eye[0], (eye[1] - p.y) / 1.2) * focal / away)
}

/// For each pixel of the screen all colours it has, with the faces they are on. Not what lies just between two, nor what is nearer than
/// `near`: there pixels are smaller than what was looked at.
fn pixels(o: &Impure, eye: [f32; 3], focal: f32, near: f32) -> HashMap<[i32; 2], HashSet<(usize, Rgba)>> {
    let mut all: HashMap<_, HashSet<_>> = HashMap::new();
    let m = &o.models[0];
    for (n, f) in m.faces.iter().enumerate() {
        let i = &m.picture_of(n).unwrap().image;
        for (k, c) in i.px.iter().enumerate() {
            let on = vec2((k % i.w) as f32 + 0.5, (k / i.w) as f32 + 0.5) / vec2(i.w as f32, i.h as f32) * f.size;
            let Some(at) = on_screen(f.at(on), eye, focal) else { continue };
            if (at - at.round()).abs().min_element() > 2e-3 && eye[2] - f.at(on).z > near {
                all.entry(at.floor().as_ivec2().to_array()).or_default().insert((n, *c));
            }
        }
    }
    all
}

/// Pixels with more than one colour.
fn uneven(all: &HashMap<[i32; 2], HashSet<(usize, Rgba)>>) -> usize {
    all.values().filter(|c| c.iter().map(|c| c.1).collect::<HashSet<_>>().len() > 1).count()
}

#[test]
fn a_picture_of_a_model_is_the_same_as_one_of_the_file_it_is_exported_to() {
    let art = numbered(208, 135);
    let tile = bake(&load(&format!("format = 1\ntall = 1.2\n{TILE}")).unwrap()).unwrap();
    assert_eq!(tile.pictures.len(), 1);
    for how in ["", "density = 300", "straighten = { size = 2 }"] {
        let text = format!("{TOP}{}", grid(2, 1, 0.0, how));
        let from = Impure::parse(&text.replace("model = \"tile\"", "file = \"tile.png\""), Path::new("a.toml"), |f| {
            Ok(if f == Path::new("tile.png") { tile.pictures[0].1.clone() } else { art.clone() })
        });
        // A joint is part of the picture there, and no longer known as one that is kept; but nothing of that matters without an eye.
        let (a, b) = (resolve(&load(&format!("{text}{TILE}")).unwrap()).unwrap().impure, resolve(&from.unwrap()).unwrap().impure);
        // How large its texels are is all a file can say.
        if how.contains("straighten") {
            assert!(texture(&a, "1.0").w < texture(&b, "1.0").w, "it goes by the pixels of the art");
            continue;
        }
        assert_eq!(a.models[0].pictures.len(), 9);
        assert!(a.models[0].pictures.iter().zip(&b.models[0].pictures).all(|(a, b)| a.image == b.image), "{how}");
        if how.is_empty() {
            let (own, over) = (texture(&a, "1.1"), texture(&a, "1.0"));
            assert!(*own == tile.pictures[0].1, "texel for texel");
            assert!(*over == Image::from_fn(own.w, own.h, |x, y| own.get(own.w - 1 - x, y)), "and mirrored");
        }
    }
}

#[test]
fn a_model_that_is_only_there_for_others_is_not_baked() {
    let floor = grid(1, 0, 0.0, "");
    let o = load(&format!("{TOP}{TILE}{floor}")).unwrap();
    assert_eq!(o.models.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["tile", "floor"], "in the order of the file");
    let baked = bake(&o).unwrap();
    assert!(!baked.text.contains("tile") && !baked.text.contains("[[show]]") && baked.pictures.len() == 2, "{}", baked.text);
    assert_eq!(bake(&baked.load().unwrap()).unwrap().text, baked.text);
    // The other way round it is the same, and what is shown is there.
    assert!(bake(&load(&format!("{TOP}{floor}{TILE}")).unwrap()).unwrap().text == baked.text);
    let both = bake(&load(&format!("{TOP}[[show]]\nmodel = \"tile\"\n{TILE}{floor}")).unwrap()).unwrap();
    assert_eq!((both.pictures.len(), both.load().unwrap().shows.len()), (3, 2));
    // One that nothing shows and nobody uses stays, as it always did.
    let alone = bake(
        &load(&format!("{TOP}{TILE}{}", floor.replace("model = \"tile\"", "file = \"p\"")).replace("name = \"over\"\n", "name = \"o\"\n"))
            .unwrap(),
    );
    assert!(alone.unwrap().text.contains("tile"));
    // What may be a mistake in it is still told.
    let patched = format!("{TOP}{TILE}[[model.patch]]\nface = \"top\"\nfile = \"q\"\nmade_for = \"another\"\n{floor}");
    let notes = bake(&load(&patched).unwrap()).unwrap().notes;
    assert!(notes.iter().any(|n| n.model == "tile" && matches!(n.what, Remark::Patch(_))), "{notes:?}");
}

#[test]
fn what_is_known_of_the_art_goes_on_through_a_cutout() {
    // The tile has 480 texels to a unit, and the art 102 to 170 pixels across, and from 37 down to 13 in depth.
    let known = |text: &str, of: &str| {
        let m = load(text).unwrap().models.into_iter().find(|m| m.name == of).unwrap();
        let r = remap(&m, None);
        let n = m.faces.iter().position(|f| f.name == "1.0" || f.name == "top").unwrap();
        drawn(&m, n, &r.textures[n]).unwrap()
    };
    let near = |a: [f32; 3], b: [f32; 3], by: f32| a.iter().zip(b).all(|(a, b)| (a * by / b - 1.0).abs() < 0.02);
    let text = |how: &str| format!("{TOP}{TILE}{}", grid(1, 0, 0.0, how));
    let (tile, floor) = (known(&text(""), "tile"), known(&text(""), "floor"));
    assert!(tile.across[1] > 3.0 && near(floor.across, tile.across, 1.0) && near(floor.down, tile.down, 1.0), "{tile:?} {floor:?}");
    let half = known(&text("density = 240"), "floor");
    assert!(near(half.across, tile.across, 2.0) && near(half.down, tile.down, 2.0), "{half:?}");
    // And through two of them.
    let two = format!("{}{}", text(""), grid(1, 0, 0.0, "").replace("\"floor\"", "\"more\"").replace("\"tile\"", "\"floor.1.0\""));
    assert!(near(known(&two, "more").down, tile.down, 1.0));
    // It is straightened to as many texels as there are pixels of the art, and not of the tile.
    let size = |text: &str| {
        let o = load(text).unwrap();
        let m = o.models.iter().find(|m| m.name == "floor").unwrap();
        let t = &remap(m, None).textures[1];
        (t.w, t.h)
    };
    let own = load(&format!("{TOP}{}", TILE.replace("\"tile\"\ndensity = 480", "\"floor\"\nstraighten = {}"))).unwrap();
    let (own, cut) = (remap(&own.models[0], None).textures.remove(0), size(&text("straighten = {}")));
    assert!(own.w.abs_diff(cut.0) <= 4 && own.h.abs_diff(cut.1) <= 4, "{} x {} and {cut:?}", own.w, own.h);

    // What was only made may be as coarse as it likes, here as there.
    let coarse =
        text("").replace("size = [480, 4]", "size = [1, 1]").replace("pixels = 480, origin = [240, 200]", "pixels = 2, origin = [0.5, 1]");
    let m = load(&coarse).unwrap().models.remove(1);
    let t = remap(&m, None).textures.remove(0);
    assert!(t.share(|t| t.source == Source::Open) == 0.0 && t.share(|t| t.color == [0, 0, 0, 255]) > 0.1);

    // Beside a picture that has more pixels than the art, and fewer than the tile: that one is the better.
    let better = |pixels: usize, projection: &str| {
        let more = format!(
            "[[model.picture]]\nfile = \"q\"\nprojection = {{ kind = \"flat\", pixels = {pixels}, origin = [{projection}], from = \"above\" }}\n"
        );
        let o = Impure::parse(&format!("{}{more}", text("")), Path::new("a.toml"), |f| {
            Ok(if f == Path::new("q") { Image::new(pixels, 2 * pixels, [9; 4].map(|v| v | 255)) } else { numbered(208, 135) })
        });
        let m = o.unwrap().models.remove(1);
        remap(&m, None).textures[1].share(|t| t.source == Source::Picture(2))
    };
    assert!(better(250, "125, 250") > 0.95 && better(8, "4, 8") < 0.05, "{} {}", better(250, "125, 250"), better(8, "4, 8"));
}

#[test]
fn circles_and_names_that_are_not_there_are_refused() {
    let floor = grid(1, 0, 0.0, "");
    let error = |text: &str| load(text).err().unwrap();
    let all = format!("{TOP}{TILE}{floor}");
    let e = error(&all.replace("model = \"tile\"", "model = \"tyle\""));
    assert!(e.contains("model floor") && e.contains("there is no model tyle"), "{e}");
    let e = error(&all.replace("model = \"tile\"", "model = \"tile.bottom\""));
    assert!(e.contains("tile has no face bottom, but top"), "{e}");
    assert!(load(&all.replace("model = \"tile\"", "model = \"tile.top\"")).is_ok());
    let e = error(&all.replace("model = \"tile\"", "model = \"floor\""));
    assert!(e.contains("circle") && e.contains("floor, floor"), "{e}");
    let e = error(&all.replace("file = \"p\"", "name = \"p\"\nmodel = \"floor.1.0\""));
    assert!(e.contains("circle") && (e.contains("tile, floor, tile") || e.contains("floor, tile, floor")), "{e}");
    // Of several faces it has to be said which.
    let two = |of: &str| format!("{all}{}", floor.replace("\"floor\"", "\"more\"").replace("\"tile\"", of));
    let e = error(&two("\"floor\""));
    assert!(e.contains("floor.FACE") && e.contains("0.0, 1.0"), "{e}");
    assert!(load(&two("\"floor.1.0\"")).is_ok());
    // Two sources at once, frames, a finished file, and a model without the others.
    assert!(error(&all.replace("model = \"tile\"", "file = \"p\"\nmodel = \"tile\"")).contains("or model"));
    let moves = error(&all.replace("file = \"p\"", "name = \"p\"\nframes = [\"p\", \"q\"]"));
    assert!(moves.contains("several frames"), "{moves}");
    assert!(load(&all.replace("format = 1", "format = 1\nresolved = true")).is_err());
    let own = models(&read(&all).unwrap()).unwrap();
    let e = Model::of(own[1].1.clone(), |_| Ok(numbered(208, 135))).err().unwrap().to_string();
    assert!(e.contains("another model"), "{e}");
}

#[test]
fn a_tile_is_resolved_once_however_often_it_is_used() {
    let asked = Cell::new(0);
    let picture = |_: &Path| {
        asked.set(asked.get() + 1);
        Ok(numbered(208, 135))
    };
    let two = grid(1, 0, 0.0, "").replace("\"floor\"", "\"more\"");
    let text = format!("{TOP}{}{two}{TILE}", grid(2, 1, 0.0, ""));
    assert!(Impure::parse(&text, Path::new("a.toml"), picture).is_ok());
    assert_eq!(asked.get(), 1);
    // Who changes one of the models again and again keeps the others; if the tile is changed it is made anew.
    let mut all = models(&read(&text).unwrap()).unwrap();
    let mut kept = Cutouts::default();
    asked.set(0);
    let wide = |m: Model| m.pictures[0].image.w;
    assert_eq!(wide(kept.model(&all, 0, picture).unwrap()), 480);
    all[0].1.insert("density".into(), 100.into());
    assert_eq!((wide(kept.model(&all, 0, picture).unwrap()), asked.get()), (480, 1));
    all[2].1.insert("density".into(), 100.into());
    assert_eq!((wide(kept.model(&all, 0, picture).unwrap()), asked.get()), (100, 2));
}

#[test]
fn a_model_keeps_its_pictures_when_it_is_renamed() {
    let text = format!("{TOP}{TILE}{}", grid(1, 0, 0.0, "").replacen("model = \"tile\"", "model = \"tile.top\"", 1));
    let mut d = Document::of(&text, Some(0)).unwrap();
    d.rename_model(0, "marble").unwrap();
    let new = d.text();
    assert!(new.contains("model = \"marble.top\"") && new.contains("model = \"marble\"") && !new.contains("tile"), "{new}");
    assert!(load(&new).is_ok());
}

#[test]
fn one_eye_sees_each_square_as_if_it_were_alone_but_for_pixels_across_edges() {
    // Without the grid: the tile as it is cut out of the art, and one that is the mirror image of it, straightened for each place.
    let alone = format!("{TOP}{TILE}").replace("\"floor\"", "\"tile\"");
    let turned = format!("{TOP}{TILE}{}", grid(0, 0, 0.0, "density = 480")).replacen(
        "\"tile\"\n",
        "\"tile\"\nfilters = [{ kind = \"mirror\" }]\n",
        2,
    );
    let turned = turned.replacen("name = \"tile\"\nfilters = [{ kind = \"mirror\" }]\n", "name = \"tile\"\n", 1);
    let ahead = Straighten { angle: 90.0, eye: Some([0.39, 1.0]), focal: Some(200.0), fine: 3, ..Default::default() };
    let places = ahead.places(3, 2);
    let ways: Vec<Straighten> = places.iter().map(|p| p.how).collect();
    let each = [alone, turned].map(|t| resolve_each(&load(&t).unwrap(), &ways).unwrap());
    let floor = |up: f32, how: &str| resolve(&load(&format!("{TOP}{TILE}{}", grid(3, 2, up, how))).unwrap()).unwrap().impure;
    let all = floor(0.0, &format!("density = 480\n{EYE}"));
    let (mut same, mut across) = (0, 0);
    let single = |k: usize| &each[(places[k].ahead as i32 + places[k].side).rem_euclid(2) as usize][k].impure.models[0].pictures[0].image;
    for (k, p) in places.iter().enumerate() {
        let one = single(k);
        let name = format!("{}.{}", p.ahead, p.side);
        let i = texture(&all, &name);
        // As large as its own place takes; only aside, where pixels lean, it has more rows.
        assert!(i.w == one.w && if p.side == 0 { i.h == one.h } else { i.h >= one.h }, "{name}: {} x {}, {} x {}", i.w, i.h, one.w, one.h);
        let f = all.models[0].faces.iter().find(|f| f.name == name).unwrap();
        // The pixels of the screen, with the colour each has on a texture of this face. Not what lies just between two.
        let seen = |i: &Image| -> HashMap<[i32; 2], Rgba> {
            let one = |(k, c): (usize, &Rgba)| {
                let on = vec2((k % i.w) as f32 + 0.5, (k / i.w) as f32 + 0.5) / vec2(i.w as f32, i.h as f32) * f.size;
                let at = on_screen(f.at(on), [0.0, 0.39, 1.0], 200.0).filter(|at| (at - at.round()).abs().min_element() > 2e-3)?;
                Some((at.floor().as_ivec2().to_array(), *c))
            };
            i.px.iter().enumerate().filter_map(one).collect()
        };
        let alone = seen(one);
        for (at, c) in seen(i) {
            // Its corners, back on the floor.
            let low = vec2(at[0] as f32, at[1] as f32);
            let edge = [low.y + 1.0, low.y].map(|y| 0.39 / 1.2 * 200.0 / y).iter().any(|z| {
                let side = [low.x, low.x + 1.0].map(|x| x * z / 200.0 - p.side as f32);
                let ahead = *z - p.ahead as f32;
                side[0] < -0.5 + 1e-4 || side[1] > 0.5 - 1e-4 || !(1e-4..1.0 - 1e-4).contains(&ahead)
            });
            if edge {
                across += 1;
            } else if let Some(o) = alone.get(&at) {
                assert_eq!(c, *o, "{name}: {at:?}");
                same += 1;
            }
        }
    }
    assert!(same > 10 * across && across > 1000, "{same} and {across}");
    // Each pixel of the screen has one colour, on whichever faces it lies.
    let seen = pixels(&all, [0.0, 0.39, 1.0], 200.0, 0.55);
    let shared =
        |s: &HashMap<_, HashSet<(usize, Rgba)>>| s.values().filter(|c| c.iter().map(|c| c.0).collect::<HashSet<_>>().len() > 1).count();
    assert!(uneven(&seen) == 0 && shared(&seen) > 300, "{} of {}, {} shared", uneven(&seen), seen.len(), shared(&seen));
    // Seen each by itself, they had two there.
    let mut parts = all.clone();
    for (k, p) in places.iter().enumerate() {
        let name = format!("{}.{}", p.ahead, p.side);
        parts.models[0].pictures.iter_mut().find(|q| q.name == name).unwrap().image = single(k).clone();
    }
    assert!(uneven(&pixels(&parts, [0.0, 0.39, 1.0], 200.0, 0.55)) > 300);

    // Somebody who stands aside and further back, before a ceiling, with half pixels. By itself it is looked at finely enough for them.
    let up = floor(0.9, "straighten = { eye = [0.3, 0.39, 1.25], focal = 200, size = 2, mix = true }");
    let seen = pixels(&up, [0.3, 0.39, 1.25], 400.0, 1.0);
    assert!(uneven(&seen) == 0 && shared(&seen) > 300, "{} of {}, {} shared", uneven(&seen), seen.len(), shared(&seen));
}

#[test]
fn one_eye_sees_floors_that_lie_another_way_and_leaves_walls_alone() {
    // Four squares, each turned another way, one of them higher; and a wall.
    let mut text = format!("{TOP}{TILE}[[model]]\nname = \"floor\"\n{EYE}\n");
    for (n, (x, y, z)) in [(0, 0.0, -1), (1, 0.0, -1), (0, 0.0, -2), (1, 0.1, -2)].into_iter().enumerate() {
        text += &format!(
            "[[model.part]]\nname = \"{n}\"\nat = [{x}, {y}, {z}]\nturn = {}\nshape = {{ kind = \"mesh\", points = [[-0.5, 0, 0.5], [0.5, 0, 0.5], \
             [0.5, 0, -0.5], [-0.5, 0, -0.5]], faces = [{{ name = \"top\", polygons = [[0, 1, 2, 3]] }}] }}\n",
            90 * n
        );
    }
    text += "[[model.part]]\nname = \"wall\"\nat = [0, 0, -3]\nshape = { kind = \"mesh\", points = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]], \
             faces = [{ name = \"front\", polygons = [[0, 1, 2, 3]] }] }\n\
             [[model.picture]]\nmodel = \"tile\"\nprojection = { kind = \"face\" }\n";
    let o = load(&text).unwrap();
    let r = remap(&o.models[1], None);
    let done = resolve(&o).unwrap().impure;
    let of = |n: usize| &r.textures[n];
    // Turned by a quarter, across the texture is away from who looks, and there are fewer texels that way.
    assert!(of(0).w > 2 * of(0).h && of(1).h > 2 * of(1).w && of(2).w > of(2).h, "{} x {}", of(1).w, of(1).h);
    // The higher one covers what is behind it, and has no part in the colours of the others.
    let mut flat = done.clone();
    flat.models[0].faces.truncate(3);
    let seen = pixels(&flat, [0.0, 0.39, 1.0], 200.0, 0.55);
    assert!(uneven(&seen) == 0 && seen.len() > 3000, "{} of {}", uneven(&seen), seen.len());
    // The wall is as if there were no eye, and only there one can say how large a drawn pixel is.
    let plain = load(&text.replace(EYE, "straighten = { fine = 3 }")).unwrap();
    assert!(remap(&plain.models[1], None).textures[4].image() == of(4).image());
    let known: Vec<bool> = (0..5).map(|n| drawn(&o.models[1], n, of(n)).is_some()).collect();
    assert_eq!(known, [false, false, false, false, true]);
    // Seen from elsewhere, the model as it is.
    let from = Straighten { eye_at: Some([0.0, 0.39, 1.0]), focal: Some(200.0), fine: 3, ..Default::default() };
    let same = bake_each(&o, &[from, Straighten::default()]).unwrap();
    assert!(
        same[0].text == bake(&o).unwrap().text && same[0].pictures == bake(&o).unwrap().pictures && same[1].pictures != same[0].pictures
    );
    let step = from.places(2, 1);
    assert_eq!(step.iter().find(|p| (p.ahead, p.side) == (2, 1)).unwrap().how.eye_at, Some([-1.0, 0.39, 2.0]));
}

#[test]
fn what_goes_on_behind_the_eye_is_no_larger_than_what_one_sees() {
    // The squares begin at z = 1: with the eye there, further ahead by one and a half, and by five.
    let at = |z: f32| {
        resolve(&load(&format!("{TOP}{TILE}{}", grid(3, 1, 0.0, &EYE.replace("1]", &format!("{z:?}]"))))).unwrap()).unwrap().impure
    };
    let size = |o: &Impure, face: &str| [texture(o, face).w, texture(o, face).h];
    let (on, over, past) = (at(1.0), at(-0.5), at(-5.0));
    let [w, h] = size(&on, "0.0");
    // The third square goes on below the eye, and the first two are behind it.
    let [below, behind] = ["1.0", "0.0"].map(|f| size(&over, f));
    assert!(below[0] <= w && below[1] <= 2 * h, "{below:?} and {w} x {h}");
    assert!(behind[0] < w / 2 && behind[0] > 60, "as it was drawn: {behind:?}");
    assert!((0..4).all(|a| size(&past, &format!("{a}.0")) == behind));
    assert!(texture(&past, "0.0").px.iter().collect::<HashSet<_>>().len() > 1000, "and it keeps its colours");
}

/// Of the places a little beside the middle of each pixel of the screen, how many have another colour than that has.
fn ragged(o: &Impure, eye: [f32; 3], focal: f32, face: &str) -> f32 {
    let f = o.models[0].faces.iter().find(|f| f.name == face).unwrap();
    let i = texture(o, face);
    let (mut all, mut other) = (0, 0);
    for (x, y) in (0..200).flat_map(|y| (-300..300).map(move |x| (x, y))) {
        let color = |u: f32, v: f32| {
            let away = eye[1] / 1.2 * focal / (y as f32 + v);
            let on = vec2((x as f32 + u) * away / focal + eye[0] - f.at(Vec2::ZERO).x, eye[2] - away - f.at(Vec2::ZERO).z);
            let at = on / f.size * vec2(i.w as f32, i.h as f32);
            (on.cmpge(Vec2::ZERO).all() && on.cmplt(f.size).all()).then(|| i.get(at.x as usize, at.y as usize))
        };
        let Some(own) = color(0.5, 0.5) else { continue };
        for c in [[0.4, 0.4], [0.6, 0.4], [0.4, 0.6], [0.6, 0.6]].into_iter().filter_map(|[u, v]| color(u, v)) {
            (all, other) = (all + 1, other + usize::from(c != own));
        }
    }
    assert!(all > 500, "{face}: {all}");
    other as f32 / all as f32
}

#[test]
fn pixels_are_whole_near_the_eye_and_far_to_the_side_without_a_density() {
    let o = resolve(
        &load(&format!("{TOP}{TILE}{}", grid(3, 2, 0.0, "straighten = { eye = [0, 0.39, 1.5], focal = 255, size = 2, fine = 3 }")))
            .unwrap(),
    );
    let o = o.unwrap().impure;
    let seen = pixels(&o, [0.0, 0.39, 1.5], 510.0, 0.8);
    assert!(uneven(&seen) == 0, "{} of {}", uneven(&seen), seen.len());
    for face in ["1.0", "2.1", "3.0", "3.1", "3.-1", "3.2"] {
        let r = ragged(&o, [0.0, 0.39, 1.5], 510.0, face);
        assert!(r < 0.01, "{face}: {r}");
    }
}

#[test]
fn straightened_into_a_projection_a_face_is_not_called_thin() {
    let thin = |how: &str| {
        let m = load(&format!("{TOP}{TILE}{}", grid(3, 1, 0.0, how))).unwrap().models.remove(1);
        impure::judge::thin(&m, &remap(&m, None)).len()
    };
    assert_eq!((thin("density = 480"), thin(EYE)), (12, 0));
}

#[test]
fn what_one_eye_cannot_have_is_refused() {
    let how = |how: &str| load(&format!("{TOP}{TILE}{}", grid(1, 0, 0.0, &format!("straighten = {{ {how} }}")))).map(|_| ());
    assert!(how("eye = [0, 0.39, 1], focal = 200").is_ok() && how("eye = [0, 0.39, 1], focal = 200, angle = 90").is_ok());
    for (wrong, why) in [
        ("eye = [0, 0.39, 1], focal = 200, aside = 1", "aside"),
        ("eye = [0, 0.39, 1], focal = 200, angle = -90", "angle"),
        ("eye = [0, 0.39, 1]", "focal"),
        ("eye = [0, 0.39, 1], focal = 200, each = true", "each"),
        ("eye = [0, 0, 1], focal = 200", "as high as 0.0"),
        ("eye = [0.39], focal = 200", "two numbers"),
        ("eye = [0, 0.39, 1, 1], focal = 200", "two numbers"),
    ] {
        let e = how(wrong).unwrap_err();
        assert!(e.contains(why), "{wrong}: {e}");
    }
    let same = format!("{TOP}{TILE}{}[[model.face]]\nname = \"1.0\"\nsame = \"0.0\"\n", grid(1, 0, 0.0, EYE));
    let e = load(&same).err().unwrap();
    assert!(e.contains("1.0 is the same as 0.0"), "{e}");
    assert!(load(&same.replace(EYE, "")).is_ok());
}

/// A ceiling seen from below with one sheet hanging from it, or the same thing standing or held at a side, before art with a dark seam in waves.
fn hanging(edge: &str, more: &str) -> (Impure, Image) {
    // Where the seam is, counted from the edge the sheet is held at, in pixels: 100 to a unit.
    let seam = |along: usize| 12 + (along / 10 % 3) * 4;
    let art = Image::from_fn(100, 100, |x, y| {
        let (along, out) = match edge {
            "top" => (x, y),
            "bottom" => (x, 99 - y),
            "left" => (y, x),
            _ => (y, 99 - x),
        };
        if out.abs_diff(seam(along)) < 2 { [10, 10, 10, 255] } else { [150, 120, 90, 255] }
    });
    let text = format!(
        "format = 1\n[[model]]\nname = \"m\"\n[[model.part]]\nname = \"layer\"\nshape = {{ kind = \"mesh\", points = [[0, 0, 0], [1, 0, 0], [1, 1, 0], \
         [0, 1, 0]], faces = [{{ name = \"1\", polygons = [[0, 1, 2, 3]], sheet = true }}] }}\n[[model.picture]]\nfile = \"a\"\n\
         projection = {{ kind = \"flat\", pixels = 100, origin = [0, 100] }}\nfilters = [{more}]\n"
    );
    (Impure::parse(&text, Path::new("a.toml"), |_| Ok(art.clone())).unwrap(), art)
}

#[test]
fn a_sheet_is_cut_along_the_seam_whichever_edge_it_is_held_at() {
    use impure::projection::Edge;
    use impure::slice::cut_from;
    for (name, edge) in [("top", Edge::Top), ("bottom", Edge::Bottom), ("left", Edge::Left), ("right", Edge::Right)] {
        let (o, art) = hanging(name, "");
        let made = cut_from(&o.models[0], 0, &[0], edge, 0.3);
        assert!(made.len() == 1 && made[0].at_limit == 0.0, "{name}");
        let filter = format!("{{ kind = \"mask\", faces = [\"layer.1\"], rows = {} }}", made[0].mask.text());
        let (cut, _) = hanging(name, &filter);
        let t = &impure::remap::remap(&cut.models[0], None).textures[0];
        assert_eq!([t.w, t.h], [100, 100]);
        for (i, x) in t.px.iter().enumerate() {
            let (along, out) = match name {
                "top" => (i % 100, i / 100),
                "bottom" => (i % 100, 99 - i / 100),
                "left" => (i / 100, i % 100),
                _ => (i / 100, 99 - i % 100),
            };
            // Beside a step of the seam it takes a little to come round.
            if (3..7).contains(&(along % 10)) {
                let seam = 12 + (along / 10 % 3) * 4;
                assert!(out + 4 > seam || x.color == art.px[i], "{name}: {along} {out} is to stay");
                assert!(out < seam + 4 || x.color[3] == 0, "{name}: {along} {out} is to go");
            }
        }
        // Without a seam in reach it says so.
        assert!(cut_from(&o.models[0], 0, &[0], edge, 0.08)[0].at_limit >= 0.0);
    }
}

#[test]
fn a_mask_is_a_picture_or_rows_and_both_do_the_same() {
    let art = Image::new(8, 8, [90, 60, 30, 255]);
    let map = Image::from_fn(8, 8, |x, y| if y > 1 && !(3..=5).contains(&x) { [255; 4] } else { [0, 0, 0, 255] });
    let make = |filters: &str| {
        let text = format!(
            "format = 1\n[[model]]\nname = \"m\"\n[[model.part]]\nshape = {{ kind = \"mesh\", points = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]], \
             faces = [{{ name = \"f\", polygons = [[0, 1, 2, 3]], sheet = true }}] }}\n[[model.picture]]\nfile = \"a\"\n\
             projection = {{ kind = \"face\" }}\nfilters = [{filters}]\n"
        );
        let asked = std::cell::RefCell::new(Vec::new());
        let o = Impure::parse(&text, Path::new("a.toml"), |f| {
            asked.borrow_mut().push(f.to_path_buf());
            Ok(if f == Path::new("map") {
                map.clone()
            } else if f == Path::new("small") {
                Image::new(4, 4, [0; 4])
            } else {
                art.clone()
            })
        })
        .map_err(|e| e.to_string())?;
        let there: Vec<bool> = impure::remap::remap(&o.models[0], None).textures[0].px.iter().map(|t| t.color[3] > 0).collect();
        Ok::<_, String>((there, asked.into_inner().len()))
    };
    let rows = "{ kind = \"mask\", rows = [[2, 0, 3, 6, 8]] }";
    let (there, asked) = make(rows).unwrap();
    assert_eq!((there.iter().filter(|t| **t).count(), asked), (30, 1), "and nobody is asked for a file");
    assert_eq!(make("{ kind = \"mask\", file = \"map\" }").unwrap().0, there);
    // Its places are those of the picture where it stands among the filters.
    let over = make(&format!("{{ kind = \"mirror\" }}, {rows}")).unwrap().0;
    assert_eq!(over, there);
    let first = make(&format!("{rows}, {{ kind = \"mirror\" }}")).unwrap().0;
    assert!(first != there && (0..64).all(|i| first[i] == there[i / 8 * 8 + 7 - i % 8]));
    for (wrong, why) in [
        ("{ kind = \"mask\" }", "either a file or rows"),
        ("{ kind = \"mask\", file = \"map\", rows = [] }", "either a file or rows"),
        ("{ kind = \"mask\", file = \"small\" }", "4 x 4, and not 8 x 8"),
        ("{ kind = \"mask\", rows = [[2, 0]] }", "pairs"),
    ] {
        let e = make(wrong).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
}
