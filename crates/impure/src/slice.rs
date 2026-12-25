//! A first proposal for taking something uneven apart into sheets: where to cut, and how far back each piece stands. What is dark is taken
//! for the gap between two features, and the line on which a piece ends below for its foot on the ground. Both may be wrong for a picture,
//! so a person has the last word.

use crate::geometry::Face;
use crate::imposter;
use crate::model::Picture;
use crate::picture::{Bitmap, CLEAR};
use glam::{Vec2, Vec3Swizzles, vec2};

pub struct Proposal {
    /// For each sheet but the last the line it ends at, going up: a [trim](crate::filter::Filter::Trim).
    pub lines: Vec<Vec<Vec2>>,
    /// How far each has to be moved back from where it is, to stand where its foot is drawn. None if the picture ends before its foot does.
    pub back: Vec<Option<f32>>,
}

impl Proposal {
    /// The filters for the picture, as they are written in a model. `names`: of the sheets.
    pub fn filters(&self, names: &[String]) -> Vec<String> {
        let point = |p: &Vec2| format!("[{}, {}]", (p.x * 10.0).round() / 10.0, (p.y * 10.0).round() / 10.0);
        let one = |(line, name): (&Vec<Vec2>, &String)| {
            let line: Vec<String> = line.iter().map(point).collect();
            format!("{{ kind = \"trim\", line = [{}], faces = [{name:?}] }}", line.join(", "))
        };
        self.lines.iter().zip(names).map(one).collect()
    }

    /// `depths` as they should be. For those whose foot is not seen the steps between the next ones go on. One is always behind the other.
    pub fn depths(&self, now: &[f32]) -> Vec<f32> {
        const APART: f32 = 0.02;
        let known: Vec<(usize, f32)> = (now.iter().zip(&self.back).enumerate()).filter_map(|(k, (d, b))| Some((k, d + (*b)?))).collect();
        let (Some(&first), Some(&last)) = (known.first(), known.last()) else { return now.to_vec() };
        let step = if last.0 > first.0 { ((last.1 - first.1) / (last.0 - first.0) as f32).max(APART) } else { APART };
        let mut out: Vec<f32> = Vec::new();
        for k in 0..now.len() {
            let there = known.iter().find(|n| n.0 == k).map(|n| n.1);
            let near = if k < first.0 { first } else { *known.iter().rfind(|n| n.0 <= k).unwrap_or(&last) };
            let d = there.unwrap_or(near.1 + step * (k as f32 - near.0 as f32));
            out.push(out.last().map_or(d, |&o| d.max(o + APART)));
        }
        out.iter().map(|d| (d * 1e3).round() / 1e3).collect()
    }
}

/// For the sheets of one part, the nearest first. The picture as its filters leave it shows the near end to the left, and the far one to the
/// right; `turned`: the other way round. Then the lines go down.
pub fn propose(p: &Picture, faces: &[Face], sheets: &[usize], turned: bool) -> Option<Proposal> {
    if sheets.len() < 2 {
        return None;
    }
    let whole = p.filtered();
    let there: Vec<(usize, usize)> = (0..whole.px.len()).filter(|&i| whole.px[i][3] > 0).map(|i| (i % whole.w, i / whole.w)).collect();
    let (left, top) = (there.iter().map(|p| p.0).min()?, there.iter().map(|p| p.1).min()?);
    let (right, bottom) = (there.iter().map(|p| p.0).max()? + 1, there.iter().map(|p| p.1).max()? + 1);
    let (w, h) = (right - left, bottom - top);
    // A number for each brightness, and one that is left for see-through.
    let mut b = Bitmap::new(w, h, CLEAR);
    for (x, y) in there {
        let c = whole.get(x, y);
        let bright = 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2]);
        let x = if turned { right - 1 - x } else { x - left };
        b.px[(y - top) * w + x] = (bright as u8).min(CLEAR - 1);
    }
    let cuts = imposter::cuts(&b, sheets.len(), f32::from);
    // Between two pixels, at the middle of each line of them.
    let across = |x: usize| if turned { right as f32 - x as f32 - 1.0 } else { left as f32 + x as f32 + 1.0 };
    let line = |cut: &Vec<usize>| {
        let mut points: Vec<Vec2> = cut.iter().enumerate().map(|(y, &x)| vec2(across(x), (top + y) as f32 + 0.5)).collect();
        if !turned {
            points.reverse();
        }
        fewer(&points, 0.75)
    };
    let back = cuts.iter().enumerate().map(|(k, cut)| {
        let new = |y: usize| if k == 0 { 0 } else { cuts[k - 1][y] + 1 }..=cut[y];
        let foot = (0..h).rev().find(|&y| new(y).any(|x| x < w && b.get(x, y) != CLEAR))? + 1;
        // Where the picture ends, or what is known of it, there may be more.
        let below = new(foot - 1).find(|&x| x < w && b.get(x, foot - 1) != CLEAR)?;
        let known = p.look(None, vec2(across(below) + if turned { 0.5 } else { -0.5 }, (top + foot) as f32 + 0.5)).is_some();
        known.then(|| stands(p, &faces[sheets[k]], (top + foot) as f32)).flatten()
    });
    Some(Proposal { lines: cuts[..cuts.len() - 1].iter().map(line).collect(), back: back.collect() })
}

/// How far back a sheet has to go for its lower edge to be drawn on this line.
fn stands(p: &Picture, f: &Face, line: f32) -> Option<f32> {
    let foot = f.at(vec2(f.size.x / 2.0, f.size.y));
    let ahead = f.at(Vec2::X) - f.at(Vec2::ZERO);
    let down = f.at(Vec2::Y) - f.at(Vec2::ZERO);
    // Right and down are a quarter apart, so this is square to both, away from who looks at it.
    let away = ahead.cross(down);
    let drawn = |back: f32| p.view.place(foot + away * back, 0, Vec2::ZERO).map(|p| p.xy().y);
    const STEPS: i32 = 400;
    let places = (-STEPS..=STEPS).map(|k| k as f32 / 100.0);
    let found: Vec<(f32, f32)> = places.filter_map(|b| Some((b, drawn(b)? - line))).collect();
    // The nearest to where it is now, if there is more than one.
    let between = found.windows(2).filter(|w| w[0].1.signum() != w[1].1.signum());
    let exact = between.map(|w| w[0].0 + (w[1].0 - w[0].0) * w[0].1 / (w[0].1 - w[1].1));
    exact.min_by(|a, b| a.abs().total_cmp(&b.abs()))
}

/// The same line with only the corners it needs to be nowhere further off than `off`.
fn fewer(line: &[Vec2], off: f32) -> Vec<Vec2> {
    let [first, .., last] = line else { return line.to_vec() };
    let along = (*last - *first).normalize_or(Vec2::Y);
    let far = |p: &Vec2| (*p - *first).perp_dot(along).abs();
    match line.iter().enumerate().max_by(|a, b| far(a.1).total_cmp(&far(b.1))) {
        Some((k, p)) if far(p) > off => {
            let mut out = fewer(&line[..=k], off);
            out.pop();
            out.extend(fewer(&line[k..], off));
            out
        }
        _ => vec![*first, *last],
    }
}
