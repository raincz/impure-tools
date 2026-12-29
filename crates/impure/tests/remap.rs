//! Pictures are drawn of a painted model, through known projections, and the paint won back from them.

use impure::align::drag;
use impure::check::{Check, Fit, misfit};
use impure::edit::Document;
use impure::export::{bake, part, whole};
use impure::fit;
use impure::fit::{fit, groups};
use impure::glam::{self, Vec2};
use impure::image::{Image, Rgba};
use impure::judge;
use impure::look::{self, Look};
use impure::model::{Model, Spec, apart};
use impure::object::Impure;
use impure::path;
use impure::raster::hits;
use impure::remap::{Remap, Source, Texture, lost, patch, remap, with_neighbours};
use impure::slice::propose;
use impure::straighten::Straighten;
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
            (p.file.clone().unwrap(), Image { w: p.image.w, h: p.image.h, px })
        })
        .collect();
    Model::new(spec(text), |f| drawn.get(f).cloned().ok_or("no such picture".into())).unwrap()
}

fn alone(m: Model) -> Impure {
    Impure::of(Model { name: "m".into(), ..m })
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
            "[[picture]]\nfile = \"{name}-200x200\"\nfilters = [{{ kind = \"crop\", rect = [0, {}, 200, 200] }}]\nprojection = {{ kind = \"flat\", pixels = {pixels}, origin = [100, 190] }}\n",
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
fn how_fine_a_texture_is_does_not_decide_which_pictures_count() {
    // Below, as good as from its edge: one pixel for 40 across.
    let squashed = r#"
        [[picture]]
        file = "p-64x64"
        projection = { kind = "linear", origin = [32, 32], x = [64, 0], y = [0, 0], z = [0, 1.6] }"#;
    let up = "[[part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"up\" }\n";
    let straight = "[[picture]]\nfile = \"p-64x64\"\nprojection = { kind = \"face\" }";
    let there = |density: &str, picture: &str| {
        let m = model(&[density, up, picture].concat(), None);
        remap(&m, None).textures[0].share(|t| matches!(t.source, Source::Picture(_)))
    };
    for density in ["", "density = 1\n", "density = 64\n", "density = 1280\n", "density = 2000\n"] {
        assert_eq!(there(density, straight), 1.0, "{density}");
        assert_eq!(there(density, squashed), 0.0, "{density}");
    }
}

#[test]
fn a_picture_laid_straight_on_a_face_keeps_its_size() {
    for tall in [1.0, 1.2] {
        for (w, h) in [(64, 64), (1024, 1024), (1000, 700)] {
            let text = format!(
                "tall = {tall}\n[[part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"front\" }}\n\
                [[picture]]\nfile = \"p\"\nprojection = {{ kind = \"face\" }}"
            );
            let m = Model::new(toml::from_str(&text).unwrap(), |_| Ok(Image::new(w, h, [9, 9, 9, 255]))).unwrap();
            let t = &remap(&m, None).textures[0];
            assert_eq!((t.w, t.h), (w, h), "tall = {tall}");
        }
    }
}

#[test]
fn gaps_are_filled_as_asked() {
    // Only the left half of the front is known.
    let half = FRONT.to_string() + "filters = [{ kind = \"crop\", rect = [0, 0, 40, 80] }]\n";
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
    let dark = FRONT.replace("front-80x80", "dark-80x80") + "filters = [{ kind = \"gain\", color = [0.5, 0.5, 0.5] }]\nweight = 0.5\n";
    let m = model(&[BLOCK, FRONT, &dark].concat(), None);
    let tone = remap(&m, None).textures[0].scores[1].tone.unwrap();
    assert!(tone.iter().all(|t| (t - 2.0).abs() < 1e-3), "{tone:?}");
    // Also under something made up that goes before all others, which has none itself.
    let over = "[[picture]]\nname = \"over\"\nmake = { kind = \"gradient\", from = [0, 0, 0], to = [0, 0, 0], size = [80, 8] }\nweight = 9999\n\
                projection = { kind = \"flat\", pixels = 80, origin = [40, 60] }\n";
    let scores =
        remap(&model(&[BLOCK, FRONT, &dark, over].concat(), Some(&[BLOCK, FRONT, &dark].concat())), None).textures[0].scores.clone();
    assert!(scores[1].tone == Some(tone) && scores[2].tone.is_none(), "{:?}", scores.iter().map(|s| s.tone).collect::<Vec<_>>());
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
        filters = [{ kind = "mirror" }]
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
    // The picture has the line between the first two fields 6 pixels too far to the right, and gives way 16 to its left and 32 to its right.
    let plain = model(&[BLOCK, FRONT].concat(), None);
    let source = plain.pictures[0].image.clone();
    let crooked = |x: f32| match x {
        x if x > 8.0 && x < 30.0 => 8.0 + (x - 8.0) / 22.0 * 16.0,
        x if (30.0..56.0).contains(&x) => 24.0 + (x - 30.0) / 26.0 * 32.0,
        x => x,
    };
    let image = Image::from_fn(80, 80, |x, y| source.get(crooked(x as f32 + 0.5) as usize, y));
    let with =
        |filters: &str| Model::new(toml::from_str::<Spec>(&[BLOCK, FRONT, filters].concat()).unwrap(), |_| Ok(image.clone())).unwrap();
    let m = with("");
    assert!(right(&m, &remap(&m, None).textures, "front") < 0.95);
    // Going up the line, its right hand is to the right.
    let m = with("filters = [{ kind = \"stretch\", line = [[30, 80], [30, 0]], by = -6, reach = [22, 26] }]");
    let r = remap(&m, None);
    assert!(right(&m, &r.textures, "front") > 0.98, "{}", right(&m, &r.textures, "front"));
    // It is compared with the picture as the filter leaves it.
    let apart = Check::new(&m, &r, &m.pictures[0]).sum();
    assert!(apart.compared == 64 * 64 && apart.apart < 0.01, "{apart:?}");
    // The pixel is that of the file.
    let t = &r.textures[0];
    assert_eq!(t.px[t.texel(&m.faces[0], Vec2::new(0.255, 0.5))].pixel[0], 30, "where the line is drawn");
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

#[test]
fn a_drag_on_a_face_becomes_a_stretch_in_the_picture() {
    let m = model(&[BLOCK, ASLANT].concat(), None);
    let p = &m.pictures[0];
    for (face, from, to) in [(0, [0.5, 0.4], [0.56, 0.4]), (1, [0.5, 0.4], [0.5, 0.47]), (4, [0.3, 0.6], [0.25, 0.6])] {
        let (from, to) = (Vec2::from(from), Vec2::from(to));
        let s = drag(p, &m.faces, face, from, to).unwrap();
        let place = |on| p.place(&m.faces, face, on).unwrap().truncate();
        // The line moves square to itself, so it comes to lie where the drag ended, though not each of its points.
        let (_, right, _) = s.axes();
        assert!((s.forth(place(from)) - place(to)).dot(right).abs() < 0.2, "{face}: {s:?}");
        let text = format!("filters = [{}]", s.text());
        assert!(toml::from_str::<Spec>(&[BLOCK, ASLANT, &text].concat()).is_ok(), "{text}");
    }
    // On a long and narrow face as well it is the way in space that counts.
    let m = model(&[&BLOCK.replace("1.0, 1.0, 1.0", "4.0, 0.2, 1.0"), ASLANT].concat(), None);
    let s = drag(&m.pictures[0], &m.faces, 0, Vec2::new(2.0, 0.1), Vec2::new(2.1, 0.12)).unwrap();
    assert!(s.axes().0.y.abs() > 0.9, "a line that stands: {s:?}");
    let (m, p) = (model(&[BLOCK, ASLANT].concat(), None), p);
    assert!(drag(p, &m.faces, 0, Vec2::splat(0.5), Vec2::splat(0.5)).is_none());
}

#[test]
fn a_mirrored_copy_shows_the_mirror_image_on_the_other_side() {
    let projections = [
        r#"{ kind = "steps", sizes = [100, 65, 43], middle = [120, 60], eye = 1.8 }"#,
        r#"{ kind = "flat", pixels = 64, origin = [90, 150] }"#,
        r#"{ kind = "plane", at = [0.4, 1.3, 2], turn = 25, tilt = 30, roll = 10, pixels = 60 }"#,
        r#"{ kind = "linear", origin = [90, 150], x = [64, 32], y = [3, -80], z = [-60, 30] }"#,
        r#"{ kind = "camera", eye = [2.5, 2.0, 2.5], to = [0.1, 0.5, 0], focal = 300, middle = [90, 100] }"#,
        r#"{ kind = "level", from = 10, eye = [2.2, 1.5, 2.5], focal = 200, middle = [230, 40] }"#,
    ];
    for projection in projections {
        let text = format!(
            r#"{BLOCK}
            [[picture]]
            file = "a-200x200"
            turn = 20
            at = [-0.3, 0, -0.5]
            shows = ["front", "right"]
            projection = {projection}
            filters = [{{ kind = "crop", rect = [5, 5, 190, 190] }}, {{ kind = "stretch", line = [[0, 90], [200, 95]], by = 6, reach = [30, 30] }}]"#
        );
        let before = model(&text, None);

        let mut d = Document::new(&text).unwrap();
        assert_eq!(d.duplicate(0, Some((200.0, &before.faces))).unwrap(), 1);
        let m = Model::new(toml::from_str(&d.text()).unwrap(), |_| Ok(before.pictures[0].image.clone())).unwrap();
        let number = |n: &str| before.faces.iter().position(|f| f.name == n).unwrap();
        assert_eq!(m.pictures[1].shows, Some(vec![number("front"), number("left")]), "{}", d.text());
        for (face, other) in [("front", "front"), ("right", "left")] {
            for on in [[0.2, 0.3], [0.7, 0.55], [0.9, 0.9]].map(Vec2::from) {
                // The same pixel of the file, for a point and for its mirror image.
                let from = |k: usize, face: &str, on: Vec2| {
                    let n = number(face);
                    m.pictures[k].back(n, m.pictures[k].place(&m.faces, n, on).unwrap().truncate())
                };
                let (a, b) = (from(0, face, on), from(1, other, Vec2::new(1.0 - on.x, on.y)));
                assert!(a.distance(b) < 0.02, "{projection}, {face}: {a} {b}");
            }
        }
    }
}

/// Three posts of one colour each with dark gaps between, the further ones ending higher up, before nothing.
fn posts() -> Image {
    Image::from_fn(60, 60, |x, y| match x {
        x if x >= 48 || y < 10 || y >= 55 - x / 16 * 10 => [0; 4],
        x if x % 16 == 15 => [2, 2, 2, 255],
        x => [100 + (x / 16 * 50) as u8, 100, 100, 255],
    })
}

const SHEETS: &str = r#"
    [[part]]
    name = "row"
    shape = { kind = "sheets", size = [2, 1.5], depths = [0.5, 1, 1.5] }
    [[picture]]
    file = "posts"
    projection = { kind = "steps", sizes = [50], factor = 0.7, middle = [30, 10], eye = 1 }
"#;

#[test]
fn a_picture_goes_through_all_sheets_and_a_cut_ends_each() {
    let load = |text: &str| Model::new(toml::from_str(text).unwrap(), |_| Ok(posts())).unwrap();
    let m = load(SHEETS);
    let r = remap(&m, None);
    let colors = |t: &Texture| -> Vec<u8> {
        let mut c: Vec<u8> = t.px.iter().filter(|t| t.color[3] > 0 && t.color[0] > 10).map(|t| t.color[0]).collect();
        c.sort_unstable();
        c.dedup();
        c
    };
    assert!(r.textures.iter().all(|t| colors(t) == [100, 150, 200]), "each has all of it, as if the others were not there");

    let made = propose(&m.pictures[0], &m.faces, &[0, 1, 2], false).unwrap();
    let names: Vec<String> = m.faces.iter().map(|f| f.name.clone()).collect();
    let mut d = Document::new(SHEETS).unwrap();
    for f in made.filters(&names) {
        d.add_filter(0, &f).unwrap();
    }
    let depths = made.depths(&[0.5, 1.0, 1.5]);
    for (i, &v) in depths.iter().enumerate() {
        d.set_number(&impure::path!["part", 0, "shape", "depths", i], v.into()).unwrap();
    }
    let m = load(&d.text());
    let r = remap(&m, None);
    let on: Vec<Vec<u8>> = r.textures.iter().map(colors).collect();
    assert_eq!(on, [vec![100], vec![100, 150], vec![100, 150, 200]], "each has its own and all that stands before it");
    // The feet are on lines 55, 45 and 35, and the ground is drawn there at these depths.
    for (d, line) in depths.iter().zip([55.0f32, 45.0, 35.0]) {
        assert!((10.0 + 50.0 * 0.7f32.powf(*d) - line).abs() < 0.1, "{depths:?}");
    }
    // From its own place the stack looks like the picture.
    let c = Check::new(&m, &r, &m.pictures[0]).sum();
    assert!(c.apart == 0.0 && c.extra == 0 && c.missing + c.bare < 40, "{c:?}");
}

#[test]
fn a_solid_thing_hides_from_sheets_what_is_behind_it() {
    let post = "[[part]]\nname = \"post\"\nat = [0, 0, 0.2]\nshape = { kind = \"block\", size = [0.3, 2, 0.2] }";
    let m = Model::new(toml::from_str(&[SHEETS, post].concat()).unwrap(), |_| Ok(Image::new(60, 60, [50, 60, 70, 255]))).unwrap();
    let r = remap(&m, None);
    let there = |face: &str, x: f32| {
        let n = m.faces.iter().position(|f| f.name == face).unwrap();
        r.textures[n].px[r.textures[n].texel(&m.faces[n], Vec2::new(m.faces[n].size.x / 2.0 + x, m.faces[n].size.y - 0.5))].color[3] > 0
    };
    assert!(!there("row.1", 0.0) && !there("row.3", 0.0) && there("row.1", 0.4) && there("post.front", 0.0));
}

#[test]
fn no_pixel_is_lost_on_a_long_face_in_perspective() {
    let look = r#"
        [[picture]]
        file = "p"
        projection = { kind = "steps", sizes = [160, 100], factor = 0.645, middle = [160, 80], eye = 0.5 }"#;
    // Every pixel is another one.
    let load = |shape: &str| {
        let image = Image::from_fn(320, 200, |x, y| [x as u8, y as u8, (x / 256) as u8, 255]);
        Model::new(toml::from_str(&[shape, look].concat()).unwrap(), |_| Ok(image.clone())).unwrap()
    };
    let wall = "[[part]]\nat = [-0.7, 0.4, -1.5]\nshape = { kind = \"plane\", size = [4, 0.8], facing = \"right\" }";
    let floor = "[[part]]\nat = [0, 0, -1.5]\nshape = { kind = \"plane\", size = [1, 4], facing = \"up\" }";
    for shape in [wall, floor] {
        let m = load(shape);
        let t = &remap(&m, None).textures[0];
        assert!(lost(&m, t, 0)[0] < 0.005, "{} x {}: {:?}", t.w, t.h, lost(&m, t, 0));
        assert!(t.w * t.h < 8 * 10_000, "but not at any price: {} x {}", t.w, t.h);
        // Coarser if one asks for it, and then it says so.
        let m = load(&format!("density = 60\n{shape}"));
        assert!(lost(&m, &remap(&m, None).textures[0], 0)[0] > 0.2);
    }
}

#[test]
fn of_a_sheet_only_what_is_on_it_is_written() {
    let trimmed = SHEETS.to_string() + "filters = [{ kind = \"trim\", line = [[15, 60], [15, 0]], faces = [\"row.1\"] }]";
    let m = Model::new(toml::from_str(&trimmed).unwrap(), |_| Ok(posts())).unwrap();
    let r = remap(&m, None);
    let m = alone(m);
    let baked = bake(&m).unwrap();
    let written = baked.pictures.iter().find(|p| p.0.ends_with("/row.1.png")).unwrap().1.clone();
    let m = &m.models[0];
    let (f, t) = (&m.faces[0], &r.textures[0]);
    let [x, y, w, h] = part(f, t);
    assert!((written.w, written.h) == (w, h) && w * h < t.w * t.h / 3, "{w} x {h} of {} x {}", t.w, t.h);
    let all = t.px.iter().filter(|p| p.color[3] > 0).count();
    assert_eq!(written.px.iter().filter(|c| c[3] > 0).count(), all, "nothing on it is cut off");
    assert!(written.px.iter().all(|c| c[0] > 0), "and what is see-through has a colour");
    // Edited as it was written, it is a patch for the whole.
    let mut edited = written.clone();
    let i = (0..edited.px.len()).find(|&i| edited.px[i][3] > 0).unwrap();
    edited.px[i] = [1, 2, 3, 255];
    let p = patch(t, &whole(f, t, edited)).unwrap();
    let changed: Vec<usize> = (0..p.px.len()).filter(|&i| p.px[i][3] > 0).collect();
    assert_eq!(changed, [(y + i / w) * t.w + x + i % w]);
}

#[test]
fn weight_goes_from_filling_gaps_to_taking_all() {
    // Two pictures of the front from the same place: a coarse one of all of it, and a fine one of its left half.
    let text = |weight: &str| {
        format!(
            "{BLOCK}{}filters = [{{ kind = \"crop\", rect = [0, 0, 40, 80] }}]\n
            [[picture]]\nfile = \"coarse-40x40\"\nprojection = {{ kind = \"flat\", pixels = 32, origin = [20, 36] }}\nweight = {weight}\n",
            FRONT
        )
    };
    let used = |weight: &str| -> Vec<f32> {
        let m = model(&text(weight), None);
        remap(&m, None).textures[0].scores.iter().map(|s| s.used).collect()
    };
    let near = |a: Vec<f32>, b: [f32; 2]| assert!((a[0] - b[0]).abs() < 0.02 && (a[1] - b[1]).abs() < 0.02, "{a:?} and not {b:?}");
    near(used("1"), [0.5, 0.5]);
    near(used("0"), [0.5, 0.5]);
    near(used("9999"), [0.0, 1.0]);
    assert!(Model::new(toml::from_str(&text("-1")).unwrap(), |_| Ok(Image::new(40, 40, [0; 4]))).is_err());
}

#[test]
fn a_made_picture_fills_what_nobody_shows_and_is_known_as_made() {
    let half = FRONT.to_string() + "filters = [{ kind = \"crop\", rect = [0, 0, 40, 80] }]\n";
    let made = |more: &str| {
        format!(
            "{BLOCK}{half}[[picture]]\nname = \"dark\"\nweight = 0\nshows = [\"front\"]\nprojection = {{ kind = \"face\" }}\n
            make = {{ kind = \"gradient\", from = [200, 0, 0], to = [0, 0, 200], size = [2, 8], steps = 4 }}\n{more}"
        )
    };
    let real = model(&[BLOCK, &half].concat(), None).pictures[0].image.clone();
    let load = |text: &str| Model::new(toml::from_str(text).unwrap(), |_| Ok(real.clone())).unwrap();
    let m = load(&made(""));
    let t = &remap(&m, None).textures[0];
    assert_eq!((t.w, t.h), (64, 64), "it does not say how fine the rest is");
    let at = |t: &Texture, x: usize, y: usize| (t.px[y * t.w + x].source, t.px[y * t.w + x].color);
    assert_eq!(at(t, 10, 5).0, Source::Picture(0));
    assert_eq!(at(t, 50, 2), (Source::Picture(1), [200, 0, 0, 255]), "the first of four bands");
    assert_eq!(at(t, 50, 60), (Source::Picture(1), [0, 0, 200, 255]), "the last one");
    assert_eq!(at(t, 50, 20).1, [133, 0, 67, 255]);
    assert!(m.pictures[1].file.is_none() && t.share(|t| t.source == Source::Open) == 0.0);
    // Turned a quarter against the clock its upper edge is on the left.
    let m = load(&made("turn = 90"));
    let t = &remap(&m, None).textures[0];
    assert_eq!((at(t, 34, 2).1, at(t, 63, 60).1), ([67, 0, 133, 255], [0, 0, 200, 255]));
}

#[test]
fn a_face_may_be_the_same_as_another() {
    let same = |of: &str| [BLOCK, FRONT, ASLANT, "[[face]]\nname = \"back\"\nsame = \"", of, "\"\n"].concat();
    let m = model(&same("front"), None);
    let r = remap(&m, None);
    let (front, back) = (texture(&m, &r.textures, "front"), texture(&m, &r.textures, "back"));
    assert!(back.same == Some(0) && back.image() == front.image());
    let baked = bake(&alone(m)).unwrap();
    assert!(
        baked.text.contains("shows = [\"front\", \"back\"]") && !baked.pictures.iter().any(|p| p.0.ends_with("back.png")),
        "{}",
        baked.text
    );
    // Also if the one that has it comes later.
    let later =
        [BLOCK, FRONT, ASLANT, "[[face]]\nname = \"front\"\nsame = \"back\"\n[[face]]\nname = \"left\"\nsame = \"right\"\n"].concat();
    for text in [same("front"), later] {
        let baked = bake(&alone(model(&text, None))).unwrap();
        let again = bake(&baked.load().unwrap()).unwrap();
        assert!(again.text == baked.text && again.pictures == baked.pictures, "{}", again.text);
    }
    let tall = same("front").replace("1.0, 1.0, 1.0", "1.0, 0.5, 1.0").replace("same = \"front\"", "same = \"top\"");
    assert!(Model::new(toml::from_str(&tall).unwrap(), |_| Ok(Image::new(9, 9, [0; 4]))).is_err(), "not as large");
}

#[test]
fn a_bent_face_of_ones_own_is_one_sheet() {
    let lid = r#"
        [[part]]
        shape = { kind = "faces", faces = [{ name = "lid", line = [[-1, 0, 0.5], [-1, 0.4, 0.3], [-1, 0.4, -0.3], [-1, 0, -0.5]], across = [2, 0, 0] }] }
        [[picture]]
        file = "above-200x100"
        projection = { kind = "flat", pixels = 80, origin = [100, 50], from = "above" }"#;
    let m = model(lid, None);
    let t = &remap(&m, None).textures[0];
    assert!(m.faces.len() == 1 && !m.faces[0].is_flat());
    assert!(t.share(|t| matches!(t.source, Source::Picture(_))) > 0.97, "it looks up everywhere");
}

#[test]
fn a_gradient_may_change_unevenly() {
    let gray = |curve: &str| {
        let filter = format!("filters = [{{ kind = \"gradient\", from = [0, 0], to = [0, 80], gain = [1, 2], curve = {curve} }}]");
        let m = Model::new(toml::from_str(&[BLOCK, FRONT, &filter].concat()).unwrap(), |_| Ok(Image::new(80, 80, [100, 100, 100, 255])))
            .unwrap();
        m.pictures[0].look(None, Vec2::new(5.0, 40.0)).unwrap().1[0]
    };
    assert_eq!((gray("1"), gray("2"), gray("0.5")), (150, 125, 171));
}

/// The anchors of a picture, as somebody would click them: places on faces, and to a tenth of a pixel where they are drawn.
fn clicked(m: &Model, places: &[(&str, [f32; 2])]) -> String {
    let one = |(face, on): &(&str, [f32; 2])| {
        let n = m.faces.iter().position(|f| f.name == *face).unwrap();
        let at = m.pictures[0].place(&m.faces, n, Vec2::from(*on) * m.faces[n].size).unwrap();
        format!("{{ face = {face:?}, on = [{}, {}], at = [{:.1}, {:.1}] }}", on[0], on[1], at.x, at.y)
    };
    format!("anchors = [{}]", places.iter().map(one).collect::<Vec<_>>().join(", "))
}

const CORNERS: [(&str, [f32; 2]); 7] = [
    ("front", [0.0, 0.0]),
    ("front", [1.0, 0.0]),
    ("front", [0.0, 1.0]),
    ("front", [1.0, 1.0]),
    ("right", [1.0, 0.0]),
    ("right", [1.0, 1.0]),
    ("top", [0.0, 0.0]),
];

#[test]
fn anchors_tell_where_a_picture_was_drawn_from() {
    let look = |at: &str| {
        format!(
            "{BLOCK}[[picture]]\nfile = \"p-300x300\"\n{at}
            projection = {{ kind = \"steps\", sizes = [100, 65, 43], middle = [240, 60], eye = 1.8 }}\n"
        )
    };
    let anchors = clicked(&model(&look("at = [-1.5, 0, -0.5]"), None), &CORNERS);
    // Nobody has said where it stands.
    let table: toml::Table = toml::from_str(&(look("") + &anchors)).unwrap();
    let knobs: Vec<_> = groups(&table, 0).into_iter().filter(|g| g.usual).flat_map(|g| g.knobs).collect();
    assert_eq!(knobs.len(), 3, "only where it stands: the law is known");
    let found = fit(&table, 0, &knobs, [300, 300]).unwrap();
    assert!(found.before > 20.0 && found.after < 0.1, "{} {}", found.before, found.after);
    for (v, right) in found.values.iter().zip([-1.5, 0.0, -0.5]) {
        assert!((v - right).abs() < 3e-3, "{:?}", found.values);
    }
    let mut d = Document::new(&(look("") + &anchors)).unwrap();
    d.put_fit(0, &knobs, &found.values).unwrap();
    let m = Model::new(toml::from_str(&d.text()).unwrap(), |_| Ok(Image::new(300, 300, [0; 4]))).unwrap();
    assert!(m.pictures[0].ends(&m.faces).into_iter().flatten().all(|(a, b)| a[0].distance(b[0]) < 0.2));
}

#[test]
fn each_piece_of_a_line_tells_how_far_it_is_beside_its_own() {
    // The front is drawn from 8 to 72; along the upper edge and down the right one, clicked where one likes on them.
    let text = |more: &str| {
        let front = FRONT.replace("origin = [40, 72]", "origin = [43, 70]");
        assert_ne!(front, FRONT, "{FRONT}");
        format!(
            "{BLOCK}{front}anchors = [{more}{{ face = \"front\", on = [[0, 0], [1, 0], [1, 1]], at = [[14, 8], [72, 8], [72, 60]] }}]\n"
        )
    };
    let table: toml::Table = toml::from_str(&text("")).unwrap();
    let knobs: Vec<_> = groups(&table, 0).into_iter().filter(|g| g.name == "origin").flat_map(|g| g.knobs).collect();
    let found = fit(&table, 0, &knobs, [80, 80]).unwrap();
    assert_eq!((found.measured, found.anchors.len()), (4, 1));
    assert!(found.after < 0.01 && (found.values[0] - 40.0).abs() < 0.01 && (found.values[1] - 72.0).abs() < 0.01, "{:?}", found.values);
    // Each anchor has its own, however many numbers it takes.
    let table: toml::Table = toml::from_str(&text("{ face = \"front\", on = [0, 1], at = [8, 72] }, ")).unwrap();
    assert_eq!(fit(&table, 0, &knobs, [80, 80]).unwrap().anchors.len(), 2);

    // As many places on both sides, and two at least.
    for wrong in ["on = [[0, 0], [1, 0]], at = [[8, 8], [72, 8], [72, 72]]", "on = [[0, 0]], at = [[8, 8]]", "on = [0, 0], at = [[8, 8]]"] {
        let text = format!("{BLOCK}{FRONT}anchors = [{{ face = \"front\", {wrong} }}]\n");
        assert!(Model::new(toml::from_str(&text).unwrap(), |_| Ok(Image::new(80, 80, [0; 4]))).is_err(), "{wrong}");
    }
}

#[test]
fn anchors_tell_how_a_floating_picture_was_turned_even_if_one_is_wrong() {
    let look = |plane: &str| format!("{BLOCK}[[picture]]\nfile = \"p-200x200\"\nprojection = {{ kind = \"plane\", {plane} }}\n");
    let right = model(&look("at = [1.2, 1.7, 1.6], pixels = 100, turn = 37, tilt = 32, roll = 5"), None);
    let run = |anchors: &str| {
        let table: toml::Table =
            toml::from_str(&(look("at = [0, 0.5, 2], pixels = 80, turn = 10, tilt = 10, roll = 0") + anchors)).unwrap();
        let usual: Vec<_> = groups(&table, 0).into_iter().filter(|g| g.usual).collect();
        let names: Vec<String> = usual.iter().flat_map(|g| g.knobs.iter().map(|_| g.name.clone())).collect();
        let knobs: Vec<_> = usual.into_iter().flat_map(|g| g.knobs).collect();
        (names, fit(&table, 0, &knobs, [200, 200]).unwrap())
    };
    let near = |anchors: &str, most: f64| {
        let (names, found) = run(anchors);
        for (name, right) in [("turn", 37.0), ("tilt", 32.0), ("roll", 5.0), ("pixels", 100.0)] {
            let v = found.values[names.iter().position(|n| n == name).unwrap()];
            assert!((v - right).abs() < most, "{name} {v}");
        }
        found
    };
    let anchors = clicked(&right, &CORNERS);
    near(&anchors, 0.2);
    // One of the clicks went 30 pixels wide. The others are right, and it is known which one was wrong.
    let at = anchors.find("at = [").unwrap() + 6;
    let end = at + anchors[at..].find(',').unwrap();
    let wrong = format!("{}{}{}", &anchors[..at], anchors[at..end].parse::<f32>().unwrap() + 30.0, &anchors[end..]);
    let found = near(&wrong, 1.0);
    assert!(found.anchors[0] > 25.0 && found.anchors[1..].iter().all(|&l| l < 1.0), "{:?}", found.anchors);

    // From one flat side nobody can tell, so it is not asked for.
    let (names, _) = run(&clicked(&right, &CORNERS[..4]));
    assert!(!names.contains(&"turn".to_string()) && names.contains(&"pixels".to_string()), "{names:?}");
}

#[test]
fn anchors_find_a_camera_and_the_height_of_a_shape() {
    let look = |high: &str, camera: &str| {
        let block = BLOCK.replace("1.0, 1.0, 1.0", &format!("1.0, {high}, 1.0"));
        format!("{block}[[picture]]\nfile = \"p-300x300\"\nprojection = {{ kind = \"camera\", middle = [150, 150], {camera} }}\n")
    };
    let anchors = clicked(&model(&look("1.0", "eye = [2.4, 1.9, 2.6], to = [0.1, 0.4, 0], focal = 400"), None), &CORNERS);
    let run = |high: &str, camera: &str, more: &[&str]| {
        let table: toml::Table = toml::from_str(&(look(high, camera) + &anchors)).unwrap();
        let knobs: Vec<_> = groups(&table, 0).into_iter().filter(|g| more.contains(&g.name.as_str())).flat_map(|g| g.knobs).collect();
        fit(&table, 0, &knobs, [300, 300]).unwrap()
    };
    // From a place somewhere to the right, above and in front.
    let camera = run("1.0", "eye = [2, 2, 3], to = [0, 0.5, 0], focal = 300", &["eye", "to", "focal"]);
    assert!(camera.after < 0.15, "{:?} {}", camera.values, camera.after);
    let shape = run("0.6", "eye = [2.4, 1.9, 2.6], to = [0.1, 0.4, 0], focal = 400", &["size"]);
    assert!((shape.values[1] - 1.0).abs() < 5e-3 && shape.after < 0.1, "{:?}", shape.values);
}

#[test]
fn what_is_anchored_is_brought_together() {
    // One line of the front lies 5 pixels too low in the picture, one point 4 too far to the right.
    let text = FRONT.to_string()
        + r#"anchors = [
            { face = "front", on = [[0, 0.5], [1, 0.5]], at = [[8, 45], [72, 45]] },
            { face = "front", on = [0.25, 0.9], at = [28, 65.6] },
            { face = "front", on = [0.9, 0.1], at = [65.6, 14.4] },
        ]
        filters = [{ kind = "anchors", reach = 12 }]"#;
    let image = Image::from_fn(80, 80, |x, y| [x as u8, y as u8, 50, 255]);
    let m = Model::new(toml::from_str(&[BLOCK, &text].concat()).unwrap(), |_| Ok(image.clone())).unwrap();
    let t = &remap(&m, None).textures[0];
    let from = |x: f32, y: f32| t.px[t.texel(&m.faces[0], Vec2::new(x, y))].pixel;
    let near = |a: [usize; 2], b: [f32; 2]| (a[0] as f32 + 0.5 - b[0]).abs() <= 1.0 && (a[1] as f32 + 0.5 - b[1]).abs() <= 1.0;
    assert!(near(from(0.3, 0.5), [27.2, 45.0]) && near(from(0.8, 0.5), [59.2, 45.0]), "all along the line: {:?}", from(0.3, 0.5));
    assert!(near(from(0.25, 0.9), [28.0, 65.6]) && near(from(0.9, 0.1), [65.6, 14.4]));
    // How far they are apart is said without that help.
    let ends = m.pictures[0].ends(&m.faces);
    let (drawn, model) = ends[1].clone().unwrap();
    assert!((apart(&drawn, &model)[0] - Vec2::new(-4.0, 0.0)).length() < 0.01);

    // A mirrored copy brings the same places of the file to the other side.
    let mut d = Document::new(&[BLOCK, &text].concat()).unwrap();
    d.duplicate(0, Some((80.0, &m.faces))).unwrap();
    let both = Model::new(toml::from_str(&d.text()).unwrap(), |_| Ok(image.clone())).unwrap();
    let back = |k: usize, x: f32| both.pictures[k].back(0, both.pictures[k].place(&both.faces, 0, Vec2::new(x, 0.5)).unwrap().truncate());
    assert!(back(0, 0.3).distance(back(1, 0.7)) < 0.05, "{} {}", back(0, 0.3), back(1, 0.7));
}

#[test]
fn a_floating_plane_draws_on_whatever_is_before_it() {
    let look =
        |plane: &str| format!("{BLOCK}[[picture]]\nfile = \"p-200x200\"\nprojection = {{ kind = \"plane\", pixels = 100, {plane} }}\n");
    let seen = |plane: &str| -> Vec<String> {
        let m = model(&look(plane), None);
        let r = remap(&m, None);
        let there = m.faces.iter().zip(&r.textures).filter(|(_, t)| t.share(|t| t.source != Source::Open) > 0.9);
        there.map(|(f, _)| f.name.clone()).inspect(|f| assert!(right(&m, &r.textures, f) > 0.85, "{plane}, {f}")).collect()
    };
    assert_eq!(seen("at = [0, 0.5, 2]"), ["front"]);
    assert_eq!(seen("at = [2, 0.5, 0], turn = 90"), ["right"]);
    assert_eq!(seen("at = [0, 3, 0], tilt = 90"), ["top"]);
    assert_eq!(seen("at = [0, -2, 0], tilt = -90"), ["bottom"]);
    // Aslant it falls on three at once, and nobody had to say on which.
    assert_eq!(seen("at = [1.2, 1.7, 1.6], turn = 37, tilt = 32, roll = 15"), ["front", "right", "top"]);
    // One that stands within the block leaves out what is behind it.
    assert_eq!(seen("at = [0, 0.5, 0]"), [""; 0]);

    // Its middle is where it says, and right in the picture is right for who stands there.
    let m = model(&look("at = [2, 0.5, 0], turn = 90"), None);
    let at = |face: usize, on: [f32; 2]| m.pictures[0].place(&m.faces, face, on.into()).unwrap().truncate();
    assert!(at(1, [0.5, 0.5]).distance(Vec2::new(100.0, 100.0)) < 1e-3 && at(1, [1.0, 0.0]).distance(Vec2::new(150.0, 50.0)) < 1e-3);
}

#[test]
fn what_one_looks_at_has_the_numbers_of_the_file() {
    let text = format!("{BLOCK}{FRONT}anchors = [{{ face = \"front\", on = [0, 0], at = [20.5, 30.5] }}]\n");
    let image = Image::from_fn(80, 80, |x, y| [x as u8 * 3, y as u8 * 3, 50, 255]);
    let m = Model::new(toml::from_str(&text).unwrap(), |_| Ok(image.clone())).unwrap();
    let part = Some([20.0, 30.0, 40.0, 45.0]);
    let plain = look::picture(&m, 0, Look { part, plain: true, frame: 0 });
    // 40 to a pixel, and the numbers left and above.
    assert_eq!((plain.w, plain.h), (20 * 40 + 44, 15 * 40 + 44));
    let middle = |x: usize, y: usize| plain.get(44 + (x - 20) * 40 + 11, 44 + (y - 30) * 40 + 11);
    assert_eq!((middle(20, 30), middle(33, 41)), ([60, 90, 50, 255], [99, 123, 50, 255]));
    // The anchor is a ring around its place.
    let drawn = look::picture(&m, 0, Look { part, plain: false, frame: 0 });
    assert_ne!(drawn.get(44 + 20 + 5, 44 + 20), plain.get(44 + 20 + 5, 44 + 20));
    assert_eq!(drawn.get(44 + 13 * 40 + 11, 44 + 11 * 40 + 11), [99, 123, 50, 255]);
    // And where a corner of the front is taken from: it was tied to that place, but nothing bends it yet.
    assert!(look::taken(&m, 0, 0, Vec2::ZERO).unwrap().distance(Vec2::new(8.0, 8.0)) < 1e-3);
    let r = remap(&m, None);
    let front = look::model(&m, &r, 0.0, 0.0, true).unwrap();
    assert!(front.get(front.w / 2, front.h / 2)[2] == 50 && front.get(2, 2)[2] != 50);
    look::face(&m, &r, 0, Some(0), Look::default());
}

#[test]
fn a_judge_knows_a_face_that_is_elsewhere_and_a_fold() {
    let judge = |anchors: &str| {
        let text = format!("{BLOCK}{FRONT}filters = [{{ kind = \"anchors\" }}]\nanchors = [{anchors}]\n");
        let image =
            Image::from_fn(80, 80, |x, y| [x as u8, y as u8, 50, if (8..72).contains(&x) && (8..72).contains(&y) { 255 } else { 0 }]);
        let m = Model::new(toml::from_str(&text).unwrap(), |_| Ok(image.clone())).unwrap();
        judge::pictures(&m, &remap(&m, None)).remove(0)
    };
    let all = "{ face = \"front\", on = [[0, 0], [1, 0], [1, 1]], at = [[8, 8], [72, 8], [72, 72]] }";
    let right = judge(all);
    assert!(right.anchors[0].unwrap() < 0.01 && right.faces[0].2 == 4 && right.folded == 0.0 && right.missing + right.extra < 0.01);
    // Two places that are side by side on the model, and the other way round in the picture.
    let wrong = judge(&format!(
        "{all}, {{ face = \"front\", on = [0.45, 0.5], at = [50, 40] }}, {{ face = \"front\", on = [0.55, 0.5], at = [30, 40] }}"
    ));
    assert!(wrong.folded > 0.02 && wrong.anchors[1].unwrap() > 10.0, "{}", wrong.folded);
    assert!(wrong.turned.is_empty() && right.turned.is_empty());
}

#[test]
fn a_line_clicked_the_other_way_round_is_known_and_turned() {
    let load = |t: &str| read(t, &Image::new(80, 80, [90, 90, 90, 255])).unwrap();
    // Three that are level on the front, the one in the middle from right to left in the picture.
    let line = |y: f32, at: &str| format!("{{ face = \"front\", on = [[0, {y}], [1, {y}]], at = {at} }}");
    let all = [line(0.0, "[[8, 8], [72, 8]]"), line(0.5, "[[72, 40], [8, 40]]"), line(1.0, "[[8, 72], [72, 72]]")];
    let text = format!("{BLOCK}{FRONT}filters = [{{ kind = \"anchors\" }}]\nanchors = [{}]\n", all.join(", "));
    let verdict = |m: &Model| judge::pictures(m, &remap(m, None)).remove(0);
    let v = verdict(&load(&text));
    assert!(v.anchors.iter().all(|a| a.unwrap() < 0.01), "no distance tells it");
    assert!(v.turned == [1] && v.folded > 0.1, "{:?} {}", v.turned, v.folded);
    let mut d = Document::new(&text).unwrap();
    d.turn_anchor(0, 1).unwrap();
    let v = verdict(&load(&d.text()));
    assert!(v.turned.is_empty() && v.folded == 0.0, "{}", d.text());
    // If all are, the picture is wrong and not each of them.
    d.turn_anchor(0, 0).unwrap();
    d.turn_anchor(0, 1).unwrap();
    d.turn_anchor(0, 2).unwrap();
    assert!(verdict(&load(&d.text())).turned.is_empty());
    // Seen in a few places only it is still seen.
    let m = load(&text);
    let hits = hits(&m.faces, &m.pictures[0].view, 80, 80, 1);
    let few = judge::folds(&m, 0, &hits, 500);
    assert!((few.share - judge::folds(&m, 0, &hits, usize::MAX).share).abs() < 0.05 && few.most.unwrap().1.contains(&1));
}

#[test]
fn the_kind_of_projection_is_told_by_the_anchors() {
    let look = |p: &str| format!("{BLOCK}[[picture]]\nfile = \"p-200x200\"\nprojection = {{ {p} }}\n");
    let begin = look("kind = \"plane\", at = [0, 0.5, 2], pixels = 80, turn = 10, tilt = 10, roll = 0");
    let best = |drawn: &str| {
        let anchors = clicked(&model(&look(drawn), None), &CORNERS);
        fit::kinds(&toml::from_str(&(begin.clone() + &anchors)).unwrap(), 0, [200, 200]).unwrap()
    };
    let error = |k: &[fit::Kind], name: &str| k.iter().find(|k| k.name == name).unwrap().after;
    // From the front, but aside and above, so that the picture is cut out far from where the lines meet.
    let level = best("kind = \"camera\", eye = [0.9, 1.5, 3], to = [0.9, 1.5, -1000], focal = 300, middle = [190, -20]");
    assert!(error(&level, "level camera") < 0.1 && error(&level, "plane") > 1.0, "{}", error(&level, "plane"));
    assert!(level[0].projection.contains("\"level\"") && level[0].projection.contains("from = 0"), "{}", level[0].projection);
    // It is taken by itself only if it is clearly better, and never from one flat side.
    let table = |drawn: &str, places: &[(&str, [f32; 2])]| -> toml::Table {
        toml::from_str(&(begin.clone() + &clicked(&model(&look(drawn), None), places))).unwrap()
    };
    let drawn = "kind = \"camera\", eye = [0.9, 1.5, 3], to = [0.9, 1.5, -1000], focal = 300, middle = [190, -20]";
    let all = table(drawn, &CORNERS);
    let found = fit::another_kind(&all, 0, [200, 200], error(&level, "plane")).unwrap();
    assert!(found.name == "level camera" && fit::another_kind(&all, 0, [200, 200], found.after).is_none());
    assert!(fit::another_kind(&table(drawn, &CORNERS[..4]), 0, [200, 200], 5.0).is_none());
    // Unless that side is drawn as nothing without perspective can be: a tile that is narrower at its far edge.
    let tile = |far: f32| -> toml::Table {
        let (l, r) = (84.0 - far / 2.0, 84.0 + far / 2.0);
        toml::from_str(&format!(
            "[[part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"up\" }}\n[[picture]]\nfile = \"p\"\n\
             projection = {{ kind = \"plane\", at = [0, 0.13, 0.99], tilt = 7.5, pixels = 168 }}\n\
             anchors = [{{ face = \"top\", on = [[0, 1], [1, 1], [1, 0], [0, 0], [0, 1]], at = [[0, 22], [168, 22], [{r}, 0], [{l}, 0], [0, 22]] }}]"
        ))
        .unwrap()
    };
    assert_eq!(fit::another_kind(&tile(102.0), 0, [168, 22], 5.0).map(|k| k.name), Some("level camera"));
    assert!(fit::unparallel(&tile(168.0), 0).unwrap() < 0.01 && fit::another_kind(&tile(168.0), 0, [168, 22], 5.0).is_none());
    // Fitted again it goes on looking level.
    let mut t: toml::Table = all.clone();
    let new: toml::Table = toml::from_str(&format!("p = {}", found.projection)).unwrap();
    t["picture"][0].as_table_mut().unwrap().insert("projection".into(), new["p"].clone());
    let usual: Vec<String> = groups(&t, 0).into_iter().filter(|g| g.usual).map(|g| g.name).collect();
    assert!(usual.contains(&"middle".to_string()) && !usual.contains(&"from".to_string()), "{usual:?}");
    let plane = best("kind = \"plane\", at = [1.2, 1.7, 1.6], pixels = 100, turn = 25, tilt = 20, roll = 0");
    assert!(error(&plane, "plane") < 0.1 && error(&plane, "level camera") > 1.0);
}

#[test]
fn a_pixel_and_its_place_on_a_face_find_each_other() {
    let m = model(&format!("{BLOCK}{FRONT}"), None);
    let (face, on) = look::laid(&m, 0, Vec2::new(24.0, 56.0)).unwrap();
    assert!(face == 0 && on.distance(Vec2::new(0.25, 0.75)) < 0.01, "{on}");
    assert!(look::taken(&m, 0, 0, on * m.faces[0].size).unwrap().distance(Vec2::new(24.0, 56.0)) < 0.5);
    assert!(look::laid(&m, 0, Vec2::new(2.0, 2.0)).is_none());
}

#[test]
fn what_is_tied_to_a_lid_is_mirrored_across_it() {
    // Bent from front to back, so that left and right are up and down on its texture.
    let text = r#"
        [[part]]
        shape = { kind = "faces", faces = [
            { name = "lid", line = [[-0.5, 1, 0.5], [-0.5, 1.4, 0], [-0.5, 1, -0.5]], across = [1, 0, 0] },
            { name = "right", corners = [[0.5, 0, 0.5], [0.5, 0, -0.5], [0.5, 1, -0.5], [0.5, 1, 0.5]] },
            { name = "left", corners = [[-0.5, 0, -0.5], [-0.5, 0, 0.5], [-0.5, 1, 0.5], [-0.5, 1, -0.5]] },
        ] }
        [[picture]]
        file = "p-100x100"
        shows = ["right"]
        projection = { kind = "camera", eye = [4, 1, 0.2], to = [0, 0.7, 0], focal = 250, middle = [50, 50] }
        anchors = [
            { face = "lid", on = [0.25, 1], at = [30, 20] },
            { face = "right", on = [[0, 0], [0.75, 0.5]], at = [[20, 30], [70, 50]] },
        ]"#;
    let mut d = Document::new(text).unwrap();
    let load = |t: &str| Model::new(toml::from_str(t).unwrap(), |_| Ok(Image::new(100, 100, [9; 4]))).unwrap();
    let faces = load(text).faces;
    d.duplicate(0, Some((100.0, &faces))).unwrap();
    let m = load(&d.text());
    assert_eq!(m.pictures[1].shows, Some(vec![2]));
    let place = |l: &impure::model::Anchor, i: usize| faces[l.face].at(l.on[i]);
    for (a, b) in m.pictures[0].anchors.iter().zip(&m.pictures[1].anchors) {
        for i in 0..a.on.len() {
            let (a, b) = (place(a, i), place(b, i));
            assert!((a.x + b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs() < 1e-3, "{a} {b}");
        }
    }
    // So they are as far apart on both sides.
    let far = |k: usize| {
        m.pictures[k].ends(&m.faces).into_iter().flatten().flat_map(|(a, b)| apart(&a, &b)).map(|v| v.length()).collect::<Vec<_>>()
    };
    assert!(far(0).iter().zip(far(1)).all(|(a, b)| (a - b).abs() < 0.05), "{:?} {:?}", far(0), far(1));
}

#[test]
fn a_figure_with_a_picture_from_each_of_eight_sides() {
    // One upright plane, eight times in the same place. Five were drawn, the other three are those turned over.
    let (mut text, mut models) = (String::new(), String::new());
    for k in 0..8 {
        let (of, at) = (if k > 4 { 8 - k } else { k }, k * 45);
        let (from, to) = (at as f32 - 22.5, at as f32 + 22.5);
        text += &format!("[[show]]\nmodel = \"p{of}\"\nturn = {at}\nmirror = {}\naround = [{from}, {to}]\n", k > 4);
        if k <= 4 {
            models += &format!(
                "[[model]]\nname = \"p{k}\"\n[[model.part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"front\" }}\n
                 [[model.picture]]\nfile = \"p{k}.png\"\nprojection = {{ kind = \"face\" }}\n"
            );
        }
    }
    let load = |f: &std::path::Path| {
        let k: u8 = f.file_stem().unwrap().to_string_lossy()[1..].parse()?;
        // Nothing on its left half: there one must not see another one.
        Ok(Image::from_fn(32, 32, |x, _| if x < 16 { [0; 4] } else { [50 + k * 30, 0, 0, 255] }))
    };
    let o = Impure::parse(&(String::from("format = 1\n") + &text + &models), std::path::Path::new("figure.toml"), load).unwrap();
    let r: Vec<Remap> = o.models.iter().map(|m| remap(m, None)).collect();
    // Which picture one sees, how wide it is, and on which side of the middle.
    let see = |yaw: f32| {
        let i = look::object(&o, &r, yaw, 0.0, true).unwrap();
        let there: Vec<usize> = (0..i.px.len()).filter(|&n| i.px[n][1] == 0).collect();
        let color = i.px[there[0]][0];
        assert!(there.iter().all(|&n| i.px[n][0] == color), "{yaw}: only one");
        let mut columns: Vec<usize> = there.iter().map(|n| n % i.w).collect();
        columns.sort_unstable();
        columns.dedup();
        ((color - 50) / 30, columns.len() as f32, columns[0] + 2 >= i.w / 2)
    };
    for k in 0..8 {
        let (picture, _, right) = see(k as f32 * 45.0 + 5.0);
        assert_eq!((picture, right), (if k > 4 { 8 - k } else { k } as u8, k <= 4), "{k}");
    }
    // Between two sides it is a little narrower. It is on one half only, which is nearer before the change and further away after it.
    let (front, before, after) = (see(0.0).1, see(22.4).1, see(22.6).1);
    assert!(((before + after) / 2.0 / front - 22.5f32.to_radians().cos()).abs() < 0.03, "{front} {before} {after}");
}

#[test]
fn what_is_shown_later_lies_on_top_and_else_the_nearer_one_is_seen() {
    let plane = |name: &str, size: f32| {
        format!(
            "[[model]]\nname = {name:?}\n[[model.part]]\nshape = {{ kind = \"plane\", size = [{size}, {size}], facing = \"up\" }}\n
             [[model.picture]]\nfile = {name:?}\nprojection = {{ kind = \"face\" }}\n"
        )
    };
    let red = |shows: [&str; 2]| {
        let shows: String = shows.iter().map(|s| format!("[[show]]\n{s}\n")).collect();
        let text = String::from("format = 1\n") + &shows + &plane("moss", 0.5) + &plane("floor", 1.0);
        let load = |f: &std::path::Path| Ok(Image::new(8, 8, if f.ends_with("moss") { [255, 0, 0, 255] } else { [0, 0, 255, 255] }));
        let o = Impure::parse(&text, std::path::Path::new("a.toml"), load).unwrap();
        let r: Vec<Remap> = o.models.iter().map(|m| remap(m, None)).collect();
        [15.0, 50.0, 89.0].map(|pitch| {
            let i = look::object(&o, &r, 33.0, pitch, true).unwrap();
            let count = |c: [u8; 4]| i.px.iter().filter(|p| **p == c).count() as f32;
            count([255, 0, 0, 255]) / (count([255, 0, 0, 255]) + count([0, 0, 255, 255]))
        })
    };
    let (floor, moss) = ("model = \"floor\"", "model = \"moss\"\nturn = 45");
    assert!(red([floor, moss]).iter().all(|r| (r - 0.25).abs() < 0.03), "{:?}", red([floor, moss]));
    assert_eq!(red([moss, floor]), [0.0; 3]);
    // A little above it the order does not matter.
    assert!(red(["model = \"moss\"\nat = [0, 0.05, 0]", floor]).iter().all(|r| *r > 0.2));
}

#[test]
fn the_models_of_a_file_are_changed_one_by_one() {
    let near = format!("{BLOCK}{FRONT}").replace("[[", "[[model.");
    let text = format!("# Mine.\nformat = 1\nname = \"thing\"\ntall = 1.2\n\n[[model]]\nname = \"near\"\ndensity = 20\n{near}");
    let load = |t: &str| Impure::parse(t, std::path::Path::new("thing.toml"), |_| Ok(Image::new(80, 80, [9, 9, 9, 255])));
    let mut d = Document::new(&text).unwrap();
    let o = load(&text).unwrap();
    assert_eq!((o.models[0].pictures.len(), o.models[0].tall, o.models[0].wishes[0].density, o.shows.len()), (1, 1.2, Some(20.0), 1));
    d.add_show("near").unwrap();

    // Another one beside it. What is done to one leaves the other as it is.
    let n = d.add_model("far").unwrap();
    let mut far = Document::of(&d.text(), Some(n)).unwrap();
    far.add_part("shape = { kind = \"plane\", size = [1, 1], facing = \"front\" }\n").unwrap();
    far.add_picture("file = \"b.png\"\nprojection = { kind = \"face\" }\n").unwrap();
    far.set_number(&path!["part", 0, "shape", "size", 0], 3.0).unwrap();
    far.add_filter(0, "{ kind = \"mirror\" }").unwrap();
    let mut d = Document::new(&far.text()).unwrap();
    d.add_show("far").unwrap();
    let o = load(&d.text()).unwrap_or_else(|e| panic!("{e}\n{}", d.text()));
    assert_eq!((o.models[1].faces[0].size.x, o.models[0].faces[0].size.x, o.shows[1].model), (3.0, 1.0, 1));
    assert_eq!((o.models[0].pictures[0].name.as_str(), o.models[1].pictures[0].name.as_str()), ("front-80x80", "b"));

    // The wiring.
    d.swap_shows(0).unwrap();
    d.repeat_show(0, 4).unwrap();
    d.rename_model(1, "side").unwrap();
    let o = load(&d.text()).unwrap_or_else(|e| panic!("{e}\n{}", d.text()));
    let shows: Vec<(usize, f32, [f32; 2])> = o.shows.iter().map(|s| (s.model, s.turn, s.around)).collect();
    assert_eq!(shows[..2], [(1, 0.0, [-45.0, 45.0]), (1, 90.0, [45.0, 135.0])]);
    assert_eq!((shows.len(), shows[4], o.models[1].name.as_str()), (5, (0, 0.0, [-180.0, 180.0]), "side"));
    d.remove_model(1).unwrap();
    let o = load(&d.text()).unwrap();
    assert!(o.models.len() == 1 && o.shows.len() == 1 && d.remove_model(0).is_err());
}

#[test]
fn a_part_stands_at_any_angle_and_its_texture_turns_with_it() {
    let faces = |more: &str, shape: &str| {
        let text = format!("[[part]]\nat = [1, 2, 3]\n{more}\nshape = {{ {shape} }}\n");
        Model::new(toml::from_str(&text).unwrap(), |_| Err("none".into())).unwrap().faces
    };
    let plane = "kind = \"plane\", size = [2, 1], facing = \"front\"";
    let near = |a: glam::Vec3, b: [f32; 3]| assert!(a.distance(b.into()) < 1e-4, "{a} {b:?}");
    let h = 0.5f32.sqrt();
    // Which way it looks, and where the middle of its upper edge is.
    for (more, looks, upper) in [
        ("", [0.0, 0.0, 1.0], [1.0, 2.5, 3.0]),
        ("turn = 45", [h, 0.0, h], [1.0, 2.5, 3.0]),
        ("tilt = 90", [0.0, 1.0, 0.0], [1.0, 2.0, 2.5]),
        ("turn = 90\ntilt = 45", [h, h, 0.0], [1.0 - h / 2.0, 2.0 + h / 2.0, 3.0]),
        ("roll = 90", [0.0, 0.0, 1.0], [0.5, 2.0, 3.0]),
    ] {
        let f = &faces(more, plane)[0];
        near(f.normal(), looks);
        near(f.at(Vec2::new(1.0, 0.0)), upper);
        assert!((f.size - Vec2::new(2.0, 1.0)).length() < 1e-5, "{more}: as large as before");
    }
    // Whatever way a block is turned, each of its faces is where it was on it, with the same corner first.
    let block = "kind = \"block\", size = [1, 2, 3]";
    let (a, b) = (faces("", block), faces("turn = 30\ntilt = 100\nroll = -20", block));
    for (f, g) in a.iter().zip(&b) {
        assert!((f.size - g.size).length() < 1e-4 && f.name == g.name);
        for (p, q) in f.corners.iter().zip(&g.corners) {
            let at = glam::Vec3::new(1.0, 2.0, 3.0);
            assert!((p.distance(at) - q.distance(at)).abs() < 1e-4);
        }
    }
    assert!((a[0].normal().dot(a[4].normal()) - b[0].normal().dot(b[4].normal())).abs() < 1e-4);
}

#[test]
fn eight_planes_that_cross_are_all_there() {
    let planes: String = (0..8)
        .map(|k| {
            format!("[[part]]\nname = \"p{k}\"\nturn = {}\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"front\" }}\n", k * 45)
        })
        .collect();
    let text = planes + "[[picture]]\nfile = \"a\"\nprojection = { kind = \"face\" }\n";
    let m = Model::new(toml::from_str(&text).unwrap(), |_| Ok(Image::new(8, 8, [9, 9, 9, 255]))).unwrap();
    let r = remap(&m, None);
    assert!(r.textures.iter().all(|t| t.share(|t| t.source == Source::Picture(0)) == 1.0));
    // From each of the eight sides one sees the plane that looks there, in the middle beside the line where all of them cross.
    for (k, f) in m.faces.iter().enumerate() {
        let a = (k as f32 * 45.0).to_radians();
        assert!(f.normal().distance(glam::Vec3::new(a.sin(), 0.0, a.cos())) < 1e-4);
    }
}

#[test]
fn one_looks_through_what_is_empty() {
    // A picture on the right half of a plane, and another plane behind it.
    let plane = |name: &str| {
        format!(
            "[[model]]\nname = {name:?}\n[[model.part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"front\" }}\n
             [[model.picture]]\nfile = {name:?}\nprojection = {{ kind = \"face\" }}\n"
        )
    };
    let shows = "[[show]]\nmodel = \"half\"\n[[show]]\nmodel = \"back\"\nat = [0, 0, -0.1]\n";
    let load = |f: &std::path::Path| {
        let half = f.ends_with("half");
        Ok(Image::from_fn(8, 8, |x, _| {
            if !half {
                [0, 0, 255, 255]
            } else if x < 4 {
                [0; 4]
            } else {
                [255, 0, 0, 255]
            }
        }))
    };
    let text = String::from("format = 1\n") + shows + &plane("half") + &plane("back");
    let o = Impure::parse(&text, std::path::Path::new("a.toml"), load).unwrap();
    let r: Vec<Remap> = o.models.iter().map(|m| remap(m, None)).collect();
    let i = look::object(&o, &r, 0.0, 0.0, true).unwrap();
    let at = |x: usize| i.get(i.w * x / 100, i.h / 2);
    assert_eq!((at(40), at(60)), ([0, 0, 255, 255], [255, 0, 0, 255]));
    // To work on them one wants to see where they are.
    let textures: Vec<&[Texture]> = r.iter().map(|r| r.textures.as_slice()).collect();
    let camera = impure::projection::Projection::Camera { eye: [0.0, 0.0, 3.0], to: [0.0; 3], focal: 60.0, middle: [20.0, 20.0] };
    let view = impure::projection::View::new(&camera, 0.0, [0.0; 3], 1.0, |_| None).unwrap();
    let scene = o.scene();
    let first = |clear: bool| scene.of[scene.seen(&textures, &view, [0.0, 0.0], clear, 40, 40).get(15, 20).unwrap().face].show;
    assert_eq!((first(false), first(true)), (0, 1));
}

#[test]
fn a_model_is_copied_and_what_is_shown_is_mirrored() {
    let text = "format = 1\nname = \"m\"\n
[[show]]\nmodel = \"side\"\nturn = 45\nat = [0.2, 0, 0.1]\naround = [22.5, 67.5]\nfade = 5\n
# From the front.\n[[model]]\nname = \"front\"\n\n[[model.part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"front\" }\n
# From aside.\n[[model]]\nname = \"side\"\n\n[[model.part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"front\" }\n
[[model.picture]]\nfile = \"a.png\" # the first\nprojection = { kind = \"face\" }\n";
    let load =
        |t: &str| Impure::parse(t, std::path::Path::new("m.toml"), |_| Ok(Image::from_fn(8, 8, |x, _| [x as u8 * 30, 0, 0, 255]))).unwrap();
    let names = |t: &str| load(t).models.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
    let mut d = Document::new(text).unwrap();
    assert_eq!(d.duplicate_model(0).unwrap(), 1);
    d.duplicate_model(1).unwrap();
    assert_eq!(names(&d.text()), ["front", "front-2", "front-3", "side"]);
    d.duplicate_model(3).unwrap();
    let o = load(&d.text());
    assert_eq!((o.models[4].name.as_str(), o.models[4].pictures.len()), ("side-2", 1));
    // Shown where the old one is; the front was not shown at all.
    assert_eq!(o.shows.len(), 2);
    assert_eq!((o.shows[1].model, impure::object::Show { model: 3, ..o.shows[1].clone() }), (4, o.shows[0].clone()));
    // What was there is as it was, with its comments, once each, and what is shown still comes first.
    let made = d.text();
    assert!(made.matches("# From aside.").count() == 1 && made.matches("# the first").count() == 2, "{made}");
    assert!(made.find("[[show]]") < made.find("[[model]]"), "{made}");
    // The copy is changed by itself.
    let mut copy = Document::of(&made, Some(4)).unwrap();
    copy.set(&path!["picture", 0, "file"], "b.png").unwrap();
    assert!(copy.text().contains("\"a.png\" # the first") && copy.text().contains("\"b.png\""));

    let mut d = Document::new(text).unwrap();
    d.mirror_show(0).unwrap();
    let o = load(&d.text());
    assert!(o.shows[1].mirror && o.shows[1].turn == -45.0 && o.shows[1].around == [-67.5, -22.5] && o.shows[1].fade == 5.0);
    // Every place is where its mirror image is.
    let scene = o.scene();
    let on = Vec2::new(0.2, 0.7);
    let [a, b] = [0, 1].map(|n| scene.faces[n].at(on));
    assert!((a * glam::Vec3::new(-1.0, 1.0, 1.0)).distance(b) < 1e-5, "{a} {b}");
    // And twice is as before.
    d.mirror_show(1).unwrap();
    let o = load(&d.text());
    assert_eq!(o.shows[2], o.shows[0]);
}

/// Sheets of one colour, by the names `red`, `green` and `none`, a smaller one, `small`, and `dot`, with a single one near its corner.
fn plain(f: &Path) -> impure::Result<Image> {
    Ok(match f.to_str().unwrap() {
        "red" => Image::new(8, 8, [255, 0, 0, 255]),
        "green" => Image::new(8, 8, [0, 255, 0, 255]),
        "none" => Image::new(8, 8, [0; 4]),
        "dot" => Image::from_fn(8, 8, |x, y| if (x, y) == (2, 2) { [255; 4] } else { [0; 4] }),
        "small" => Image::new(4, 4, [0, 0, 255, 255]),
        other => return Err(format!("no {other}").into()),
    })
}

const SQUARE: &str = "[[part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"front\" }\n";

fn framed(picture: &str) -> impure::Result<Model> {
    let text = format!("{SQUARE}[[picture]]\nname = \"p\"\nprojection = {{ kind = \"face\" }}\n{picture}");
    Model::new(toml::from_str::<Spec>(&text)?, plain)
}

#[test]
fn frames_take_turns_in_the_same_place() {
    let m = framed(r#"frames = ["red", "none", { file = "small", at = [2, 3] }, "green"]"#).unwrap();
    let r = remap(&m, None);
    let at = |k: usize, x: usize, y: usize| r.frame(&m, k).textures[0].image().get(x, y);
    assert_eq!((r.textures[0].w, m.frames()), (8, 4));
    assert_eq!([0, 1, 3].map(|k| at(k, 0, 0)), [[255, 0, 0, 255], [0; 4], [0, 255, 0, 255]]);
    assert_eq!([(1, 3), (2, 2), (2, 3), (5, 6), (6, 6)].map(|(x, y)| at(2, x, y)[2]), [0, 0, 255, 255, 0]);
    assert_eq!(at(4, 0, 0), [0; 4], "beyond its last one it is empty");
    // Moving one changes nothing for the others, as long as nothing of it has to be cut off for that.
    let wide = |at: i32| framed(&format!("frames = [\"red\", {{ file = \"dot\", at = [{at}, 0] }}]")).unwrap().pictures[0].image.w;
    assert_eq!([-1, 5, 6].map(wide), [8, 8, 9]);
    // One that is misplaced for now is no reason to show nothing at all.
    for odd in [r#"frames = ["small", "red"]"#, r#"frames = [{ file = "red", at = [-3, 20] }, "small"]"#, r#"frames = ["red"]"#] {
        assert!(framed(odd).is_ok(), "{odd}");
    }
    for wrong in ["frames = []", "frames = [\"red\"]\nfile = \"red\"", "frames = [{ file = \"red\", turn = 3 }]"] {
        assert!(framed(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn where_a_frame_has_nothing_one_sees_what_stands_still() {
    let more = r#"frames = ["none", "small"]
        weight = 9
        [[picture]]
        file = "green"
        projection = { kind = "face" }"#;
    let m = framed(more).unwrap();
    let r = remap(&m, None);
    assert_eq!(r.textures[0].px[2 * 8 + 2].source, Source::Picture(0));
    let of = |k: usize| r.frame(&m, k).textures[0].image().get(2, 2);
    assert_eq!([0, 1, 2].map(of), [[0, 255, 0, 255], [0, 0, 255, 255], [0, 255, 0, 255]]);
}

#[test]
fn filters_and_what_is_filled_go_along_with_each_frame() {
    // Red is see-through, so the first frame has nothing; the left half is cut and filled from the right one.
    let more = r#"frames = ["red", "green"]
        filters = [{ kind = "key", color = [255, 0, 0], near = 1 }, { kind = "gain", color = [1, 0.5, 1] }, { kind = "cut", rect = [0, 0, 4, 8] }]
        [[face]]
        name = "front"
        fill = ["nearest"]"#;
    let m = framed(more).unwrap();
    let r = remap(&m, None);
    let of = |k: usize| r.frame(&m, k).textures[0].clone();
    assert_eq!((of(1).px[0].source, of(1).px[0].color, of(1).px[7].color), (Source::Filled, [0, 128, 0, 255], [0, 128, 0, 255]));
    assert!(of(0).px.iter().all(|t| t.color[3] == 0), "and what is filled goes with what it was filled from");
}

#[test]
fn of_each_frame_is_written_what_differs() {
    let m = framed(r#"frames = ["red", "green", "red"]"#).unwrap();
    let baked = bake(&alone(m)).unwrap();
    let files: Vec<&str> = baked.pictures.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(files, ["m/front.png", "m/front.frame2.png"]);
    assert_eq!(baked.pictures.iter().map(|p| p.1.get(3, 3)).collect::<Vec<_>>(), [[255, 0, 0, 255], [0, 255, 0, 255]]);
    assert!(
        baked.text.contains("frames = [\n    \"m/front.png\",\n    \"m/front.frame2.png\",\n    \"m/front.png\",\n]"),
        "{}",
        baked.text
    );
}

#[test]
fn an_object_says_in_which_order_frames_are_played() {
    let file = |more: &str| {
        let model = |name: &str, frames: &str| {
            format!(
                "[[model]]\nname = \"{name}\"\n{}[[model.picture]]\nname = \"p\"\nprojection = {{ kind = \"face\" }}\n{frames}\n",
                SQUARE.replace("[[part", "[[model.part")
            )
        };
        let text = format!("format = 1\n{more}\n{}{}", model("a", "frames = [\"red\", \"green\", \"red\"]"), model("b", "file = \"red\""));
        Impure::parse(&text, Path::new("x.toml"), plain)
    };
    let all = file("").unwrap();
    assert_eq!((all.frames(), all.animations.len(), all.animations[0].frames.clone()), (3, 1, vec![0, 1, 2]), "without a word all of them");
    // More than there are for now is fine: nothing is shown then.
    let own = file("[[animation]]\nname = \"walk\"\nfps = 2\nframes = [2, 1, 9]").unwrap().animations;
    assert_eq!((own[0].at(0.0), own[0].at(0.6), own[0].at(1.5)), (Some(1), Some(0), Some(1)));
    assert_eq!(own[0].at(1.2), Some(8));
    for wrong in ["frames = [0]", "fps = 0", "loop = true"] {
        assert!(file(&format!("[[animation]]\nname = \"walk\"\n{wrong}")).is_err(), "{wrong}");
    }
}

#[test]
fn what_is_baked_is_exact_whichever_way_a_part_stands() {
    let text = |how: &str| {
        format!(
            "format = 1\n[[model]]\nname = \"m\"\n[[model.part]]\nname = \"a b\"\nat = [0.3, 0.1, -0.2]\n{how}\n\
             shape = {{ kind = \"block\", size = [1, 0.7, 0.4] }}\n[[model.part]]\nname = \"gate\"\nat = [2, 0, 0]\nturn = 20\n\
             shape = {{ kind = \"arch\", size = [1, 1], depth = 0.2, opening = [0.5, 0.8], rise = 0.2 }}\n\
             [[model.picture]]\nname = \"p\"\nfile = \"any\"\nprojection = {{ kind = \"face\" }}\n"
        )
    };
    let any = Image::from_fn(9, 7, |x, y| [x as u8 * 20, y as u8 * 30, 7, 255]);
    for how in ["", "turn = 45", "roll = 90", "tilt = 90\nroll = 30", "turn = 33\ntilt = -20\nroll = 200"] {
        let o = Impure::parse(&text(how), Path::new("x.toml"), |_| Ok(any.clone())).unwrap();
        let done = bake(&o).unwrap().load().unwrap();
        assert!(done.resolved() && !o.resolved());
        let (a, b) = (&o.models[0], &done.models[0]);
        let (r, q) = (remap(a, None), remap(b, None));
        assert_eq!(a.faces.len(), b.faces.len());
        for (n, (f, g)) in a.faces.iter().zip(&b.faces).enumerate() {
            assert_eq!(f.name, g.name);
            // The same place of the texture is in the same place in space.
            for at in [Vec2::new(0.1, 0.2), Vec2::new(0.9, 0.3), Vec2::new(0.5, 0.8)] {
                assert!(f.at(at * f.size).distance(g.at(at * g.size)) < 1e-4, "{how}, {}", f.name);
            }
            assert!(f.normal().distance(g.normal()) < 1e-3);
            let there = |t: &Texture| t.image().px.iter().map(|c| if c[3] == 0 { [0; 4] } else { *c }).collect::<Vec<_>>();
            assert!(there(&r.textures[n]) == there(&q.textures[n]), "{how}, {}", f.name);
        }
    }
}

#[test]
fn what_says_it_is_resolved_has_nothing_left_to_do() {
    let m = framed("file = \"red\"").unwrap();
    let baked = bake(&Impure { name: "x".into(), ..alone(m) }).unwrap();
    let again = |text: &str| Impure::parse(text, Path::new("x.toml"), |_| Ok(Image::new(8, 8, [1; 4])));
    assert!(again(&baked.text).is_ok());
    for more in ["filters = [{ kind = \"mirror\" }]", "turn = 90", "off = true"] {
        let e = again(&format!("{}{more}\n", baked.text)).err().map(|e| e.to_string()).unwrap_or_default();
        assert!(e.contains("resolved"), "{more}: {e}");
    }
    assert!(bake(&Impure::of(framed("file = \"red\"").unwrap())).is_err(), "without a name it has no folder");
    // Nothing on it at all.
    assert!(bake(&alone(framed("file = \"none\"").unwrap())).is_err());
}

#[test]
fn a_tile_seen_from_its_four_sides_takes_the_near_part_of_each() {
    // Far wider than high, so that it is coarse in depth everywhere, and nothing is ever finer by a quarter of a pixel to a texel.
    let from = |turn: u32| {
        format!(
            "[[picture]]\nname = \"{turn}\"\nfile = \"any-168x22\"\nturn = {turn}\n\
             projection = {{ kind = \"level\", eye = [0, 0.3333, 2.0455], focal = 259.636, middle = [84, -34] }}\n"
        )
    };
    let tile = "[[part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"up\" }\n";
    let load = |text: String| Model::new(toml::from_str::<Spec>(&text).unwrap(), |_| Ok(Image::new(168, 22, [9, 99, 9, 255]))).unwrap();
    let m = load([tile.to_string(), from(0), from(90), from(180), from(270)].concat());
    let t = &remap(&m, None).textures[0];
    assert!(t.scores.iter().all(|s| (s.used - 0.25).abs() < 0.01), "{:?}", t.scores.iter().map(|s| s.used).collect::<Vec<_>>());
    // Along the diagonals, and the near edge is from who stands before it. With `turn` it is the model that is turned.
    let at = |x: f32, y: f32| t.px[(y * t.h as f32) as usize * t.w + (x * t.w as f32) as usize].source;
    let near = [at(0.5, 0.95), at(0.05, 0.5), at(0.5, 0.05), at(0.95, 0.5)];
    assert!((0..4).all(|k| near.contains(&Source::Picture(k))) && near[0] == Source::Picture(0), "{near:?}");
    assert!(at(0.45, 0.6) == near[0] && at(0.6, 0.55) == near[3] && at(0.3, 0.4) == near[1]);
    // Where none is clearly better there is no seam at all.
    let m = load([tile.to_string(), from(0), from(0).replace("\"0\"", "\"again\"").replace("259.636", "262")].concat());
    let used: Vec<f32> = remap(&m, None).textures[0].scores.iter().map(|s| s.used).collect();
    assert!(used.iter().any(|&u| u > 0.98), "{used:?}");
}

#[test]
fn a_picture_is_put_on_from_all_sides_at_once() {
    let text = "[[part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"up\" }\n[[picture]]\nname = \"p\"\nfile = \"any\"\n\
                projection = { kind = \"level\", eye = [0, 0.3333, 2.0455], focal = 259.636, middle = [84, -34] }\n\
                filters = [{ kind = \"gamma\", value = 1.1 }, { kind = \"anchors\", off = true }]\n\
                anchors = [{ face = \"top\", on = [0, 1], at = [0, 22] }]\n[[face]]\nname = \"top\"\nfrom = [\"p\"]\n";
    let mut d = Document::new(text).unwrap();
    let faces = Model::new(toml::from_str(text).unwrap(), |_| Ok(Image::new(168, 22, [9; 4]))).unwrap().faces;
    d.all_sides(0, 4, &faces).unwrap();
    let m = Model::new(toml::from_str(&d.text()).unwrap(), |_| Ok(Image::new(168, 22, [9, 99, 9, 255]))).unwrap();
    let names: Vec<&str> = m.pictures.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["p", "p-90", "p-180", "p-270"]);
    assert_eq!(m.pictures.iter().map(|p| p.anchors.len()).collect::<Vec<_>>(), [1, 0, 0, 0]);
    let scores = &remap(&m, None).textures[0].scores;
    assert!(scores.iter().all(|s| (s.used - 0.25).abs() < 0.01), "{}", d.text());
    let mut bent = Document::new(&text.replace(", off = true", "")).unwrap();
    assert!(bent.all_sides(0, 4, &faces).is_err());
}

/// Every pixel is another one.
fn numbered(w: usize, h: usize) -> Image {
    Image::from_fn(w, h, |x, y| [x as u8, y as u8, 7, 255])
}

fn read(text: &str, image: &Image) -> impure::Result<Model> {
    Model::new(toml::from_str::<Spec>(text)?, |_| Ok(image.clone()))
}

#[test]
fn a_front_is_folded_around_each_of_its_edges() {
    let fold = |edge: &str| {
        format!("[[picture]]\nname = \"{edge}\"\nweight = 9999\nprojection = {{ kind = \"fold\", of = \"b.front\", edge = \"{edge}\" }}\n")
    };
    for (tall, turn, filters) in [(1.0, 0, ""), (1.25, 35, ""), (1.0, 0, "filters = [{ kind = \"mirror\" }]\n")] {
        // The folds may come first; the picture stands turned as the part does.
        let text = format!(
            "tall = {tall}\n[[part]]\nname = \"b\"\nturn = {turn}\nshape = {{ kind = \"block\", size = [1, 1, 0.5] }}\n{}{}\
             [[picture]]\nfile = \"front\"\nshows = [\"b.front\"]\nturn = -{turn}\nprojection = {{ kind = \"flat\", pixels = 40, origin = [20, {}] }}\n{filters}{}{}",
            fold("right"),
            fold("bottom"),
            40.0 / tall,
            fold("top"),
            fold("left"),
        );
        let m = read(&text, &numbered(40, (40.0 / tall) as usize)).unwrap();
        assert_eq!(m.pictures.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["right", "bottom", "front", "top", "left"]);
        let r = remap(&m, None);
        let front = m.faces.iter().position(|f| f.name == "b.front").unwrap();
        let (f, own) = (&m.faces[front], &r.textures[front]);
        for edge in ["right", "bottom", "top", "left"] {
            let n = m.faces.iter().position(|f| f.name == format!("b.{edge}")).unwrap();
            let (g, t) = (&m.faces[n], &r.textures[n]);
            assert_eq!(t.share(|t| t.source == Source::Open), 0.0, "{edge}, {tall}, {turn}");
            for i in 0..t.px.len() {
                // So far behind the edge on the side, so far within it on the front.
                let at = g.at(t.middle(g, i));
                let (depth, across) = (-(at - f.at(Vec2::ZERO)).dot(f.normal()), at - f.at(Vec2::ZERO));
                let right = f.at(Vec2::X) - f.at(Vec2::ZERO);
                let on = match edge {
                    "right" => Vec2::new(1.0 - depth, -across.y),
                    "left" => Vec2::new(depth, -across.y),
                    "top" => Vec2::new(across.dot(right), depth),
                    _ => Vec2::new(across.dot(right), 1.0 - depth),
                };
                let there = own.px[own.texel(f, on)].pixel;
                let off = [0, 1].map(|k| t.px[i].pixel[k].abs_diff(there[k]));
                assert!(off[0] <= 1 && off[1] <= 1, "{edge}, {tall}, {turn}: {:?} and not {there:?}", t.px[i].pixel);
            }
        }
        // It says nothing about the shape.
        assert_eq!(judge::pictures(&m, &r).len(), 1);
        assert!(misfit(&m) < 0.9);
    }
}

#[test]
fn a_fold_says_what_is_wrong_with_it() {
    let text = |more: &str, fold: &str| {
        format!("{BLOCK}{FRONT}{more}\n[[picture]]\nname = \"side\"\nprojection = {{ kind = \"fold\", {fold} }}\n")
    };
    let load = |more: &str, fold: &str, after: &str| read(&(text(more, fold) + after), &numbered(80, 80));
    let wrong = |more: &str, fold: &str, after: &str| load(more, fold, after).err().unwrap().to_string();
    let right = "of = \"front\", edge = \"right\"";
    assert!(load("", right, "").is_ok());
    // What nobody sees on the front is no reason to ask.
    let aside = "[[picture]]\nfile = \"aside\"\nturn = -90\nprojection = { kind = \"flat\", pixels = 64, origin = [40, 72] }";
    assert!(load(aside, right, "").is_ok());
    let again = "[[picture]]\nfile = \"again\"\nprojection = { kind = \"flat\", pixels = 64, origin = [40, 72] }";
    assert!(wrong(again, right, "").contains("front-80x80, again"));
    assert_eq!(load(again, right, "file = \"again\"").unwrap().pictures[2].file.as_deref(), Some(Path::new("again")));
    assert!(wrong("", "of = \"back\", edge = \"left\"", "").contains("no such picture"));
    assert!(wrong("", right, "shows = [\"left\"]").contains("left does not meet front"));
    assert!(wrong("", right, "turn = 90").contains("only file"));
    assert!(wrong("", right, "filters = [{ kind = \"anchors\" }]").contains("no anchors"));
    // A fold is no picture to fold again.
    let twice = "\n[[picture]]\nname = \"back\"\nprojection = { kind = \"fold\", of = \"right\", edge = \"right\" }";
    assert!(wrong("", right, twice).contains("no such picture"));
}

#[test]
fn a_fold_goes_along_with_frames_and_has_filters_of_its_own() {
    let text = format!(
        "{BLOCK}[[picture]]\nname = \"front\"\nframes = [\"a\", \"b\"]\nshows = [\"front\"]\nprojection = {{ kind = \"face\" }}\n\
         filters = [{{ kind = \"gain\", color = [0.5, 0.5, 0.5], faces = [\"front\"] }}]\n\
         [[picture]]\nname = \"under\"\nprojection = {{ kind = \"fold\", of = \"front\", edge = \"bottom\" }}\n\
         filters = [{{ kind = \"gain\", color = [1, 1, 0.5] }}]\n"
    );
    let load = |f: &Path| Ok(Image::new(8, 8, if f == Path::new("a") { [200, 200, 200, 255] } else { [100, 100, 100, 255] }));
    let m = Model::new(toml::from_str(&text).unwrap(), load).unwrap();
    let r = remap(&m, None);
    let color = |r: &Remap| texture(&m, &r.textures, "bottom").px[10].color;
    assert_eq!((color(&r.frame(&m, 0)), color(&r.frame(&m, 1))), ([100, 100, 50, 255], [50, 50, 25, 255]));
}

#[test]
fn what_two_pictures_have_in_common_is_taken_out() {
    // A gate before stones, and the stones without it.
    let stones = numbered(32, 32);
    let bar = |x: usize| x % 8 < 2;
    let gate = Image::from_fn(32, 32, |x, y| if bar(x) { [250, 200, 200, 255] } else { stones.get(x, y) });
    let model = |minus: &str, small: bool| {
        let text = format!(
            "[[part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"front\" }}\n[[picture]]\nfile = \"gate\"\n\
             projection = {{ kind = \"face\" }}\nfilters = [{{ kind = \"mirror\" }}, {{ kind = \"gain\", color = [0.5, 0.5, 0.5] }}, {minus}]\n"
        );
        let load = |f: &Path| match f.to_str() {
            Some("gate") => Ok(gate.clone()),
            _ if small => Ok(Image::new(16, 32, [0; 4])),
            // Not quite the same, as after dithering.
            _ => Ok(Image::from_fn(32, 32, |x, y| [stones.get(x, y)[0] + 2, y as u8, 7, 255])),
        };
        Model::new(toml::from_str::<Spec>(&text)?, load)
    };
    let m = model("{ kind = \"minus\", file = \"stones\", near = 2 }", false).unwrap();
    let t = &remap(&m, None).textures[0];
    for (i, x) in t.px.iter().enumerate() {
        // Turned over and darkened, but compared as they are in their files.
        assert_eq!(x.color, if bar(31 - i % 32) { [125, 100, 100, 255] } else { [0; 4] });
    }
    assert_eq!(m.pictures[0].files().count(), 2, "both are watched");
    let all = remap(&model("{ kind = \"minus\", file = \"stones\", near = 1 }", false).unwrap(), None);
    assert_eq!(all.textures[0].share(|t| t.color[3] > 0), 1.0);
    let wrong = model("{ kind = \"minus\", file = \"stones\" }", true).err().unwrap().to_string();
    assert!(wrong.contains("16 x 32, and not 32 x 32"), "{wrong}");
}

/// A wall with bars standing before it, on a sheet: seen from the front, where one sees the bars alone, and from aside, where they are drawn
/// over the wall.
fn barred(hides: &str) -> Model {
    let bar = |on: Vec2| (on.x * 4.0).fract() < 0.25;
    let text = format!(
        "[[part]]\nname = \"bars\"\nat = [0, 0, 0.3]\nshape = {{ kind = \"sheets\", size = [1, 1], depths = [0] }}\n\
         [[part]]\nname = \"wall\"\nat = [0, 0.5, 0]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"front\" }}\n\
         [[picture]]\nfile = \"bars\"\nprojection = {{ kind = \"face\" }}\nshows = [\"bars.1\"]\n\
         [[picture]]\nfile = \"aside\"\nprojection = {{ kind = \"camera\", eye = [1.2, 0.5, 3], to = [0, 0.5, 0], focal = 400, middle = [100, 100] }}\n\
         shows = [\"wall.front\"]\n{hides}"
    );
    let empty = Model::new(toml::from_str(&text).unwrap(), |_| Ok(Image::new(200, 200, [0; 4]))).unwrap();
    let seen = impure::raster::hits_where(&empty.faces, &empty.pictures[1].view, 200, 200, 1, |f, on| !empty.faces[f].sheet || bar(on));
    let color = |h: &Option<impure::raster::Hit>| h.map_or([0; 4], |h| if h.face == 0 { [250, 0, 0, 255] } else { [0, 90, 0, 255] });
    let aside = Image { w: 200, h: 200, px: seen.px.iter().map(color).collect() };
    let bars = Image::from_fn(64, 64, |x, _| if x % 16 < 4 { [250, 0, 0, 255] } else { [0; 4] });
    Model::new(toml::from_str(&text).unwrap(), |f| Ok(if f == Path::new("bars") { bars.clone() } else { aside.clone() })).unwrap()
}

#[test]
fn a_sheet_hides_what_is_behind_it_if_asked() {
    let red = |m: &Model| texture(m, &remap(m, None).textures, "wall.front").share(|t| t.color[0] > 200);
    let open = |m: &Model| texture(m, &remap(m, None).textures, "wall.front").share(|t| t.source == Source::Open);
    let m = barred("");
    assert!(red(&m) > 0.15 && open(&m) < 0.05, "the bars are on the wall: {} {}", red(&m), open(&m));
    let m = barred("hides = [\"bars.*\"]\n");
    // At the edges of the bars it may be the pixel beside.
    assert!(red(&m) < 0.02 && (0.15..0.35).contains(&open(&m)), "{} {}", red(&m), open(&m));
    let solid = format!("{BLOCK}{FRONT}hides = [\"top\"]\n");
    assert!(read(&solid, &numbered(80, 80)).err().unwrap().to_string().contains("no sheet"));
}

#[test]
fn a_gap_that_is_meant_stays_open() {
    // A door with a gap below, and stones that another picture has there.
    let text = |more: &str, face: &str| {
        format!(
            "[[part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"front\" }}\n\
             [[picture]]\nfile = \"door\"\nprojection = {{ kind = \"face\" }}\n{more}\n\
             [[picture]]\nfile = \"stones\"\nprojection = {{ kind = \"face\" }}\nweight = 0.5\n[[face]]\nname = \"front\"\nfill = [\"nearest\"]\n{face}"
        )
    };
    let load = |more: &str, face: &str| {
        let door = Image::from_fn(40, 40, |_, y| if y < 30 { [90, 60, 30, 255] } else { [0; 4] });
        let image = |f: &Path| Ok(if f == Path::new("door") { door.clone() } else { Image::new(40, 40, [120, 120, 120, 255]) });
        let m = Model::new(toml::from_str(&text(more, face)).unwrap(), image).unwrap();
        let r = remap(&m, None);
        (m, r)
    };
    let (_, r) = load("", "");
    assert_eq!(r.textures[0].share(|t| t.color[0] == 120), 0.25, "filled by the other one");
    let (m, r) = load("", "open = true");
    let t = &r.textures[0];
    assert_eq!((t.share(|t| t.source == Source::Empty), t.share(|t| t.color[0] == 90)), (0.25, 0.75));
    assert!(judge::holes(&m, &r).iter().all(|h| h.count == 0), "and is no hole");
    assert_eq!(t.scores[1].used, 0.0);
    assert_eq!(bake(&alone(m)).unwrap().pictures[0].1.get(5, 35)[3], 0);
    // Where it says nothing, others may: beyond what is left of it, or beside a piece.
    for more in ["filters = [{ kind = \"crop\", rect = [0, 0, 40, 30] }]", "piece = true"] {
        assert_eq!(load(more, "open = true").1.textures[0].share(|t| t.source == Source::Empty), 0.0, "{more}");
    }
}

#[test]
fn a_picture_that_shows_nothing_of_its_face_says_why() {
    use impure::model::Glance;
    let why = |picture: &str| {
        let m = read(&format!("{BLOCK}[[picture]]\nfile = \"p\"\nshows = [\"right\"]\n{picture}"), &numbered(80, 80)).unwrap();
        judge::unseen(&m, &remap(&m, None)).first().map(|u| u.2)
    };
    let linear = |z: i32| format!("projection = {{ kind = \"linear\", origin = [40, 70], x = [0, 0], y = [0, -40], z = [{z}, 0] }}");
    assert_eq!((why(&linear(-40)), why(&linear(40))), (None, Some(Glance::Behind)), "a wrong sign");
    let away = "turn = -90\nprojection = { kind = \"flat\", pixels = 40, origin = [400, 70] }";
    assert_eq!(why(away), Some(Glance::Beyond));
    let gone = "turn = -90\nprojection = { kind = \"flat\", pixels = 40, origin = [40, 70] }\nfilters = [{ kind = \"key\", color = [0, 0, 0], near = 255 }]";
    assert_eq!(why(gone), Some(Glance::Empty));
}

#[test]
fn a_front_is_folded_around_the_edge_of_an_opening() {
    // The wall is as large as the picture, 100 pixels to a unit; the arch is half of a circle.
    let arch = "tall = 1\n[[part]]\nshape = { kind = \"arch\", size = [2, 2], depth = 0.2, opening = [1, 1.2], rise = 0.5 }\n\
        [[picture]]\nfile = \"front\"\nshows = [\"front\"]\nprojection = { kind = \"flat\", pixels = 100, origin = [100, 200] }\n\
        [[picture]]\nname = \"inside\"\nshows = [\"lining\"]\nprojection = { kind = \"fold\", of = \"front\" }\n";
    let m = read(arch, &numbered(200, 200)).unwrap();
    let r = remap(&m, None);
    let (n, t) = (m.faces.iter().position(|f| f.name == "lining").unwrap(), texture(&m, &r.textures, "lining"));
    let f = &m.faces[n];
    assert!(t.share(|t| t.source == Source::Open) < 0.01, "{}", t.share(|t| t.source == Source::Open));
    // No larger than it takes: around the curve the front is longer, and aslant one crosses more pixels.
    assert!((257..620).contains(&t.w) && (20..30).contains(&t.h), "{} x {}", t.w, t.h);
    for i in 0..t.px.len() {
        let on = t.middle(f, i);
        let (at, deep) = (f.at(on), on.y);
        // Straight away from the opening: to the side at the posts, from the middle of the circle above.
        let to = if at.y < 0.7 { glam::vec2(at.x.signum(), 0.0) } else { glam::vec2(at.x, at.y - 0.7).normalize() };
        let there = glam::vec2(at.x, at.y) + to * deep;
        let pixel = Vec2::new(100.0 + there.x * 100.0, 200.0 - there.y * 100.0);
        let far = pixel.distance(Vec2::new(t.px[i].pixel[0] as f32 + 0.5, t.px[i].pixel[1] as f32 + 0.5));
        assert!(far < 2.0, "{at}, {deep} deep: {:?} and not {pixel}", t.px[i].pixel);
    }
    // With no word about where, it is on all it meets.
    let all = read(&arch.replace("shows = [\"lining\"]\n", ""), &numbered(200, 200)).unwrap();
    let names: Vec<&str> = all.pictures[1].shows.iter().flatten().map(|&n| all.faces[n].name.as_str()).collect();
    assert_eq!(names, ["lining", "right", "left", "top"]);
}

#[test]
fn a_wall_in_pieces_is_folded_into_its_window() {
    // Four pieces around a window from -0.5 to 0.5 and 0.5 to 1.5, and its inner side in one, from the lower left corner upwards and around.
    let quad = |name: &str, [l, r]: [f32; 2], [b, t]: [f32; 2]| {
        format!("{{ name = \"{name}\", corners = [[{l}, {b}, 0], [{r}, {b}, 0], [{r}, {t}, 0], [{l}, {t}, 0]] }}")
    };
    let faces = [
        quad("below", [-1.0, 1.0], [0.0, 0.5]),
        quad("above", [-1.0, 1.0], [1.5, 2.0]),
        quad("left", [-1.0, -0.5], [0.5, 1.5]),
        quad("right", [0.5, 1.0], [0.5, 1.5]),
        "{ name = \"inside\", line = [[-0.5, 0.5, 0], [-0.5, 1.5, 0], [0.5, 1.5, 0], [0.5, 0.5, 0], [-0.5, 0.5, 0]], across = [0, 0, -0.3] }".into(),
    ];
    let text = format!(
        "[[part]]\nname = \"wall\"\nshape = {{ kind = \"faces\", faces = [{}] }}\n[[part]]\nname = \"window\"\nshape = {{ kind = \"faces\", faces = [{}] }}\n\
         [[picture]]\nfile = \"wall\"\nshows = [\"wall.*\"]\nprojection = {{ kind = \"flat\", pixels = 60, origin = [60, 120] }}\n\
         [[picture]]\nname = \"fold\"\nprojection = {{ kind = \"fold\", of = \"wall.*\" }}\n",
        faces[..4].join(", "),
        faces[4]
    );
    let m = read(&text, &numbered(120, 120)).unwrap();
    assert_eq!(m.pictures[1].shows.as_deref(), Some(&[4][..]), "the pieces themselves are left alone");
    let r = remap(&m, None);
    let (f, t) = (&m.faces[4], &r.textures[4]);
    assert_eq!((t.w, t.h, t.share(|t| t.source == Source::Open)), (240, 18, 0.0));
    for i in 0..t.px.len() {
        let on = t.middle(f, i);
        let at = f.at(on);
        let to = [glam::vec2(-1.0, 0.0), glam::vec2(0.0, 1.0), glam::vec2(1.0, 0.0), glam::vec2(0.0, -1.0)][on.x as usize];
        let there = (glam::vec2(at.x, at.y) + to * on.y) * 60.0;
        let off = [60.0 + there.x, 120.0 - there.y].map(|v| v as usize);
        assert!((0..2).all(|k| t.px[i].pixel[k].abs_diff(off[k]) <= 1), "{at}: {:?} and not {off:?}", t.px[i].pixel);
    }
    // One of them may have a filter of its own, but then nobody knows what holds inside.
    let some = text
        .replace("shows = [\"wall.*\"]\n", "shows = [\"wall.*\"]\nfilters = [{ kind = \"gamma\", value = 2, faces = [\"wall.left\"] }]\n");
    assert!(read(&some, &numbered(120, 120)).err().unwrap().to_string().contains("only"));
}

#[test]
fn what_is_shown_has_a_size() {
    let text = |size: &str| {
        format!(
            "format = 1\n[[show]]\nmodel = \"a\"\nturn = 90\nat = [1, 0, 0]\n{size}\n[[model]]\nname = \"a\"\n[[model.part]]\nat = [0, 1, 0]\n\
             shape = {{ kind = \"arch\", size = [1, 1], depth = 0.2, opening = [0.5, 0.8], rise = 0.25 }}\n\
             [[model.picture]]\nfile = \"p\"\nprojection = {{ kind = \"face\" }}\n"
        )
    };
    let load = |size: &str| Impure::parse(&text(size), Path::new("x.toml"), |_| Ok(numbered(20, 20)));
    let (one, half) = (load("").unwrap(), load("size = 0.5").unwrap());
    let baked = bake(&half).unwrap();
    assert!(baked.text.contains("size = 0.5") && !bake(&one).unwrap().text.contains("\nsize"));
    let again = baked.load().unwrap();
    for o in [&half, &again] {
        for (a, b) in one.scene().faces.iter().zip(&o.scene().faces) {
            // From where it stands, and not from the middle of the object.
            let at = glam::vec3(1.0, 0.0, 0.0);
            assert!(a.corners.iter().zip(&b.corners).all(|(a, b)| ((*a - at) * 0.5 + at).distance(*b) < 1e-4), "{}", a.name);
            for on in [glam::vec2(0.1, 0.1), glam::vec2(0.7, 0.4)] {
                assert!(((a.at(on * a.size) - at) * 0.5 + at).distance(b.at(on * b.size)) < 1e-4, "{}", a.name);
                assert_eq!(a.has(on * a.size, Vec2::ZERO), b.has(on * b.size, Vec2::ZERO));
            }
        }
    }
    assert!(load("size = 0").is_err() && load("size = -1").is_err());
}

#[test]
fn a_floor_has_as_many_rows_as_its_picture() {
    // In perspective, and seen from the side as well, so that a step away also goes aside.
    let floor = "tall = 1.2\n[[part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"up\" }\n[[picture]]\nfile = \"p\"\nat = [0, 0, -0.5]\n\
        projection = { kind = \"steps\", sizes = [170, 102], between = \"perspective\", middle = [104, 68.5], eye = 0.39 }";
    let m = read(floor, &numbered(208, 135)).unwrap();
    let t = &remap(&m, None).textures[0];
    // At its near edge there are 37 rows to a unit.
    assert!((165..=175).contains(&t.w) && (35..=42).contains(&t.h), "{} x {}", t.w, t.h);
    assert!(lost(&m, t, 0)[0] < 0.005);
    // Of a small one nothing is spared: there every texel counts.
    let desk = "[[part]]\nshape = { kind = \"block\", size = [0.1, 0.5, 0.1] }\n[[picture]]\nfile = \"p\"\n\
        projection = { kind = \"linear\", origin = [20, 30], x = [16, -8], y = [0, -19.6], z = [16, 8] }";
    let m = read(desk, &numbered(40, 40)).unwrap();
    let t = &remap(&m, None);
    let front = texture(&m, &t.textures, "front");
    assert!(front.w >= 2 && front.share(|t| t.source == Source::Open) == 0.0, "{} x {}", front.w, front.h);
}

#[test]
fn a_picture_that_shows_more_than_the_model_says_so() {
    let judge = |more: &str| {
        let m = read(
            &format!("{BLOCK}[[picture]]\nfile = \"view\"\nprojection = {{ kind = \"flat\", pixels = 20, origin = [100, 100] }}\n{more}"),
            &numbered(200, 200),
        );
        let m = m.unwrap();
        (judge::pictures(&m, &remap(&m, None)).remove(0), misfit(&m))
    };
    let ((plain, bad), (scene, good)) = (judge(""), judge("scene = true\n"));
    assert!(plain.missing > 0.9 && bad > 0.9, "{} {bad}", plain.missing);
    // And alone it cannot tell whether the shape is right.
    assert!(scene.missing == 0.0 && good == 1.0, "{} {good}", scene.missing);
}

#[test]
fn what_is_baked_says_what_is_not_as_one_may_think() {
    use impure::export::{Remark, resolve};
    use impure::model::Glance;
    // Half of the front is in the picture, the right is meant and seen from behind, the rest nobody speaks of.
    let text = "format = 1\n[[model]]\nname = \"m\"\n[[model.part]]\nshape = { kind = \"block\", size = [1, 1, 1] }\n\
        [[model.picture]]\nfile = \"half\"\nshows = [\"front\"]\nprojection = { kind = \"flat\", pixels = 20, origin = [10, 10] }\n\
        [[model.picture]]\nfile = \"side\"\nshows = [\"right\"]\nturn = 90\nprojection = { kind = \"flat\", pixels = 20, origin = [10, 20] }\n";
    let load = |more: &str| {
        Impure::parse(&format!("{text}{more}"), Path::new("x.toml"), |f| Ok(numbered(20, if f == Path::new("half") { 10 } else { 20 })))
            .unwrap()
    };
    let r = resolve(&load("")).unwrap();
    let of = |face: &str| r.notes.iter().filter(|n| n.face == face).map(|n| n.what.clone()).collect::<Vec<_>>();
    assert!(matches!(of("front")[..], [Remark::Open(part)] if (part - 0.5).abs() < 0.03), "{:?}", of("front"));
    assert_eq!(of("right"), [Remark::Unseen("side".into(), Glance::Behind), Remark::LeftOut]);
    assert_eq!(of("top"), [Remark::LeftOut], "and that alone where nobody wanted anything");
    assert_eq!(
        r.notes[0].to_string(),
        "m: side is meant for right, but its projection sees that from behind: a sign is wrong, or it has to be mirrored"
    );
    // To be used at once: each face with its texture and its place.
    let m = &r.impure.models[0];
    let [corner, right, down] = m.faces[0].frame().unwrap();
    assert!(
        corner.distance(glam::vec3(-0.5, 1.0, 0.5)) < 1e-4 && right.distance(glam::Vec3::X) < 1e-4 && down.distance(-glam::Vec3::Y) < 1e-4
    );
    assert!(m.faces.len() == 1 && m.picture_of(0).unwrap().image.w == 20);
    let filled = resolve(&load("[[model.face]]\nname = \"front\"\nfill = [\"nearest\"]\n")).unwrap();
    assert!(filled.notes.iter().any(|n| n.face == "front" && matches!(n.what, Remark::Filled(part) if (part - 0.5).abs() < 0.03)));
    // What is finished has nothing to say about that any more.
    assert!(resolve(&r.impure).unwrap().notes.is_empty());
}

#[test]
fn every_texel_is_a_pixel_unless_a_filter_changes_colours() {
    // Numbers of a palette as grey: none that is not there may come out, whatever way a picture lies.
    let numbers: Vec<u8> = (0..16).map(|i| i * 13 + 1).collect();
    let image = Image::from_fn(200, 200, |x, y| {
        [numbers[(x * 7 + y * 3 + x * y / 5) % 16]; 3].into_iter().chain([255]).collect::<Vec<_>>().try_into().unwrap()
    });
    let text = format!(
        "{BLOCK}{ASLANT}filters = [{{ kind = \"stretch\", line = [[60, 90], [140, 90]], by = 5, reach = [20, 20] }}]\n\
         [[picture]]\nname = \"fold\"\nweight = 0\nprojection = {{ kind = \"fold\", of = \"front\", edge = \"left\" }}\n\
         [[face]]\nname = \"bottom\"\nfill = [\"nearest\"]\n"
    );
    let m = Model { name: "m".into(), ..read(&text, &image).unwrap() };
    for (file, image) in bake(&alone(m)).unwrap().pictures {
        assert!(
            image.px.iter().filter(|c| c[3] > 0).all(|c| c[0] == c[1] && c[1] == c[2] && c[3] == 255 && numbers.contains(&c[0])),
            "{file}"
        );
    }
}

#[test]
fn a_shadow_is_taken_out_of_every_frame() {
    let (lit, dark) = ([200, 150, 90, 255], [0, 0, 0, 255]);
    // A block with a shadow to its right, which moves.
    let image = |shift: usize| {
        Image::from_fn(40, 20, |x, y| {
            if x < 20 {
                lit
            } else if y >= 8 + shift {
                dark
            } else {
                [0; 4]
            }
        })
    };
    let load = |filter: &str| {
        let text = format!(
            "[[part]]\nshape = {{ kind = \"plane\", size = [2, 1], facing = \"front\" }}\n[[picture]]\nname = \"p\"\nframes = [\"0\", \"4\"]\n\
             projection = {{ kind = \"face\" }}\nfilters = [{filter}]\n"
        );
        Model::new(toml::from_str::<Spec>(&text)?, |f| Ok(image(f.to_str().unwrap().parse().unwrap())))
    };
    let m = load("{ kind = \"flood\", color = [0, 0, 0], outline = 1 }").unwrap();
    let r = remap(&m, None);
    for frame in 0..2 {
        // Of the dark only the line beside what is lit is left, which might be its outline.
        let left = r.frame(&m, frame).textures[0].share(|t| t.color == dark);
        assert!(left > 0.0 && left <= 12.0 / 800.0, "{frame}: {left}");
    }
    let one = |c: &str| {
        remap(&load(&format!("{{ kind = \"flood\", color = {c}, outline = 1 }}")).unwrap(), None).textures[0].share(|t| t.color == dark)
    };
    assert!(one("[[9, 9, 9], [0, 0, 0]]") < 0.02 && one("[9, 9, 9]") > 0.2);
    assert!(load("{ kind = \"flood\", color = [0, 0, 0], faces = [\"front\"] }").is_err());
    assert!(load("{ kind = \"flood\", color = [0, 0, 0], from = \"inside\" }").is_err());
    // From a place in the dark all of it goes, and from one that is lit nothing.
    let from = |at: &str| {
        let r = remap(&load(&format!("{{ kind = \"flood\", color = [0, 0, 0], from = [{at}] }}")).unwrap(), None);
        r.textures[0].share(|t| t.color == dark)
    };
    assert!(from("[30, 15]") == 0.0 && from("[5, 5]") > 0.2);
}

#[test]
fn what_stands_aside_is_turned_around_its_middle() {
    // A table that is longer than wide, beside the origin, in a view of its own.
    let table = "[[part]]\nname = \"t\"\nat = [0.4, 0, -0.1]\nshape = { kind = \"block\", size = [1.4, 0.3, 0.6] }\n[[picture]]\nname = \"p\"\nfile = \"p\"\n\
        turn = 10\nat = [0.2, 0, 0]\nshows = [\"t.front\", \"t.right\", \"t.top\"]\n\
        projection = { kind = \"linear\", origin = [30, 40], x = [20, 10], y = [0, -20], z = [-20, 10] }\n";
    let load = |t: &str| read(t, &numbered(80, 80)).unwrap();
    let m = load(table);
    let mut d = Document::new(table).unwrap();
    d.all_sides(0, 2, &m.faces).unwrap();
    let both = load(&d.text());
    assert_eq!(both.pictures.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["p", "p-180"]);
    let names = |k: usize| both.pictures[k].shows.iter().flatten().map(|&n| both.faces[n].name.as_str()).collect::<Vec<_>>();
    assert_eq!(names(1), ["t.back", "t.left", "t.top"]);
    // Each place of the back is where the same one of the front was.
    let n = |f: &str| both.faces.iter().position(|g| g.name == f).unwrap();
    for (one, other) in [("t.front", "t.back"), ("t.right", "t.left")] {
        for on in [glam::vec2(0.1, 0.05), glam::vec2(0.5, 0.2)] {
            let [a, b] = [(0, one), (1, other)].map(|(k, f)| both.pictures[k].place(&both.faces, n(f), on).unwrap());
            assert!(a.distance(b) < 0.02, "{one}: {a} {b}");
        }
    }
    assert!(d.all_sides(0, 3, &m.faces).is_err());
    // Around the origin nothing has to be moved.
    let middle = table.replace("at = [0.4, 0, -0.1]\n", "").replace("at = [0.2, 0, 0]\n", "");
    let mut d = Document::new(&middle).unwrap();
    d.all_sides(0, 2, &load(&middle).faces).unwrap();
    assert!(!d.text().contains("at = "), "{}", d.text());
}

#[test]
fn a_tile_tells_how_its_edges_meet() {
    use impure::look::{Mirrored, tiles};
    // Even to the side; downwards it is itself turned over that goes on.
    let slope = |x: usize| (x * 10) as u8;
    let image = Image::from_fn(20, 20, |x, y| [if y < 10 { slope(x) } else { slope(19 - x) }, 50, 50, 255]);
    let m = read("[[part]]\nshape = { kind = \"plane\", size = [1, 1], facing = \"up\" }\n[[picture]]\nfile = \"p\"\nprojection = { kind = \"face\" }", &image).unwrap();
    let r = remap(&m, None);
    let s = judge::seams(&r.textures[0]);
    let [beside, below, mirrored, within] = [s.beside, s.below, s.below_mirrored, s.within[0]].map(Option::unwrap);
    assert!(mirrored < 1e-6 && below > 0.1 && beside > 0.2 && (within - 10.0 / 765.0).abs() < 1e-4, "{s:?}");
    // Below the seam a row that is turned over goes on as the one above ends.
    let seam = |how: Mirrored| {
        let i = tiles(&m, &r, 0, [2, 2], how);
        let (x, y) = (i.w / 10, i.h / 2);
        i.get(x, y - 2)[0].abs_diff(i.get(x, y + 2)[0])
    };
    assert!(seam(Mirrored::Rows) == 0 && seam(Mirrored::None) > 50 && seam(Mirrored::Checker) == 0);
}

#[test]
fn an_error_is_one_line_and_says_what_kind_it_is() {
    use impure::object::Kind;
    let good = "format = 1\n[[model]]\nname = \"a\"\n[[model.part]]\nshape = { kind = \"block\", size = [1, 1, 1] }\n[[model.picture]]\nfile = \"p\"\nprojection = { kind = \"face\" }\n";
    let error = |text: &str, there: bool| {
        let picture = |f: &Path| if there { Ok(numbered(4, 4)) } else { Err(format!("no {}", f.display()).into()) };
        Impure::parse(text, Path::new("m.toml"), picture).err().unwrap()
    };
    let wrong = error(&good.replace("file =", "fille ="), true);
    assert_eq!(wrong.kind, Kind::File);
    let text = wrong.to_string();
    assert!(text.starts_with("m.toml: line 7: unknown field `fille`") && !text.contains('\n'), "{text}");
    assert!(format!("{wrong:#}").lines().count() > 2, "and in its place, for who asks");
    assert_eq!(error("format = 7", true).kind, Kind::File);
    let missing = error(good, false);
    assert_eq!((missing.kind, missing.to_string().as_str()), (Kind::Picture, "m.toml: model a: no p"));
    assert_eq!(error(&format!("{good}shows = [\"roof\"]\n"), true).kind, Kind::Model);
    assert_eq!(Impure::load(Path::new("/nowhere/m.toml"), None).err().unwrap().kind, Kind::File);
}

#[test]
fn a_sheet_that_is_no_rectangle_keeps_its_outline() {
    // Something is only in the middle of it, and reaches over its slanted edges.
    let sheet = |corners: &str| {
        let text = format!(
            "[[part]]\nshape = {{ kind = \"faces\", faces = [{{ name = \"door\", sheet = true, corners = [{corners}] }}] }}\n\
             [[picture]]\nfile = \"p\"\nprojection = {{ kind = \"face\" }}"
        );
        let image = Image::from_fn(40, 40, |x, _| if (10..30).contains(&x) { [200, 90, 40, 255] } else { [0; 4] });
        let m = alone(read(&text, &image).unwrap());
        let done = bake(&m).unwrap().load().unwrap();
        let view = |o: &Impure| {
            let r = remap(&o.models[0], None);
            look::model(&o.models[0], &r, 20.0, 10.0, true).unwrap()
        };
        (done.models[0].faces[0].corners.len(), done.models[0].pictures[0].image.w, view(&m), view(&done))
    };
    let (corners, wide, before, after) = sheet("[-0.5, 0, 0], [0.5, 0, 0], [0.5, 0.6, 0], [0, 1, 0], [-0.5, 0.6, 0]");
    assert_eq!((corners, wide), (5, 40));
    assert!(before == after, "to the pixel");
    // A rectangle is still cut to what is on it.
    let (corners, wide, ..) = sheet("[-0.5, 0, 0], [0.5, 0, 0], [0.5, 1, 0], [-0.5, 1, 0]");
    assert_eq!((corners, wide), (4, 22));
}

#[test]
fn a_shape_that_is_the_models_own_changes_nothing() {
    let shapes = [
        "{ kind = \"plane\", size = [1, 0.7], facing = \"left\" }",
        "{ kind = \"block\", size = [1, 0.7, 0.333] }",
        "{ kind = \"gable\", size = [1, 1], eaves = 0.1, ridge = 0.437 }",
        "{ kind = \"cross-gable\", size = 1, eaves = 0.05, ridge = 0.4 }",
        "{ kind = \"arch\", size = [1, 1], depth = 0.15, opening = [0.5, 0.8], rise = 0.25, steps = 11 }",
        "{ kind = \"sheets\", size = [1, 1], depths = [0, 0.2, 0.4] }",
        "{ kind = \"faces\", faces = [{ name = \"lid\", line = [[-1, 0, 0.5], [-1, 0.4, 0.3], [-1, 0.4, -0.3], [-1, 0, -0.5]], across = [2, 0, 0] }, \
         { name = \"tile\", up = [1, 0, 1], corners = [[0, 1, 0], [1, 1, 1], [2, 1, 0], [1, 1, -1]] }] }",
    ];
    for shape in shapes {
        let text = format!(
            "# Mine.\n[[part]]\nname = \"p\" # its name\nat = [0.1, 0, 0.2]\nturn = 33\ntilt = 12\nshape = {shape} # a shape\n\n{ASLANT}\
             [[picture]]\nname = \"g\"\nweight = 0\nmake = {{ kind = \"gradient\", from = [9, 9, 9], to = [200, 99, 9], size = [16, 16] }}\n\
             projection = {{ kind = \"face\" }}\n"
        );
        let load = |t: &str| alone(read(t, &numbered(200, 200)).unwrap());
        let mut d = Document::new(&text).unwrap();
        assert!(d.own_shape(0).unwrap());
        let own = d.text();
        assert!(own.starts_with("# Mine.\n") && own.contains("# its name\nat = [0.1, 0, 0.2]") && own.contains("] } # a shape"), "{own}");
        assert!(own.contains("kind = \"mesh\"") && !own.contains("size = [1,"), "{own}");
        assert!(!d.own_shape(0).unwrap() && d.text() == own, "once is enough");
        let (a, b) = (load(&text), load(&own));
        let names = |o: &Impure| o.models[0].faces.iter().map(|f| (f.name.clone(), f.sheet, f.is_flat())).collect::<Vec<_>>();
        assert_eq!(names(&a), names(&b));
        let (a, b) = (bake(&a).unwrap(), bake(&b).unwrap());
        assert!(!a.pictures.is_empty() && a.pictures.len() == b.pictures.len(), "{shape}");
        for ((name, a), (other, b)) in a.pictures.iter().zip(&b.pictures) {
            // Points are written as fine as a millionth, so what lies just between two pixels may be the other one.
            let differ = a.px.iter().zip(&b.px).filter(|(a, b)| a != b).count();
            assert!(name == other && (a.w, a.h) == (b.w, b.h) && differ * 100 <= a.px.len(), "{shape} {name}: {differ} of {}", a.px.len());
        }
        // And what is finished stays as it is, however often.
        let again = bake(&b.load().unwrap()).unwrap();
        assert!(again.text == b.text && again.pictures == b.pictures, "{shape}\n{}\n{}", b.text, again.text);
    }
}

/// A floor in perspective, each pixel of which is another one.
fn squashed(more: &str, picture: &str) -> String {
    format!(
        "tall = 1.2\n{more}\n[[part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"up\" }}\n[[picture]]\n{picture}\nat = [0, 0, -0.5]\n\
         projection = {{ kind = \"steps\", sizes = [170, 102], between = \"perspective\", middle = [104, 68.5], eye = 0.39 }}\n"
    )
}

#[test]
fn straightened_pixels_are_square_and_still_those_of_the_art() {
    let art = numbered(208, 135);
    let load = |more: &str| read(&squashed(more, "file = \"p\""), &art).unwrap();
    let texture = |more: &str| remap(&load(more), None).textures.remove(0);
    let (now, straight) = (texture(""), texture("straighten = {}"));
    // As many as there are pixels, on a square of the screen.
    let pixels = now.px.iter().map(|x| x.pixel).collect::<std::collections::HashSet<_>>().len() as f32;
    assert!((straight.w as f32 / straight.h as f32 / 1.2 - 1.0).abs() < 0.03, "{} x {}", straight.w, straight.h);
    assert!(((straight.w * straight.h) as f32 / pixels - 1.0).abs() < 0.05, "{} x {} and {pixels}", straight.w, straight.h);
    assert!(straight.px.iter().all(|x| x.color == art.get(x.pixel[0], x.pixel[1])), "none that is not in the art");
    // Each is one that lies there.
    let m = load("");
    for (i, x) in straight.px.iter().enumerate() {
        let at = m.pictures[0].place(&m.faces, 0, straight.middle(&m.faces[0], i)).unwrap();
        assert!((at.x - x.pixel[0] as f32 - 0.5).abs() < 3.0 && (at.y - x.pixel[1] as f32 - 0.5).abs() < 1.6, "{at} {:?}", x.pixel);
    }
    let mixed = texture("straighten = { mix = true }");
    assert!((mixed.w, mixed.h) == (straight.w, straight.h) && mixed.px.iter().any(|x| x.color != art.get(x.pixel[0], x.pixel[1])));
    // The size may be said, and switched off it is as if it were not there.
    let said = texture("density = 48\nstraighten = { fine = 2 }");
    assert_eq!((said.w, said.h), (48, 40));
    // Twice as large, and what is left of the pixels is more.
    let large = texture("straighten = { size = 2 }");
    assert!(large.w.abs_diff(2 * straight.w) <= 1 && large.h.abs_diff(2 * straight.h) <= 1);
    let kept = |t: &Texture| t.px.iter().map(|x| x.pixel).collect::<std::collections::HashSet<_>>().len() as f32 / pixels;
    assert!(kept(&large) > 0.9 && kept(&large) > kept(&straight) + 0.1, "{} {}", kept(&straight), kept(&large));
    // Looked at once only each texel is what is at its middle, mixed or not.
    let [once, same] = ["", ", mix = true"].map(|m| texture(&format!("straighten = {{ fine = 1{m} }}")));
    assert!(once.px.iter().zip(&same.px).all(|(a, b)| a.color == b.color));
    let half = texture("straighten = { size = 4, fine = 4 }");
    assert!(half.px.iter().all(|x| x.color == art.get(x.pixel[0], x.pixel[1])) && half.w.abs_diff(4 * straight.w) <= 2);
    assert!(read(&squashed("straighten = { size = 0 }", "file = \"p\""), &art).is_err());
    let off = texture("straighten = { off = true }");
    assert!((off.w, off.h) == (now.w, now.h) && off.px.iter().zip(&now.px).all(|(a, b)| a.color == b.color));
    assert!(read(&squashed("straighten = { fine = 0 }", "file = \"p\""), &art).is_err());
}

#[test]
fn pixels_are_straightened_into_the_projection_they_are_seen_in() {
    let art = numbered(208, 135);
    let text = |more: &str| squashed(more, "file = \"p\"").replace("68.5", "68");
    let load = |more: &str| read(&text(more), &art);
    let texture = |more: &str| remap(&load(more).unwrap(), None).textures.remove(0);
    let into = |eye: &str, more: &str| format!("density = 600\nstraighten = {{ angle = 90, {eye}, focal = 255{more} }}");
    let differ = |a: &Texture, b: &Texture| {
        assert_eq!((a.w, a.h), (b.w, b.h));
        a.px.iter().zip(&b.px).filter(|(a, b)| a.color != b.color).count() as f32 / a.px.len() as f32
    };
    // Into that it was drawn in: 170 wide at its near edge and 102 at the far one is 1.5 and 2.5 away. Each pixel is as it was.
    let drawn = texture("density = 600");
    let face = &load("").unwrap().faces[0];
    // The colours in the middle of each pixel of the screen, seen from there.
    let on_the_screen = |t: &Texture, before: f32| {
        let mut all = Vec::new();
        for y in 1..200 {
            let away = 0.39 / 1.2 * 255.0 / (y as f32 + 0.5);
            for x in (-104..104).filter(|_| (before..before + 1.0).contains(&away)) {
                let on = Vec2::new((x as f32 + 0.5) * away / 255.0 + 0.5, 1.0 - (away - before));
                if (0.0..1.0).contains(&on.x) {
                    all.push(t.px[t.texel(face, on)].color);
                }
            }
        }
        all
    };
    let near = texture(&into("eye = [0.39, 1.5]", ""));
    let [a, b] = [&drawn, &near].map(|t| on_the_screen(t, 1.5));
    let same = a.iter().zip(&b).filter(|(a, b)| a == b).count() as f32 / a.len() as f32;
    assert!(a.len() > 2000 && same > 0.99, "{same} of {}", a.len());
    // As large as it takes, four texels for the smallest pixel, and no larger further away.
    assert_eq!((near.w, near.h), (680, 147));
    // It is looked at finely enough by itself: with a line in every fifth column all of it gets its share, however small the pixels are.
    let lines = Image::from_fn(208, 135, |x, _| if x % 5 == 0 { [0, 0, 0, 255] } else { [250, 250, 250, 255] });
    for size in [1, 2, 4] {
        let how = format!("straighten = {{ angle = 90, eye = [0.39, 1.5], focal = 255, mix = true, size = {size} }}");
        let t = remap(&read(&text(&how), &lines).unwrap(), None).textures.remove(0);
        let light = t.px.iter().map(|x| (f32::from(x.color[0]) / 250.0).powf(2.2)).sum::<f32>() / t.px.len() as f32;
        assert!((light - 0.8).abs() < 0.03, "{size}: {light}");
    }
    // Pixels half as large are the same as those of a screen that is twice as fine.
    let half = texture(&into("eye = [0.39, 2.5]", ", size = 2"));
    assert_eq!(differ(&half, &texture(&into("eye = [0.39, 2.5]", "").replace("focal = 255", "focal = 510"))), 0.0);
    // Seen from a step back a pixel of the screen has several of the art, and gets the colour of one of them, or their mean.
    let further = texture(&into("eye = [0.39, 2.5]", ""));
    assert!(further.w * further.h * 4 < near.w * near.h && further.px.iter().all(|x| x.color == art.get(x.pixel[0], x.pixel[1])));
    let checked = Image::from_fn(208, 135, |x, y| if (x + y) % 2 == 0 { [250, 250, 250, 255] } else { [0, 0, 0, 255] });
    let grey = |more: &str| {
        let m = read(&text(&into("eye = [0.39, 2.5]", more)), &checked).unwrap();
        remap(&m, None).textures[0].share(|x| (1..250).contains(&x.color[0]))
    };
    assert!(grey("") == 0.0 && grey(", mix = true") > 0.5);
    // What there is most of in a pixel has it, though the mean is nearer to something else.
    let lined =
        Image::from_fn(208, 135, |x, _| if x % 5 < 3 { [0, 0, 0, 255] } else { [[120, 120, 120, 255], [250, 250, 250, 255]][x % 5 - 3] });
    let m = read(&text(&into("eye = [0.39, 6]", "").replace("focal = 255", "focal = 60")), &lined).unwrap();
    let dark = remap(&m, None).textures[0].share(|x| x.color[0] == 0);
    assert!(dark > 0.7, "{dark}");
    // All of one pixel of that screen has one colour. From the side it is another one.
    let on_screen = |t: &Texture, aside: f32| {
        let mut all = std::collections::HashMap::new();
        for (i, x) in t.px.iter().enumerate() {
            let p = Vec2::new((i % t.w) as f32 + 0.5, (i / t.w) as f32 + 0.5) / Vec2::new(t.w as f32, t.h as f32);
            let away = 2.5 + 1.0 - p.y;
            let at = [(p.x - 0.5 - aside) * 255.0 / away, 0.39 / 1.2 * 255.0 / away].map(|v| (v + 1e-4).floor() as i32);
            all.entry(at).or_insert_with(std::collections::HashSet::new).insert(x.color);
        }
        all.values().filter(|c| c.len() > 1).count() as f32 / all.len() as f32
    };
    let aside = texture(&into("eye = [0.39, 2.5]", ", aside = 1"));
    let of = [on_screen(&further, 0.0), on_screen(&aside, 1.0), on_screen(&aside, 0.0)];
    assert!(of[0] < 0.03 && of[1] < 0.03 && of[2] > 0.5, "{of:?}");
    // Without an eye an angle only says how high a texel is: at 60 degrees twice.
    assert_eq!(differ(&texture("straighten = { angle = 60 }"), &texture("straighten = { tall = 2.4 }")), 0.0);
    for wrong in ["angle = 90", "eye = [0.4, 1]", "focal = 9", "aside = 1", "angle = 91, eye = [1, 1], focal = 9"] {
        assert!(load(&format!("straighten = {{ {wrong} }}")).is_err(), "{wrong}");
    }
}

#[test]
fn a_square_is_straightened_for_all_places_at_once() {
    let text = squashed("density = 300", "file = \"p\"").replace("[[p", "[[model.p").replace("tall = 1.2\n", "");
    let text = format!("format = 1\ntall = 1.2\n[[model]]\nname = \"m\"\n{text}");
    let art = numbered(208, 135);
    let o = Impure::parse(&text, std::path::Path::new("a.toml"), |_| Ok(art.clone())).unwrap();
    let ahead = Straighten { angle: 90.0, eye: Some([0.39, 1.0]), focal: Some(200.0), ..Default::default() };
    let all = ahead.places(2, 1);
    assert_eq!(all.len(), 9);
    let there = |a: usize, s: i32| all.iter().position(|p| (p.ahead, p.side) == (a, s)).unwrap();
    // The eye may be right above the near edge of the square one stands on, and what is ahead to the right has it on its left.
    assert_eq!((all[there(0, 0)].how.eye, all[there(1, 0)].how), (Some([0.39, 0.0]), ahead));
    assert_eq!((all[there(2, 1)].how.eye, all[there(2, 1)].how.aside), (Some([0.39, 2.0]), -1.0));
    let ways: Vec<Straighten> =
        all.iter().map(|p| p.how).chain([Straighten::default(), Straighten { off: true, ..Default::default() }]).collect();
    let done = impure::export::resolve_each(&o, &ways).unwrap();
    assert_eq!(done.len(), 11);
    for (how, one) in ways.iter().zip(&done) {
        let mut alone = o.clone();
        alone.models[0].straighten = Some(*how);
        let alone = impure::export::resolve(&alone).unwrap();
        assert!(alone.impure.models[0].pictures[0].image == one.impure.models[0].pictures[0].image, "{how:?}: the same as by itself");
    }
    let image = |a, s| &done[there(a, s)].impure.models[0].pictures[0].image;
    assert!(image(0, 0) != image(1, 0) && image(1, 0) != image(1, 1));
    assert!(impure::export::resolve_each(&o, &[Straighten { focal: None, ..ahead }]).is_err());
}

#[test]
fn it_is_said_how_large_a_drawn_pixel_is_on_the_finished_texture() {
    let text = |more: &str| {
        let t = squashed(more, "file = \"p\"").replace("[[p", "[[model.p").replace("tall = 1.2\n", "");
        format!("format = 1\ntall = 1.2\n[[model]]\nname = \"m\"\n{t}")
    };
    let load = |more: &str| Impure::parse(&text(more), std::path::Path::new("a.toml"), |_| Ok(numbered(208, 135))).unwrap();
    let said = |more: &str| {
        let baked = bake(&load(more)).unwrap();
        let done = baked.load().unwrap();
        assert_eq!(bake(&done).unwrap().text, baked.text, "and it stays when baked again");
        done.models[0].picture_of(0).unwrap().drawn
    };
    // On a floor from 1.5 to 2.5 away a pixel is 1/255 of that wide, and deeper by the square of it: 600 texels across, 500 down.
    let d = said("density = 600").unwrap();
    let near = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).all(|(a, b)| (a / b - 1.0).abs() < 0.03);
    let deep = |z: f32| 500.0 * z * z / (0.39 / 1.2 * 255.0);
    assert!(near(d.across, [1.5, 2.0, 2.5].map(|z| 600.0 * z / 255.0)), "{d:?}");
    assert!(near(d.down, [deep(1.5), deep(2.0) * 1.02, deep(2.5)]), "{d:?}");
    // What is straightened has a texel for each, or as many as it was asked for.
    let one = said("straighten = {}").unwrap();
    assert!(one.across == one.down && one.across[0] >= 1.0 && one.across[1] < 1.3, "{one:?}");
    let two = said("straighten = { size = 2 }").unwrap();
    assert!((1.7..2.4).contains(&two.across[1]), "{two:?}");
    assert_eq!(said("straighten = { angle = 90, eye = [0.39, 1.5], focal = 255 }"), None);
    let wrong = text("").replace("file = \"p\"", "file = \"p\"\ndrawn = { across = [1, 1, 1], down = [1, 1, 1] }");
    assert!(Impure::parse(&wrong, std::path::Path::new("a.toml"), |_| Ok(numbered(208, 135))).is_err());
}

#[test]
fn a_joint_gets_thinner_with_the_distance_and_is_never_gone() {
    // White stone with a black line across, as deep as one line of the screen from 1.5 away.
    let texture = |eye: f32, keep: &str| {
        let text = format!(
            "density = 1000\nstraighten = {{ angle = 90, eye = [0.4, {eye}], focal = 250 }}\n\
             [[part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"up\" }}\n\
             [[picture]]\nname = \"stone\"\nmake = {{ kind = \"gradient\", from = [200, 200, 200], to = [200, 200, 200], size = [8, 8] }}\n\
             projection = {{ kind = \"face\" }}\n\
             [[picture]]\nname = \"joint\"\nweight = 9999\n{keep}make = {{ kind = \"gradient\", from = [0, 0, 0], to = [0, 0, 0], size = [100, 2] }}\n\
             projection = {{ kind = \"flat\", pixels = 100, origin = [50, 1], from = \"above\" }}\n"
        );
        remap(&read(&text, &numbered(1, 1)).unwrap(), None).textures.remove(0)
    };
    let darkest = |t: &Texture| (0..t.h).map(|y| t.px[y * t.w + t.w / 2].color[0]).min().unwrap();
    let kept: Vec<u8> = [1.0, 2.5, 4.0, 6.0].map(|e| darkest(&texture(e, "keep = 0.3\n"))).to_vec();
    assert!(kept[0] == 0 && kept.windows(2).all(|w| w[0] <= w[1]) && kept[3] > 50 && kept[3] <= 141, "{kept:?}");
    assert_eq!(darkest(&texture(6.0, "")), 200, "gone, if nobody asks for it");
    assert_eq!(darkest(&texture(6.0, "keep = 1\n")), 0, "or always wholly there");
}

#[test]
fn where_pictures_meet_they_fade_and_share_their_grain() {
    // On the left a coarse picture that shows all of it, on the right a fine one that begins in the middle; a third lies over both.
    let picture = |f: &std::path::Path| {
        Ok(match f.to_str().unwrap() {
            "coarse" => Image::from_fn(10, 10, |_, _| [100, 100, 100, 255]),
            "fine" => Image::from_fn(50, 100, |x, y| if (x + y) % 2 == 0 { [220, 220, 220, 255] } else { [180, 180, 180, 255] }),
            _ => Image::from_fn(100, 4, |_, _| [0, 0, 0, 255]),
        })
    };
    let texture = |pick: &str| {
        let one = |file: &str, pixels: u32, origin: &str, more: &str| {
            format!(
                "[[model.picture]]\nfile = \"{file}\"\n{more}projection = {{ kind = \"flat\", pixels = {pixels}, origin = {origin} }}\n"
            )
        };
        let text = format!(
            "format = 1\n[[model]]\nname = \"m\"\ndensity = 100\n{pick}\n[[model.part]]\nshape = {{ kind = \"plane\", size = [1, 1], facing = \"front\" }}\n{}{}{}",
            one("coarse", 10, "[5, 10]", ""),
            one("fine", 100, "[0, 100]", ""),
            one("over", 100, "[50, 52]", "weight = 9999\n")
        );
        let o = Impure::parse(&text, std::path::Path::new("a.toml"), picture).unwrap();
        remap(&o.models[0], None).textures.remove(0)
    };
    let at = |t: &Texture, x: usize, y: usize| i32::from(t.px[y * t.w + x].color[0]);
    let mean = |t: &Texture, x: std::ops::Range<usize>| {
        let (a, n) = ((x.start..x.end).flat_map(|x| (10..30).map(move |y| (x, y))), 20 * x.len() as i32);
        a.map(|(x, y)| at(t, x, y)).sum::<i32>() / n
    };
    let restless = |t: &Texture, x: usize| (10..30).map(|y| (at(t, x, y) - at(t, x, y + 1)).abs()).sum::<i32>() / 20;
    let cut = texture("");
    assert_eq!((cut.w, mean(&cut, 48..50), mean(&cut, 50..52), restless(&cut, 45)), (100, 100, 200, 0));
    // The fine one ends in the middle, so all of it happens where both are: from the coarse one there to itself.
    let fade = texture("pick = { fade = 0.2 }");
    let steps = [40..50, 50..52, 59..61, 72..80].map(|x| mean(&fade, x));
    assert!(steps[0] == 100 && steps[1] < 110 && (140..160).contains(&steps[2]) && steps[3] == 200, "{steps:?}");
    // The grain comes to the coarse one, and its brightness stays.
    let grain = texture("pick = { grain = 1 }");
    assert!(restless(&grain, 45) > 25 && restless(&grain, 5) > 25 && restless(&cut, 55) == restless(&grain, 55));
    assert!((95..=105).contains(&mean(&grain, 40..50)), "{}", mean(&grain, 40..50));
    // What goes before all others by its weight stays as it is.
    let both = texture("pick = { fade = 0.2, grain = 1 }");
    assert!((0..100).all(|x| at(&both, x, 50) == 0 && at(&both, x, 53) == 0), "{}", at(&both, 45, 50));
}

#[test]
fn what_is_straight_is_left_alone() {
    for more in ["", "tall = 1.2\n"] {
        let text = |s: &str| format!("{more}{s}\n{BLOCK}{FRONT}");
        let [a, b] = ["", "straighten = {}"].map(|s| remap(&read(&text(s), &numbered(80, 80)).unwrap(), None).textures.remove(0));
        assert!((a.w, a.h) == (b.w, b.h) && a.px.iter().zip(&b.px).all(|(a, b)| a.color == b.color), "{more}");
    }
}

#[test]
fn a_thin_line_is_not_lost_when_pixels_are_straightened() {
    // Joints one pixel wide that go away from who looks, on a floor of one colour.
    let art = Image::from_fn(208, 135, |x, y| if (x + y / 9) % 17 == 0 { [20, 20, 20, 255] } else { [160, 120, 90, 255] });
    let share = |more: &str| {
        let t = remap(&read(&squashed(more, "file = \"p\""), &art).unwrap(), None).textures.remove(0);
        t.share(|t| t.color[0] == 20)
    };
    let (now, straight) = (share(""), share("straighten = {}"));
    assert!(straight > 0.8 * now && straight < 2.5 * now, "{now} {straight}");
}

/// An isometric tile of 32 x 16 as old games have them, its rows 0, 4, 8 .. 32 .. 8, 4 wide. `turn`: -45 as it was drawn, 45 from aside.
fn tile(turn: i32, more: &str, picture: &str, color: impl Fn(usize, usize) -> Rgba) -> (Model, Image) {
    let there = |x: usize, y: usize| (2 * x + 1).abs_diff(32) < 4 * if y > 8 { 16 - y } else { y };
    let art = Image::from_fn(32, 16, |x, y| if there(x, y) || picture.contains("scene") { color(x, y) } else { [0; 4] });
    let straighten = if more == "off" { String::new() } else { format!("straighten = {{ tall = 2{more} }}") };
    let text = format!(
        "{straighten}\n[[face]]\nname = \"top\"\noverhang = true\n[[part]]\nturn = {turn}\nshape = {{ kind = \"mesh\", points = [[0, 0, 0.70710678], \
         [0.70710678, 0, 0], [0, 0, -0.70710678], [-0.70710678, 0, 0]], faces = [{{ name = \"top\", polygons = [[0, 1, 2, 3]] }}] }}\n\
         [[picture]]\nfile = \"p\"\n{picture}\n\
         projection = {{ kind = \"linear\", origin = [16, 8], x = [16, -8], y = [0, -19.596], z = [16, 8] }}\n"
    );
    (read(&text, &art).unwrap(), art)
}

#[test]
fn tiles_keep_their_teeth_and_fit_together_from_aside() {
    let own = |x: usize, y: usize| [x as u8 * 8, y as u8 * 16, 90, 255];
    for more in ["", ", each = true", ", fine = 3", ", fine = 1"] {
        let (m, art) = tile(-45, more, "", own);
        let t = &remap(&m, None).textures[0];
        assert!(t.image() == art, "as it was drawn, pixel for pixel: {more}");
        for (turn, picture) in [(45, ""), (45, "scene = true"), (-45, "scene = true")] {
            let (m, _) = tile(turn, more, picture, own);
            let t = &remap(&m, None).textures[0];
            assert_eq!((t.w, t.h), (32, 16));
            // Neighbours are 16 to the side and 8 down or up. So each place there is belongs to one tile, and one only.
            let mut whose = [0; 32 * 8];
            for i in (0..t.px.len()).filter(|&i| t.px[i].color[3] > 0) {
                let (x, y) = (i % 32, i / 32);
                whose[y % 8 * 32 + (x + 16 * (y / 8)) % 32] += 1;
            }
            assert!(whose.iter().all(|&n| n == 1), "{more} {picture} {turn}");
            assert!(t.share(|x| x.source == Source::Open) == 0.0, "gaps between teeth are no holes");
        }
    }
    // Finished it is the whole rectangle, looks the same, and stays like that.
    let (m, _) = tile(45, "", "", own);
    let t = remap(&m, None).textures.remove(0);
    let once = bake(&alone(m)).unwrap();
    let o = once.load().unwrap();
    let (f, r) = (&o.models[0].faces[0], remap(&o.models[0], None));
    assert!(f.sheet && f.outline().len() == 4 && f.frame().is_some());
    let colors = |t: &Texture| t.px.iter().filter(|x| x.color[3] > 0).map(|x| x.color).collect::<Vec<_>>();
    assert_eq!(colors(&t), colors(&r.textures[0]));
    let again = bake(&o).unwrap();
    assert!(again.text == once.text && again.pictures == once.pictures);
    // What is missing well within it is a hole nevertheless, and can be filled.
    let (m, _) = tile(45, "", "", |x, y| if x.abs_diff(16) < 5 && y.abs_diff(8) < 3 { [0; 4] } else { own(x, y) });
    assert!(remap(&m, None).textures[0].share(|x| x.source == Source::Open) > 0.05);
}

#[test]
fn what_stands_out_over_an_edge_is_kept_without_straight_pixels_too() {
    let own = |x: usize, y: usize| [x as u8 * 8, y as u8 * 16, 90, 255];
    let (m, art) = tile(-45, "off", "", own);
    let t = &remap(&m, None).textures[0];
    assert!(m.straighten.is_none() && t.image() == art, "{} x {}", t.w, t.h);
    // From aside in texels of any size: as much of it as there is of the art, half of the rectangle, and no holes.
    let (m, _) = tile(45, "off", "", own);
    let t = &remap(&m, None).textures[0];
    let there = t.px.iter().filter(|x| x.color[3] > 0).count() as f32 / t.px.len() as f32;
    assert!((there - 0.5).abs() < 0.01 && t.share(|x| x.source == Source::Open) == 0.0, "{there} of {} x {}", t.w, t.h);
    // Only the faces it is said of, and none that fills its rectangle.
    let load = |more: &str| read(&format!("{BLOCK}{FRONT}{more}"), &numbered(80, 80)).unwrap();
    assert!(load("[[face]]\nname = \"*\"\noverhang = true\n").faces.iter().all(|f| !f.overhang));
}

#[test]
fn from_aside_each_pixel_of_a_tile_is_there_once() {
    // Each with a colour of its own.
    let own = |x: usize, y: usize| [x as u8 * 8, y as u8 * 16, 90, 255];
    let colors = |i: &Image| {
        let mut all: Vec<Rgba> = i.px.iter().copied().filter(|c| c[3] > 0).collect();
        all.sort_unstable();
        all
    };
    for fine in [2, 3, 4, 8] {
        let more = format!(", each = true, fine = {fine}");
        let (m, art) = tile(-45, &more, "", own);
        assert!(remap(&m, None).textures[0].image() == art, "as it was drawn nothing changes");
        let (m, _) = tile(45, &more, "", own);
        let t = &remap(&m, None).textures[0];
        assert_eq!(colors(&t.image()), colors(&art), "{fine}");
        // And close to where it belongs.
        for (i, x) in t.px.iter().enumerate().filter(|(_, x)| x.color[3] > 0) {
            let at = m.pictures[0].place(&m.faces, 0, t.middle(&m.faces[0], i)).unwrap();
            assert!((at.x - x.pixel[0] as f32 - 0.5).abs() < 0.6 && (at.y - x.pixel[1] as f32 - 0.5).abs() < 0.3, "{at} {:?}", x.pixel);
        }
    }
    // Where there are not as many of both, more of them are kept than by majority, and no texel stays without.
    let art = numbered(208, 135);
    let kept = |more: &str| {
        let t = remap(&read(&squashed(&format!("straighten = {{ {more} }}"), "file = \"p\""), &art).unwrap(), None).textures.remove(0);
        assert!(t.share(|x| x.source == Source::Open) < 0.01);
        t.px.iter().map(|x| x.pixel).collect::<std::collections::HashSet<_>>().len()
    };
    assert!(kept("each = true") > kept(""));
    assert!(read(&squashed("straighten = { tall = 0 }", "file = \"p\""), &art).is_err());
}

#[test]
fn filling_painting_and_frames_go_with_straight_pixels() {
    // Two frames, of which the second is darker; the right part is in neither.
    let art = |dark: u8| Image::from_fn(208, 135, |x, y| if x < 120 { [x as u8, y as u8, 90 - dark, 255] } else { [0; 4] });
    let text = squashed("straighten = { mix = true }", "name = \"p\"\nframes = [\"0\", \"50\"]")
        + "[[face]]\nname = \"top\"\nfill = [\"nearest\"]\n";
    let load = |f: &Path| f.to_str().unwrap().parse().map(art).map_err(|_| "none".into());
    let m = Model::new(toml::from_str::<Spec>(&text).unwrap(), load).unwrap();
    let r = remap(&m, None);
    let t = &r.textures[0];
    assert!(t.share(|t| t.source == Source::Filled) > 0.1 && t.share(|t| t.source == Source::Open) == 0.0);
    let (a, b) = (r.frame(&m, 0), r.frame(&m, 1));
    for (a, b) in a.textures[0].px.iter().zip(&b.textures[0].px) {
        assert!(
            a.color[..2] == b.color[..2] && (a.color[2], b.color[2]) == (90, 40),
            "the same pixel of each frame: {:?} {:?}",
            a.color,
            b.color
        );
    }
    // A patch is as large as what one sees, and lies on it untouched.
    let mut edited = t.image();
    edited.px[5] = [1, 2, 3, 255];
    let laid = patch(t, &edited).unwrap();
    let more = format!("{text}[[patch]]\nface = \"top\"\nfile = \"laid\"\nmade_for = {:?}\n", t.made_for);
    let load = |f: &Path| if f == Path::new("laid") { Ok(laid.clone()) } else { load(f) };
    let r = remap(&Model::new(toml::from_str::<Spec>(&more).unwrap(), load).unwrap(), None);
    assert!(r.warnings.is_empty() && r.textures[0].px[5].color == [1, 2, 3, 255]);
}

#[test]
fn of_two_that_are_as_good_the_first_is_taken_at_any_size() {
    // From both ends of something that lies there, in a view without perspective.
    let one = |name: &str, turn: u32| {
        format!(
            "[[picture]]\nname = \"{name}\"\nfile = \"{name}\"\nturn = {turn}\n\
             projection = {{ kind = \"linear\", origin = [40, 40], x = [16, -8], y = [0, -19.6], z = [16, 8] }}\n"
        )
    };
    let part = "[[part]]\nshape = { kind = \"plane\", size = [1.37, 0.62], facing = \"up\" }\n";
    for (first, second) in [(one("a", 0), one("b", 180)), (one("b", 180), one("a", 0))] {
        for more in ["", "density = 41\n", "straighten = {}\n", "straighten = { size = 1.7 }\n", "straighten = { size = 2, fine = 7 }\n"] {
            let m = read(&format!("{more}{part}{first}{second}"), &numbered(80, 80)).unwrap();
            let t = &remap(&m, None).textures[0];
            assert!(t.base == Some(0) && t.scores[0].used > 0.9, "{more}: {:?}", t.scores.iter().map(|s| s.used).collect::<Vec<_>>());
        }
    }
}

#[test]
fn a_stretched_shape_is_the_one_with_other_sizes() {
    let faces = |part: &str| read(&format!("[[part]]\nat = [0.3, 0, 0]\nturn = 25\n{part}\n"), &numbered(2, 2)).unwrap().faces;
    let same = |a: &str, b: &str| {
        let (a, b) = (faces(a), faces(b));
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().zip(&b) {
            assert!(a.name == b.name && a.size.distance(b.size) < 1e-4, "{}: {} {}", a.name, a.size, b.size);
            for on in [glam::vec2(0.0, 0.0), glam::vec2(1.0, 0.3), glam::vec2(0.4, 1.0)] {
                assert!(a.at(on * a.size).distance(b.at(on * b.size)) < 1e-4, "{} at {on}", a.name);
            }
        }
    };
    let wide = "{ along = [2, 0, 0], by = 1.5 }";
    same(
        &format!("shape = {{ kind = \"block\", size = [1, 1, 1] }}\nstretch = [{wide}, {{ along = [0, 1, 0], by = 0.5 }}]"),
        "shape = { kind = \"block\", size = [1.5, 0.5, 1] }",
    );
    // One after the other, and from where one says: from above the upper end stays.
    same(
        "shape = { kind = \"block\", size = [1, 1, 1] }\nstretch = [{ along = [0, 1, 0], by = 3 }, { along = [0, 1, 0], by = 0.5, from = [0, 4, 0] }]",
        "shape = { kind = \"faces\", faces = [{ name = \"front\", corners = [[-0.5, 2, 0.5], [0.5, 2, 0.5], [0.5, 3.5, 0.5], [-0.5, 3.5, 0.5]] }, \
         { name = \"right\", corners = [[0.5, 2, 0.5], [0.5, 2, -0.5], [0.5, 3.5, -0.5], [0.5, 3.5, 0.5]] }, \
         { name = \"back\", corners = [[0.5, 2, -0.5], [-0.5, 2, -0.5], [-0.5, 3.5, -0.5], [0.5, 3.5, -0.5]] }, \
         { name = \"left\", corners = [[-0.5, 2, -0.5], [-0.5, 2, 0.5], [-0.5, 3.5, 0.5], [-0.5, 3.5, -0.5]] }, \
         { name = \"top\", corners = [[-0.5, 3.5, 0.5], [0.5, 3.5, 0.5], [0.5, 3.5, -0.5], [-0.5, 3.5, -0.5]] }, \
         { name = \"bottom\", corners = [[-0.5, 2, -0.5], [0.5, 2, -0.5], [0.5, 2, 0.5], [-0.5, 2, 0.5]] }] }",
    );
    // An arch, with its lining: as it is, and as geometry of its own.
    let arch = "shape = { kind = \"arch\", size = [1, 1], depth = 0.2, opening = [0.5, 0.8], rise = 0.25 }\n";
    let deep = "stretch = [{ along = [0, 0, 1], by = 2 }]";
    same(&format!("{arch}{deep}"), &arch.replace("depth = 0.2", "depth = 0.4"));
    let own = |text: &str| {
        let mut d = Document::new(&format!("[[part]]\n{text}\n")).unwrap();
        assert!(d.own_shape(0).unwrap());
        d.text().replace("[[part]]\n", "")
    };
    let mesh = own(arch);
    same(&format!("{mesh}{deep}"), &format!("{arch}{deep}"));
    // Which takes in what it is stretched by, at first or later.
    for all in [own(&format!("{arch}{deep}")), own(&format!("{mesh}{deep}"))] {
        assert!(!all.contains("stretch"), "{all}");
        same(&all, &arch.replace("depth = 0.2", "depth = 0.4"));
    }
}

#[test]
fn a_shape_may_be_stretched_aslant_unless_it_is_bent() {
    let load = |shape: &str, stretch: &str| read(&format!("[[part]]\nshape = {shape}\nstretch = [{stretch}]\n"), &numbered(2, 2));
    let (block, aslant) = ("{ kind = \"block\", size = [1, 1, 1] }", "{ along = [1, 1, 0], by = 2 }");
    let faces = load(block, aslant).unwrap().faces;
    // Its corner on the diagonal is twice as far from the origin.
    let far = faces[0].corners.iter().map(|c| c.dot(glam::vec3(1.0, 1.0, 0.0).normalize())).fold(0.0, f32::max);
    assert!((far - 2.0 * 1.5 / 2f32.sqrt()).abs() < 1e-4, "{far}");
    let arch = "{ kind = \"arch\", size = [1, 1], depth = 0.2, opening = [0.5, 0.8], rise = 0.25 }";
    assert!(load(arch, aslant).is_ok(), "square to the way through it");
    let error = |shape: &str, stretch: &str| load(shape, stretch).err().unwrap().to_string();
    assert!(error(arch, "{ along = [1, 0, 1], by = 2 }").contains("aslant"));
    assert!(error(block, "{ along = [0, 0, 0], by = 2 }").contains("no length"));
    assert!(error(block, "{ along = [1, 0, 0], by = -1 }").contains("more than 0"));
}

#[test]
fn how_much_a_shape_is_stretched_can_be_found() {
    // Drawn of a block that is 1.3 wide and 0.8 high.
    let look = "[[picture]]\nfile = \"p-200x200\"\nprojection = { kind = \"flat\", pixels = 100, origin = [100, 150] }\n";
    let real = model(&format!("[[part]]\nshape = {{ kind = \"block\", size = [1.3, 0.8, 1] }}\n{look}"), None);
    let anchors = clicked(&real, &CORNERS[..4]);
    let begin = format!(
        "[[part]]\nshape = {{ kind = \"block\", size = [1, 1, 1] }}\nstretch = [{{ along = [1, 0, 0], by = 1 }}, {{ along = [0, 1, 0], by = 1 }}]\n{look}{anchors}\n"
    );
    let table: toml::Table = toml::from_str(&begin).unwrap();
    let all = groups(&table, 0);
    let knobs: Vec<_> = all.iter().filter(|g| g.name.starts_with("stretch")).flat_map(|g| g.knobs.iter().cloned()).collect();
    assert_eq!(knobs.len(), 2);
    let found = fit(&table, 0, &knobs, [200, 200]).unwrap();
    assert!((found.values[0] - 1.3).abs() < 0.01 && (found.values[1] - 0.8).abs() < 0.01, "{:?}", found.values);
}

#[test]
fn a_built_in_shape_is_told_until_it_is_the_models_own() {
    use impure::export::{Remark, resolve};
    let text = "format = 1\nname = \"thing\"\n[[model]]\nname = \"m\"\n[[model.part]]\nname = \"box\"\nshape = { kind = \"block\", size = [1, 1, 1] }\n\
        [[model.part]]\nname = \"lid\"\nshape = { kind = \"faces\", faces = [{ name = \"top\", corners = [[0, 2, 0], [1, 2, 0], [0, 2, -1]] }] }\n\
        [[model.picture]]\nfile = \"p\"\nprojection = { kind = \"face\" }\n";
    let notes = |t: &str| resolve(&Impure::parse(t, Path::new("m.toml"), |_| Ok(numbered(8, 8))).unwrap()).unwrap().notes;
    let told = notes(text);
    assert!(matches!(&told[..], [n] if n.face == "box" && n.what == Remark::BuiltIn("block") && !n.what.is_hole()), "{told:?}");
    assert!(told[0].to_string().contains("impure own"));
    let mut d = Document::of(text, Some(0)).unwrap();
    assert_eq!(d.part_names().unwrap(), ["box", "lid"]);
    d.own_shape(0).unwrap();
    assert!(notes(&d.text()).is_empty());
    // An error with and without the file in front of it.
    let error = Impure::parse("format = 9", Path::new("dir/m.toml"), |_| Ok(numbered(8, 8))).err().unwrap();
    assert_eq!(format!("dir/m.toml: {}", error.message()), error.to_string());
    let nothing = text.replace("kind = \"face\" }", "kind = \"flat\", pixels = 4, origin = [900, 900] }");
    let error = resolve(&Impure::parse(&nothing, Path::new("m.toml"), |_| Ok(numbered(8, 8))).unwrap()).err().unwrap();
    assert!(error.kind == impure::object::Kind::Model && error.message().contains("nothing would be left"), "{error}");
}

#[test]
fn a_picture_with_nothing_of_the_shape_is_no_fit() {
    let at = |x: i32| {
        let text = format!(
            "{BLOCK}[[picture]]\nfile = \"p\"\nscene = true\nprojection = {{ kind = \"flat\", pixels = 20, origin = [{x}, 60] }}\n"
        );
        misfit(&read(&text, &numbered(80, 80)).unwrap())
    };
    // Of a scene its outline says nothing, so alone it cannot tell at all; with another one it can, as long as both show something.
    assert_eq!((at(40), at(900)), (1.0, 1.0));
    let two = |x: i32| {
        let one = |name: &str, x: i32| {
            format!(
                "[[picture]]\nname = \"{name}\"\nfile = \"p\"\nscene = true\nprojection = {{ kind = \"flat\", pixels = 20, origin = [{x}, 60] }}\n"
            )
        };
        misfit(&read(&format!("{BLOCK}{}{}", one("a", 40), one("b", x)), &numbered(80, 80)).unwrap())
    };
    assert!(two(40) < 0.01 && two(41) > two(40) && two(900) == 1.0, "{} {} {}", two(40), two(41), two(900));
}

#[test]
fn parts_of_another_file_are_copied_as_geometry() {
    let other = "# Of the other file.\nformat = 1\n[[model]]\nname = \"thing\"\n# A box.\n[[model.part]]\nshape = { kind = \"block\", size = [1, 1, 1] }\n\
        stretch = [{ along = [0, 1, 0], by = 2 }]\nat = [0, 0, 3]\nturn = 20\n[[model.part]]\nname = \"lid\"\n\
        shape = { kind = \"plane\", size = [1, 1], facing = \"up\" }\n[[model.picture]]\nfile = \"p\"\nprojection = { kind = \"face\" }\n";
    let own = "# Mine.\nformat = 1\n\n[[model]]\nname = \"m\"\n\n[[model.part]]\nname = \"lid\"\nshape = { kind = \"block\", size = [2, 2, 2] }\n";
    let mut d = Document::of(own, Some(0)).unwrap();
    assert_eq!(d.add_parts_of(other).unwrap(), ["thing", "lid-2"]);
    let text = d.text();
    assert!(
        text.starts_with(own.trim_end()) && !text.contains("A box") && !text.contains("stretch") && !text.contains("[[model.picture]]"),
        "{text}"
    );
    let faces = |t: &str| Impure::parse(t, Path::new("m.toml"), |_| Ok(numbered(4, 4))).unwrap().models.remove(0).faces;
    let (a, b) = (faces(other), faces(&text));
    for f in &a {
        let name = if f.name.starts_with("lid.") { f.name.replace("lid.", "lid-2.") } else { format!("thing.{}", f.name) };
        let g = b.iter().find(|g| g.name == name).unwrap_or_else(|| panic!("no {name}"));
        assert!(f.corners.iter().zip(&g.corners).all(|(p, q)| p.distance(*q) < 1e-4), "{name}");
    }
    let two = format!("{other}[[model]]\nname = \"another\"\n");
    assert!(d.add_parts_of(&two).unwrap_err().to_string().contains("2 models"));
    assert!(d.add_parts_of("nothing = 1").is_err() && d.text() == text);
}

#[test]
fn what_does_nothing_or_is_hardly_meant_is_said() {
    use impure::export::{Remark, resolve};
    let notes = |more: &str, straighten: &str, polygon: &str| {
        let text = format!(
            "format = 1\n[[model]]\nname = \"m\"\n{straighten}\n[[model.part]]\nshape = {{ kind = \"mesh\", points = [[0, 0, 0], [1, 0, 0], \
             [1, 1, 0], [0, 1, 0]], faces = [{{ name = \"front\", polygons = [[{polygon}]] }}] }}\n[[model.picture]]\nfile = \"p\"\n\
             projection = {{ kind = \"flat\", pixels = 20, origin = [0, 20] }}\n[[model.face]]\nname = \"front\"\n{more}\n"
        );
        resolve(&Impure::parse(&text, Path::new("a.toml"), |_| Ok(numbered(20, 20))).unwrap()).unwrap().notes
    };
    let of = |n: Vec<impure::export::Note>| n.into_iter().map(|n| n.what).collect::<Vec<_>>();
    assert_eq!(of(notes("", "straighten = { tall = 1.2 }", "0, 1, 2, 3")), []);
    assert_eq!(of(notes("overhang = true", "", "0, 1, 2, 3")), [Remark::NoOverhang]);
    assert_eq!(of(notes("overhang = true", "", "0, 1, 2")), [], "there it does something");
    let odd = notes("", "straighten = { tall = 0.13 }", "0, 1, 2, 3");
    assert!(odd[0].what == Remark::Tall(0.13) && !odd[0].what.is_hole());
    assert!(odd[0].to_string().contains("7.7 times as wide as high"), "{}", odd[0]);
}

#[test]
fn a_hole_in_what_is_only_cut_out_is_none_by_itself() {
    use impure::export::{Remark, resolve};
    let square = "shape = { kind = \"mesh\", points = [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]], faces = [{ name = \"front\", polygons = [[0, 1, 2, 3]] }] }";
    let load = |more: &str| {
        let text = format!(
            "format = 1\n[[show]]\nmodel = \"wall\"\n[[model]]\nname = \"tile\"\n[[model.part]]\n{square}\n[[model.picture]]\nfile = \"p\"\n\
             projection = {{ kind = \"flat\", pixels = 20, origin = [0, 20] }}\n\
             [[model]]\nname = \"wall\"\n[[model.part]]\n{square}\n[[model.picture]]\nmodel = \"tile\"\nprojection = {{ kind = \"face\" }}\n{more}"
        );
        let o = Impure::parse(&text, Path::new("a.toml"), |_| Ok(numbered(20, 10))).unwrap();
        resolve(&o).unwrap().notes.into_iter().map(|n| (n.model.clone(), n.what.is_hole(), n.what)).collect::<Vec<_>>()
    };
    let covered = load(
        "[[model.picture]]\nname = \"all\"\nmake = { kind = \"gradient\", from = [9, 9, 9], to = [9, 9, 9], size = [20, 20] }\nweight = 0\n\
         projection = { kind = \"face\" }\n",
    );
    assert!(matches!(&covered[..], [(m, false, Remark::Within(_))] if m == "tile"), "{covered:?}");
    // Where it is seen it is still said, of that one.
    assert!(matches!(&load("")[..], [(_, false, Remark::Within(_)), (m, true, Remark::Open(_))] if m == "wall"), "{:?}", load(""));
}
