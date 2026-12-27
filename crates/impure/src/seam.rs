//! Where one picture takes over from another on a face. They were drawn from different places, so what they show is not quite the same there,
//! and often one of them is much coarser. If asked, they fade over into each other, and the coarser one gets the fine grain of the other.
//!
//! Both make up colours that nobody drew, so neither is done by itself.

use crate::remap::each;
use glam::{Vec2, Vec3, vec2};

/// What there is to know about a face, texel by texel.
pub(crate) struct Side<'a, F: Fn(usize, usize) -> Option<Vec3>> {
    pub w: usize,
    pub h: usize,
    /// How large a texel is.
    pub step: Vec2,
    /// Which picture each texel is from, and the pixel of it.
    pub from: &'a [Option<(usize, [usize; 2])>],
    /// The colour a picture has at a texel, if it shows that.
    pub color: F,
    /// Pictures that may go over into each other. One that goes before the others by its weight is meant to end where it ends.
    pub alike: &'a [Vec<bool>],
}

/// The new colours, where they change. `fade`: how far it reaches, in units of space. `grain`: how much of it, 1 for as much as is missing.
pub(crate) fn soften<F: Fn(usize, usize) -> Option<Vec3> + Sync>(s: &Side<F>, fade: f32, grain: f32) -> Vec<Option<Vec3>> {
    let all = s.w * s.h;
    let of = |i: usize| s.from[i].map(|f| f.0);
    let mut out = vec![None; all];
    let mut used: Vec<usize> = s.from.iter().flatten().map(|f| f.0).collect();
    used.sort_unstable();
    used.dedup();
    let sizes = sizes(s);
    let sums: Vec<Option<Sums>> = (0..s.alike.len())
        .map(|k| (grain > 0.0 && used.contains(&k)).then(|| Sums::new(s, |i| (of(i) == Some(k)).then(|| (s.color)(k, i)).flatten())))
        .collect();
    // The detail of a picture at a texel that is smaller than such a pixel.
    let detail = |k: usize, i: usize, pixel: [usize; 2]| Some((s.color)(k, i)? - sums[k].as_ref()?.mean(i, pixel)?);
    let missing = |fine: [usize; 2], coarse: [usize; 2]| {
        let area = |p: [usize; 2]| (p[0] * p[1]) as f32;
        grain * (1.0 - (area(fine) / area(coarse)).sqrt()).max(0.0)
    };
    for &k in &used {
        let near = nearest(s, |i| of(i).is_some_and(|j| j != k && s.alike[k][j]));
        let one = |i: usize| {
            let (n, own) = (near[i].filter(|_| of(i) == Some(k))?, (s.color)(k, i)?);
            let j = of(n)?;
            let mut color = own;
            let much = missing(sizes[n], sizes[i]);
            if much > 0.0
                && let Some(d) = mirrored(s, i, n, j).and_then(|q| detail(j, q, sizes[i]))
            {
                color += d * much;
            }
            let away = ((place(s, i) - place(s, n)) * s.step).length();
            if away < fade
                && let Some(mut other) = (s.color)(j, i)
            {
                // The one that is coarser there has what the finer one adds to it here as well.
                let much = missing(sizes[i], sizes[n]);
                if much > 0.0
                    && let Some(d) = detail(k, i, sizes[n])
                {
                    other += d * much;
                }
                // Where this one ends the other one has to be there wholly, or they meet halfway.
                let whole = if (s.color)(k, n).is_some() { 0.5 } else { 1.0 };
                let t = 1.0 - away / fade;
                color = color.lerp(other, whole * t * t * (3.0 - 2.0 * t));
            }
            (color != own).then(|| color.clamp(Vec3::ZERO, Vec3::splat(255.0)))
        };
        let rows: Vec<usize> = (0..s.h).collect();
        let new = each(&rows, |_, y| (y * s.w..(y + 1) * s.w).map(one).collect::<Vec<_>>());
        out.iter_mut().zip(new.into_iter().flatten()).filter(|(_, new)| new.is_some()).for_each(|(o, new)| *o = new);
    }
    out
}

fn place<F: Fn(usize, usize) -> Option<Vec3>>(s: &Side<F>, i: usize) -> Vec2 {
    vec2((i % s.w) as f32, (i / s.w) as f32)
}

/// How many texels wide and high the pixel is that each one is from.
fn sizes<F: Fn(usize, usize) -> Option<Vec3>>(s: &Side<F>) -> Vec<[usize; 2]> {
    let mut out = vec![[1; 2]; s.w * s.h];
    let mut runs = |axis: usize, lines: usize, long: usize, at: &dyn Fn(usize, usize) -> usize| {
        for line in 0..lines {
            let mut from = 0;
            for k in 1..=long {
                if k == long || s.from[at(line, k)] != s.from[at(line, from)] {
                    (from..k).for_each(|q| out[at(line, q)][axis] = k - from);
                    from = k;
                }
            }
        }
    };
    runs(0, s.h, s.w, &|y, x| y * s.w + x);
    runs(1, s.w, s.h, &|x, y| y * s.w + x);
    out
}

/// For each texel the nearest one that is a goal, as good as exactly: passed on from neighbour to neighbour, there and back.
fn nearest<F: Fn(usize, usize) -> Option<Vec3>>(s: &Side<F>, goal: impl Fn(usize) -> bool) -> Vec<Option<usize>> {
    let (w, h) = (s.w as i32, s.h as i32);
    let mut out: Vec<Option<usize>> = (0..s.w * s.h).map(|i| goal(i).then_some(i)).collect();
    let far = |i: usize, n: usize| ((place(s, i) - place(s, n)) * s.step).length_squared();
    let mut pass = |x: i32, y: i32, beside: &[(i32, i32)]| {
        let i = (y * w + x) as usize;
        for (a, b) in beside.iter().map(|b| (x + b.0, y + b.1)) {
            if (0..w).contains(&a)
                && (0..h).contains(&b)
                && let Some(n) = out[(b * w + a) as usize]
                && out[i].is_none_or(|o| far(i, n) < far(i, o))
            {
                out[i] = Some(n);
            }
        }
    };
    for y in 0..h {
        (0..w).for_each(|x| pass(x, y, &[(-1, 0), (-1, -1), (0, -1), (1, -1)]));
        (0..w).rev().for_each(|x| pass(x, y, &[(1, 0)]));
    }
    for y in (0..h).rev() {
        (0..w).rev().for_each(|x| pass(x, y, &[(1, 0), (1, 1), (0, 1), (-1, 1)]));
        (0..w).for_each(|x| pass(x, y, &[(-1, 0)]));
    }
    out
}

/// As far beyond the seam as this texel is before it, on what the other picture `j` has there; from its end back again, over and over.
fn mirrored<F: Fn(usize, usize) -> Option<Vec3>>(s: &Side<F>, i: usize, n: usize, j: usize) -> Option<usize> {
    let way = place(s, n) - place(s, i);
    let long = way.abs().max_element();
    let on = |k: f32| {
        let p = (place(s, n) + way / long * k).round();
        let inside = p.x >= 0.0 && p.y >= 0.0 && p.x < s.w as f32 && p.y < s.h as f32;
        inside.then(|| p.y as usize * s.w + p.x as usize).filter(|&q| s.from[q].is_some_and(|f| f.0 == j))
    };
    let deep = (1..=long as usize).take_while(|&k| on(k as f32).is_some()).last().unwrap_or(0) as f32;
    let k = if deep == 0.0 { 0.0 } else { deep - ((long - 1.0).rem_euclid(2.0 * deep) - deep).abs() };
    on(k)
}

/// For the mean over any box at once.
struct Sums {
    w: usize,
    h: usize,
    /// The colours and the number of all above and to the left.
    all: Vec<[f64; 4]>,
}

impl Sums {
    fn new<F: Fn(usize, usize) -> Option<Vec3>>(s: &Side<F>, color: impl Fn(usize) -> Option<Vec3>) -> Sums {
        let wide = s.w + 1;
        let mut all = vec![[0.0; 4]; wide * (s.h + 1)];
        for y in 0..s.h {
            let mut row = [0.0; 4];
            for x in 0..s.w {
                if let Some(c) = color(y * s.w + x) {
                    [f64::from(c.x), f64::from(c.y), f64::from(c.z), 1.0].iter().zip(&mut row).for_each(|(c, r)| *r += c);
                }
                all[(y + 1) * wide + x + 1] = std::array::from_fn(|k| all[y * wide + x + 1][k] + row[k]);
            }
        }
        Sums { w: s.w, h: s.h, all }
    }

    fn mean(&self, i: usize, [across, down]: [usize; 2]) -> Option<Vec3> {
        let (x, y) = (i % self.w, i / self.w);
        let [l, t] = [x.saturating_sub(across / 2), y.saturating_sub(down / 2)];
        let [r, b] = [(x + across / 2 + 1).min(self.w), (y + down / 2 + 1).min(self.h)];
        let at = |x: usize, y: usize| self.all[y * (self.w + 1) + x];
        let [red, green, blue, n]: [f64; 4] = std::array::from_fn(|k| at(r, b)[k] - at(l, b)[k] - at(r, t)[k] + at(l, t)[k]);
        (n > 0.0).then(|| (glam::dvec3(red, green, blue) / n).as_vec3())
    }
}
