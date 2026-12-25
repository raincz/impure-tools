//! Everything the library can do, without a window.

use impure::Result;
use impure::check::{Check, Fit, misfit};
use impure::edit::{Document, Step};
use impure::export;
use impure::fit::{Group, ODD, deep, fit, groups, kinds, unparallel};
use impure::glam::Vec2;
use impure::image::Image;
use impure::look::{self, Look, shown, taken};
use impure::model::{Glance, Model, Spec};
use impure::object::{FORMAT, Impure, VERSION, beside, fetch, models, read};
use impure::remap::{Remap, Sight, Source, lost, patch, remap, with_neighbours};
use impure::slice::propose;
use std::path::{Path, PathBuf};

const USAGE: &str = "\
usage: impure COMMAND MODEL.toml ... [--art FOLDER]

A file is one object, made of one model or of several that are wired together. If there are several, FILE.toml:NAME is one of them; show,
export, look from and judge take the whole file as well.

  show MODEL                          what each picture gives to each face
  export MODEL FOLDER [--mesh]        the finished thing: impure.toml, which all commands read as well, with only faces and a texture for each;
                                      with --mesh also NAME.obj for each model
  unfold MODEL FACE OUT.png           a face with its neighbours folded flat around it: do lines go on across the edge?
  look MODEL OUT.png [WHAT] [--plain] a picture to work by, enlarged and with a grid whose numbers are those of the file. WHAT:
      from YAW PITCH                    the model from there, in degrees: 0 0 is the front, 90 0 its right, 0 90 from above (30 20)
      picture NAME [L T R B]            a picture's file, in pixels as `at` of an anchor has them, or only that part of it: where the faces
                                        are taken from (cyan), its anchors (rings), and where the model has these places by itself (crosses)
      face NAME [PICTURE]               the texture of a face from 0 to 1, as `on` of an anchor has it, with the anchors of that picture
    --plain: nothing drawn over it but the grid; --frame N: that frame of what is animated, instead of the first
  where MODEL PICTURE X Y             on which place of which face a pixel is laid
  where MODEL PICTURE FACE U V        where in the picture's file a place on a face, from 0 to 1, is taken from
  judge MODEL                         how good it is: where anchors, outlines and other pictures do not agree
  redraw MODEL FOLDER                 the model as each picture would show it, beside the picture and what differs
  vary MODEL WHAT FROM TO STEP        try values for a number of the model, such as part.0.shape.ridge, and say which fits best
  fit MODEL PICTURE [WHAT ...] [--write]
                                      find where a picture was drawn from by its anchors; WHAT: other numbers than the usual ones, such as
                                      at, eye, sizes or size of a shape; --write: put it into the model
  kinds MODEL PICTURE [--write]       which kind of projection suits its anchors best: a plane, a camera that looks level, or any camera
  duplicate MODEL PICTURE [--mirrored] the picture once more in the model, with all that is said of it; --mirrored: turned over and from the
                                      other side, for the other half of what is known to be even
  cut MODEL PICTURE PART [--turned]   where to cut a picture for the sheets of a part, and how far back each stands: a proposal, to be
                                      put into the model by hand; --turned: the near end is on the right
  patch MODEL FACE EDITED.png OUT.png what was changed by hand in an exported texture, as a patch

--version: that of this program, and of the format of its files
--art: only for a model whose pictures were moved: where its paths begin, instead of where it is itself";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let (mut words, mut art, mut mesh) = (Vec::new(), None, false);
    let (mut turned, mut plain, mut write, mut mirrored) = (false, false, false, false);
    let mut frame = 0;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--art" => art = Some(PathBuf::from(args.next().ok_or("--art needs a folder")?)),
            "--mesh" => mesh = true,
            "--turned" => turned = true,
            "--plain" => plain = true,
            "--write" => write = true,
            "--mirrored" => mirrored = true,
            "--frame" => {
                let n: Option<usize> = args.next().and_then(|n| n.parse().ok());
                frame = n.and_then(|n| n.checked_sub(1)).ok_or("--frame needs a number, from 1")?;
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--version" => {
                println!("impure {VERSION}, format {FORMAT}");
                return Ok(());
            }
            // Numbers may begin with a minus as well.
            _ if a.starts_with("--") => return Err(format!("{a} is unknown\n\n{USAGE}").into()),
            _ => words.push(a),
        }
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let art = art.as_deref();
    let open = |file: &str| Target::new(file, art);
    // One model: the only one, or the one that is named.
    let load = |file: &str| open(file)?.model();
    match words[..] {
        ["show", file] => {
            for m in open(file)?.models()? {
                show(&m, &remap(&m, None));
            }
        }
        ["export", file, to] => {
            let (o, to) = (open(file)?, Path::new(to));
            let o = if o.name.is_none() { o.all } else { Impure::of(o.model()?) };
            let baked = export::bake(&o)?;
            // Only what can be loaded again is written.
            let done = baked.load()?;
            baked.save(to)?;
            if mesh {
                export::mesh(&done, to)?;
            }
            baked.notes.iter().for_each(|n| eprintln!("{n}"));
            println!("{} and {} textures", to.join(export::FILE).display(), baked.pictures.len());
        }
        ["unfold", file, face, out] => {
            let m = load(file)?;
            let n = m.faces.iter().position(|f| f.name == face).ok_or_else(|| format!("there is no face {face}"))?;
            let flat = with_neighbours(&m, &remap(&m, None).textures, n, 16);
            // Large enough to be looked at.
            look::enlarged(&flat, (900 / flat.w.max(flat.h)).max(1)).save(Path::new(out))?;
        }
        ["look", file, out, ref what @ ..] => {
            let o = open(file)?;
            let from = match *what {
                [] => Some([30.0, 20.0]),
                ["from", yaw, pitch] => Some([yaw.parse()?, pitch.parse()?]),
                _ => None,
            };
            let image = match from {
                Some([yaw, pitch]) if o.name.is_none() => {
                    let r: Vec<Remap> = o.all.models.iter().map(|m| remap(m, None).frame(m, frame)).collect();
                    let there = o.all.shows.iter().map(|s| (&o.all.models[s.model].name, s.much([yaw, pitch]))).filter(|s| s.1 > 0.0);
                    there.for_each(|(name, much)| println!("{name} {:.0} %", much * 100.0));
                    look::object(&o.all, &r, yaw, pitch, plain)?
                }
                _ => look(&o.model()?, what, plain, frame)?,
            };
            image.save(Path::new(out))?;
        }
        ["where", file, picture, x, y] => {
            let m = load(file)?;
            let n = m.pictures.iter().position(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            match look::laid(&m, n, Vec2::new(x.parse()?, y.parse()?)) {
                Some((f, on)) => println!("{} [{}, {}]", m.faces[f].name, round(on.x), round(on.y)),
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
            Impure::parse_with(&d.text(), &o, beside(&o), |f| Image::load(&art.or(o.parent()).unwrap_or(Path::new("")).join(f)))?;
            std::fs::write(&o, d.text())?;
            println!("{} written into {file}", load(file)?.pictures[new].name);
        }
        ["judge", file] => open(file)?.models()?.iter().for_each(judge),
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
            println!("{changed} texels changed. For the model, with the path as seen from the folder of the pictures:\n");
            println!("[[model.patch]]\nface = {:?}\nfile = {:?}\nmade_for = {:?}", face, out, t.made_for);
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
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
        _ => return Err(format!("look at what?\n\n{USAGE}").into()),
    })
}

fn round(v: f32) -> f32 {
    (v * 1e4).round() / 1e4
}

/// With fewer pixels to a texel than this a face is smeared.
const THIN: f32 = 0.35;

/// So far off on average, in pixels, and a face is not where the projection has it.
const OFF: f32 = 2.0;

fn judge(m: &Model) {
    let r = remap(m, None);
    let percent = |v: f32| format!("{:.1} %", v * 100.0);
    for v in impure::judge::pictures(m, &r) {
        let p = &m.pictures[v.picture];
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
        println!("  outline   {} drawn where there is no shape, {} shape where nothing is drawn", percent(v.missing), percent(v.extra));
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
    unseen(m, &r);
    for h in impure::judge::holes(m, &r) {
        println!("open: {} texels of {}, {}, most around [{:.2}, {:.2}]", h.count, m.faces[h.face].name, percent(h.share), h.at.x, h.at.y);
    }
    for (f, t) in m.faces.iter().zip(&r.textures).filter(|(f, t)| !f.sheet && t.same.is_none() && t.base.is_some()) {
        let density = t.mean_density();
        if density < THIN {
            println!(
                "thin: {} has {density:.2} pixels to a texel, no picture sees it well. If it is as the opposite one: duplicate --mirrored",
                f.name
            );
        }
    }
    r.warnings.iter().for_each(|w| println!("{w}"));
}

/// A file, or one of the models in it: `grass.toml:blades`.
struct Target {
    file: PathBuf,
    name: Option<String>,
    all: Impure,
}

impl Target {
    fn new(word: &str, art: Option<&Path>) -> Result<Target> {
        let (file, name) = match word.rsplit_once(':') {
            Some((file, name)) if !Path::new(word).exists() => (file, Some(name.to_string())),
            _ => (word, None),
        };
        let file = PathBuf::from(file);
        let all = Impure::load(&file, art)?;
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
        let all = fetch(&read(&std::fs::read_to_string(&self.file)?)?, beside(&self.file))?;
        Ok(models(&all)?.swap_remove(self.number()?).1)
    }

    /// To change it, and the file it is in.
    fn document(&self) -> Result<(PathBuf, Document)> {
        let n = self.number()?;
        let mut d = Document::of(&std::fs::read_to_string(&self.file)?, Some(n))?;
        if let Some(from) = d.from() {
            return Err(format!("that model is from {from}: change it there").into());
        }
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
    unseen(m, r);
    r.warnings.iter().for_each(|w| println!("{w}"));
}

/// Pictures that have nothing for a face they are meant for, and why.
fn unseen(m: &Model, r: &Remap) {
    for (k, n, why) in impure::judge::unseen(m, r) {
        let why = match why {
            Glance::Behind => "its projection sees that from behind: a sign is wrong, or it has to be mirrored",
            Glance::Beyond => "that is not in the picture, or a filter takes it away",
            Glance::Empty => "the picture is see-through there",
            Glance::There => "something else hides that, or it is seen from its edge",
        };
        println!("nothing: {} is meant for {}, but {why}", m.pictures[k].name, m.faces[n].name);
    }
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
    println!("\nmisfit of the shape: {:.4}", misfit(m));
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
    let target = Target::new(file, art)?;
    let table = target.table()?;
    let art = art.or(target.file.parent()).unwrap_or(Path::new(""));
    let mut best: Option<(f64, f32)> = None;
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
        let spec: Spec = t.try_into()?;
        let fit = misfit(&Model::new(spec, |f| Image::load(&art.join(f)))?);
        println!("{v:>10.4}  {fit:.4}");
        if best.is_none_or(|b| fit < b.1) {
            best = Some((v, fit));
        }
    }
    if let Some((v, fit)) = best {
        println!("\nbest: {v:.4}, misfit {fit:.4}");
    }
    Ok(())
}
