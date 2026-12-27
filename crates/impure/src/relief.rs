//! Reliefs: a flat picture of a wall with an opening in it, made solid. Around the opening is a frame, of stones for example. The frame is
//! raised from the wall, and the pixels of its front are folded around its edges, so that its sides show the same stones as its front,
//! joints in line.
//!
//! Nothing here knows a game. Coordinates are pixels of the picture, y down.

pub struct Relief {
    /// The pixels of the frame.
    pub raised: Vec<bool>,
    /// The pixels of the opening, with the inner side of the frame, if that is painted in the picture: a dark band around what one can see
    /// through. The model has a side of its own there.
    pub opening: Vec<bool>,
    /// The part of it that shows what is in the opening, such as bars, and not a painted side of the frame.
    pub within: Vec<bool>,
    /// How bright that painted side is, compared with the front of the frame; None if there is none.
    pub shade: Option<f32>,
    /// The same as rectangles: left, top, right, bottom. A front made of these ends exactly where the edges are; one cut out of a
    /// picture by what is see-through would leave a line of what is behind.
    pub front: Vec<[usize; 4]>,
    pub edges: Vec<Edge>,
}

/// A piece of the frame's outline, along a line or a column of pixels.
pub struct Edge {
    /// With the frame to the right when going from the first to the second.
    pub ends: [[f32; 2]; 2],
    /// From the frame outwards: a step along one axis.
    pub out: [f32; 2],
    /// At both ends: across the frame, away from this edge, along the joints of the stones, also where the outline is round. Of length 1.
    /// An outline of pixels goes in steps; this goes evenly over them, and is the same where two edges meet.
    pub across: [[f32; 2]; 2],
    /// At both ends: where the outline would be without its steps.
    pub smooth: [[f32; 2]; 2],
    /// On the opening, not on the wall.
    pub inner: bool,
    /// How far one can go that way within the frame, in widths of a pixel.
    pub room: f32,
}

/// `opening` says for each pixel whether it belongs to the opening, `bright` how bright it is. `tall`: how many times as high as wide a
/// pixel is. The frame is as wide everywhere as where, going out from the opening, the brightness changes most. `straight`: its posts are,
/// down to the floor. Pictures often show the opening wider there, as a painted inner side ends a little above the floor.
pub fn relief(w: usize, h: usize, opening: &[bool], bright: impl Fn(usize) -> f32, tall: f32, straight: bool) -> Relief {
    let far = distances(w, h, opening, tall);
    let (painted, shade) = painted_side(w, h, opening, &far, &bright, tall, straight);
    // Below the opening one looks at the top of the frame, which has light. What is dark there is a bar, or its shadow.
    let within = (0..w * h).map(|i| opening[i] || painted[i] == Some(Way::Down)).collect();
    // Where the sides meet, a pixel or two of the frame may be left standing by themselves.
    let mut frame: Vec<bool> = (0..w * h).map(|i| !opening[i] && painted[i].is_none()).collect();
    if straight {
        let columns = || (0..w * h).filter(|&i| painted[i] == Some(Way::Aside)).map(|i| i % w);
        if let (Some(from), Some(to)) = (columns().min(), columns().max()) {
            (0..w * h).filter(|i| !(from..=to).contains(&(i % w))).for_each(|i| frame[i] = true);
        }
    }
    let opening: Vec<bool> = without_notches(w, h, &frame).into_iter().map(|f| !f).collect();
    let far = distances(w, h, &opening, tall);
    let width = frame_width(&far, &bright);
    let mut raised: Vec<bool> = far.iter().map(|&d| d > 0.0 && d < width).collect();
    trim(w, h, &mut raised, &far, width, bright);
    let at = |x: i32, y: i32| (0..w as i32).contains(&x) && (0..h as i32).contains(&y) && raised[y as usize * w + x as usize];
    // Which way the distance from the opening grows, looked at over a few pixels: across the frame.
    let away = |x: i32, y: i32| {
        let d = |x: i32, y: i32| far[y.clamp(0, h as i32 - 1) as usize * w + x.clamp(0, w as i32 - 1) as usize];
        let (mut gx, mut gy) = (0.0, 0.0);
        for (i, j) in (-2..=2).flat_map(|i| (-2..=2).map(move |j| (i, j))) {
            gx += d(x + i + 2, y + j) - d(x + i - 2, y + j);
            gy += d(x + i, y + j + 2) - d(x + i, y + j - 2);
        }
        let len = f32::hypot(gx, gy).max(1e-6);
        [gx / len, gy / len]
    };
    let mut edges: Vec<Edge> = Vec::new();
    // Around each pixel clockwise as one sees it, the frame to the right: top, right, bottom, left.
    for (dx, dy, from, to) in [(0, -1, [0, 0], [1, 0]), (1, 0, [1, 0], [1, 1]), (0, 1, [1, 1], [0, 1]), (-1, 0, [0, 1], [0, 0])] {
        // Along the edge, so that neighbours come one after the other and can be joined.
        let (outer, inner) = if dx == 0 { (h, w) } else { (w, h) };
        for (o, i) in (0..outer as i32).flat_map(|o| (0..inner as i32).map(move |i| (o, i))) {
            let (x, y) = if dx == 0 { (i, o) } else { (o, i) };
            // The edge of the picture is not an edge of the frame.
            let (nx, ny) = (x + dx, y + dy);
            if !at(x, y) || at(nx, ny) || !(0..w as i32).contains(&nx) || !(0..h as i32).contains(&ny) {
                continue;
            }
            let point = |c: [i32; 2]| [(x + c[0]) as f32, (y + c[1]) as f32];
            let grows = away(x, y);
            let inner = far[ny as usize * w + nx as usize] == 0.0;
            let sign = if inner { 1.0 } else { -1.0 };
            let (ends, across) = ([point(from), point(to)], grows.map(|c| c * sign));
            let along = |d: f32| ((x as f32 + 0.5 + across[0] * d).floor() as i32, (y as f32 + 0.5 + across[1] * d / tall).floor() as i32);
            let room = (1..40).map(|d| d as f32 * 0.5).take_while(|&d| at(along(d).0, along(d).1)).last().unwrap_or(0.0);
            let out = [dx as f32, dy as f32];
            if let Some(last) = edges.last_mut()
                && (last.out, last.inner) == (out, inner)
                && last.across[0][0] * across[0] + last.across[0][1] * across[1] > 0.995
            {
                if last.ends[1] == ends[0] {
                    (last.ends[1], last.room) = (ends[1], last.room.min(room));
                    continue;
                }
                if last.ends[0] == ends[1] {
                    (last.ends[0], last.room) = (ends[0], last.room.min(room));
                    continue;
                }
            }
            edges.push(Edge { ends, out, across: [across; 2], smooth: ends, inner, room });
        }
    }
    smoothen(&mut edges, tall);
    let front = rectangles(w, &raised);
    Relief { raised, opening, within, shade, front, edges }
}

/// Find for each end of an edge the even course of the outline there, from all of it that is near.
fn smoothen(edges: &mut [Edge], tall: f32) {
    const NEAR: f32 = 4.0;
    // The outline as points half a pixel apart, each with the way out.
    let points: Vec<([f32; 2], [f32; 2], bool)> = edges
        .iter()
        .flat_map(|e| {
            let [a, b] = e.ends;
            let n = (((b[0] - a[0]).abs() + (b[1] - a[1]).abs()) * 2.0) as usize;
            (0..n).map(move |i| {
                let t = (i as f32 + 0.5) / n as f32;
                ([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], e.out, e.inner)
            })
        })
        .collect();
    for e in edges {
        for k in 0..2 {
            let p = e.ends[k];
            let (mut sum, mut out, mut all) = ([0.0; 2], [0.0; 2], 0.0);
            for (q, o, _) in points.iter().filter(|q| q.2 == e.inner) {
                let far = f32::hypot(q[0] - p[0], (q[1] - p[1]) * tall) / NEAR;
                if far < 1.0 {
                    let weight = (1.0 - far * far).powi(2);
                    // The longer way counts: a flank is longer than it is wide.
                    let long = if o[0] == 0.0 { 1.0 } else { tall };
                    (0..2).for_each(|c| sum[c] += (q[c] - p[c]) * weight * long);
                    (0..2).for_each(|c| out[c] += o[c] * weight * long);
                    all += weight * long;
                }
            }
            let len = f32::hypot(out[0], out[1]);
            if len < 1e-3 {
                continue;
            }
            let across = out.map(|c| -c / len);
            // Only across: along it, it stays where it is.
            let off = (sum[0] * across[0] + sum[1] * tall * across[1]) / all;
            e.across[k] = across;
            e.smooth[k] = [p[0] + across[0] * off, p[1] + across[1] * off / tall];
        }
    }
}

/// A piece of the outline of a thing cut out of a plate.
pub struct Side {
    /// With the thing to the right when going from the first to the second.
    pub ends: [[f32; 2]; 2],
    /// Out of the thing: a step along one axis.
    pub out: [f32; 2],
}

/// The whole outline of `there`, its holes included, in pieces as long as they are straight. Unlike a frame this may be as fine as bars.
pub fn outline(w: usize, h: usize, there: &[bool]) -> Vec<Side> {
    let at = |x: i32, y: i32| (0..w as i32).contains(&x) && (0..h as i32).contains(&y) && there[y as usize * w + x as usize];
    let mut sides = Vec::new();
    for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
        let (lines, long) = if dx == 0 { (h, w) } else { (w, h) };
        for line in 0..lines as i32 {
            let edge = |i: &i32| {
                let (x, y) = if dx == 0 { (*i, line) } else { (line, *i) };
                at(x, y) && !at(x + dx, y + dy)
            };
            let mut next = 0;
            while let Some(from) = (next..long as i32).find(edge) {
                let to = (from..long as i32).find(|i| !edge(i)).unwrap_or(long as i32);
                let on = (line + (dx + dy).max(0)) as f32;
                let point = |i: i32| if dx == 0 { [i as f32, on] } else { [on, i as f32] };
                // Clockwise around the thing: to the right above it, down on its right.
                let (a, b) = if dx > 0 || dy < 0 { (from, to) } else { (to, from) };
                sides.push(Side { ends: [point(a), point(b)], out: [dx as f32, dy as f32] });
                next = to;
            }
        }
    }
    sides
}

/// Pixels as rectangles: left, top, right, bottom.
pub fn rectangles(w: usize, raised: &[bool]) -> Vec<[usize; 4]> {
    let mut out: Vec<[usize; 4]> = Vec::new();
    for (y, row) in raised.chunks(w).enumerate() {
        let mut x = 0;
        while let Some(from) = (x..w).find(|&x| row[x]) {
            let to = (from..w).find(|&x| !row[x]).unwrap_or(w);
            // The same as in the line above: one rectangle.
            match out.iter_mut().find(|r| r[3] == y && r[0] == from && r[2] == to) {
                Some(r) => r[3] = y + 1,
                None => out.push([from, y, to, y + 1]),
            }
            x = to;
        }
    }
    out
}

/// The frame need not be equally wide everywhere. From outside inwards, take away what looks more like the wall than like the frame.
fn trim(w: usize, h: usize, raised: &mut [bool], far: &[f32], width: f32, bright: impl Fn(usize) -> f32) {
    let mean = |from: f32, to: f32| {
        let of: Vec<f32> = (0..far.len()).filter(|&i| far[i] > from && far[i] <= to).map(&bright).collect();
        of.iter().sum::<f32>() / of.len().max(1) as f32
    };
    let (frame, wall) = (mean(0.0, width - 2.0), mean(width + 1.0, width + 8.0));
    let like_wall = |i: usize| (bright(i) - wall).abs() < (bright(i) - frame).abs();
    // At most half of it, or a light stone would be lost whole.
    for _ in 0..(width / 2.0) as usize {
        let outside = |i: usize| !raised[i] && far[i] > 0.0;
        let gone: Vec<usize> = (0..w * h)
            .filter(|&i| raised[i] && far[i] > width / 2.0 && like_wall(i))
            .filter(|&i| {
                let (x, y) = (i % w, i / w);
                x > 0 && outside(i - 1) || x + 1 < w && outside(i + 1) || y > 0 && outside(i - w) || y + 1 < h && outside(i + w)
            })
            .collect();
        gone.into_iter().for_each(|i| raised[i] = false);
    }
    // What is no longer held by anything falls off: only what is joined to the rim of the opening stays.
    let mut held: Vec<bool> = (0..w * h).map(|i| raised[i] && far[i] < 2.0).collect();
    let mut todo: Vec<usize> = (0..w * h).filter(|&i| held[i]).collect();
    while let Some(i) = todo.pop() {
        let (x, y) = (i % w, i / w);
        let next = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        for n in next.into_iter().flatten().filter(|&n| raised[n]) {
            if !std::mem::replace(&mut held[n], true) {
                todo.push(n);
            }
        }
    }
    raised.copy_from_slice(&held);
}

/// How far each pixel is from the opening, in widths of a pixel.
fn distances(w: usize, h: usize, opening: &[bool], tall: f32) -> Vec<f32> {
    let is = |x: usize, y: usize| opening[y * w + x];
    // Only the rim counts.
    let rim: Vec<(f32, f32)> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            is(x, y) && (x == 0 || y == 0 || x + 1 == w || y + 1 == h || !is(x - 1, y) || !is(x + 1, y) || !is(x, y - 1) || !is(x, y + 1))
        })
        .map(|(x, y)| (x as f32, y as f32))
        .collect();
    let far = |i: usize| {
        if opening[i] {
            return 0.0;
        }
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        rim.iter().map(|&(a, b)| (a - x).powi(2) + ((b - y) * tall).powi(2)).fold(f32::MAX, f32::min).sqrt()
    };
    (0..w * h).map(far).collect()
}

/// From the opening to a pixel of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Up,
    Aside,
    Down,
}

/// The pixels of the painted inner side of the frame, by where they are from the opening, and its brightness by that of the stones beyond.
/// It is not equally wide above, beside and below, and may be missing.
fn painted_side(
    w: usize,
    h: usize,
    opening: &[bool],
    far: &[f32],
    bright: &impl Fn(usize) -> f32,
    tall: f32,
    straight: bool,
) -> (Vec<Option<Way>>, Option<f32>) {
    // At most so wide it is; the stones are what comes next. A bar below the opening may have a shadow.
    let most = |side: Way| if side == Way::Down { 4 } else { 3 };
    let stone = |side: Way, ring: usize| (most(side) + 1..=most(side) + 3).contains(&ring);
    let ring = |i: usize| far[i].ceil() as usize;
    let of = nearest(w, h, opening);
    let way = |i: usize| {
        let (dx, dy) = ((i % w) as f32 - (of[i] % w) as f32, ((i / w) as f32 - (of[i] / w) as f32) * tall);
        if dx.abs() > dy.abs() {
            Way::Aside
        } else if dy < 0.0 {
            Way::Up
        } else {
            Way::Down
        }
    };
    let frame: Vec<(usize, Way)> =
        (0..w * h).filter(|&i| !opening[i] && of[i] != usize::MAX && ring(i) <= 7).map(|i| (i, way(i))).collect();
    let mean = |of: &mut dyn Iterator<Item = usize>| {
        let (sum, n) = of.fold((0.0, 0u32), |(s, n), i| (s + bright(i), n + 1));
        (n > 0).then(|| sum / n as f32)
    };
    let mut painted = vec![None; w * h];
    for side in [Way::Up, Way::Aside, Way::Down] {
        let here = || frame.iter().filter(move |p| p.1 == side).map(|p| p.0);
        let Some(beyond) = mean(&mut here().filter(|&i| stone(side, ring(i)))) else { continue };
        // Pixels are higher than wide, so there may be none at some distance.
        let mut rings = (1..=most(side)).filter_map(|r| Some((r, mean(&mut here().filter(|&i| ring(i) == r))?)));
        // It may be light again towards the opening: metal with a dark slot between it and the front.
        let wide = rings.rfind(|&(_, m)| m < 0.9 * beyond).map_or(0, |(r, _)| r);
        let (from, to) = most_common_ends(w, opening).map_or((0, w), |(a, b)| (a.saturating_sub(wide), b + wide));
        let there = |i: usize| ring(i) <= wide && (!straight || side != Way::Aside || (from..to).contains(&(i % w)));
        here().filter(|&i| there(i)).for_each(|i| painted[i] = Some(side));
    }
    let sides = || frame.iter().filter(|p| p.1 != Way::Down).map(|p| p.0);
    let shade = mean(&mut sides().filter(|&i| painted[i].is_some()))
        .zip(mean(&mut sides().filter(|&i| stone(Way::Up, ring(i)))))
        .map(|(side, beyond)| side / beyond.max(1.0));
    (painted, shade)
}

/// Where most lines of the opening begin and end.
fn most_common_ends(w: usize, opening: &[bool]) -> Option<(usize, usize)> {
    let lines = || opening.chunks(w).filter(|line| line.contains(&true));
    let most = |of: &dyn Fn(&[bool]) -> Option<usize>| {
        let mut count = vec![0; w + 1];
        lines().filter_map(of).for_each(|x| count[x] += 1);
        (0..=w).max_by_key(|&x| count[x])
    };
    lines().next()?;
    Some((most(&|line| line.iter().position(|&o| o))?, most(&|line| line.iter().rposition(|&o| o).map(|x| x + 1))?))
}

fn frame_width(far: &[f32], bright: &impl Fn(usize) -> f32) -> f32 {
    const MOST: usize = 24;
    let mut rings = [(0.0f32, 0u32); MOST + 4];
    for (i, &d) in far.iter().enumerate().filter(|(_, d)| **d > 0.0) {
        if let Some(r) = rings.get_mut(d as usize) {
            *r = (r.0 + bright(i), r.1 + 1);
        }
    }
    let mean = |a: usize| rings[a..a + 3].iter().map(|r| r.0).sum::<f32>() / rings[a..a + 3].iter().map(|r| r.1).sum::<u32>().max(1) as f32;
    let change = |d: usize| (mean(d) - mean(d - 3)).abs();
    // Not beyond the edge of the picture: nothing is no change of brightness.
    let there = |d: usize| rings[d - 3..d + 3].iter().skip_while(|r| r.1 == 0).all(|r| r.1 > 0);
    (6..MOST).filter(|&d| there(d)).max_by(|&a, &b| change(a).total_cmp(&change(b))).unwrap_or(6) as f32
}

/// For each pixel the nearest one of the frame, itself if it is one: to fill a picture for the sides, which must have no holes.
pub fn nearest(w: usize, h: usize, raised: &[bool]) -> Vec<usize> {
    let mut of: Vec<usize> = (0..w * h).map(|i| if raised[i] { i } else { usize::MAX }).collect();
    // One that has only such ones beside it has nobody to tell.
    let ends = |i: usize| {
        let (x, y) = (i % w, i / w);
        x > 0 && !raised[i - 1] || x + 1 < w && !raised[i + 1] || y > 0 && !raised[i - w] || y + 1 < h && !raised[i + w]
    };
    let mut todo: std::collections::VecDeque<usize> = (0..w * h).filter(|&i| raised[i] && ends(i)).collect();
    while let Some(i) = todo.pop_front() {
        let (x, y) = (i % w, i / w);
        let next = [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)];
        for n in next.into_iter().flatten() {
            if of[n] == usize::MAX {
                of[n] = of[i];
                todo.push_back(n);
            }
        }
    }
    of
}

/// The same without notches one or two pixels wide, as joints between stones make them: they would have sides of their own.
pub fn without_notches(w: usize, h: usize, open: &[bool]) -> Vec<bool> {
    const NARROW: usize = 2;
    let mut out = open.to_vec();
    // From the end of a notch outwards.
    for _ in 0..3 {
        // How far it is open from a pixel on, along a line of pixels; without end beyond the edge of the picture.
        let run = |line: &mut dyn Iterator<Item = usize>| line.enumerate().find(|&(_, i)| !out[i]).map_or(usize::MAX / 4, |(n, _)| n);
        let narrow = |i: usize| {
            let (x, y) = (i % w, i / w);
            let across = run(&mut (0..x).rev().map(|x| y * w + x)) + run(&mut (x + 1..w).map(|x| y * w + x));
            let down = run(&mut (0..y).rev().map(|y| y * w + x)) + run(&mut (y + 1..h).map(|y| y * w + x));
            across.min(down) < NARROW
        };
        let next = (0..w * h).map(|i| out[i] && !narrow(i)).collect();
        out = next;
    }
    out
}

/// The opening of a window with bars: what is see-through, and what is narrow between.
pub fn without_bars(w: usize, h: usize, clear: &[bool], bar: i32) -> Vec<bool> {
    let any = |of: &[bool], x: i32, y: i32| {
        (-bar..=bar)
            .flat_map(|i| (-bar..=bar).map(move |j| (x + i, y + j)))
            .any(|(x, y)| (0..w as i32).contains(&x) && (0..h as i32).contains(&y) && of[y as usize * w + x as usize])
    };
    let places = || (0..h as i32).flat_map(|y| (0..w as i32).map(move |x| (x, y)));
    let grown: Vec<bool> = places().map(|(x, y)| any(clear, x, y)).collect();
    let rest: Vec<bool> = grown.iter().map(|g| !g).collect();
    places().map(|(x, y)| !any(&rest, x, y)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 60;
    const H: usize = 40;

    /// A gate 20 wide and 25 high in the middle of the lower edge, with a dark frame of 8 around it.
    fn gate() -> (Vec<bool>, Vec<f32>) {
        let place = |i: usize| ((i % W) as i32, (i / W) as i32);
        let opening: Vec<bool> = (0..W * H).map(|i| (20..40).contains(&place(i).0) && place(i).1 >= 15).collect();
        let far = distances(W, H, &opening, 1.0);
        (opening, far.iter().map(|&d| if d <= 8.0 { 40.0 } else { 160.0 }).collect())
    }

    #[test]
    fn the_frame_is_found_by_its_colour_and_has_an_edge_all_around() {
        let (opening, bright) = gate();
        let r = relief(W, H, &opening, |i| bright[i], 1.0, false);
        let at = |x: usize, y: usize| r.raised[y * W + x];
        assert!(at(12, 30) && at(19, 30) && at(30, 8) && !at(11, 30) && !at(20, 30) && !at(30, 6));
        let area: usize = r.front.iter().map(|[a, b, c, d]| (c - a) * (d - b)).sum();
        assert_eq!(area, r.raised.iter().filter(|r| **r).count(), "the rectangles are all of the frame");
        // The inside of the left post: one long edge that looks right, the stones going on to the left.
        let inside = r.edges.iter().find(|e| e.ends[0][0] == 20.0 && e.ends[1][0] == 20.0 && e.ends[1][1] == 40.0).unwrap();
        assert!(inside.out == [1.0, 0.0] && inside.across[1][0] < -0.99 && inside.ends[0][1] <= 20.0, "{:?}", inside.ends);
        assert!(inside.room >= 7.0 && inside.room <= 8.0, "as far as the frame is wide: {}", inside.room);
        assert!(r.edges.iter().all(|e| e.ends.iter().all(|p| p[1] < H as f32) || e.out[1] == 0.0), "nothing at the lower edge");
    }

    #[test]
    fn a_round_outline_goes_evenly_over_its_steps() {
        // A round opening: across the frame is away from its middle, at every end of every step.
        let from = |x: f32, y: f32| f32::hypot(x - 30.0, y - 20.0);
        let opening: Vec<bool> = (0..W * H).map(|i| from((i % W) as f32 + 0.5, (i / W) as f32 + 0.5) < 9.0).collect();
        let bright = |i: usize| if from((i % W) as f32 + 0.5, (i / W) as f32 + 0.5) < 16.0 { 40.0 } else { 160.0 };
        let r = relief(W, H, &opening, bright, 1.0, false);
        for (p, a, s) in r.edges.iter().filter(|e| e.inner).flat_map(|e| (0..2).map(|k| (e.ends[k], e.across[k], e.smooth[k]))) {
            let away = [(p[0] - 30.0) / from(p[0], p[1]), (p[1] - 20.0) / from(p[0], p[1])];
            assert!(a[0] * away[0] + a[1] * away[1] > 0.98, "{p:?}: {a:?}");
            assert!((from(s[0], s[1]) - 9.0).abs() < 0.5, "{p:?} on the circle: {s:?}");
        }
    }

    #[test]
    fn a_painted_inner_side_is_not_part_of_the_front() {
        let (opening, bright) = gate();
        let far = distances(W, H, &opening, 1.0);
        let r = relief(W, H, &opening, |i| if far[i] <= 3.0 { 20.0 } else { bright[i] }, 1.0, false);
        assert!(r.shade.is_some_and(|s| (s - 0.5).abs() < 0.05), "{:?}", r.shade);
        let row = |x: usize| (r.opening[30 * W + x], r.raised[30 * W + x]);
        assert!(row(17) == (true, false) && row(16) == (false, true) && row(12) == (false, true) && row(11) == (false, false));
        assert!(relief(W, H, &opening, |i| bright[i], 1.0, false).shade.is_none(), "nothing painted, nothing taken away");
    }

    #[test]
    fn the_painted_side_is_measured_above_and_beside_by_itself() {
        // Painted 3 wide above the opening and 1 wide beside it.
        let (opening, bright) = gate();
        let dark = |i: usize| {
            let (x, y) = (i % W, i / W);
            (20..40).contains(&x) && (12..15).contains(&y) || y >= 15 && (x == 19 || x == 40)
        };
        let r = relief(W, H, &opening, |i| if dark(i) { 20.0 } else { bright[i] }, 1.0, false);
        let at = |x: usize, y: usize| (r.opening[y * W + x], r.raised[y * W + x]);
        assert_eq!((at(30, 12), at(30, 11)), ((true, false), (false, true)), "above");
        assert_eq!((at(19, 30), at(18, 30)), ((true, false), (false, true)), "beside");
        assert!(r.within[30 * W + 30] && !r.within[30 * W + 19] && !r.within[12 * W + 30], "the painted side shows nothing that is inside");
    }

    #[test]
    fn the_painted_side_may_have_a_slot_and_end_above_the_floor() {
        // From the opening outwards: two light pixels, one dark; the lowest lines show the opening up to the front.
        let (mut opening, mut bright) = gate();
        for i in 0..W * H {
            let (x, y) = (i % W, i / W);
            if y >= 15 && ((17..20).contains(&x) || (40..43).contains(&x)) {
                bright[i] = if x == 17 || x == 42 { 5.0 } else { 40.0 };
                opening[i] = y >= 36;
            }
            // The last lines even a little further.
            if y >= 38 && (x == 16 || x == 43) {
                opening[i] = true;
            }
        }
        let r = relief(W, H, &opening, |i| bright[i], 1.0, true);
        for y in 18..H {
            assert!(r.opening[y * W + 17] && r.raised[y * W + 16] && r.raised[y * W + 43], "one straight edge, line {y}");
        }
    }

    #[test]
    fn the_outline_of_bars_goes_around_them_and_their_holes() {
        // A ring: 4 x 4 with a hole of 2 x 2.
        let there: Vec<bool> = (0..64)
            .map(|i| (i % 8, i / 8))
            .map(|(x, y)| (2..6).contains(&x) && (2..6).contains(&y) && !((3..5).contains(&x) && (3..5).contains(&y)))
            .collect();
        let sides = outline(8, 8, &there);
        assert_eq!(sides.len(), 8);
        for s in &sides {
            let [a, b] = s.ends;
            // Clockwise, y down: out is to the left.
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            assert!(dy * s.out[0] - dx * s.out[1] > 0.0, "{a:?} {b:?} {:?}", s.out);
        }
        let long: f32 = sides.iter().map(|s| (s.ends[1][0] - s.ends[0][0]).abs() + (s.ends[1][1] - s.ends[0][1]).abs()).sum();
        assert_eq!(long, 4.0 * 4.0 + 4.0 * 2.0);
    }

    #[test]
    fn notches_are_smoothed_and_the_rest_stays() {
        let (opening, _) = gate();
        let mut notched = opening.clone();
        [(19, 25), (18, 25), (40, 30), (40, 31), (30, 14)].into_iter().for_each(|(x, y)| notched[y * W + x] = true);
        assert_eq!(without_notches(W, H, &notched), opening);
        assert_eq!(without_notches(W, H, &opening), opening);
    }

    #[test]
    fn bars_belong_to_the_opening() {
        let clear: Vec<bool> = (0..W * H).map(|i| (10..40).contains(&(i % W)) && (10..30).contains(&(i / W)) && i % W % 8 > 1).collect();
        let open = without_bars(W, H, &clear, 2);
        assert!((10..38).all(|x| open[20 * W + x]) && !open[20 * W + 45] && !open[5 * W + 20]);
    }
}
