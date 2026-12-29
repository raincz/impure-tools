//! A first proposal for taking something uneven apart into sheets: where to cut, and how far back each piece stands. What is dark is taken
//! for the gap between two features, and the line on which a piece ends below for its foot on the ground. Both may be wrong for a picture,
//! so a person has the last word.

use crate::filter::beyond;
use crate::geometry::Face;
use crate::imposter;
use crate::mask::Mask;
use crate::model::{Model, Picture};
use crate::picture::{Bitmap, CLEAR};
use crate::projection::Edge;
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

/// A sheet cut along what is dark, see [`cut_from`].
pub struct Cut {
    pub face: usize,
    /// For the picture as it is after all of its filters.
    pub mask: Mask,
    /// Such a part of the line runs as far out as it may, from 0 to 1: there was no gap before that, and it is as straight as the sheet.
    pub at_limit: f32,
    /// What is to its right goes.
    line: Vec<[f32; 2]>,
}

impl Cut {
    /// The same for another picture that lies in the same place, but may be of another size.
    pub fn mask_of(&self, w: usize, h: usize) -> Mask {
        Mask::from_fn(w, h, |x, y| !beyond(&self.line, vec2(x as f32 + 0.5, y as f32 + 0.5)))
    }
}

/// Cuts sheets where they stand: each keeps what it has between the edge it is held at, such as the upper one of what hangs from a ceiling, and
/// the darkest line beside that, from a third of `within` to all of it away, in units of space. Whichever way the sheets stand, the line runs along that edge.
/// A sheet has all that nearer ones have as well, or there would be holes behind them. Those the picture does not show are left out.
pub fn cut_from(m: &Model, picture: usize, sheets: &[usize], edge: Edge, within: f32) -> Vec<Cut> {
    let p = &m.pictures[picture];
    let place = |n: usize, on: Vec2| p.place(&m.faces, n, on);
    // Along the edge from 0 to 1, and so far out.
    let on = |n: usize, t: f32, out: f32| {
        let size = m.faces[n].size;
        match edge {
            Edge::Top => vec2(t * size.x, out),
            Edge::Bottom => vec2(t * size.x, size.y - out),
            Edge::Left => vec2(out, t * size.y),
            Edge::Right => vec2(size.x - out, t * size.y),
        }
    };
    let shows = |n: &usize| p.shows.as_ref().is_none_or(|s| s.contains(n));
    let mut order: Vec<(usize, f32)> =
        sheets.iter().copied().filter(shows).filter_map(|n| Some((n, place(n, on(n, 0.5, 0.0))?.z))).collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut before: Option<Vec<[f32; 2]>> = None;
    let mut out = Vec::new();
    for (n, _) in order {
        let size = m.faces[n].size;
        let within = within.min(if matches!(edge, Edge::Top | Edge::Bottom) { size.y } else { size.x });
        let at = |t: f32, out: f32| place(n, on(n, t, out)).map(|q| q.xy());
        let (Some(a), Some(b), Some(root), Some(tip)) = (at(0.0, 0.0), at(1.0, 0.0), at(0.5, 0.0), at(0.5, within)) else { continue };
        // A place for each pixel along it, and two for each pixel outwards.
        let long = (a.distance(b).ceil() as usize).max(2);
        let deep = ((root.distance(tip) * 2.0).ceil() as usize).max(2);
        let of = |i: usize, k: f32| at(i as f32 / long as f32, (k / deep as f32) * within);
        let bright = |i: usize, k: usize| {
            let (_, c) = p.look(Some(n), of(i, k as f32)?).filter(|l| l.1[3] > 0)?;
            Some(0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2]))
        };
        let known: Vec<Option<f32>> = (0..=long).flat_map(|i| (0..=deep).map(move |k| (i, k))).map(|(i, k)| bright(i, k)).collect();
        let sum = known.iter().flatten().fold((0.0, 0), |s, b| (s.0 + b, s.1 + 1));
        if sum.1 == 0 {
            continue;
        }
        // Where nothing is known there is nothing to go by, neither for nor against it.
        let mean = sum.0 / sum.1 as f32;
        let cost = |i: usize, k: usize| {
            let nearer = before.as_ref().is_some_and(|line| of(i, k as f32).is_some_and(|q| !beyond(line, q)));
            // Beside the edge there often is a gap as well, the one before what this sheet is to show. Then nothing would be left of it.
            let gone = k * 3 < deep;
            known[i * (deep + 1) + k].unwrap_or(mean) + if nearer { 1e3 } else { 0.0 } + if gone { 1e4 } else { 0.0 }
        };
        let path = darkest(long + 1, deep + 1, cost);
        // The gap stays with the sheet: the line runs just outside of it.
        let mut line: Vec<Vec2> = path.iter().enumerate().filter_map(|(i, &k)| of(i, (k as f32 + 1.0).min(deep as f32))).collect();
        // Straight on beyond both ends of the sheet.
        let way = (b - a).normalize_or(Vec2::X) * 1e4;
        line.insert(0, line[0] - way);
        line.push(line[line.len() - 1] + way);
        // What is to its right goes, and that has to be away from the edge.
        if vec2(-way.y, way.x).dot(tip - root) < 0.0 {
            line.reverse();
        }
        let line: Vec<[f32; 2]> = line.into_iter().map(|p| p.to_array()).collect();
        let at_limit = path.iter().filter(|&&k| k + 1 >= deep).count() as f32 / path.len() as f32;
        let mut cut = Cut { face: n, mask: Mask::new(0, 0), at_limit, line };
        cut.mask = cut.mask_of(p.image.w, p.image.h);
        before = Some(cut.line.clone());
        out.push(cut);
    }
    out
}

/// From one end to the other the way that costs least, as one number for each place along it. It costs something to change that.
fn darkest(long: usize, deep: usize, cost: impl Fn(usize, usize) -> f32) -> Vec<usize> {
    const TURN: f32 = 3.0;
    const STEEP: usize = 4;
    let mut sums: Vec<f32> = (0..deep).map(|k| cost(0, k)).collect();
    let mut from: Vec<Vec<usize>> = Vec::new();
    for i in 1..long {
        let best = |k: usize| {
            let near = k.saturating_sub(STEEP)..(k + STEEP + 1).min(deep);
            near.map(|j| (sums[j] + TURN * j.abs_diff(k) as f32, j)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, k))
        };
        let next: Vec<(f32, usize)> = (0..deep).map(best).collect();
        sums = next.iter().enumerate().map(|(k, n)| n.0 + cost(i, k)).collect();
        from.push(next.into_iter().map(|n| n.1).collect());
    }
    let mut k = (0..deep).min_by(|&a, &b| sums[a].total_cmp(&sums[b])).unwrap_or(0);
    let mut path = vec![k];
    for step in from.iter().rev() {
        k = step[k];
        path.push(k);
    }
    path.reverse();
    path
}

/// How far back a flat face has to go, straight away from who sees it from outside, for one of its edges to be drawn at a place of the picture
/// as it is after all of its filters. Less than 0: so far to the front. None if it does not come there, as with pictures laid straight onto it.
pub fn back_to(m: &Model, picture: usize, face: usize, edge: Edge, at: Vec2) -> Option<f32> {
    let (p, f) = (&m.pictures[picture], &m.faces[face]);
    if !f.is_flat() || p.view.is_laid() {
        return None;
    }
    let [a, b] = match edge {
        Edge::Top => [Vec2::ZERO, vec2(f.size.x, 0.0)],
        Edge::Bottom => [vec2(0.0, f.size.y), f.size],
        Edge::Left => [Vec2::ZERO, vec2(0.0, f.size.y)],
        Edge::Right => [vec2(f.size.x, 0.0), f.size],
    }
    .map(|on| f.at(on));
    // On which side of the edge the place is.
    let away = -f.normal();
    crossing(|back| {
        let [a, b] = [a, b].map(|q| p.view.place(q + away * back, face, Vec2::ZERO).map(|q| q.xy()));
        Some((b? - a?).normalize_or_zero().perp_dot(at - a?))
    })
}

/// How far back a sheet has to go for its lower edge to be drawn on this line.
fn stands(p: &Picture, f: &Face, line: f32) -> Option<f32> {
    let foot = f.at(vec2(f.size.x / 2.0, f.size.y));
    let ahead = f.at(Vec2::X) - f.at(Vec2::ZERO);
    let down = f.at(Vec2::Y) - f.at(Vec2::ZERO);
    // Right and down are a quarter apart, so this is square to both, away from who looks at it.
    let away = ahead.cross(down);
    crossing(|back| Some(p.view.place(foot + away * back, 0, Vec2::ZERO)?.y - line))
}

/// Where this becomes 0, nearest to 0 if there are several.
fn crossing(off: impl Fn(f32) -> Option<f32>) -> Option<f32> {
    const STEPS: i32 = 400;
    let places = (-STEPS..=STEPS).map(|k| k as f32 / 100.0);
    let found: Vec<(f32, f32)> = places.filter_map(|b| Some((b, off(b)?))).collect();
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
