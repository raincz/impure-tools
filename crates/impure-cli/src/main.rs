//! Everything the library can do, without a window.

use impure::Result;
use impure::check::{Check, Fit, misfit};
use impure::edit::Step;
use impure::export;
use impure::fit::{Group, fit, groups};
use impure::image::Image;
use impure::model::{Model, Spec};
use impure::remap::{Remap, Sight, Source, lost, patch, remap, with_neighbours};
use impure::slice::propose;
use std::path::{Path, PathBuf};

const USAGE: &str = "\
usage: impure COMMAND MODEL.toml ... [--art FOLDER]

  show MODEL                          what each picture gives to each face
  export MODEL FOLDER [--mesh]        a texture for each face, where it is from, model.json; with --mesh also model.obj
  unfold MODEL FACE OUT.png           a face with its neighbours folded flat around it: do lines go on across the edge?
  redraw MODEL FOLDER                 the model as each picture would show it, beside the picture and what differs
  vary MODEL WHAT FROM TO STEP        try values for a number of the model, such as part.0.shape.ridge, and say which fits best
  fit MODEL PICTURE [WHAT ...]        find where a picture was drawn from by its links; WHAT: other numbers than the usual ones, such as
                                      at, eye, sizes or size of a shape; writes nothing
  cut MODEL PICTURE PART [--turned]   where to cut a picture for the sheets of a part, and how far back each stands: a proposal, to be
                                      put into the model by hand; --turned: the near end is on the right
  patch MODEL FACE EDITED.png OUT.png what was changed by hand in an exported texture, as a patch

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
    let mut turned = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--art" => art = Some(PathBuf::from(args.next().ok_or("--art needs a folder")?)),
            "--mesh" => mesh = true,
            "--turned" => turned = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            // Numbers may begin with a minus as well.
            _ if a.starts_with("--") => return Err(format!("{a} is unknown\n\n{USAGE}").into()),
            _ => words.push(a),
        }
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let art = art.as_deref();
    let load = |file: &str| Model::load(Path::new(file), art);
    match words[..] {
        ["show", file] => {
            let m = load(file)?;
            show(&m, &remap(&m, None));
        }
        ["export", file, to] => {
            let (m, to) = (load(file)?, Path::new(to));
            let r = remap(&m, None);
            export::export(&m, &r, to)?;
            if mesh {
                export::mesh(&m, &r, to)?;
            }
            r.warnings.iter().for_each(|w| eprintln!("{w}"));
            println!("{} textures in {}", r.textures.len(), to.display());
        }
        ["unfold", file, face, out] => {
            let m = load(file)?;
            let n = m.faces.iter().position(|f| f.name == face).ok_or_else(|| format!("there is no face {face}"))?;
            with_neighbours(&m, &remap(&m, None).textures, n, 16).save(Path::new(out))?;
        }
        ["redraw", file, to] => redraw(&load(file)?, Path::new(to))?,
        ["vary", file, what, from, to, step] => vary(file, art, what, [from.parse()?, to.parse()?, step.parse()?])?,
        ["fit", file, picture, ref what @ ..] => {
            let m = load(file)?;
            let n = m.pictures.iter().position(|p| p.name == picture).ok_or_else(|| format!("there is no picture {picture}"))?;
            let table: toml::Table = toml::from_str(&std::fs::read_to_string(file)?)?;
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
            println!("\n{:.2} pixels apart before, {:.2} now", found.before, found.after);
            for (l, off) in m.pictures[n].links.iter().zip(&found.links) {
                let on: Vec<String> = l.on.iter().map(|p| *p / m.faces[l.face].size).map(|p| format!("{:.3}, {:.3}", p.x, p.y)).collect();
                println!("  {:20} {off:.2}", format!("{} {}", m.faces[l.face].name, on.join(" - ")));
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
            let t = &remap(&m, None).textures[n];
            // Of a sheet only a part was written.
            let p = patch(t, &export::whole(&m.faces[n], t, Image::load(Path::new(edited))?))?;
            let changed = p.px.iter().filter(|c| c[3] > 0).count();
            p.save(Path::new(out))?;
            println!("{changed} texels changed. For the model, with the path as seen from the folder of the pictures:\n");
            println!("[[patch]]\nface = {:?}\nfile = {:?}\nmade_for = {:?}", face, out, t.made_for);
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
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
        for (what, is) in [("open", Source::Open), ("filled", Source::Filled), ("patched", Source::Patch)] {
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
    r.warnings.iter().for_each(|w| println!("{w}"));
}

/// Beside each other: the picture, the model, what differs; then the model without this picture, and what differs then.
fn redraw(m: &Model, to: &Path) -> Result<()> {
    std::fs::create_dir_all(to)?;
    let sight = Sight::new(m);
    let r = sight.remap(m, None);
    println!("{:20} {:>8} {:>8} {:>8} {:>8}   by the others: {:>6} {:>8}", "", "apart", "bare", "missing", "extra", "apart", "bare");
    for (n, p) in m.pictures.iter().enumerate().filter(|(_, p)| !p.off && p.file.is_some()) {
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
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let table: toml::Table = toml::from_str(&text)?;
    let art = art.or(Path::new(file).parent()).unwrap_or(Path::new(""));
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
