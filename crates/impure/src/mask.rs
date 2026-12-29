//! Which pixels of a picture stay, and which are cut away: any shape, with as many holes as one likes. It is written in the model itself, as
//! numbers for each row of pixels, or it is a picture that somebody has painted.

use crate::Result;
use crate::image::Image;
use glam::Vec2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    /// Line by line from the top.
    stays: Vec<bool>,
}

impl Mask {
    /// Everything stays.
    pub fn new(w: usize, h: usize) -> Mask {
        Mask { w, h, stays: vec![true; w * h] }
    }

    pub fn from_fn(w: usize, h: usize, stays: impl Fn(usize, usize) -> bool) -> Mask {
        Mask { w, h, stays: (0..w * h).map(|i| stays(i % w, i / w)).collect() }
    }

    /// What is see-through goes. If nothing is, and all is grey, it is a map in black and white, of which the dark goes.
    pub fn of(image: &Image) -> Mask {
        let map = image.px.iter().all(|&[r, g, b, a]| a == 255 && r == g && g == b);
        Mask { w: image.w, h: image.h, stays: image.px.iter().map(|c| if map { c[0] >= 128 } else { c[3] >= 128 }).collect() }
    }

    /// As it is written: for a row of pixels its number, and from where to where they stay, as with the edges of a crop. It holds for all rows
    /// below until the next one that is there. Above the first one nothing stays.
    pub fn from_rows(rows: &[Vec<u32>], w: usize, h: usize) -> Mask {
        let mut out = Mask { w, h, stays: vec![false; w * h] };
        for (n, row) in rows.iter().enumerate() {
            let Some((&from, ends)) = row.split_first() else { continue };
            let to = rows.get(n + 1).and_then(|r| r.first()).map_or(h, |&r| (r as usize).min(h));
            for y in from as usize..to {
                for two in ends.chunks_exact(2) {
                    let [l, r] = [two[0], two[1]].map(|x| (x as usize).min(w));
                    out.stays[y * w + l..y * w + r].fill(true);
                }
            }
        }
        out
    }

    pub(crate) fn check(rows: &[Vec<u32>]) -> std::result::Result<(), String> {
        let wrong = |n: usize, why: &str| Err(format!("row {} of the mask: {why}", n + 1));
        for (n, row) in rows.iter().enumerate() {
            let Some((first, ends)) = row.split_first() else { return wrong(n, "it needs the number of a row of pixels") };
            if n > 0 && rows[n - 1].first().is_some_and(|before| before >= first) {
                return wrong(n, "it has to be further down than the one before");
            }
            if ends.len() % 2 == 1 {
                return wrong(n, "after its number come pairs, from where to where pixels stay");
            }
            if ends.windows(2).any(|w| w[0] >= w[1]) {
                return wrong(n, "its places have to go from left to right");
            }
        }
        Ok(())
    }

    pub fn rows(&self) -> Vec<Vec<u32>> {
        let mut out: Vec<Vec<u32>> = Vec::new();
        for (y, row) in self.stays.chunks(self.w.max(1)).enumerate() {
            let mut ends = Vec::new();
            let mut x = 0;
            for run in row.chunk_by(|a, b| a == b) {
                if run[0] {
                    ends.extend([x as u32, (x + run.len()) as u32]);
                }
                x += run.len();
            }
            if out.last().map_or(!ends.is_empty(), |before| before[1..] != ends) {
                out.push(std::iter::once(y as u32).chain(ends).collect());
            }
        }
        out
    }

    /// The same as text, one below the other, to stand within a filter.
    pub fn text(&self) -> String {
        let rows: String = self.rows().iter().map(|r| format!("        {r:?},\n")).collect();
        format!("[\n{rows}    ]")
    }

    /// Whether what is at this place stays. Beyond its edges nothing does.
    pub fn has(&self, p: Vec2) -> bool {
        p.x >= 0.0 && p.y >= 0.0 && p.x < self.w as f32 && p.y < self.h as f32 && self.stays[p.y as usize * self.w + p.x as usize]
    }

    pub fn is_empty(&self) -> bool {
        !self.stays.contains(&true)
    }

    /// Goes over it with something round from one place to another: all pixels whose middle it touches stay from now on, or go. The one it is on
    /// always does. Whether anything changed.
    pub fn brush(&mut self, from: Vec2, to: Vec2, wide: f32, stays: bool) -> bool {
        let r = wide / 2.0;
        let (least, most) = (from.min(to) - r - 1.0, from.max(to) + r + 1.0);
        let range = |a: f32, b: f32, end: usize| (a.max(0.0) as usize)..(b.clamp(0.0, end as f32) as usize);
        let way = to - from;
        let mut changed = false;
        for y in range(least.y, most.y + 1.0, self.h) {
            for x in range(least.x, most.x + 1.0, self.w) {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let t = ((p - from).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
                let near = from + way * t;
                if (p.distance(near) <= r || p.distance(near) < 0.5 || near.floor() == p.floor()) && self.stays[y * self.w + x] != stays {
                    self.stays[y * self.w + x] = stays;
                    changed = true;
                }
            }
        }
        changed
    }

    pub(crate) fn sized(self, [w, h]: [usize; 2]) -> Result<Mask> {
        if [self.w, self.h] == [w, h] { Ok(self) } else { Err(format!("that is {} x {}, and not {w} x {h}", self.w, self.h).into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_say_the_same_as_the_mask() {
        let m = Mask::from_fn(9, 7, |x, y| y > 0 && (x < 2 || x > 4 + y / 3));
        let rows = m.rows();
        assert_eq!(rows, [vec![1, 0, 2, 5, 9], vec![3, 0, 2, 6, 9], vec![6, 0, 2, 7, 9]]);
        assert!(Mask::check(&rows).is_ok() && Mask::from_rows(&rows, 9, 7) == m);
        // It may end again, and be larger than what it is for.
        assert_eq!(Mask::from_rows(&[vec![0, 0, 99], vec![2]], 3, 4).rows(), [vec![0, 0, 3], vec![2]]);
        assert!(Mask::from_rows(&[], 3, 4).is_empty() && Mask::new(3, 4).rows() == [vec![0, 0, 3]]);
        for (wrong, why) in [
            (vec![vec![]], "number"),
            (vec![vec![1], vec![1]], "further down"),
            (vec![vec![0, 1]], "pairs"),
            (vec![vec![0, 3, 2]], "left to right"),
        ] {
            assert!(Mask::check(&wrong).unwrap_err().contains(why));
        }
    }

    #[test]
    fn a_brush_takes_away_and_puts_back() {
        let mut m = Mask::new(20, 20);
        assert!(m.brush(Vec2::new(5.5, 5.5), Vec2::new(5.5, 5.5), 0.1, false), "one pixel at least");
        assert_eq!(m.rows(), [vec![0, 0, 20], vec![5, 0, 5, 6, 20], vec![6, 0, 20]]);
        assert!(!m.brush(Vec2::new(5.5, 5.5), Vec2::new(5.5, 5.5), 0.1, false), "nothing new");
        m.brush(Vec2::new(-3.0, 10.0), Vec2::new(30.0, 10.0), 4.0, false);
        assert!(!m.has(Vec2::new(0.5, 9.5)) && !m.has(Vec2::new(19.5, 11.5)) && m.has(Vec2::new(9.5, 12.5)));
        m.brush(Vec2::new(-3.0, 10.0), Vec2::new(30.0, 10.0), 8.0, true);
        m.brush(Vec2::new(5.5, 5.5), Vec2::new(5.5, 5.5), 1.0, true);
        assert_eq!(m, Mask::new(20, 20));
    }

    #[test]
    fn a_picture_says_it_by_what_is_see_through_or_in_black_and_white() {
        let of = |px: [[u8; 4]; 3]| Mask::of(&Image { w: 3, h: 1, px: px.to_vec() }).stays;
        assert_eq!(of([[0, 0, 0, 255], [255, 255, 255, 255], [90, 90, 90, 255]]), [false, true, false]);
        // A copy of the art with something erased: also what is black stays.
        assert_eq!(of([[0, 0, 0, 255], [9, 50, 3, 0], [255; 4]]), [true, false, true]);
        assert_eq!(of([[0, 0, 0, 255], [9, 50, 3, 255], [255; 4]]), [true, true, true]);
    }
}
