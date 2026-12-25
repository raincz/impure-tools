//! Imposters: a picture of something uneven that is seen aslant, such as the side wall of a cave, taken apart into flat pictures that
//! stand one behind the other. From where it was drawn the stack looks like the picture; when one moves, its parts move as they should.
//!
//! The picture shows the near end of the thing at its left edge and the far end at its right one. It is cut from top to bottom
//! along what is dark, which is where one feature ends and the next begins. The nearest slice has only what is left of the first
//! cut, the next one also what is left of the second, and so on; the last one is the whole picture. So behind each slice there is more
//! of the same, not a hole.
//!
//! Nothing here knows a game: how deep in space a slice stands is for the caller to say, from its foot.

use crate::picture::{Bitmap, CLEAR};

pub struct Slice {
    /// As large as the whole picture; see-through right of the cut.
    pub px: Bitmap,
    /// What this slice has more than the one before it: the middle of its columns, and the line below its lowest pixel, if the picture
    /// does not end there.
    pub column: f32,
    pub foot: Option<usize>,
}

/// `shade`: how bright a colour is, 0-255.
pub fn slices(b: &Bitmap, count: usize, shade: impl Fn(u8) -> f32) -> Vec<Slice> {
    let cuts = cuts(b, count, shade);
    let mut before = vec![None; b.h];
    let mut out = Vec::new();
    for cut in cuts {
        let mut px = b.clone();
        let (mut columns, mut lowest, mut n) = (0, None, 0);
        for (y, row) in px.px.chunks_mut(b.w).enumerate() {
            row[cut[y] + 1..].fill(CLEAR);
            let new = (before[y].map_or(0, |x| x + 1)..=cut[y]).filter(|&x| row[x] != CLEAR);
            for x in new {
                (columns, n, lowest) = (columns + x, n + 1, Some(y + 1));
            }
        }
        if n > 0 {
            out.push(Slice { px, column: columns as f32 / n as f32 + 0.5, foot: lowest.filter(|&y| y < b.h) });
        }
        before = cut.into_iter().map(Some).collect();
    }
    out
}

/// Where the slices end: for each the last column it has, line by line. The last one has all there is.
pub fn cuts(b: &Bitmap, count: usize, shade: impl Fn(u8) -> f32) -> Vec<Vec<usize>> {
    let last = (0..b.w).rfind(|&x| (0..b.h).any(|y| b.get(x, y) != CLEAR)).unwrap_or(0);
    let margin = (last + 1) as f32 / (2 * count) as f32;
    let step = (last as f32 + 1.0 - 2.0 * margin) / (count.max(2) - 1) as f32;
    let mut out: Vec<Vec<usize>> = (0..count - 1).map(|k| cut(b, margin + step * k as f32, &shade)).collect();
    out.push(vec![last; b.h]);
    // Two cuts may meet, but never cross.
    for k in 1..out.len() {
        let (before, after) = out.split_at_mut(k);
        after[0].iter_mut().zip(&before[k - 1]).for_each(|(x, b)| *x = (*x).max(*b));
    }
    out
}

/// The last column left of a cut, line by line: a way down through what is dark, not far from the column `about`, that moves aside by
/// one pixel at most from line to line.
fn cut(b: &Bitmap, about: f32, shade: &impl Fn(u8) -> f32) -> Vec<usize> {
    let cost = |x: usize, y: usize| {
        let c = b.get(x, y);
        (if c == CLEAR { 0.0 } else { shade(c) }) + 0.9 * (x as f32 - about).abs().powf(1.5)
    };
    // The cheapest way from the top to each pixel.
    let mut ways: Vec<Vec<f32>> = vec![(0..b.w).map(|x| cost(x, 0)).collect()];
    let near = |x: usize| x.saturating_sub(1)..(x + 2).min(b.w);
    let best = |row: &[f32], among: std::ops::Range<usize>| among.min_by(|&a, &b| row[a].total_cmp(&row[b])).unwrap_or(0);
    for y in 1..b.h {
        let above = &ways[y - 1];
        ways.push((0..b.w).map(|x| cost(x, y) + above[best(above, near(x))]).collect());
    }
    let mut x = best(&ways[b.h - 1], 0..b.w);
    let mut path = vec![x];
    for row in ways[..b.h - 1].iter().rev() {
        x = best(row, near(x));
        path.push(x);
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three bright posts with dark gaps between them, the further ones ending higher up.
    fn posts() -> Bitmap {
        let mut b = Bitmap::new(12, 8, CLEAR);
        for (x, y) in (0..12).flat_map(|x| (0..8 - x / 4).map(move |y| (x, y))) {
            b.px[y * 12 + x] = if x % 4 == 3 { 1 } else { 200 };
        }
        b
    }

    #[test]
    fn cuts_run_between_the_posts_and_each_slice_has_all_before_it() {
        let s = slices(&posts(), 3, f32::from);
        assert_eq!(s.len(), 3);
        for (k, s) in s.iter().enumerate() {
            let row: Vec<bool> = (0..12).map(|x| s.px.get(x, 2) != CLEAR).collect();
            assert!(row.iter().enumerate().all(|(x, &there)| there == (x <= k * 4 + 3)), "slice {k}: {row:?}");
        }
        assert_eq!(s[2].px, posts(), "the last one is the whole picture");
        assert_eq!(s.iter().map(|s| s.foot).collect::<Vec<_>>(), [None, Some(7), Some(6)], "the first runs out of the picture");
    }
}
