//! Finding numbers of a model from anchors: where a picture was drawn from, or how large a shape is, so that the places tied together meet.

use crate::Result;
use crate::edit::Step;
use crate::filter::Chain;
use crate::geometry::Face;
use crate::model::{Anchor, PictureSpec, Spec, apart, faces_of, view_of};
use crate::projection::{Projection, axes};
use crate::remap::each;
use glam::{Quat, Vec2, Vec3};
use toml::{Table, Value};

pub struct Fit {
    /// The new numbers, in the order they were asked for.
    pub values: Vec<f64>,
    /// How far the anchors were apart, and are now, in pixels: the root of the mean square.
    pub before: f32,
    pub after: f32,
    /// How far each anchor is apart now, by its worse end: to find the wrong click, or the wrong shape.
    pub anchors: Vec<f32>,
    /// How many things were measured. With fewer than there are numbers to find they are not all determined.
    pub measured: usize,
}

/// Numbers that belong together, such as the three of `at`.
pub struct Group {
    pub name: String,
    pub knobs: Vec<Vec<Step>>,
    /// To be found unless one says otherwise: what tells where the picture was drawn from, when the game's law of perspective is known.
    pub usual: bool,
}

/// What may be found for a picture: the numbers of its projection, and those of the shapes its anchors are on.
pub fn groups(table: &Table, picture: usize) -> Vec<Group> {
    let mut table = table.clone();
    complete(&mut table, picture);
    let Some(p) = table.get("picture").and_then(|p| p.get(picture)) else { return Vec::new() };
    let mut out = Vec::new();
    let mut add = |name: String, path: Vec<Step>, v: &Value, usual: bool| {
        let mut knobs = Vec::new();
        leaves(v, &path, &mut knobs);
        if !knobs.is_empty() {
            out.push(Group { name, knobs, usual });
        }
    };
    let kind = p.get("projection").and_then(|p| p.get("kind")).and_then(Value::as_str).unwrap_or_default();
    let here = |k: &str| crate::path!["picture", picture, k].to_vec();
    if !matches!(kind, "face" | "corners" | "fold") {
        // A plane has a place and a turn of its own.
        for k in ["at", "turn"].into_iter().filter(|_| kind != "plane") {
            p.get(k).into_iter().for_each(|v| add(k.into(), here(k), v, kind == "steps" && k == "at"));
        }
        let usual: &[&str] = match kind {
            "flat" => &["origin", "pixels"],
            "plane" if deep(&table, picture) => &["at", "pixels", "turn", "tilt", "roll"],
            "plane" => &["at", "pixels"],
            "linear" => &["origin", "x", "y", "z"],
            // From which side it looks is for a person to say: mostly it is straight from one of them.
            "level" => &["eye", "focal", "middle"],
            "camera" => &["eye", "to", "focal"],
            _ => &[],
        };
        for (k, v) in p.get("projection").and_then(Value::as_table).into_iter().flatten() {
            add(k.clone(), crate::path!["picture", picture, "projection", k.as_str()].to_vec(), v, usual.contains(&k.as_str()));
        }
    }
    let anchors = p.get("anchors").and_then(Value::as_array).cloned().unwrap_or_default();
    let faces: Vec<&str> = anchors.iter().filter_map(|l| l.get("face")?.as_str()).collect();
    for (n, part) in table.get("part").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let name = part.get("name").and_then(Value::as_str).unwrap_or_default();
        let of = |f: &&str| if name.is_empty() { !f.contains('.') } else { f.strip_prefix(name).is_some_and(|r| r.starts_with('.')) };
        let titled = |what: String| if name.is_empty() { what } else { format!("{name} {what}") };
        // How much, but not along which way: that is said on purpose.
        for (k, s) in part.get("stretch").and_then(Value::as_array).into_iter().flatten().enumerate().filter(|_| faces.iter().any(of)) {
            if let Some(by) = s.get("by") {
                add(titled(format!("stretch {}", k + 1)), crate::path!["part", n, "stretch", k, "by"].to_vec(), by, false);
            }
        }
        // Of what is given corner by corner nobody wants all numbers to move.
        let shape = part
            .get("shape")
            .and_then(Value::as_table)
            .filter(|s| !matches!(s.get("kind").and_then(Value::as_str), Some("faces" | "mesh")));
        for (k, v) in shape.into_iter().flatten().filter(|(k, _)| *k != "steps" && faces.iter().any(of)) {
            add(titled(k.clone()), crate::path!["part", n, "shape", k.as_str()].to_vec(), v, false);
        }
    }
    out
}

/// Whether the anchors of a picture are on places that do not all lie in one plane. Only then do they tell from which side it was drawn: on a
/// flat thing, turned to the left and turned to the right look the same.
pub fn deep(table: &Table, picture: usize) -> bool {
    let places = || -> Option<Vec<Vec3>> {
        let faces = faces_of(&table.get("part")?.clone().try_into::<Vec<crate::model::Part>>().ok()?).ok()?;
        let anchors: Vec<crate::model::AnchorSpec> = table.get("picture")?.get(picture)?.get("anchors")?.clone().try_into().ok()?;
        let anchors = anchors.iter().map(|l| Anchor::new(&faces, l).ok()).collect::<Option<Vec<_>>>()?;
        Some(anchors.iter().flat_map(|l| l.on.iter().map(|&on| faces[l.face].at(on))).collect())
    };
    let Some(places) = places().filter(|p| p.len() > 3) else { return false };
    let from = |a: Vec3| places.iter().map(move |&p| p - a);
    let far = |a: Vec3, b: Vec3| if a.length_squared() < b.length_squared() { b } else { a };
    let long = from(places[0]).fold(Vec3::ZERO, far);
    let across = from(places[0]).map(|p| p.reject_from_normalized(long.normalize_or(Vec3::X))).fold(Vec3::ZERO, far);
    let normal = long.cross(across).normalize_or_zero();
    from(places[0]).any(|p| p.dot(normal).abs() > 0.1 * long.length())
}

fn leaves(v: &Value, path: &[Step], out: &mut Vec<Vec<Step>>) {
    match v {
        Value::Integer(_) | Value::Float(_) => out.push(path.to_vec()),
        Value::Array(all) => {
            all.iter().enumerate().for_each(|(i, v)| leaves(v, &path.iter().cloned().chain([i.into()]).collect::<Vec<_>>(), out));
        }
        _ => {}
    }
}

/// Where the model stands in a picture may be left out in a file.
fn complete(table: &mut Table, picture: usize) {
    if let Some(p) = table.get_mut("picture").and_then(|p| p.get_mut(picture)).and_then(Value::as_table_mut) {
        p.entry("at").or_insert_with(|| Value::Array(vec![Value::Float(0.0); 3]));
        p.entry("turn").or_insert(Value::Float(0.0));
    }
}

/// `table`: a whole model. `knobs`: the numbers that may change, each by its path in it. They have to begin somewhere near.
/// `size`: of the picture.
pub fn fit(table: &Table, picture: usize, knobs: &[Vec<Step>], size: [usize; 2]) -> Result<Fit> {
    let mut table = table.clone();
    complete(&mut table, picture);
    let mut whole = Value::Table(table);
    // Only this one matters, and it stays at its place.
    let mut values = Vec::new();
    for k in knobs {
        let v = at(&mut whole, k)?;
        values.push(v.as_float().or(v.as_integer().map(|n| n as f64)).ok_or("one of these is no number")?);
    }
    if knobs.is_empty() {
        return Err("nothing may change".into());
    }
    let spec = |x: &[f64]| -> Result<(Vec<crate::model::Part>, f32, PictureSpec)> {
        let mut t = whole.clone();
        for (k, x) in knobs.iter().zip(x) {
            *at(&mut t, k)? = Value::Float(*x);
        }
        // Read without the others, whose files do not matter here.
        let only = t.get("picture").and_then(|p| p.get(picture)).cloned().ok_or("there is no such picture")?;
        let parts = t.get("part").cloned().unwrap_or(Value::Array(Vec::new()));
        let mut small = Table::new();
        small.extend([("part".to_string(), parts), ("picture".to_string(), Value::Array(vec![only]))]);
        small.extend(t.get("tall").cloned().map(|v| ("tall".to_string(), v)));
        let mut s: Spec = Value::Table(small).try_into()?;
        Ok((std::mem::take(&mut s.parts), s.tall, s.pictures.remove(0)))
    };
    // How far before the model a plane floats changes nothing in the picture. While its place is looked for it must not run into the model.
    let place: Vec<usize> =
        (0..3).filter_map(|i| knobs.iter().position(|k| *k == crate::path!["picture", picture, "projection", "at", i])).collect();
    let floats = place.len() == 3;
    // None if a point cannot be in the picture with these numbers.
    let off = |x: &[f64]| -> Result<Option<Vec<f64>>> {
        let Ok((parts, tall, mut p)) = spec(x) else { return Ok(None) };
        let Ok(faces) = faces_of(&parts) else { return Ok(None) };
        if floats {
            let (room, back) = room(&p, &faces);
            stand(&mut p, back * (1.0 - room));
        }
        // Such as a camera that sees nothing any more: not that way.
        let Ok(view) = view_of(&p, &faces, tall, size) else { return Ok(None) };
        let filters = Chain::new(&p.filters, |_| Ok(Vec::new()))?.without_anchors();
        let mut out = Vec::new();
        for l in &p.anchors {
            let l = Anchor::new(&faces, l)?;
            let Some((drawn, model)) = l.ends(&filters, &view, &faces, size[0] as f32) else { return Ok(None) };
            let of = apart(&drawn, &model);
            if drawn.len() > 1 {
                for (piece, of) in drawn.windows(2).zip(of.chunks(2)) {
                    let across = (piece[1] - piece[0]).normalize_or_zero().perp();
                    out.extend(of.iter().map(|d| f64::from(d.dot(across))));
                }
            } else {
                out.extend(of.iter().flat_map(|d: &Vec2| [f64::from(d.x), f64::from(d.y)]));
            }
        }
        Ok(Some(out))
    };
    let mut now = off(&values)?.ok_or("with the numbers as they are an anchor cannot be in the picture")?;
    if now.is_empty() {
        return Err("the picture has no anchors".into());
    }
    let room_now = |x: &[f64]| spec(x).and_then(|(parts, _, p)| Ok(room(&p, &faces_of(&parts)?)));
    let room_before = room_now(&values)?.0;
    let mean = |r: &[f64]| (r.iter().map(|v| v * v).sum::<f64>() / r.len() as f64).sqrt() as f32;
    let before = mean(&now);
    let mut weights = vec![1.0; now.len()];
    improve(&off, &mut values, &mut now, &weights)?;
    // Art is not drawn exactly, and clicks go wrong: what is further off than most counts less and less. With hardly more places than numbers
    // nobody knows which of them is wrong.
    if now.len() >= 2 * values.len() {
        for round in 0..24 {
            let far: Vec<f64> = now.chunks(2).map(|r| r[0].hypot(r[1])).collect();
            let mut sorted = far.clone();
            sorted.sort_by(f64::total_cmp);
            // A click is not better than a quarter of a pixel.
            let usual = (1.5 * sorted[sorted.len() / 2]).max(0.25);
            // First each by how far it is, not by the square of that, as a median does: or a single one far off bends the beginning.
            let weight = |f: &f64| if round < 12 { 1.0 / f.max(0.05) } else { 1.0 / (1.0 + (f / usual).powi(2)) };
            weights = far.iter().map(weight).flat_map(|w| [w, w]).collect();
            improve(&off, &mut values, &mut now, &weights)?;
        }
    }
    if floats {
        // As far before the model as it was.
        let (room, back) = room_now(&values)?;
        let by = back * (room_before - room);
        place.iter().zip(by.to_array()).for_each(|(&k, by)| values[k] += f64::from(by));
    }
    // Two numbers for each point, and for each piece of a line one at each of its ends.
    let kinds = whole.get("picture").and_then(|p| p.get(picture)?.get("anchors")?.as_array()).into_iter().flatten();
    let mut rest = &now[..];
    let far = |l: &Value| {
        let line = l.get("at").and_then(Value::as_array).filter(|a| a.iter().all(Value::is_array));
        let (own, others) = rest.split_at(line.map_or(2, |a| 2 * (a.len() - 1)));
        rest = others;
        if line.is_some() { own.iter().fold(0.0, |far: f64, v| far.max(v.abs())) as f32 } else { own[0].hypot(own[1]) as f32 }
    };
    let anchors = kinds.map(far).collect();
    Ok(Fit { values, before, after: mean(&now), anchors, measured: now.len() })
}

/// A kind of projection, with the numbers that suit the anchors best.
pub struct Kind {
    pub name: &'static str,
    /// As it is written in a model.
    pub projection: String,
    /// How far the anchors are still apart, as [`Fit::after`].
    pub after: f32,
    /// How many numbers were found, and from how many measurements.
    pub knobs: usize,
    pub measured: usize,
}

/// Which kind of projection a picture may be drawn in: each is tried from several beginnings, and the best comes first. It has to be a
/// [plane](Projection::Plane) or a camera now, which tells roughly from which side it was drawn. More numbers always
/// fit a little better, so only a clear difference says anything.
pub fn kinds(table: &Table, picture: usize, size: [usize; 2]) -> Result<Vec<Kind>> {
    let mut whole = table.clone();
    complete(&mut whole, picture);
    let spec: PictureSpec = whole.get("picture").and_then(|p| p.get(picture)).cloned().ok_or("there is no such picture")?.try_into()?;
    let parts: Vec<crate::model::Part> = whole.get("part").cloned().ok_or("the model has no part")?.try_into()?;
    let own = Quat::from_rotation_y(spec.turn.to_radians());
    let corners: Vec<Vec3> = faces_of(&parts)?.iter().flat_map(|f| f.corners.clone()).map(|c| own * c + Vec3::from(spec.at)).collect();
    let (least, most) = corners.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), &c| (a.min(c), b.max(c)));
    let (middle, long) = ((least + most) / 2.0, least.distance(most));
    let back = match spec.projection {
        Projection::Plane { turn, tilt, roll, .. } => axes(turn, tilt, roll)[2],
        Projection::Camera { eye, to, .. } => (Vec3::from(eye) - Vec3::from(to)).normalize_or(Vec3::Z),
        Projection::Level { from, .. } => axes(from, 0.0, 0.0)[2],
        _ => return Err("only for a picture that is a plane or a camera now".into()),
    };
    // The nearest of the four sides.
    let side = if back.x.abs() > back.z.abs() { Vec3::X * back.x.signum() } else { Vec3::Z * back.z.signum() };
    let [w, h] = size.map(|v| v as f32);
    let pixels = w.max(h) / long;
    let numbers = |v: Vec3| format!("[{}, {}, {}]", v.x, v.y, v.z);
    let camera = |away: f32| {
        let eye = middle + back * away * long;
        let (to, focal) = (middle, pixels * away * long);
        format!(
            "{{ kind = \"camera\", eye = {}, to = {}, focal = {focal}, middle = [{}, {}] }}",
            numbers(eye),
            numbers(to),
            w / 2.0,
            h / 2.0
        )
    };
    let turn = back.x.atan2(back.z).to_degrees();
    let tilt = back.y.clamp(-1.0, 1.0).asin().to_degrees();
    let plane = |tilt: f32| {
        let at = numbers(middle + axes(turn, tilt, 0.0)[2] * long);
        format!("{{ kind = \"plane\", at = {at}, turn = {turn}, tilt = {tilt}, roll = 0.0, pixels = {pixels} }}")
    };
    let level = |away: f32| {
        let (eye, from) = (numbers(middle + side * away * long), side.x.atan2(side.z).to_degrees());
        format!("{{ kind = \"level\", from = {from}, eye = {eye}, focal = {}, middle = [{}, {}] }}", pixels * away * long, w / 2.0, h / 2.0)
    };
    let flat = !deep(&whole, picture);
    let tries: [(&'static str, &[&str], Vec<String>); 3] = [
        ("plane", if flat { &["at", "pixels"] } else { &["at", "pixels", "turn", "tilt", "roll"] }, vec![plane(tilt), plane(5.0)]),
        ("level camera", &["eye", "focal", "middle"], vec![level(2.0), level(4.0), level(8.0)]),
        ("camera", &["eye", "to", "focal"], [2.0, 4.0, 8.0].map(camera).into()),
    ];
    let one = |_: usize, (name, keys, begins): &(&'static str, &[&str], Vec<String>)| -> Result<Option<Kind>> {
        let mut best: Option<Kind> = None;
        for begin in begins {
            let mut t = whole.clone();
            let mut new: Table = toml::from_str(&format!("p = {begin}"))?;
            let new = new.remove("p").ok_or("no projection")?;
            t.get_mut("picture")
                .and_then(|p| p.get_mut(picture)?.as_table_mut())
                .ok_or("no picture")?
                .insert("projection".into(), new.clone());
            let mut knobs = Vec::new();
            for &k in *keys {
                leaves(new.get(k).ok_or("no such number")?, &crate::path!["picture", picture, "projection", k], &mut knobs);
            }
            // From some beginnings there is no way.
            let Ok(found) = fit(&t, picture, &knobs, size) else { continue };
            if best.as_ref().is_some_and(|b| b.after <= found.after) {
                continue;
            }
            let mut all = Value::Table(t);
            for (k, v) in knobs.iter().zip(&found.values) {
                *at(&mut all, k)? = Value::Float((v * 1e4).round() / 1e4);
            }
            let made = at(&mut all, &crate::path!["picture", picture, "projection"])?.clone();
            best = Some(Kind { name, projection: made.to_string(), after: found.after, knobs: knobs.len(), measured: found.measured });
        }
        Ok(best)
    };
    let mut out: Vec<Kind> = each(&tries, one).into_iter().collect::<Result<Vec<_>>>()?.into_iter().flatten().collect();
    out.sort_by(|a, b| a.after.total_cmp(&b.after));
    if out.is_empty() { Err("no kind of projection fits: are there anchors?".into()) } else { Ok(out) }
}

/// So many pixels off, and it is not for how somebody clicked.
pub const ODD: f32 = 0.7;

/// How far apart the anchors of a picture stay on average, in pixels, whichever way it is laid on without any perspective, if all of them lie in
/// one plane. More than [`ODD`]: it was drawn in perspective, or bent. None if there are too few to tell.
pub fn unparallel(table: &Table, picture: usize) -> Option<f32> {
    let faces = faces_of(&table.get("part")?.clone().try_into::<Vec<crate::model::Part>>().ok()?).ok()?;
    let anchors: Vec<crate::model::AnchorSpec> = table.get("picture")?.get(picture)?.get("anchors")?.clone().try_into().ok()?;
    let anchors = anchors.iter().map(|l| Anchor::new(&faces, l).ok()).collect::<Option<Vec<_>>>()?;
    let first = anchors.first()?;
    let [origin, right, down] = [Vec2::ZERO, Vec2::X, Vec2::Y].map(|p| faces[first.face].at(p));
    // For each measurement how the six numbers of such a projection count in it, and what should come out. Of a line only what is square to it.
    let mut rows: Vec<([f64; 6], f64)> = Vec::new();
    let mut add = |anchor: &Anchor, i: usize, way: Vec2| {
        let p = faces[anchor.face].at(anchor.on[i]) - origin;
        let (u, v) = (f64::from(p.dot(right - origin)), f64::from(p.dot(down - origin)));
        let (x, y) = (f64::from(way.x), f64::from(way.y));
        rows.push(([x * u, x * v, x, y * u, y * v, y], f64::from(way.dot(anchor.at[i]))));
    };
    for a in &anchors {
        if a.at.len() == 1 {
            [Vec2::X, Vec2::Y].into_iter().for_each(|way| add(a, 0, way));
        }
        for i in 1..a.at.len() {
            let way = (a.at[i] - a.at[i - 1]).normalize_or_zero().perp();
            [i - 1, i].into_iter().for_each(|k| add(a, k, way));
        }
    }
    // Six are always met.
    if rows.len() < 8 {
        return None;
    }
    let mut m = vec![vec![0.0; 6]; 6];
    let mut v = vec![0.0; 6];
    for (row, to) in &rows {
        for i in 0..6 {
            (0..6).for_each(|j| m[i][j] += row[i] * row[j]);
            v[i] += row[i] * to;
        }
    }
    // Some of them may not be determined at all; then any will do.
    (0..6).for_each(|i| m[i][i] += 1e-9);
    let found = solve(m, v);
    let off = |(row, to): &([f64; 6], f64)| (row.iter().zip(&found).map(|(a, b)| a * b).sum::<f64>() - to).abs();
    Some((rows.iter().map(off).sum::<f64>() / rows.len() as f64) as f32)
}

/// Another kind of projection than the one it has, if that is clearly better than `after`, and the anchors can tell.
pub fn another_kind(table: &Table, picture: usize, size: [usize; 2], after: f32) -> Option<Kind> {
    if !deep(table, picture) {
        // From one flat side most pictures could be either. But without perspective what is parallel stays so.
        let straight = unparallel(table, picture).filter(|&far| far > ODD)?;
        let camera = |k: &Kind| k.name != "plane" && k.measured >= k.knobs && k.after < 0.25 * straight.min(after);
        let mut found: Vec<Kind> = kinds(table, picture, size).ok()?.into_iter().filter(camera).collect();
        // Both may fit, and this one has less to be wrong about.
        found.sort_by_key(|k| k.name != "level camera");
        return found.into_iter().next();
    }
    // The first that has enough to go by.
    let found = kinds(table, picture, size).ok()?.into_iter().find(|k| k.measured >= 2 * k.knobs)?;
    (found.after < 0.75 * after && after - found.after > 0.2).then_some(found)
}

/// How far a floating plane is before the foremost corner of the model, less than 0 if it stands within it, and which way it is from there.
fn room(p: &PictureSpec, faces: &[Face]) -> (f32, Vec3) {
    let Projection::Plane { at, turn, tilt, roll, .. } = p.projection else { return (0.0, Vec3::ZERO) };
    let [_, _, back] = axes(turn, tilt, roll);
    let own = Quat::from_rotation_y(p.turn.to_radians());
    let corners = faces.iter().flat_map(|f| &f.corners).map(|&c| own * c + Vec3::from(p.at));
    (corners.map(|c| (Vec3::from(at) - c).dot(back)).fold(f32::MAX, f32::min), back)
}

fn stand(p: &mut PictureSpec, by: Vec3) {
    if let Projection::Plane { at, .. } = &mut p.projection {
        *at = (Vec3::from(*at) + by).to_array();
    }
}

/// None if an anchor cannot be in the picture with these numbers.
type Off<'a> = dyn Fn(&[f64]) -> Result<Option<Vec<f64>>> + 'a;

/// Changes the values until what `off` makes of them is as small as can be, each of it with its weight. `now`: what it makes of them.
fn improve(off: &Off, values: &mut Vec<f64>, now: &mut Vec<f64>, weights: &[f64]) -> Result<()> {
    let sum = |r: &[f64]| r.iter().zip(weights).map(|(v, w)| w * v * v).sum::<f64>();
    // Levenberg and Marquardt: as far as the slopes say, and more careful whenever that was too far.
    let mut care = 1e-3;
    for _ in 0..200 {
        let mut slopes = Vec::new();
        for k in 0..values.len() {
            // Places are only known to a hundred thousandth, so the step must not be too small.
            let step = 2e-3 * values[k].abs().max(1.0);
            let side = |d: f64| {
                let mut x = values.clone();
                x[k] += d;
                off(&x)
            };
            slopes.push(match (side(step)?, side(-step)?) {
                (Some(a), Some(b)) => a.iter().zip(&b).map(|(a, b)| (a - b) / (2.0 * step)).collect::<Vec<f64>>(),
                (Some(a), None) => a.iter().zip(&*now).map(|(a, b)| (a - b) / step).collect(),
                (None, Some(b)) => now.iter().zip(&b).map(|(a, b)| (a - b) / step).collect(),
                (None, None) => vec![0.0; now.len()],
            });
        }
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).zip(weights).map(|((a, b), w)| a * b * w).sum::<f64>();
        let mut better = false;
        while care < 1e9 {
            let n = values.len();
            let mut m: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| dot(&slopes[i], &slopes[j])).collect()).collect();
            let most = (0..n).map(|i| m[i][i]).fold(1e-12, f64::max);
            (0..n).for_each(|i| m[i][i] += care * m[i][i].max(1e-9 * most));
            let way = solve(m, slopes.iter().map(|s| -dot(s, now)).collect());
            let new: Vec<f64> = values.iter().zip(&way).map(|(v, w)| v + w).collect();
            if let Some(r) = off(&new)?.filter(|r| sum(r) < sum(now)) {
                better = sum(now) - sum(&r) > 1e-9 * (1.0 + sum(now));
                (*values, *now, care) = (new, r, (care * 0.3).max(1e-9));
                break;
            }
            care *= 4.0;
        }
        if !better {
            break;
        }
    }
    Ok(())
}

fn at<'a>(v: &'a mut Value, path: &[Step]) -> Result<&'a mut Value> {
    path.iter().try_fold(v, |v, step| {
        let next = match step {
            Step::Key(k) => v.get_mut(k.as_str()),
            Step::At(n) => v.get_mut(*n),
        };
        next.ok_or_else(|| format!("nothing at {step:?}").into())
    })
}

/// As many equations as unknowns. What nothing determines stays 0.
pub(crate) fn solve(mut m: Vec<Vec<f64>>, mut v: Vec<f64>) -> Vec<f64> {
    let n = v.len();
    for k in 0..n {
        let Some(best) = (k..n).max_by(|&a, &b| m[a][k].abs().total_cmp(&m[b][k].abs())) else { break };
        m.swap(k, best);
        v.swap(k, best);
        if m[k][k].abs() < 1e-300 {
            continue;
        }
        for r in 0..n {
            if r != k {
                let f = m[r][k] / m[k][k];
                let row = m[k].clone();
                m[r].iter_mut().zip(&row).for_each(|(a, b)| *a -= f * b);
                v[r] -= f * v[k];
            }
        }
    }
    (0..n).map(|k| if m[k][k].abs() < 1e-300 { 0.0 } else { v[k] / m[k][k] }).collect()
}
