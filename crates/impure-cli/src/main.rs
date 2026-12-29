//! Everything the library can do, without a window.

use impure::Result;
use impure::check::{Check, Fit, misfit};
use impure::edit::{Document, Step};
use impure::export;
use impure::fit::{Group, ODD, deep, fit, groups, kinds, unparallel};
use impure::glam::{Vec2, Vec3};
use impure::image::Image;
use impure::look::{self, Look, Mirrored, Stand, shown, taken};
use impure::mask::Mask;
use impure::model::{Model, Picture};
use impure::object::{Cutouts, FORMAT, Impure, Movement, VERSION, models, read, sources, steps, ways};
use impure::projection::Edge;
use impure::remap::{Remap, Sight, Source, drawn, lost, patch, remap, with_neighbours};
use impure::slice::{Cut, back_to, cut_from, propose};
use std::path::{Path, PathBuf};

const USAGE: &str = "\
usage: impure COMMAND MODEL.toml ... [--art FOLDER]

A file is one object, made of one model or of several that are wired together. If there are several, FILE.toml:NAME is one of them; show,
export, look from and judge take the whole file as well.

  show MODEL                          what each picture gives to each face
  export MODEL FOLDER [--mesh] [--places AxS]
                                      the finished thing: impure.toml, which all commands read as well, with only faces and a texture for each;
                                      with --mesh also NAME.obj for each model
                                      with --places it is a square of size 1 on a floor, straightened once for each place in the view: so many
                                      squares ahead and to each side, in folders such as 2_-1. --straighten is for the one right ahead
                                      a model that nothing shows and others have pictures from is left out
  unfold MODEL FACE OUT.png           a face with its neighbours folded flat around it: do lines go on across the edge?
  look MODEL OUT.png [WHAT] [--plain] a picture to work by, enlarged and with a grid whose numbers are those of the file. WHAT:
      from YAW PITCH                    the model from there, in degrees: 0 0 is the front, 90 0 its right, 0 90 from above (30 20)
      eye [X Y Z]                       the whole file from the eye its textures are made for, as Walk in the editor shows it: to be laid
                                        beside a picture of the game, from the same place. It goes on beyond its edge, and is evenly bright.
                                        --angle DEGREES: from the upper edge of the picture to the lower one; --size WxH;
                                        --step: at that moment of the movement; --mirrored: on a spot that is turned over
                                        X Y Z: from there, in the space of the file, such as where the eye of the game is
                                        --repeat AxS: a model of one square of size 1, laid so many squares ahead and to each side
      picture NAME [L T R B]            a picture's file, in pixels as `at` of an anchor has them, or only that part of it: where the faces
                                        are taken from (cyan), its anchors (rings), and where the model has these places by itself (crosses)
      face NAME [PICTURE]               the texture of a face from 0 to 1, as `on` of an anchor has it, with the anchors of that picture
      tiles FACE [WxH] [columns|rows|checker]
                                        the texture as a tile, 3x3 times, every other one turned over by columns, rows or both; and how well
                                        its edges meet, in numbers
    --plain: nothing drawn over it but the grid; --frame N: that frame of what is animated, instead of the first
    --step WORD=PART: from YAW PITCH, or eye, but during that movement, so much of it done, from 0 to 1, such as ahead=0.4
  where MODEL PICTURE X Y             on which place of which face a pixel is laid
  where MODEL PICTURE FACE U V        where in the picture's file a place on a face, from 0 to 1, is taken from
  judge MODEL                         how good it is: where anchors, outlines and other pictures do not agree
  redraw MODEL FOLDER                 the model as each picture would show it, beside the picture and what differs
  vary MODEL WHAT FROM TO STEP        try values for a number of the model, such as part.0.shape.ridge, and say which fits best
  fit MODEL PICTURE [WHAT ...] [--write]
                                      find where a picture was drawn from by its anchors; WHAT: other numbers than the usual ones, such as
                                      at, eye, sizes, size of a shape or 'stretch 1'; --write: put it into the model
  kinds MODEL PICTURE [--write]       which kind of projection suits its anchors best: a plane, a camera that looks level, or any camera
  duplicate MODEL PICTURE [--mirrored] the picture once more in the model, with all that is said of it; --mirrored: turned over and from the
                                      other side, for the other half of what is known to be even
  own MODEL [PART]                    the shape of a part, or of all, as geometry of the model's own: points and polygons in place of its kind
                                      and sizes. Nothing looks different, and nothing depends on that kind any more. Find its sizes first. Without a
                                      name behind the file it is done to all models
  sides MODEL PICTURE 2|4             the picture once more for each other side, with the model turned around its middle: 4 for what is square
                                      and looks the same from everywhere, 2 for what does so from behind only
  cut MODEL PICTURE PART [--turned]   where to cut a picture for the sheets of a part, and how far back each stands: a proposal, to be
                                      put into the model by hand; --turned: the near end is on the right
  cut MODEL PICTURE PART --from EDGE --within FAR [--write]
                                      sheets cut where they stand, in any direction: EDGE is the one they are held at, top for what hangs, bottom
                                      for what stands on the ground, left or right for what stands out of a wall, as one sees them from outside. Each
                                      keeps what is between that and the darkest line beside it, not more than FAR away in units of space. PART may
                                      also be a single sheet, and PICTURE end in *, such as 's*', for all that begin like that; --write: into the model, as masks, to be corrected with the brush of the editor
  depth MODEL PICTURE SHEET EDGE X Y [--write]
                                      how far back a sheet has to go for that edge to be drawn at this pixel of the file; --write: it goes there
  patch MODEL FACE EDITED.png OUT.png what was changed by hand in an exported texture, as a patch

--straighten HOW: show, look, judge and export as if every model said so: off, on, or such as size=2,fine=4,mix
                  or tall=2,each, or angle=90,eye=[0.5,1],focal=300, or eye=[0,0.5,1],focal=300 for one eye at that place;
                  but not a model that others have pictures from, as these are straightened already
--version: that of this program, of the format of its files, and the revision, which goes up when something is baked differently
--art: only for a model whose pictures were moved: where its paths begin, instead of where it is itself";

/// As the usual one, but where nobody listens any more, as behind `| head`, it ends without a word.
macro_rules! println {
    ($($t:tt)*) => { say(format_args!($($t)*)) };
}

fn say(text: std::fmt::Arguments) {
    if let Err(e) = std::io::Write::write_fmt(&mut std::io::stdout(), format_args!("{text}\n")) {
        std::process::exit(if e.kind() == std::io::ErrorKind::BrokenPipe { 0 } else { 1 });
    }
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e:#}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let (mut words, mut art, mut mesh) = (Vec::new(), None, false);
    let (mut turned, mut plain, mut write, mut mirrored) = (false, false, false, false);
    let (mut frame, mut straighten, mut places) = (0, None, None);
    let mut step: Option<(String, f32)> = None;
    let mut stand = Stand::default();
    let mut stands = false;
    let (mut from, mut within): (Option<Edge>, Option<f32>) = (None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--art" => art = Some(PathBuf::from(args.next().ok_or("--art needs a folder")?)),
            "--mesh" => mesh = true,
            "--turned" => turned = true,
            "--plain" => plain = true,
            "--write" => write = true,
            "--straighten" => straighten = Some(straightened(&args.next().ok_or("--straighten needs to know how, such as size=2,mix")?)?),
            "--mirrored" => mirrored = true,
            "--places" => {
                let two = args.next().and_then(|p| p.split_once('x').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?])));
                places = Some(two.ok_or("--places needs how many squares ahead and to each side, such as 3x2")?);
            }
            "--step" => {
                let two = args.next().and_then(|s| s.rsplit_once('=').and_then(|(w, p)| Some((w.to_string(), p.parse().ok()?))));
                let two = two.filter(|(_, p)| (0.0..=1.0).contains(p));
                step = Some(two.ok_or("--step needs a word and how much of that is done, from 0 to 1, such as ahead=0.4")?);
            }
            "--from" => from = Some(edge(&args.next().unwrap_or_default())?),
            "--within" => {
                let far = args.next().and_then(|a| a.parse().ok()).filter(|a: &f32| *a > 0.0 && a.is_finite());
                within = Some(far.ok_or("--within needs how far a sheet may reach, such as 0.06")?);
            }
            "--angle" => {
                let angle: Option<f32> = args.next().and_then(|a| a.parse().ok()).filter(|a| (1.0..=170.0).contains(a));
                (stand.angle, stands) = (angle.ok_or("--angle needs degrees, from 1 to 170")?, true);
            }
            "--size" => {
                let two = args.next().and_then(|s| s.split_once('x').and_then(|(w, h)| Some([w.parse().ok()?, h.parse().ok()?])));
                let two = two.filter(|s: &[usize; 2]| s.iter().all(|v| (1..=8192).contains(v)));
                (stand.size, stands) = (two.ok_or("--size needs how many pixels wide and high, such as 1280x960")?, true);
            }
            "--repeat" => {
                let two = args.next().and_then(|p| p.split_once('x').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?])));
                let two = two.filter(|t: &[usize; 2]| t.iter().all(|v| *v <= 32));
                (stand.repeat, stands) = (Some(two.ok_or("--repeat needs how many squares ahead and to each side, such as 5x4")?), true);
            }
            "--frame" => {
                let n: Option<usize> = args.next().and_then(|n| n.parse().ok());
                frame = n.and_then(|n| n.checked_sub(1)).ok_or("--frame needs a number, from 1")?;
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--version" => {
                println!("impure {VERSION}, format {FORMAT}, revision {}", export::REVISION);
                return Ok(());
            }
            // Numbers may begin with a minus as well.
            _ if a.starts_with("--") => return Err(format!("{a} is unknown\n\n{USAGE}").into()),
            _ => words.push(a),
        }
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let art = art.as_deref();
    let open = |file: &str| Target::new(file, art, straighten.as_ref());
    // One model: the only one, or the one that is named.
    let load = |file: &str| open(file)?.model();
    match words[..] {
        ["show", file] => {
            let o = open(file)?;
            if o.name.is_none() {
                movements(&o.all).iter().for_each(|l| println!("{l}"));
            }
            let all = o.models()?;
            for m in &all {
                heading(m, all.len());
                show(m, &remap(m, None));
            }
        }
        ["export", file, to] => {
            let (o, to) = (open(file)?, Path::new(to));
            let o = if o.name.is_none() { o.all } else { Impure::of(o.model()?) };
            if let Some([ahead, side]) = places {
                let how = o.models.iter().filter_map(|m| m.straighten).find(|s| s.eye.is_some() || s.eye_at.is_some());
                let all = how
                    .ok_or("--places needs an eye: --straighten angle=90,eye=[0.5,1],focal=300, or the same in the file")?
                    .places(ahead, side);
                let baked = export::bake_each(&o, &all.iter().map(|p| p.how).collect::<Vec<_>>())?;
                for (p, b) in all.iter().zip(&baked) {
                    b.load()?;
                    b.save(&to.join(format!("{}_{}", p.ahead, p.side)))?;
                }
                baked[0].notes.iter().filter(|n| !n.what.is_little()).for_each(|n| eprintln!("{n}"));
                println!("{} places, each in {}/AHEAD_SIDE", all.len(), to.display());
                return Ok(());
            }
            let baked = export::bake(&o)?;
            // Only what can be loaded again is written.
            let done = baked.load()?;
            baked.save(to)?;
            if mesh {
                export::mesh(&done, to)?;
            }
            baked.notes.iter().filter(|n| !n.what.is_little()).for_each(|n| eprintln!("{n}"));
            println!("{} and {} textures", to.join(export::FILE).display(), baked.pictures.len());
            movements(&done).iter().for_each(|l| println!("{l}"));
        }
        ["unfold", file, face, out] => {
            let m = load(file)?;
            let n = m.faces.iter().position(|f| f.name == face).ok_or_else(|| format!("there is no face {face}"))?;
            let flat = with_neighbours(&m, &remap(&m, None).textures, n, 16);
            // Large enough to be looked at.
            look::enlarged(&flat, (900 / flat.w.max(flat.h)).max(1)).save(Path::new(out))?;
            println!("{out} written");
        }
        ["look", file, out, ref what @ ..] => {
            let o = open(file)?;
            if let ["eye", ref at @ ..] = *what {
                stand.eye = match *at {
                    [] => None,
                    [x, y, z] => Some(Vec3::new(x.parse()?, y.parse()?, z.parse()?)),
                    _ => return Err("eye by itself, or with its place X Y Z".into()),
                };
                if stand.repeat.is_some() && step.is_some() {
                    return Err("--repeat lays it for one spot only, so there is no --step".into());
                }
                let named = o.name.is_some();
                if named && step.is_some() {
                    return Err("--step is for a whole file".into());
                }
                let o = if named { Impure::of(o.model()?) } else { o.all };
                let step = step.as_ref().map(|(word, part)| Movement { word, part: *part });
                eye(&o, frame, Stand { step, over: mirrored, ..stand })?.save(Path::new(out))?;
                println!("{out} written");
                return Ok(());
            }
            if stands || mirrored {
                return Err("--angle, --size, --repeat and --mirrored are for look ... eye".into());
            }
            let from = match *what {
                [] => Some([30.0, 20.0]),
                ["from", yaw, pitch] => Some([yaw.parse()?, pitch.parse()?]),
                _ => None,
            };
            if step.is_some() && (from.is_none() || o.name.is_some()) {
                return Err("--step is for a whole file, looked at from YAW PITCH or by its eye".into());
            }
            let image = match from {
                Some([yaw, pitch]) if o.name.is_none() => {
                    let r: Vec<Remap> = o.all.models.iter().map(|m| remap(m, None).frame(m, frame)).collect();
                    let step = step.as_ref().map(|(word, part)| Movement { word, part: *part });
                    there(&o.all, [yaw, pitch], step);
                    look::object_during(&o.all, &r, yaw, pitch, plain, step)?
                }
                _ => look(&o.model()?, what, plain, frame)?,
            };
            image.save(Path::new(out))?;
            println!("{out} written");
        }
        ["where", file, picture, x, y] => {
            let m = load(file)?;
            let n = m.pictures.iter().position(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            match look::laid(&m, n, Vec2::new(x.parse()?, y.parse()?)) {
                Some((f, on)) => {
                    let at = m.faces[f].at(on * m.faces[f].size);
                    println!(
                        "{} [{}, {}], in space [{}, {}, {}]",
                        m.faces[f].name,
                        round(on.x),
                        round(on.y),
                        round(at.x),
                        round(at.y),
                        round(at.z)
                    );
                }
                None => println!("on no face"),
            }
        }
        ["where", file, picture, face, u, v] => {
            let m = load(file)?;
            let n = m.pictures.iter().position(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            let f = m.faces.iter().position(|f| f.name == face).ok_or_else(|| format!("there is no face {face}"))?;
            match taken(&m, n, f, Vec2::new(u.parse()?, v.parse()?) * m.faces[f].size) {
                Some(at) => println!("{picture} [{:.2}, {:.2}]", at.x, at.y),
                None => println!("not in the picture"),
            }
        }
        ["kinds", file, picture] => {
            let m = load(file)?;
            let n = m.pictures.iter().position(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            let image = &m.pictures[n].image;
            let found = kinds(&open(file)?.table()?, n, [image.w, image.h])?;
            for k in &found {
                let few = if k.measured < 2 * k.knobs { "   (few anchors for so many numbers: says little)" } else { "" };
                println!(
                    "{:13} {:.2} pixels apart, {} numbers from {}{few}\n    projection = {}",
                    k.name, k.after, k.knobs, k.measured, k.projection
                );
            }
            let table = open(file)?.table()?;
            if deep(&table, n) {
            } else if let Some(far) = unparallel(&table, n).filter(|&far| far > ODD) {
                println!(
                    "\nWithout perspective these anchors stay {far:.1} pixels apart at best, whichever way it is laid on: so there is one"
                );
            } else {
                println!("\nAll anchors lie in one plane, so this cannot be told from them: tie places on another face as well");
            }
            if write {
                let (o, mut d) = open(file)?.document()?;
                d.set(&impure::path!["picture", n, "projection"], found[0].projection.parse::<impure::edit::Value>()?)?;
                std::fs::write(&o, d.text())?;
                println!("\nthe first is written into {file}");
            }
        }
        ["duplicate", file, picture] => {
            let m = load(file)?;
            let n = m.pictures.iter().position(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            let (o, mut d) = open(file)?.document()?;
            let new = d.duplicate(n, mirrored.then_some((m.pictures[n].image.w as f64, &m.faces[..])))?;
            // Only what can be loaded again is written.
            Impure::parse(&d.text(), &o, |f| Image::load(&art.or(o.parent()).unwrap_or(Path::new("")).join(f)))?;
            std::fs::write(&o, d.text())?;
            println!("{} written into {file}", load(file)?.pictures[new].name);
        }
        ["own", file, ref part @ ..] => {
            let t = open(file)?;
            // Of a part one has to know of which model.
            let models = if t.name.is_none() && part.is_empty() { (0..t.all.models.len()).collect() } else { vec![t.number()?] };
            let mut text = std::fs::read_to_string(&t.file)?;
            for n in models {
                let mut d = Document::of(&text, Some(n))?;
                let name = &t.all.models[n].name;
                let names = d.part_names()?;
                let wanted: Vec<usize> = match *part {
                    [] => (0..names.len()).collect(),
                    [part] => vec![names.iter().position(|n| n == part).ok_or_else(|| format!("there is no part {part}"))?],
                    _ => return Err("one part, or none for all".into()),
                };
                for k in wanted {
                    let done = d.own_shape(k)?;
                    let part = if names[k].is_empty() { "its shape" } else { &names[k] };
                    println!("{name}: {part} {}", if done { "is geometry of its own now" } else { "was geometry of its own already" });
                }
                text = d.text();
            }
            // Only what can be loaded again is written.
            Impure::parse(&text, &t.file, |f| Image::load(&art.or(t.file.parent()).unwrap_or(Path::new("")).join(f)))?;
            std::fs::write(&t.file, text)?;
            println!("{} written", t.file.display());
        }
        ["sides", file, picture, times] => {
            let m = load(file)?;
            let n = m.pictures.iter().position(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            let (o, mut d) = open(file)?.document()?;
            d.all_sides(n, times.parse().map_err(|_| "from 2 sides or from 4")?, &m.faces)?;
            // Only what can be loaded again is written.
            Impure::parse(&d.text(), &o, |f| Image::load(&art.or(o.parent()).unwrap_or(Path::new("")).join(f)))?;
            std::fs::write(&o, d.text())?;
            println!("written into {file}");
        }
        ["judge", file] => {
            let t = open(file)?;
            // Of a model that is shown again and again, each time turned further.
            let quarters = t
                .all
                .shows
                .iter()
                .filter(|s| s.turn != 0.0 && s.step.is_none())
                .map(|s| t.all.models[s.model].name.clone())
                .collect::<Vec<_>>();
            let all = t.models()?;
            for m in &all {
                heading(m, all.len());
                judge(m, quarters.contains(&m.name));
            }
        }
        ["redraw", file, to] => redraw(&load(file)?, Path::new(to))?,
        ["vary", file, what, from, to, step] => vary(file, art, what, [from.parse()?, to.parse()?, step.parse()?])?,
        ["fit", file, picture, ref what @ ..] => {
            let m = load(file)?;
            let n = m.pictures.iter().position(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            let table = open(file)?.table()?;
            let all = groups(&table, n);
            if let Some(w) = what.iter().find(|w| !all.iter().any(|g| g.name == **w)) {
                let names: Vec<&str> = all.iter().map(|g| g.name.as_str()).collect();
                return Err(format!("{w} cannot be found for {picture}; there is {}", names.join(", ")).into());
            }
            let wanted: Vec<&Group> =
                all.iter().filter(|g| if what.is_empty() { g.usual } else { what.contains(&g.name.as_str()) }).collect();
            let knobs: Vec<Vec<Step>> = wanted.iter().flat_map(|g| g.knobs.iter().cloned()).collect();
            let found = fit(&table, n, &knobs, [m.pictures[n].image.w, m.pictures[n].image.h])?;
            let mut values = found.values.iter();
            for g in wanted {
                let of: Vec<String> = values.by_ref().take(g.knobs.len()).map(|v| format!("{v:.4}")).collect();
                println!("{} = {}", g.name, of.join(", "));
            }
            if write {
                let (o, mut d) = open(file)?.document()?;
                d.put_fit(n, &knobs, &found.values)?;
                std::fs::write(&o, d.text())?;
                println!("\nwritten into {file}");
            }
            println!("\n{:.2} pixels apart before, {:.2} now", found.before, found.after);
            for (i, (l, off)) in m.pictures[n].anchors.iter().zip(&found.anchors).enumerate() {
                let on: Vec<String> = l.on.iter().map(|p| *p / m.faces[l.face].size).map(|p| format!("{:.3}, {:.3}", p.x, p.y)).collect();
                println!("  {:3}  {off:5.2}  {} {}", i + 1, m.faces[l.face].name, on.join(" - "));
            }
            if found.measured < knobs.len() {
                println!("{} numbers from {} measurements: not all of them are determined, tie more places", knobs.len(), found.measured);
            }
        }
        ["cut", file, picture, part] if from.is_some() || within.is_some() => {
            let (Some(from), Some(within)) = (from, within) else {
                return Err("cut needs both: --from top, bottom, left or right, and --within how far".into());
            };
            let m = load(file)?;
            let own = |n: &str| n == part || n.rsplit_once('.').is_some_and(|n| n.0 == part);
            let sheets: Vec<usize> = (0..m.faces.len()).filter(|&f| m.faces[f].sheet && own(&m.faces[f].name)).collect();
            if sheets.is_empty() {
                return Err(format!("{part} has no sheets").into());
            }
            let is = |n: &str| picture.strip_suffix('*').map_or(n == picture, |begin| n.starts_with(begin));
            let mut pictures: Vec<usize> = (0..m.pictures.len()).filter(|&k| is(&m.pictures[k].name) && !m.pictures[k].off).collect();
            if pictures.is_empty() {
                return Err(format!("there is no picture {picture}").into());
            }
            // A sheet is cut by what shows it first. Whatever only fills in beside that gets the same mask, or it would fill what was cut.
            pictures.sort_by(|&a, &b| m.pictures[b].weight.total_cmp(&m.pictures[a].weight));
            let mut made: Vec<(usize, Cut)> = Vec::new();
            for &k in &pictures {
                let left: Vec<usize> = sheets.iter().copied().filter(|&f| made.iter().all(|(_, c)| c.face != f)).collect();
                made.extend(cut_from(&m, k, &left, from, within).into_iter().map(|c| (k, c)));
            }
            if made.is_empty() {
                return Err(format!("{picture} shows nothing of {part} there").into());
            }
            made.sort_by_key(|(_, c)| c.face);
            let mut all: Vec<(usize, usize, Mask)> = Vec::new();
            for (k, c) in &made {
                let (name, by) = (&m.faces[c.face].name, &m.pictures[*k].name);
                let straight = if c.at_limit > 0.25 {
                    ": straight there, as no gap was found before. Let it reach further, or use the brush"
                } else {
                    ""
                };
                println!("{name}: {:.0} % of its line is as far out as it may be, by {by}{straight}", c.at_limit * 100.0);
                all.push((*k, c.face, c.mask.clone()));
                for &other in pictures.iter().filter(|&o| o != k && m.pictures[*o].shows.as_ref().is_none_or(|s| s.contains(&c.face))) {
                    let (p, q) = (&m.pictures[*k], &m.pictures[other]);
                    let at =
                        |p: &Picture| m.faces[c.face].outline().iter().map(|&on| p.place(&m.faces, c.face, on)).collect::<Option<Vec<_>>>();
                    let alike = at(p).zip(at(q)).is_some_and(|(a, b)| a.iter().zip(&b).all(|(a, b)| a.distance(*b) < 0.01));
                    if alike {
                        println!("  and the same for {}", q.name);
                        all.push((other, c.face, c.mask_of(q.image.w, q.image.h)));
                    } else {
                        println!("  but not for {}, which has it in another place: see to that by hand", q.name);
                    }
                }
            }
            if !write {
                println!("\nNothing is written. With --write each becomes a mask in {file}");
                return Ok(());
            }
            let (o, mut d) = open(file)?.document()?;
            for (k, face, mask) in &all {
                let (name, p) = (&m.faces[*face].name, &m.pictures[*k]);
                // Somebody may have corrected it.
                if p.is_masked(*face) {
                    return Err(format!(
                        "{name} has a mask in {} already: take that out first, if it is to be made anew. Nothing is written",
                        p.name
                    )
                    .into());
                }
                d.add_filter(*k, &format!("{{ kind = \"mask\", faces = [{name:?}], rows = {} }}", mask.text()))?;
            }
            // Only what can be loaded again is written.
            Impure::parse(&d.text(), &o, |f| Image::load(&art.or(o.parent()).unwrap_or(Path::new("")).join(f)))?;
            std::fs::write(&o, d.text())?;
            println!("\n{} masks written into {file}. Look at it from aside, and correct them in the editor", all.len());
        }
        ["depth", file, picture, sheet, held, x, y] => {
            let m = load(file)?;
            let k = m.pictures.iter().position(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            let f = m.faces.iter().position(|f| f.name == sheet).ok_or_else(|| format!("there is no face {sheet}"))?;
            let p = &m.pictures[k];
            let at = p.filters.forth(Some(f), Vec2::new(x.parse()?, y.parse()?), p.image.w as f32);
            let by = back_to(&m, k, f, edge(held)?, at)
                .ok_or_else(|| format!("the {held} edge of {sheet} never comes to that pixel, however far it goes"))?;
            println!("{sheet} has to go {:.4} {}", by.abs(), if by < 0.0 { "to the front" } else { "back" });
            if write {
                let (o, mut d) = open(file)?.document()?;
                d.move_back(sheet, by.into())?;
                Impure::parse(&d.text(), &o, |f| Image::load(&art.or(o.parent()).unwrap_or(Path::new("")).join(f)))?;
                std::fs::write(&o, d.text())?;
                println!("written into {file}");
            }
        }
        ["cut", file, picture, part] => {
            let m = load(file)?;
            let p = m.pictures.iter().find(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            let of = |n: &str| n.rsplit_once('.').map_or("", |n| n.0) == part;
            let sheets: Vec<usize> = (0..m.faces.len()).filter(|&f| m.faces[f].sheet && of(&m.faces[f].name)).collect();
            let made =
                propose(p, &m.faces, &sheets, turned).ok_or_else(|| format!("{part} has no two sheets, or {picture} shows nothing"))?;
            println!("For the filters of {picture}:\n");
            let names: Vec<String> = sheets.iter().map(|&f| m.faces[f].name.clone()).collect();
            made.filters(&names).iter().for_each(|f| println!("    {f},"));
            println!("\nHow much further back than now, by where their feet are drawn:\n");
            for (n, b) in names.iter().zip(&made.back) {
                println!("  {n}: {}", b.map_or("its foot is not in the picture".into(), |b| format!("{b:+.3}")));
            }
        }
        ["patch", file, face, edited, out] => {
            let m = load(file)?;
            let n = m.faces.iter().position(|f| f.name == face).ok_or_else(|| format!("there is no face {face}"))?;
            // The one without a number in its name is the first frame.
            let t = &remap(&m, None).frame(&m, 0).textures[n];
            // Of a sheet only a part was written.
            let p = patch(t, &export::whole(&m.faces[n], t, Image::load(Path::new(edited))?))?;
            let changed = p.px.iter().filter(|c| c[3] > 0).count();
            p.save(Path::new(out))?;
            println!("{out} written, {changed} texels changed. For the model, with the path as seen from the folder of the pictures:\n");
            println!("[[model.patch]]\nface = {:?}\nfile = {:?}\nmade_for = {:?}", face, out, t.made_for);
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

/// The words of all movements, as any will do and a wrong one is only seen in the game, and whether what comes lies where something goes.
fn movements(o: &Impure) -> Vec<String> {
    let mut out = Vec::new();
    let scene = o.scene();
    let goes: Vec<usize> = scene.of.iter().zip(scene.places()).filter(|(p, _)| o.shows[p.show].step.is_none()).map(|(_, &at)| at).collect();
    for word in steps(&o.shows) {
        let of = |p: &impure::object::Part| o.shows[p.show].step.as_deref() == Some(word);
        let comes: Vec<usize> = scene.of.iter().zip(scene.places()).filter(|(p, _)| of(p)).map(|(_, &at)| at).collect();
        let on = comes.iter().filter(|at| goes.contains(at)).count();
        out.push(format!("step {word}: {on} of {} faces come where another one goes", comes.len()));
        // A game turns over all of an object, or nothing.
        let over: Vec<bool> = ways(&o.shows, word).iter().map(|w| w.1.mirror).collect();
        if over.contains(&true) && over.contains(&false) {
            out.push(format!(
                "step {word}: some of it is turned over and some is not, so one of these jumps at the end; that needs two files"
            ));
        }
    }
    out
}

/// From where the textures are made for, and in words where that is: a game whose eye is elsewhere shows pixels that lean.
fn eye(o: &Impure, frame: usize, stand: Stand) -> Result<Image> {
    if let Some(s) = stand.step {
        known(o, s.word);
    }
    // Those that others have pictures from are done already.
    let shown = |n: usize| o.shows.iter().any(|s| s.model == n);
    let none = || Remap { textures: Vec::new(), warnings: Vec::new() };
    let r: Vec<Remap> = o.models.iter().enumerate().map(|(n, m)| if shown(n) { remap(m, None).frame(m, frame) } else { none() }).collect();
    let (image, eye, look) = look::from_eye(o, &r, stand);
    let place = |v: Vec3| format!("[{}, {}, {}]", round(v.x), round(v.y), round(v.z));
    if stand.eye.is_some() {
        println!("From {}, looking level, {:.1} degrees from top to bottom", place(eye.at), stand.angle);
    } else if eye.said {
        println!("The eye is at {} in the file, looking level, and sees {:.1} degrees from top to bottom", place(eye.at), stand.angle);
        println!("The game's has to be at the same place above the floor and behind the near edge, or pixels lean and are not even");
    } else {
        println!("The file does not say where its eye is, so this is from about where one would stand: {}", place(eye.at));
        if o.models.iter().any(|m| m.resolved) {
            println!("It is an exported file, which never says it: look at the one it was made from");
        } else {
            println!("Say where it is in the game: look FILE OUT.png eye X Y Z");
        }
    }
    if stand.step.is_some() || stand.over {
        println!("At this moment it is at {}, turned {:.1} degrees to the left", place(look.eye), round(look.yaw));
    }
    Ok(image)
}

/// Says so if no movement is called that.
fn known(o: &Impure, word: &str) {
    let words = steps(&o.shows);
    if !words.contains(&word) {
        let known = if words.is_empty() { "nothing is said about steps".into() } else { format!("there is {}", words.join(", ")) };
        println!("nothing comes during {word}: {known}");
    }
}

/// How much of what is there from somewhere.
fn there(o: &Impure, from: [f32; 2], step: Option<Movement>) {
    let Some(step) = step else {
        let there = o.shows.iter().map(|s| (&o.models[s.model].name, s.much(from))).filter(|s| s.1 > 0.0);
        there.for_each(|(name, much)| println!("{name} {:.0} %", much * 100.0));
        return;
    };
    known(o, step.word);
    let scene = o.scene();
    let much = scene.much_during(from, Some(step));
    for (n, s) in o.shows.iter().enumerate() {
        // Those of one show need not all come at the same time.
        let mut parts: Vec<(i32, usize)> = Vec::new();
        for m in scene.of.iter().zip(&much).filter(|(p, _)| p.show == n).map(|(_, m)| (m * 100.0).round() as i32) {
            match parts.iter_mut().find(|p| p.0 == m) {
                Some(p) => p.1 += 1,
                None => parts.push((m, 1)),
            }
        }
        if parts.iter().any(|p| p.0 > 0) {
            let parts: Vec<String> = parts.iter().map(|(m, count)| format!("{m} % of {count} faces")).collect();
            let what = if s.step.is_some() { "comes" } else { "is there" };
            println!("{} {what}: {}", o.models[s.model].name, parts.join(", "));
        }
    }
}

/// Also says in words where the corners are: these need not be read off.
fn look(m: &Model, what: &[&str], plain: bool, frame: usize) -> Result<Image> {
    let picture = |name: &str| m.pictures.iter().position(|p| p.name == name).ok_or_else(|| format!("there is no picture {name}"));
    let face = |name: &str| m.faces.iter().position(|f| f.name == name).ok_or_else(|| format!("there is no face {name}"));
    let on = |f: usize, p: Vec2| p / m.faces[f].size;
    let r = remap(m, None).frame(m, frame);
    Ok(match *what {
        [] => look::model(m, &r, 30.0, 20.0, plain)?,
        ["from", yaw, pitch] => look::model(m, &r, yaw.parse()?, pitch.parse()?, plain)?,
        ["picture", name, ref part @ ..] => {
            let n = picture(name)?;
            let part = match *part {
                [] => None,
                [l, t, r, b] => Some([l.parse()?, t.parse()?, r.parse()?, b.parse()?]),
                _ => return Err("a part is LEFT TOP RIGHT BOTTOM".into()),
            };
            println!(
                "{name}: {} x {} pixels. Corners of the faces, and where in it they are taken from now:",
                m.pictures[n].image.w, m.pictures[n].image.h
            );
            for f in shown(m, n) {
                let one = |&p: &Vec2| {
                    let (o, to) = (on(f, p), taken(m, n, f, p)?);
                    Some(format!("[{}, {}] at [{:.1}, {:.1}]", round(o.x), round(o.y), to.x, to.y))
                };
                println!("  {}: {}", m.faces[f].name, m.faces[f].outline().iter().filter_map(one).collect::<Vec<_>>().join(", "));
            }
            let count = m.pictures[n].frames.len();
            if count > 0 {
                println!("This is frame {} of {count}", frame + 1);
            }
            look::picture(m, n, Look { part, plain, frame })
        }
        ["face", name, ref of @ ..] => {
            let n = face(name)?;
            let of = of.first().map(|p| picture(p)).transpose()?;
            let corners: Vec<String> =
                m.faces[n].outline().iter().map(|&p| on(n, p)).map(|p| format!("[{}, {}]", round(p.x), round(p.y))).collect();
            println!("{name}: corners {}", corners.join(", "));
            look::face(m, &r, n, of, Look { part: None, plain, frame })
        }
        ["tiles", name, ref how @ ..] => {
            let n = face(name)?;
            let (mut times, mut mirrored) = ([3, 3], Mirrored::None);
            for word in how {
                match (*word, word.split_once('x').map(|(a, b)| (a.parse::<usize>(), b.parse::<usize>()))) {
                    ("columns", _) => mirrored = Mirrored::Columns,
                    ("rows", _) => mirrored = Mirrored::Rows,
                    ("checker", _) => mirrored = Mirrored::Checker,
                    (_, Some((Ok(w), Ok(h)))) if (1..=50).contains(&w) && (1..=50).contains(&h) => times = [w, h],
                    _ => return Err(format!("{word}? How many, such as 3x3, and columns, rows or checker").into()),
                }
            }
            let s = impure::judge::seams(&r.textures[n]);
            let percent = |v: Option<f32>| v.map_or("nothing there".into(), |v| format!("{:.1} %", v * 100.0));
            println!("{name}: how far colours are apart from one texel to the next");
            println!(
                "  to the side  {} within, {} at the seam; beside itself mirrored it always fits",
                percent(s.within[0]),
                percent(s.beside)
            );
            println!(
                "  downwards    {} within, {} at the seam, {} if every other row is mirrored",
                percent(s.within[1]),
                percent(s.below),
                percent(s.below_mirrored)
            );
            look::tiles(m, &r, n, times, mirrored)
        }
        _ => return Err(format!("look at what?\n\n{USAGE}").into()),
    })
}

fn round(v: f32) -> f32 {
    (v * 1e4).round() / 1e4
}

/// With so much of it beside the model a picture is one of something larger.
const MORE: f32 = 0.6;

/// So far off on average, in pixels, and a face is not where the projection has it.
const OFF: f32 = 2.0;

/// At the commas, but not at those within brackets.
fn parts(text: &str) -> Vec<&str> {
    let mut deep = 0;
    let at = |c: char| {
        deep += i32::from(c == '[') - i32::from(c == ']');
        c == ',' && deep == 0
    };
    text.split(at).collect()
}

/// As one sees a face from outside.
fn edge(word: &str) -> Result<Edge> {
    Ok(match word {
        "top" => Edge::Top,
        "bottom" => Edge::Bottom,
        "left" => Edge::Left,
        "right" => Edge::Right,
        _ => return Err(format!("which edge is {word}? top, bottom, left or right").into()),
    })
}

/// `off`, or `size=2,fine=4,mix`, as it would stand in the file.
fn straightened(how: &str) -> Result<toml::Table> {
    if how == "off" {
        return Ok(toml::Table::from_iter([("off".to_string(), true.into())]));
    }
    let word = |w: &str| if w.contains('=') { w.to_string() } else { format!("{w} = true") };
    let text = if how == "on" { String::new() } else { parts(how).into_iter().map(word).collect::<Vec<_>>().join("\n") };
    let table: toml::Table = toml::from_str(&text).map_err(|_| format!("--straighten {how}? on, off, or such as size=2,fine=4,mix"))?;
    table.clone().try_into::<impure::straighten::Straighten>().map_err(|e| format!("--straighten {how}: {}", e.message()))?;
    Ok(table)
}

/// Which one it is, if there are several.
fn heading(m: &Model, of: usize) {
    if of > 1 {
        println!("[{}]", m.name);
    }
}

fn judge(m: &Model, quarters: bool) {
    let r = remap(m, None);
    let (mut said, mut looked) = (0, 0);
    let percent = |v: f32| format!("{:.1} %", v * 100.0);
    for v in impure::judge::pictures(m, &r) {
        let p = &m.pictures[v.picture];
        looked += 1;
        said += v.turned.len() + usize::from(v.folded > 0.0) + v.faces.iter().filter(|f| f.1 > OFF && f.2 > 1).count();
        println!("{}", p.name);
        let known: Vec<(usize, f32)> = v.anchors.iter().enumerate().filter_map(|(i, l)| Some((i + 1, (*l)?))).collect();
        if let Some(worst) = known.iter().max_by(|a, b| a.1.total_cmp(&b.1)) {
            let mean = known.iter().map(|l| l.1).sum::<f32>() / known.len() as f32;
            println!(
                "  anchors     {} of them, {mean:.1} pixels apart before they bend it, number {} most: {:.1}",
                v.anchors.len(),
                worst.0,
                worst.1
            );
            for &(f, off, count) in &v.faces {
                let says = if off > OFF && count > 1 { "   <- the projection does not hold for this face" } else { "" };
                println!("            {:20} {off:.1}{says}", m.faces[f].name);
            }
        } else {
            println!("  anchors     none");
        }
        if p.scene {
            println!("  outline   it shows more than the model; {} shape where nothing is drawn", percent(v.extra));
        } else {
            let more = if v.missing > MORE { ". If it shows more than the model, say `scene = true`" } else { "" };
            let (missing, extra) = (percent(v.missing), percent(v.extra));
            println!("  outline   {missing} drawn where there is no shape, {extra} shape where nothing is drawn{more}");
        }
        for n in &v.turned {
            println!("  turned    anchor {} runs the other way in the picture than on the model: turn its places in `at` round", n + 1);
        }
        if v.folded > 0.0 {
            let by = v.fold.iter().map(|(at, by)| {
                let by: Vec<String> = by.iter().map(|l| (l + 1).to_string()).collect();
                format!(", most near [{:.1}, {:.1}], by anchors {}", at.x, at.y, by.join(" and "))
            });
            println!("  folded    {} of it: anchors pull in different ways{}", percent(v.folded), by.collect::<String>());
        }
        if v.others.1 > 0 {
            println!("  others    {} apart from what other pictures make of the same {} pixels", percent(v.others.0), v.others.1);
        }
    }
    said += unseen(m, &r);
    for h in impure::judge::holes(m, &r) {
        said += 1;
        println!("open: {} texels of {}, {}, most around [{:.2}, {:.2}]", h.count, m.faces[h.face].name, percent(h.share), h.at.x, h.at.y);
    }
    for (n, density) in impure::judge::thin(m, &r) {
        let f = &m.faces[n];
        let flat = f.is_flat() && f.normal().y.abs() > 0.99;
        // Drawn from one side a floor is always coarse in depth, and there is no opposite one.
        let what = match flat {
            true if quarters => continue,
            true => "It lies flat, so it is coarse in depth: show it again for each quarter, as in samples/floor.toml",
            false => "If it is as the opposite one: duplicate --mirrored",
        };
        said += 1;
        println!("thin: {} has {density:.2} pixels to a texel, no picture sees it well. {what}", f.name);
    }
    r.warnings.iter().for_each(|w| println!("{}", w.1));
    said += odd(m);
    let faces = r.textures.iter().filter(|t| t.base.is_some()).count();
    let found = match said + r.warnings.len() {
        0 => "nothing to complain about".to_string(),
        1 => "one thing to look at".to_string(),
        n => format!("{n} things to look at"),
    };
    let many = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    println!("{} on {}: {found}", many(looked, "picture"), many(faces, "face"));
}

/// A file, or one of the models in it: `grass.toml:blades`.
struct Target {
    file: PathBuf,
    name: Option<String>,
    all: Impure,
}

impl Target {
    /// `straighten`: instead of what the file says about that.
    fn new(word: &str, art: Option<&Path>, straighten: Option<&toml::Table>) -> Result<Target> {
        let (file, name) = match word.rsplit_once(':') {
            Some((file, name)) if !Path::new(word).exists() => (file, Some(name.to_string())),
            _ => (word, None),
        };
        let file = PathBuf::from(file);
        let all = match straighten {
            None => Impure::load(&file, art)?,
            Some(how) => {
                let mut table = read(&std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?)?;
                let own = models(&table)?;
                let from = (0..own.len()).map(|n| sources(&own, n)).collect::<Result<Vec<_>>>()?.concat();
                let all = table.get_mut("model").and_then(|m| m.as_array_mut()).into_iter().flatten().filter_map(|m| m.as_table_mut());
                for (_, m) in all.enumerate().filter(|(n, _)| !from.contains(n)) {
                    m.insert("straighten".into(), how.clone().into());
                }
                let art = art.or(file.parent()).unwrap_or(Path::new(""));
                Impure::parse(&toml::to_string(&table)?, &file, |f| Image::load(&art.join(f)))?
            }
        };
        let t = Target { file, name, all };
        if t.name.is_some() {
            t.number()?;
        }
        Ok(t)
    }

    fn number(&self) -> Result<usize> {
        let names = || self.all.models.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", ");
        match &self.name {
            Some(n) => {
                self.all.models.iter().position(|m| m.name == *n).ok_or_else(|| format!("there is no model {n}, but {}", names()).into())
            }
            None if self.all.models.len() == 1 => Ok(0),
            None => Err(format!("which model? {}:NAME, with one of {}", self.file.display(), names()).into()),
        }
    }

    fn model(mut self) -> Result<Model> {
        let n = self.number()?;
        Ok(self.all.models.swap_remove(n))
    }

    /// The one that is named, or all.
    fn models(self) -> Result<Vec<Model>> {
        if self.name.is_some() {
            return Ok(vec![self.model()?]);
        }
        if self.all.models.len() > 1 {
            println!("{}: {} models, shown {} times\n", self.all.name, self.all.models.len(), self.all.shows.len());
        }
        Ok(self.all.models)
    }

    /// What the file says of the model.
    fn table(&self) -> Result<toml::Table> {
        let all = read(&std::fs::read_to_string(&self.file)?)?;
        Ok(models(&all)?.swap_remove(self.number()?).1)
    }

    /// To change it, and the file it is in.
    fn document(&self) -> Result<(PathBuf, Document)> {
        let n = self.number()?;
        let d = Document::of(&std::fs::read_to_string(&self.file)?, Some(n))?;
        Ok((self.file.clone(), d))
    }
}

fn show(m: &Model, r: &Remap) {
    let percent = |v: f32| format!("{:.0} %", v * 100.0);
    for (n, (f, t)) in m.faces.iter().zip(&r.textures).enumerate() {
        let lost = lost(m, t, n);
        if let Some(of) = t.same {
            println!("{}: the same as {}", f.name, m.faces[of].name);
            continue;
        }
        let mut line = format!("{}: {} x {}", f.name, t.w, t.h);
        for (what, is) in
            [("open", Source::Open), ("empty as meant", Source::Empty), ("filled", Source::Filled), ("patched", Source::Patch)]
        {
            let share = t.share(|t| t.source == is);
            if share > 0.0 {
                line += &format!(", {what} {}", percent(share));
            }
        }
        if t.base.is_some() {
            line += &format!(", density {:.2}", t.mean_density());
        }
        if let Some(d) = drawn(m, n, t) {
            line += &format!(", a drawn pixel takes {:.1} x {:.1} texels", d.across[1], d.down[1]);
        }
        println!("{line}");
        for (k, (p, s)) in m.pictures.iter().zip(&t.scores).enumerate().filter(|(_, (_, s))| s.shows > 0.0) {
            let tone = s.tone.map_or(String::new(), |t| format!("  tone {:.2} {:.2} {:.2}", t[0], t[1], t[2]));
            let base = if t.base == Some(k) { "*" } else { " " };
            println!(
                "  {base} {:20} shows {:>5}  worth {:.2}  used {:>5}  lost {:>5}{tone}",
                p.name,
                percent(s.shows),
                s.worth,
                percent(s.used),
                percent(lost[k])
            );
        }
    }
    if m.straighten.is_some_and(|s| m.faces.iter().any(|f| s.projects(f))) {
        println!(
            "lost: no fault here. Seen from the eye, a place has only so many pixels, and the further away it is the fewer. It says how much \
             of the art one does not see there, and 90 % is usual a few squares ahead"
        );
    }
    unseen(m, r);
    r.warnings.iter().for_each(|w| println!("{}", w.1));
    odd(m);
}

/// What is said and does nothing or is hardly meant, and parts that depend on a shape the library has built in. How many of the first.
fn odd(m: &Model) -> usize {
    let odd = export::odd(m);
    odd.iter().for_each(|n| println!("{n}"));
    for (part, kind) in &m.built_in {
        let what = impure::export::Remark::BuiltIn(kind);
        println!("{}", export::Note { model: m.name.clone(), face: part.clone(), what });
    }
    odd.len()
}

/// Pictures that have nothing for a face they are meant for, and why.
fn unseen(m: &Model, r: &Remap) -> usize {
    let all = impure::judge::unseen(m, r);
    for &(k, n, why) in &all {
        println!("nothing: {} is meant for {}, but {why}", m.pictures[k].name, m.faces[n].name);
    }
    all.len()
}

/// Beside each other: the picture, the model, what differs; then the model without this picture, and what differs then.
fn redraw(m: &Model, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    let sight = Sight::new(m);
    let r = sight.remap(m, None);
    println!("{:20} {:>8} {:>8} {:>8} {:>8}   by the others: {:>6} {:>8}", "", "apart", "bare", "missing", "extra", "apart", "bare");
    for (n, p) in m.pictures.iter().enumerate().filter(|(_, p)| p.tells()) {
        let (own, others) = (Check::new(m, &r, p), Check::by_the_others(m, &sight, n));
        let [a, b] = [own.sum(), others.sum()];
        println!(
            "{:20} {:>6.1} % {:>8} {:>8} {:>8}                  {:>4.1} % {:>8}",
            p.name,
            a.apart * 100.0,
            a.bare,
            a.missing,
            a.extra,
            b.apart * 100.0,
            b.bare
        );
        let (w, gap) = (p.image.w, 4);
        let images = [&p.image, &own.image, &differences(&own, w), &others.image, &differences(&others, w)];
        let sheet = Image::from_fn((w + gap) * images.len() - gap, p.image.h, |x, y| {
            let (k, x) = (x / (w + gap), x % (w + gap));
            if x < w { images[k].get(x, y) } else { [255; 4] }
        });
        sheet.save(&to.join(format!("{}.png", p.name)))?;
    }
    println!("\nmisfit of the shape: {:.4}\npictures written into {}", misfit(m), to.display());
    Ok(())
}

fn differences(c: &Check, w: usize) -> Image {
    let color = |f: &Fit| match f {
        Fit::Nothing => [0; 4],
        Fit::Apart(a) => {
            let v = (a.sqrt() * 255.0) as u8;
            [v, v, v, 255]
        }
        Fit::Bare => [120, 60, 200, 255],
        Fit::Missing => [255, 60, 60, 255],
        Fit::Extra => [60, 160, 255, 255],
    };
    Image { w, h: c.fit.len() / w.max(1), px: c.fit.iter().map(color).collect() }
}

fn vary(file: &str, art: Option<&Path>, what: &str, [from, to, step]: [f64; 3]) -> Result<()> {
    if !(step > 0.0 && to >= from) || (to - from) / step > 1000.0 {
        return Err("the values must go up from FROM to TO, in at most 1000 steps".into());
    }
    let target = Target::new(file, art, None)?;
    let (mut all, n) = (models(&read(&std::fs::read_to_string(&target.file)?)?)?, target.number()?);
    let table = all[n].1.clone();
    let art = art.or(target.file.parent()).unwrap_or(Path::new(""));
    // What does not change is resolved once.
    let mut cutouts = Cutouts::default();
    let mut best: Option<(f64, f32)> = None;
    let mut worst = 0f32;
    for k in 0..=((to - from) / step + 1e-6) as usize {
        let v = from + step * k as f64;
        let mut t = toml::Value::Table(table.clone());
        let mut at = &mut t;
        for part in what.split('.') {
            let next = match part.parse::<usize>() {
                Ok(n) => at.get_mut(n),
                Err(_) => at.get_mut(part),
            };
            at = next.ok_or_else(|| format!("the model has no {what}: nothing at {part:?}"))?;
        }
        if !at.is_float() && !at.is_integer() {
            return Err(format!("{what} is no number").into());
        }
        *at = toml::Value::Float(v);
        all[n].1 = t.try_into()?;
        let fit = misfit(&cutouts.model(&all, n, |f| Image::load(&art.join(f)))?);
        println!("{v:>10.4}  {fit:.4}");
        worst = worst.max(fit);
        if best.is_none_or(|b| fit < b.1) {
            best = Some((v, fit));
        }
    }
    match best {
        Some((_, fit)) if worst - fit < 1e-6 => println!("\nno best: it is the same for each, so nothing here can tell"),
        Some((v, fit)) => println!("\nbest: {v:.4}, misfit {fit:.4}"),
        None => println!("\nno values to try"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_if_only_some_of_it_is_turned_over() {
        let model =
            |name: &str| format!("[[model]]\nname = \"{name}\"\n[[model.part]]\nshape = {{ kind = \"block\", size = [1, 1, 1] }}\n");
        let show = |name: &str, more: &str| format!("[[show]]\nmodel = \"{name}\"\n{more}");
        let lines = |ceiling: &str| {
            let shows = [("floor", ""), ("ceiling", ""), ("floor", "step = \"ahead\"\nmirror = true\n"), ("ceiling", ceiling)];
            let shows: String = shows.iter().map(|(name, more)| show(name, more)).collect();
            let text = format!("format = 1\n{shows}{}{}", model("floor"), model("ceiling"));
            movements(&Impure::parse(&text, Path::new("a.toml"), |_| Err("no pictures".into())).unwrap())
        };
        assert_eq!(lines("step = \"ahead\"\nmirror = true\n").len(), 1);
        let differ = lines("step = \"ahead\"\n");
        assert!(differ.len() == 2 && differ[1].contains("needs two files"), "{differ:?}");
    }
}
