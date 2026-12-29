//! What is there while one moves on: what goes, what comes, and that there is never less than all of it.

use impure::export::bake;
use impure::glam::{Vec3, vec3};
use impure::image::Image;
use impure::object::{Impure, Movement, Show, comes, mixed, steps};
use impure::projection::{Projection, View};
use impure::remap::{Remap, Texture, remap};
use std::path::Path;

/// Three squares in a row, away from z = 1, red on the left half and green on the right one; the one that one stands on is late.
const ROW: &str = "[[model]]\nname = \"row\"\nlate = { faces = [\"0*\"], during = [0.6, 0.9] }\n\
    [[model.part]]\nshape = { kind = \"mesh\", points = [\
    [-0.5, 0, 1], [0.5, 0, 1], [0.5, 0, 0], [-0.5, 0, 0], [0.5, 0, -1], [-0.5, 0, -1], [0.5, 0, -2], [-0.5, 0, -2]], faces = [\
    { name = \"0\", polygons = [[0, 1, 2, 3]] }, { name = \"1\", polygons = [[3, 2, 4, 5]] }, { name = \"2\", polygons = [[5, 4, 6, 7]] }] }\n\
    [[model.picture]]\nfile = \"p\"\nprojection = { kind = \"face\" }\n";
const STEPS: &str = "format = 1\n[[show]]\nmodel = \"row\"\n\
    [[show]]\nmodel = \"row\"\nstep = \"ahead\"\nat = [0, 0, -1]\nmirror = true\n\
    [[show]]\nmodel = \"row\"\nstep = \"back\"\nat = [0, 0, 1]\nmirror = true\n\
    [[show]]\nmodel = \"row\"\nstep = \"turn-left\"\nduring = [0.4, 0.6]\nat = [-0.5, 0, 0.5]\nturn = 90\n";

fn load(text: &str) -> Result<Impure, String> {
    let picture = Image::from_fn(16, 16, |x, _| if x < 8 { [200, 0, 0, 255] } else { [0, 200, 0, 255] });
    Impure::parse(text, Path::new("a.toml"), |_| Ok(picture.clone())).map_err(|e| e.to_string())
}

fn during(word: &str, part: f32) -> Option<Movement<'_>> {
    Some(Movement { word, part })
}

/// What is seen straight from above, 60 pixels for 6 units, each with how much of it is there.
fn above(o: &Impure, from: [f32; 2], step: Option<Movement>) -> impl Fn(f32, f32) -> [u8; 4] {
    let made: Vec<Remap> = o.models.iter().map(|m| remap(m, None)).collect();
    let textures: Vec<&[Texture]> = made.iter().map(|r| r.textures.as_slice()).collect();
    let flat: Projection = toml::from_str("kind = \"flat\"\npixels = 10\norigin = [30, 30]\nfrom = \"above\"").unwrap();
    let view = View::new(&flat, 0.0, [0.0; 3], 1.0, |_| None).unwrap();
    let scene = o.scene();
    let seen = scene.blend_during(&textures, &view, from, step, true, 60, 60);
    assert!((seen.iter().map(|s| s.0).sum::<f32>() - 1.0).abs() < 1e-3);
    let px = mixed(&seen, |h| {
        let t = &textures[scene.of[h.face].model][scene.of[h.face].face];
        Some(t.px[t.texel(&scene.faces[h.face], h.on)].color)
    });
    move |x, z| px[(30.0 + z * 10.0) as usize * 60 + (30.0 + x * 10.0) as usize]
}

#[test]
fn without_a_movement_only_that_is_there_which_has_no_step() {
    let o = load(&(STEPS.to_string() + ROW)).unwrap();
    assert_eq!(steps(&o.shows), ["ahead", "back", "turn-left"]);
    let there = [[1.0; 3], [0.0; 3], [0.0; 3], [0.0; 3]].concat();
    let scene = o.scene();
    assert!(scene.much([0.0, 0.0]) == there && scene.much_during([0.0, 0.0], None) == there);
    assert_eq!(o.shows.iter().map(|s| s.much([0.0, 0.0])).collect::<Vec<_>>(), [1.0, 0.0, 0.0, 0.0]);
    // A word nobody has said anything about changes nothing.
    assert_eq!(scene.much_during([0.0, 0.0], during("aheda", 0.5)), there);
    let plain = load(&("format = 1\n".to_string() + ROW)).unwrap().scene();
    assert!(plain.places().is_empty() && plain.much_during([0.0, 0.0], during("ahead", 0.5)) == [1.0; 3]);
}

#[test]
fn what_goes_and_what_comes_are_one_together_in_each_place() {
    let o = load(&(STEPS.to_string() + ROW)).unwrap();
    let (scene, over) = (o.scene(), o.scene_mirrored());
    let late = Some([0.6, 0.9]);
    for part in (0..=20).map(|k| k as f32 / 20.0) {
        let near = |is: &[f32], to: [f32; 3]| assert!(is.iter().zip(to).all(|(a, b)| (a - b).abs() < 1e-5), "{part}: {is:?} {to:?}");
        let much = scene.much_during([0.0, 0.0], during("ahead", part));
        // The new first one lies where the old second one is, and comes late.
        let (strip, all) = (comes(part, None, [None, late]), comes(part, None, [None, None]));
        near(&much[..3], [1.0, 1.0 - strip, 1.0 - all]);
        near(&much[3..6], [strip, all, 1.0]);
        assert_eq!(much[6..], [0.0; 6]);
        let much = scene.much_during([0.0, 0.0], during("back", part));
        let strip = 1.0 - comes(1.0 - part, None, [None, late]);
        near(&much[..3], [1.0 - strip, 1.0 - all, 1.0]);
        near(&much[6..9], [1.0, strip, all]);
        // With a time of its own that holds for all: here only the first one lies on another, itself turned.
        let much = scene.much_during([0.0, 0.0], during("turn-left", part));
        let turned = comes(part, Some([0.4, 0.6]), [late, late]);
        near(&much[..3], [1.0 - turned, 1.0, 1.0]);
        near(&much[9..], [turned, 1.0, 1.0]);
        // Turned over as a whole nothing changes but where it lies.
        assert_eq!(over.much_during([0.0, 0.0], during("ahead", part)), scene.much_during([0.0, 0.0], during("ahead", part)));
    }
    let middle = |f: &impure::geometry::Face| f.corners.iter().sum::<Vec3>() / 4.0;
    for (a, b) in scene.faces.iter().zip(&over.faces) {
        assert!(middle(a).distance(middle(b) * vec3(-1.0, 1.0, 1.0)) < 1e-5);
    }
}

#[test]
fn nothing_shines_through_and_what_is_alone_is_there() {
    let o = load(&(STEPS.to_string() + ROW)).unwrap();
    for (word, squares) in [("ahead", [0.5, -0.5, -1.5, -2.5]), ("back", [1.5, 0.5, -0.5, -1.5])] {
        for part in [0.0, 0.3, 0.5, 0.65, 0.8, 1.0] {
            let at = above(&o, [0.0, 0.0], during(word, part));
            assert!(squares.iter().all(|&z| at(-0.25, z)[3] == 255 && at(0.25, z)[3] == 255), "{word} {part}");
            assert_eq!(at(0.0, 2.5)[3], 0);
        }
    }
    // Red goes over into green where one lies on the other.
    let at = above(&o, [0.0, 0.0], during("ahead", 0.5));
    assert_eq!((at(-0.25, 0.5), at(-0.25, -1.5), at(-0.25, -2.5)), ([200, 0, 0, 255], [100, 100, 0, 255], [0, 200, 0, 255]));
    assert_eq!(at(-0.25, -0.5), [200, 0, 0, 255], "that one is late");
}

#[test]
fn angles_go_on_working_beside_a_step() {
    let quarter = |step: &str, around: &str| format!("[[show]]\nmodel = \"row\"\nfade = 20\naround = {around}\n{step}");
    let ahead = "step = \"ahead\"\nat = [0, 0, -1]\n";
    let text = [quarter("", "[-90, 90]"), quarter("", "[90, 270]"), quarter(ahead, "[-90, 90]"), quarter(ahead, "[90, 270]")].concat();
    let o = load(&format!("format = 1\n{text}{ROW}")).unwrap();
    for (yaw, much) in [(0.0, 1.0), (90.0, 0.5), (85.0, 0.75), (180.0, 0.0)] {
        let is = o.scene().much_during([yaw, 0.0], during("ahead", 0.5));
        // The third square of those one leaves, and the second of those that come there.
        for (face, to) in [(2, much / 2.0), (5, (1.0 - much) / 2.0), (7, much / 2.0), (10, (1.0 - much) / 2.0), (0, much), (8, much)] {
            assert!((is[face] - to).abs() < 1e-3, "{yaw}, {face}: {is:?}");
        }
        assert_eq!(above(&o, [yaw, 0.0], during("ahead", 0.5))(0.25, -1.5)[3], 255);
    }
}

#[test]
fn faces_that_lie_on_each_other_only_in_part_are_both_there() {
    let text = "format = 1\n[[show]]\nmodel = \"row\"\nat = [0, 1, 0]\n[[show]]\nmodel = \"row\"\nstep = \"half\"\nat = [0, 1, -0.5]\nmirror = true\n";
    let o = load(&(text.to_string() + ROW)).unwrap();
    assert_eq!(o.scene().much_during([0.0, 0.0], during("half", 0.5)), [1.0; 6]);
    // And the later one is on top.
    let at = above(&o, [0.0, 0.0], during("half", 0.5));
    assert_eq!((at(-0.25, 0.75), at(-0.25, 0.25)), ([200, 0, 0, 255], [0, 200, 0, 255]));
}

#[test]
fn a_floor_goes_on_without_an_end_as_its_steps_lay_it() {
    let left = "[[show]]\nmodel = \"row\"\nstep = \"left\"\nat = [-1, 0, 0]\n";
    let o = load(&(STEPS.to_string() + left + ROW)).unwrap();
    let (own, all) = (o.scene(), o.scene().endless(8));
    assert!(all.of[..own.of.len()] == own.of[..] && all.faces.len() > 5 * 40);
    let middle = |n: usize| all.faces[n].corners.iter().sum::<Vec3>() / 4.0;
    let still = all.much([0.0, 0.0]);
    let at = |much: &[f32], x: f32, z: f32| -> Vec<(usize, f32)> {
        (0..much.len()).filter(|&n| much[n] > 0.0 && middle(n).distance(vec3(x, 0.0, z)) < 0.01).map(|n| (n, much[n])).collect()
    };
    // Red is on the left where a square is not turned over: `right` is where its texture goes to the right.
    let over = |n: usize| all.faces[n].frame().unwrap()[1].x < 0.0;
    for x in -3..=3 {
        for row in -3..=4 {
            let there = at(&still, x as f32, 0.5 - row as f32);
            assert_eq!(there.len(), 1, "{x} {row}: just one everywhere");
            let n = there[0].0;
            // One step on it is turned over, so the numbers of rows go on by that. Two steps from its own place it is as it was there.
            assert_eq!(over(n), (row - all.of[n].face as i32).rem_euclid(2) == 1, "{x} {row}");
            // The late one belongs to where one stands.
            assert_eq!(all.of[n].face == 0, (x, row) == (0, 0));
        }
    }
    // During a step all places have one that goes and one that comes, all in all once. At 0.7 the late ones are on their way.
    for word in ["ahead", "back", "left"] {
        let much = all.much_during([0.0, 0.0], during(word, 0.7));
        for (x, row) in (-2..=2).flat_map(|x| (-1..=3).map(move |row| (x, row))) {
            let there = at(&much, x as f32, 0.5 - row as f32);
            assert!(there.len() <= 2 && (there.iter().map(|t| t.1).sum::<f32>() - 1.0).abs() < 1e-5, "{word} {x} {row}: {there:?}");
        }
    }
    // Without a movement that only moves there is nothing to go on by.
    let turns =
        load(&("format = 1\n[[show]]\nmodel = \"row\"\n[[show]]\nmodel = \"row\"\nstep = \"round\"\nturn = 90\n".to_string() + ROW))
            .unwrap();
    assert_eq!(
        (turns.scene().endless(6).faces.len(), load(&("format = 1\n".to_string() + ROW)).unwrap().scene().endless(6).faces.len()),
        (6, 3)
    );
    // A step that is much too short piles nothing up.
    let short = load(&(STEPS.to_string().replace("[0, 0, -1]", "[0, 0, -0.01]").replace("[0, 0, 1]", "[0, 0, 0.01]") + ROW)).unwrap();
    assert_eq!(short.scene().endless(20).faces.len(), 12);
}

#[test]
fn short_steps_beside_long_ones_take_no_time() {
    let more: String = [("left", "[-1, 0, 0]"), ("creep", "[0, 0, -0.35]"), ("lean", "[0.35, 0, 0]")]
        .map(|(word, at)| format!("[[show]]\nmodel = \"row\"\nstep = \"{word}\"\nat = {at}\n"))
        .concat();
    let scene = load(&(STEPS.to_string() + &more + ROW)).unwrap().scene();
    let begun = std::time::Instant::now();
    assert!(scene.endless(16).faces.len() > 5000);
    // It was more than ten seconds when each spot was compared with all others, and is a small part of one.
    assert!(begun.elapsed().as_secs_f32() < 3.0, "{:?}", begun.elapsed());
}

#[test]
fn an_export_keeps_what_is_said_about_steps() {
    let o = load(&(STEPS.to_string() + ROW)).unwrap();
    let baked = bake(&o).unwrap();
    let done = baked.load().unwrap();
    assert!(done.shows == o.shows && done.models[0].late == o.models[0].late, "{}", baked.text);
    assert_eq!(bake(&done).unwrap().text, baked.text);
    let over: Vec<Show> = o.shows.iter().map(Show::mirrored).collect();
    assert_eq!(over.iter().map(Show::mirrored).collect::<Vec<_>>(), o.shows);
}

#[test]
fn a_time_that_cannot_be_is_refused() {
    let show = |more: &str| load(&format!("format = 1\n[[show]]\nmodel = \"row\"\n{more}\n{ROW}")).map(|_| ());
    assert!(show("step = \"a word\"\nduring = [0.5, 0.5]").is_ok());
    for (wrong, why) in [
        ("step = \"a\"\nduring = [0.6, 0.5]", "during"),
        ("step = \"a\"\nduring = [0.6, 1.5]", "during"),
        ("during = [0.2, 0.5]", "needs a step"),
        ("step = \" \"", "word"),
    ] {
        let e = show(wrong).unwrap_err();
        assert!(e.contains(why) && e.contains("show 1"), "{e}");
    }
    let late = |now: &str| load(&format!("format = 1\n{}", ROW.replace("faces = [\"0*\"], during = [0.6, 0.9]", now))).map(|_| ());
    assert!(late("faces = [\"7\"], during = [0.6, 0.9]").unwrap_err().contains("late: there is no face 7"));
    assert!(late("faces = [\"0\"], during = [0.9, 0.6]").unwrap_err().contains("late: during"));
    assert!(late("faces = [\"0\"]").is_err());
}

/// Two rows of three squares made for one eye, dark on the left and light on the right, every other row the other way round.
const FLOOR: &str = "format = 1\n[[show]]\nmodel = \"floor\"\n\
    [[show]]\nmodel = \"floor\"\nstep = \"ahead\"\nat = [0, 0, -1]\nmirror = true\n\
    [[show]]\nmodel = \"floor\"\nstep = \"left\"\nat = [-1, 0, 0]\n\
    [[show]]\nmodel = \"floor\"\nstep = \"turn-left\"\nturn = 90\nat = [-0.5, 0, 0.5]\nmirror = true\n\
    [[model]]\nname = \"floor\"\ndensity = 64\nstraighten = { eye = [0, 0.4, 1.5], focal = 60 }\n\
    [[model.part]]\nshape = { kind = \"mesh\", points = [[-1.5, 0, 1], [-0.5, 0, 1], [0.5, 0, 1], [1.5, 0, 1], [-1.5, 0, 0], [-0.5, 0, 0], \
    [0.5, 0, 0], [1.5, 0, 0], [-1.5, 0, -1], [-0.5, 0, -1], [0.5, 0, -1], [1.5, 0, -1]], faces = [\
    { name = \"0.-1\", polygons = [[0, 1, 5, 4]] }, { name = \"0.0\", polygons = [[1, 2, 6, 5]] }, { name = \"0.1\", polygons = [[2, 3, 7, 6]] }, \
    { name = \"1.-1\", polygons = [[4, 5, 9, 8]] }, { name = \"1.0\", polygons = [[5, 6, 10, 9]] }, { name = \"1.1\", polygons = [[6, 7, 11, 10]] }] }\n\
    [[model.picture]]\nfile = \"p\"\nprojection = { kind = \"face\" }\nshows = [\"0*\"]\n\
    [[model.picture]]\nname = \"over\"\nfile = \"p\"\nprojection = { kind = \"face\" }\nfilters = [{ kind = \"mirror\" }]\nshows = [\"1*\"]\n";

#[test]
fn from_its_eye_each_spot_looks_like_the_one_before() {
    use impure::look::{Stand, from_eye};
    let art = |_: &Path| Ok(Image::from_fn(16, 16, |x, _| if x < 8 { [20, 40, 60, 255] } else { [200, 180, 160, 255] }));
    let o = Impure::parse(FLOOR, Path::new("a.toml"), art).unwrap();
    let r: Vec<_> = o.models.iter().map(|m| impure::remap::remap(m, None)).collect();
    let seen = |step: Option<Movement<'static>>, over: bool| from_eye(&o, &r, Stand { step, over, size: [160, 120], ..Stand::default() });
    let differ = |a: &Image, b: &Image| a.px.iter().zip(&b.px).filter(|(a, b)| a != b).count();
    let (still, eye, look) = seen(None, false);
    assert!(eye.said && look.eye == glam::vec3(0.0, 0.4, 1.5) && (look.yaw, look.pitch) == (0.0, 0.0));
    // Below the horizon there is a floor, whose left half is dark right at one's feet, and nothing above.
    let at = |x: usize, y: usize| still.px[y * 160 + x];
    assert!(at(70, 115)[0] < 60 && at(90, 115)[0] > 150 && at(80, 40) == at(3, 3));
    let over = seen(None, true).0;
    let turned = Image::from_fn(160, 120, |x, y| over.px[y * 160 + 159 - x]);
    let few = 160 * 120 / 50;
    assert!(differ(&still, &turned) < few && differ(&still, &over) > 10 * few);
    // When a movement is done it is all as on the next spot, turned over where the file says so.
    for (word, mirror) in [("ahead", true), ("left", false), ("turn-left", true)] {
        for from in [false, true] {
            let (there, _, look) = seen(during(word, 1.0), from);
            assert!(differ(&there, if from != mirror { &over } else { &still }) < few, "{word} {from}: {look:?}");
        }
        assert!(differ(&seen(during(word, 0.0), false).0, &still) == 0);
    }
}

/// The recipe in agents.md for a patch that grows over its edges: every square has its overhang, and squares lie over all overhangs.
#[test]
fn squares_lie_over_all_overhangs_and_these_over_the_road() {
    use impure::look::{Stand, from_eye};
    const ROAD: [u8; 4] = [90, 90, 90, 255];
    // Green on the square, red where it hangs over by 0.2, and nothing beyond.
    let art = |_: &Path| {
        Ok(Image::from_fn(160, 160, |x, y| match (x as i32 - 80).max(79 - x as i32).max(y as i32 - 80).max(79 - y as i32) {
            0..50 => [0, 200, 0, 255],
            50..70 => [200, 0, 0, 255],
            _ => [0; 4],
        }))
    };
    let flat = "projection = { kind = \"flat\", pixels = 100, origin = [80, 80], from = \"above\" }";
    let square = |(x, z): (f32, f32), r: f32| {
        format!("[{}, 0, {}], [{}, 0, {}], [{}, 0, {}], [{}, 0, {}]", x - r, z + r, x + r, z + r, x + r, z - r, x - r, z - r)
    };
    // An L, and one that touches it only by a corner.
    let patch = [(0.0, -1.0), (0.0, -2.0), (1.0, -2.0), (-1.0, -3.0)];
    let model = |name: &str, more: &str, places: &[(f32, f32)], r: f32, sheet: bool, picture: &str| {
        let points: Vec<String> = places.iter().map(|&p| square(p, r)).collect();
        let faces: Vec<String> = (0..places.len())
            .map(|n| {
                format!("{{ name = \"f{n}\", polygons = [[{}, {}, {}, {}]], sheet = {sheet} }}", 4 * n, 4 * n + 1, 4 * n + 2, 4 * n + 3)
            })
            .collect();
        format!(
            "[[model]]\nname = \"{name}\"\n{more}\n[[model.part]]\nshape = {{ kind = \"mesh\", points = [{}], faces = [{}] }}\n[[model.picture]]\n{picture}\n",
            points.join(", "),
            faces.join(", ")
        )
    };
    let cut = |of: &str| format!("model = \"{of}\"\nprojection = {{ kind = \"face\" }}");
    for overhang in ["", "straighten = { eye = [0, 0.8, 1.5], focal = 300 }"] {
        let text = ["format = 1\n[[show]]\nmodel = \"road\"\n[[show]]\nmodel = \"overhang\"\n[[show]]\nmodel = \"grass\"\n".to_string()]
            .into_iter()
            .chain([
                model("wide", "density = 100", &[(0.0, 0.0)], 0.8, true, &format!("file = \"p\"\n{flat}")),
                model("square", "density = 100", &[(0.0, 0.0)], 0.5, false, &format!("file = \"p\"\n{flat}")),
                model("overhang", overhang, &patch, 0.8, true, &cut("wide")),
                model("grass", "straighten = { eye = [0, 0.8, 1.5], focal = 300 }", &patch, 0.5, false, &cut("square")),
                model(
                    "road",
                    "",
                    &[(0.0, -2.0)],
                    6.0,
                    false,
                    "name = \"grey\"\nmake = { kind = \"gradient\", from = [90, 90, 90], to = [90, 90, 90], size = [4, 4] }\nprojection = { kind = \"face\" }",
                ),
            ])
            .collect::<String>();
        let o = Impure::parse(&text, Path::new("a.toml"), art).unwrap();
        let r: Vec<_> = o.models.iter().map(|m| remap(m, None)).collect();
        let (image, eye, look) = from_eye(&o, &r, Stand { size: [600, 450], angle: 60.0, ..Stand::default() });
        assert!(eye.said);
        let focal = 225.0 / 30f32.to_radians().tan();
        let at = |x: f32, z: f32| {
            let to = vec3(x, 0.0, z) - look.eye;
            image.px[(225.0 - to.y / -to.z * focal) as usize * 600 + (300.0 + to.x / -to.z * focal) as usize]
        };
        let (green, red) = ([0, 200, 0, 255], [200, 0, 0, 255]);
        for (x, z, is, what) in [
            (0.0, -1.42, green, "the square, where the next one hangs over it"),
            (0.42, -2.0, green, "and to the side"),
            (-0.42, -2.42, green, "and by its corner"),
            (0.6, -1.0, red, "beside it"),
            (0.6, -1.4, red, "in the corner of the L"),
            (-0.6, -2.0, red, "on the other side"),
            (0.85, -1.0, ROAD, "beyond the overhang"),
            (-1.0, -1.5, ROAD, "where nothing is"),
        ] {
            assert_eq!(at(x, z), is, "{overhang}: {what}");
        }
    }
}

#[test]
fn a_model_of_one_square_is_laid_all_over_the_view() {
    use impure::look::{Stand, from_eye};
    // A red square with a blue one over its left half, which is on top wherever it lies.
    let art = |f: &Path| Ok(Image::new(4, 4, if f == Path::new("r") { [200, 0, 0, 255] } else { [0, 0, 200, 255] }));
    let one = |name: &str, right: f32| {
        format!(
            "[[model]]\nname = \"{name}\"\n[[model.part]]\nshape = {{ kind = \"mesh\", points = [[-0.5, 0, 0.5], [{right:?}, 0, 0.5], [{right:?}, 0, -0.5], \
             [-0.5, 0, -0.5]], faces = [{{ name = \"f\", polygons = [[0, 1, 2, 3]] }}] }}\n[[model.picture]]\nfile = \"{name}\"\nprojection = {{ kind = \"face\" }}\n"
        )
    };
    let o = Impure::parse(&format!("format = 1\n{}{}", one("r", 0.5), one("b", 0.0)), Path::new("a.toml"), art).unwrap();
    let r: Vec<_> = o.models.iter().map(|m| remap(m, None)).collect();
    let eye = vec3(0.0, 1.0, 1.5);
    let stand = Stand { size: [400, 300], angle: 90.0, eye: Some(eye), repeat: Some([3, 1]), ..Stand::default() };
    let (image, _, look) = from_eye(&o, &r, stand);
    assert_eq!(look.eye, eye);
    let at = |x: f32, z: f32| {
        let to = vec3(x, 0.0, z) - eye;
        image.px[(150.0 - to.y / -to.z * 150.0) as usize * 400 + (200.0 + to.x / -to.z * 150.0) as usize]
    };
    for (ahead, side) in (0..=3).flat_map(|a| (-1..=1).map(move |s| (a as f32, s as f32))) {
        assert_eq!([at(side - 0.25, -ahead), at(side + 0.25, -ahead)], [[0, 0, 200, 255], [200, 0, 0, 255]], "{ahead} {side}");
    }
    assert_eq!(at(1.75, -2.0), at(0.0, -4.0), "nothing beyond");
}
