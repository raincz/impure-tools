//! Pictures are drawn of a painted model, through known projections, and the paint won back from them.

use impure::check::{Check, Fit, misfit};
use impure::glam::Vec2;
use impure::image::{Image, Rgba};
use impure::model::{Model, Spec};
use impure::raster::hits;
use impure::remap::{Source, Texture, patch, remap, with_neighbours};
use std::collections::HashMap;
use std::path::Path;

/// Fields of a size of a quarter, each face and each field with a colour of its own.
fn paint(face: usize, on: Vec2) -> Rgba {
    let (x, y) = ((on.x * 4.0 + 1e-3) as usize, (on.y * 4.0 + 1e-3) as usize);
    [(40 + face * 35) as u8, (30 + x * 50) as u8, (30 + y * 50) as u8, 255]
}

/// The model of this text; its pictures are drawn of `real`, or of itself, in the size each has in its file's name: `name-WxH`.
fn model(text: &str, real: Option<&str>) -> Model {
    let size = |f: &Path| -> (usize, usize) {
        let (w, h) = f.to_str().unwrap().rsplit_once('-').unwrap().1.split_once('x').unwrap();
        (w.parse().unwrap(), h.parse().unwrap())
    };
    let spec = |t: &str| toml::from_str::<Spec>(t).unwrap();
    let empty = Model::new(spec(real.unwrap_or(text)), |f| Ok(Image::new(size(f).0, size(f).1, [0; 4]))).unwrap();
    let drawn: HashMap<_, _> = (empty.pictures.iter())
        .map(|p| {
            let seen = hits(&empty.faces, &p.view, p.image.w, p.image.h, 1);
            let px = seen.px.iter().map(|h| h.map_or([0; 4], |h| paint(h.face, h.on))).collect();
            (p.file.clone(), Image { w: p.image.w, h: p.image.h, px })
        })
        .collect();
    Model::new(spec(text), |f| drawn.get(f).cloned().ok_or("no such picture".into())).unwrap()
}

fn texture<'a>(m: &Model, all: &'a [Texture], face: &str) -> &'a Texture {
    &all[m.faces.iter().position(|f| f.name == face).unwrap()]
}

/// The part of the texels from pictures that have the colour they were painted with.
fn right(m: &Model, all: &[Texture], face: &str) -> f32 {
    let n = m.faces.iter().position(|f| f.name == face).unwrap();
    let (f, t) = (&m.faces[n], &all[n]);
    let of: Vec<bool> = (t.px.iter().enumerate())
        .filter(|(i, x)| matches!(x.source, Source::Picture(_)) && f.has(t.middle(f, *i), Vec2::ZERO))
        .map(|(i, x)| x.color == paint(n, t.middle(f, i)))
        .collect();
    of.iter().filter(|r| **r).count() as f32 / of.len().max(1) as f32
}

const BLOCK: &str = r#"
    [[part]]
    shape = { kind = "block", size = [1.0, 1.0, 1.0] }
"#;
const FRONT: &str = r#"
    [[picture]]
    file = "front-80x80"
    projection = { kind = "flat", pixels = 64, origin = [40, 72] }
"#;
/// From the right, above and in front.
const ASLANT: &str = r#"
    [[picture]]
    file = "aslant-200x200"
    projection = { kind = "camera", eye = [2.5, 2.0, 2.5], to = [0, 0.5, 0], focal = 300, middle = [100, 100] }
"#;

#[test]
fn a_block_is_won_back_from_two_pictures() {
    let m = model(&[BLOCK, FRONT, ASLANT].concat(), None);
    let r = remap(&m, None);
    let t = |f| texture(&m, &r.textures, f);
    let front = t("front");
    assert_eq!(m.pictures[front.base.unwrap()].name, "front-80x80", "seen straight it has more than aslant");
    assert_eq!((front.scores[0].used, front.scores[1].used), (1.0, 0.0), "and nothing is taken from the other: no seam without need");
    assert!(front.scores[1].shows > 0.95, "though that shows it as well: {}", front.scores[1].shows);
    for (face, least) in [("front", 1.0), ("right", 0.9), ("top", 0.9)] {
        assert!(t(face).share(|t| matches!(t.source, Source::Picture(_))) > 0.95, "{face}");
        assert!(right(&m, &r.textures, face) >= least, "{face}: {}", right(&m, &r.textures, face));
    }
    for face in ["back", "left", "bottom"] {
        assert!(t(face).share(|t| t.source == Source::Open) == 1.0, "nobody saw the {face}, and nobody makes it up");
    }
}

#[test]
fn every_projection_finds_what_it_drew() {
    let all = [
        ("steps", r#"kind = "steps", sizes = [100, 65, 43], middle = [240, 60], eye = 1.8"#, "at = [-1.5, 0, -0.5]"),
        ("linear", r#"kind = "linear", origin = [100, 150], x = [64, 32], y = [0, -80], z = [-64, 32]"#, ""),
        ("turned", r#"kind = "flat", pixels = 64, origin = [100, 150]"#, "turn = -90"),
        ("mirrored", r#"kind = "flat", pixels = 64, origin = [100, 150], from = "above""#, ""),
    ];
    for (name, projection, more) in all {
        let m = model(&format!("{BLOCK}\n[[picture]]\nfile = \"{name}-300x300\"\nprojection = {{ {projection} }}\n{more}"), None);
        let r = remap(&m, None);
        let seen: Vec<&str> = (m.faces.iter().zip(&r.textures))
            .filter(|(_, t)| t.share(|t| t.source != Source::Open) > 0.9)
            .map(|(f, _)| f.name.as_str())
            .collect();
        let expected: &[&str] = match name {
            "steps" | "linear" => &["front", "right", "top"],
            "turned" => &["right"],
            _ => &["top"],
        };
        assert_eq!(seen, expected, "{name}");
        seen.iter().for_each(|f| assert!(right(&m, &r.textures, f) > 0.85, "{name}, {f}: {}", right(&m, &r.textures, f)));
    }
}

#[test]
fn what_is_hidden_by_another_part_is_not_taken_from_it() {
    let before = r#"
        [[part]]
        name = "wall"
        shape = { kind = "plane", size = [2, 2], facing = "front" }
        [[part]]
        name = "post"
        at = [0, -1, 0.5]
        shape = { kind = "block", size = [0.5, 1, 0.2] }
        [[picture]]
        file = "front-100x100"
        projection = { kind = "flat", pixels = 40, origin = [50, 50] }
    "#;
    let m = model(before, None);
    let r = remap(&m, None);
    let open = texture(&m, &r.textures, "wall.front").share(|t| t.source == Source::Open);
    assert!((open - 0.125).abs() < 0.01, "as large as the post: {open}");
    assert_eq!(right(&m, &r.textures, "wall.front"), 1.0);
}

#[test]
fn a_cut_off_picture_is_completed_by_a_smaller_one() {
    // The finest shows a third, the next most of it, the third all.
    let picture = |name: &str, pixels: u32, top: f32| {
        format!(
            "[[picture]]\nfile = \"{name}-200x200\"\nwindow = [0, {}, 200, 200]\nprojection = {{ kind = \"flat\", pixels = {pixels}, origin = [100, 190] }}\n",
            190 - (pixels as f32 * top) as u32
        )
    };
    let text = |density: u32| {
        format!("density = {density}\n{BLOCK}{}{}{}", picture("near", 100, 0.3), picture("next", 64, 0.8), picture("far", 40, 1.1))
    };
    let m = model(&text(64), None);
    let r = remap(&m, None);
    let t = texture(&m, &r.textures, "front");
    assert_eq!(m.pictures[t.base.unwrap()].name, "next-200x200");
    let used: Vec<f32> = t.scores.iter().map(|s| s.used).collect();
    assert!(used[0] == 0.0 && (used[1] - 0.8).abs() < 0.02 && (used[2] - 0.2).abs() < 0.02, "{used:?}");
    // With texels as fine as the finest picture, that one is worth a seam.
    let m = model(&text(100), None);
    let r = remap(&m, None);
    let t = texture(&m, &r.textures, "front");
    assert_eq!(m.pictures[t.base.unwrap()].name, "next-200x200");
    assert!((t.scores[0].used - 0.3).abs() < 0.02);
}

#[test]
fn texels_are_as_fine_as_the_finest_picture() {
    let m = model(&[BLOCK, FRONT, ASLANT].concat(), None);
    let r = remap(&m, None);
    let t = texture(&m, &r.textures, "front");
    assert!(t.w >= 64 && t.w <= 90 && t.w == t.h, "{} x {}", t.w, t.h);
    let m = model(&[BLOCK, FRONT].concat(), None);
    let t = &remap(&m, None).textures[0];
    assert_eq!((t.w, t.h), (64, 64));
    assert!((t.mean_density() - 1.0).abs() < 1e-3);
    // Pixels higher than wide make texels higher than wide.
    let m = model(&["tall = 1.25", BLOCK, FRONT].concat(), None);
    let t = &remap(&m, None).textures[0];
    assert_eq!((t.w, t.h), (64, 52));
}

#[test]
fn gaps_are_filled_as_asked() {
    // Only the left half of the front is known.
    let half = FRONT.to_string() + "window = [0, 0, 40, 80]\n";
    let of = |fill: &str| {
        let m = model(&format!("{BLOCK}{half}[[face]]\nname = \"front\"\nfill = [{fill}]"), None);
        let t = remap(&m, None).textures.swap_remove(0);
        (t.share(|t| t.source == Source::Open), t)
    };
    assert!((of("").0 - 0.5).abs() < 0.01);
    let (open, t) = of("{ step = [-16, 0] }");
    assert!(open == 0.0 && t.px[63].color == t.px[31].color);
    let (open, t) = of("\"nearest\"");
    assert!(open == 0.0 && t.px[63].color == t.px[31].color);
}

#[test]
fn a_patch_is_laid_on_top_and_left_out_when_the_face_changes() {
    let m = model(&[BLOCK, FRONT].concat(), None);
    let t = &remap(&m, None).textures[0];
    let mut edited = t.image();
    edited.px[5] = [1, 2, 3, 255];
    edited.px[6] = [0; 4];
    let by_hand = patch(t, &edited).unwrap();
    assert_eq!(by_hand.px.iter().filter(|c| c[3] > 0).count(), 2, "only what was changed");

    let with = |block: &str| {
        let entry = format!("[[patch]]\nface = \"front\"\nfile = \"patch\"\nmade_for = \"{}\"", t.made_for);
        let spec: Spec = toml::from_str(&[block, FRONT, &entry].concat()).unwrap();
        let load = |f: &Path| Ok(if f == Path::new("patch") { by_hand.clone() } else { m.pictures[0].image.clone() });
        remap(&Model::new(spec, load).unwrap(), None)
    };
    let r = with(BLOCK);
    assert!(r.warnings.is_empty());
    assert_eq!(r.textures[0].px.iter().map(|t| t.color).collect::<Vec<_>>(), edited.px, "again as it was edited");
    assert_eq!(r.textures[0].px[5].source, Source::Patch);
    let r = with(&BLOCK.replace("1.0, 1.0, 1.0", "1.0, 0.9, 1.0"));
    assert!(r.warnings.len() == 1 && r.textures[0].px.iter().all(|t| t.source != Source::Patch), "{:?}", r.warnings);
}

#[test]
fn a_wrong_shape_shows_when_a_picture_is_left_out() {
    let of = |high: f32| [&BLOCK.replace("1.0, 1.0, 1.0", &format!("1.0, {high}, 1.0")), FRONT, ASLANT].concat();
    let fit: Vec<f32> = [0.8, 0.9, 1.0, 1.1, 1.2].iter().map(|&h| misfit(&model(&of(h), Some(&of(1.0))))).collect();
    assert!((0..5).all(|i| i == 2 || fit[i] > 2.0 * fit[2]), "the right height fits best by far: {fit:?}");

    let m = model(&of(1.0), None);
    let own = Check::new(&m, &remap(&m, None), &m.pictures[0]);
    assert!(own.fit.iter().all(|f| matches!(f, Fit::Nothing | Fit::Apart(0.0))), "what a picture gave comes back unchanged");
}

#[test]
fn colours_that_differ_in_tone_are_measured() {
    let dark = FRONT.replace("front-80x80", "dark-80x80") + "gain = [0.5, 0.5, 0.5]\nweight = 0.5\n";
    let m = model(&[BLOCK, FRONT, &dark].concat(), None);
    let tone = remap(&m, None).textures[0].scores[1].tone.unwrap();
    assert!(tone.iter().all(|t| (t - 2.0).abs() < 1e-3), "{tone:?}");
}

#[test]
fn the_lining_of_an_arch_is_read_from_a_view_past_it() {
    // One walks past with the wall to the left, and sees only the further half of the lining.
    let arch = r#"
        [[part]]
        shape = { kind = "arch", size = [1, 1], depth = 0.2, opening = [0.5, 0.8], rise = 0.25 }
        [[picture]]
        file = "past-300x300"
        turn = 90
        at = [-0.5, 0, 0.2]
        projection = { kind = "steps", sizes = [200, 130, 85], middle = [290, 120], eye = 0.6 }"#;
    let m = model(arch, None);
    let r = remap(&m, None);
    let (n, t) = (m.faces.iter().position(|f| f.name == "lining").unwrap(), texture(&m, &r.textures, "lining"));
    let known = |i: &usize| matches!(t.px[*i].source, Source::Picture(_));
    let nearer = (0..t.px.len()).filter(known).filter(|i| i % t.w < t.w * 2 / 5).count();
    assert_eq!(nearer, 0, "the nearer half looks away, and what hides it is not taken for it");
    let further = (0..t.px.len()).filter(known).filter(|i| i % t.w > t.w * 3 / 5).count();
    // Not all of that half: its back is behind the nearer post.
    assert!(further as f32 > 0.2 * t.px.len() as f32, "{further} of {}", t.px.len());
    assert!(right(&m, &r.textures, "lining") > 0.75, "{}", right(&m, &r.textures, "lining"));

    // From the other side, by the same picture turned over. It is said for this picture, and assumed of none.
    let over = r#"
        [[picture]]
        name = "over"
        file = "past-300x300"
        mirror = true
        turn = -90
        at = [0.5, 0, 0.2]
        projection = { kind = "steps", sizes = [200, 130, 85], middle = [10, 120], eye = 0.6 }"#;
    let past = remap(&m, None).textures.swap_remove(n);
    // Drawn before it is turned over, so only the first picture is drawn, and the second one read from it.
    let image = m.pictures[0].image.clone();
    let both = Model::new(toml::from_str(&[arch, over].concat()).unwrap(), |_| Ok(image.clone())).unwrap();
    let t = remap(&both, None).textures.swap_remove(n);
    let from = |k: usize| t.px.iter().filter(|x| x.source == Source::Picture(k)).count();
    assert!(from(0) > 0 && from(0).abs_diff(from(1)) < from(0) / 20, "{} {}", from(0), from(1));
    let even = (0..t.px.len()).filter(|i| past.px[*i].source == Source::Picture(0) && i % t.w > t.w * 3 / 5);
    let (same, all) = even.fold((0, 0), |(s, n), i| {
        let over = i / t.w * t.w + t.w - 1 - i % t.w;
        (s + usize::from(t.px[i].color == t.px[over].color), n + 1)
    });
    assert!(same as f32 > 0.95 * all as f32, "{same} of {all}");
}

#[test]
fn what_is_drawn_in_the_wrong_place_can_be_moved_to_the_right_one() {
    // The picture has the line between the first two fields at 0.35 instead of 0.25, and all else stretched along.
    let plain = model(&[BLOCK, FRONT].concat(), None);
    let mut image = plain.pictures[0].image.clone();
    let row = |on: f32| 8 + (on * 64.0) as usize;
    let source = plain.pictures[0].image.clone();
    for i in 0..64 {
        let at = (i as f32 + 0.5) / 64.0;
        let from = if at < 0.35 { at / 0.35 * 0.25 } else { 0.25 + (at - 0.35) / 0.65 * 0.75 };
        (0..80).for_each(|y| image.px[y * 80 + 8 + i] = source.get(row(from), y));
    }
    let with = |align: &str| {
        let spec = toml::from_str::<Spec>(&[BLOCK, FRONT, align].concat());
        Model::new(spec.unwrap(), |_| Ok(image.clone()))
    };
    let crooked = with("").unwrap();
    assert!(right(&crooked, &remap(&crooked, None).textures, "front") < 0.9);
    let m = with("align = [{ face = \"front\", along = \"right\", pairs = [[0.35, 0.25]] }]").unwrap();
    let r = remap(&m, None);
    assert!(right(&m, &r.textures, "front") > 0.98, "{}", right(&m, &r.textures, "front"));
    // Drawn back it is as crooked as the picture is.
    let apart = Check::new(&m, &r, &m.pictures[0]).sum();
    assert!(apart.compared == 64 * 64 && apart.apart < 0.01, "{apart:?}");
    let on = Vec2::new(0.6, 0.3);
    assert!(m.pictures[0].belongs(0, m.pictures[0].drawn(0, on)).distance(on) < 1e-5);
    assert!(with("align = [{ face = \"front\", along = \"down\", pairs = [[0.5, 0.6], [0.6, 0.4]] }]").is_err(), "folded over");
}

#[test]
fn neighbours_go_on_beyond_the_edge() {
    let m = model(&[BLOCK, FRONT, ASLANT].concat(), None);
    let r = remap(&m, None);
    let t = texture(&m, &r.textures, "front");
    let all = with_neighbours(&m, &r.textures, 0, 8);
    assert_eq!((all.w, all.h), (t.w + 16, t.h + 16));
    assert_eq!(all.get(8 + 3, 8 + 5), t.px[5 * t.w + 3].color);
    // To the right the right side begins with its own left edge; above it is the top, with its near edge.
    assert_eq!(all.get(8 + t.w + 3, 8 + t.h / 2 + 4), paint(1, Vec2::new(0.05, 0.55)));
    assert_eq!(all.get(8 + t.w / 2 + 4, 4), paint(4, Vec2::new(0.55, 0.95)));
    assert_eq!(all.get(1, 1)[3], 0, "nothing beyond a corner");
}
