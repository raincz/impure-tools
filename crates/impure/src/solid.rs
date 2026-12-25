//! Solids: a thing of posts and rungs, such as a ladder, out of two flat pictures, one from the front and one from the side. Both have
//! the same lines. The front says where there is wood, the side how thick it is at each height.
//!
//! Nothing here knows a game. Coordinates are pixels, from the middle of the thing: to the right, down from the pictures' upper end, and
//! towards who looks at the front.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    Front,
    Side,
}

/// One flat piece of the surface, its corners counter-clockwise from the lower left as one sees it.
pub struct Face {
    pub at: [[f32; 3]; 4],
    pub picture: Picture,
    /// The place in that picture for each corner.
    pub read: [[f32; 2]; 4],
}

/// How far a rung reaches to the front and to the back.
const RUNG: f32 = 2.5;

/// `front` and `side` say which pixels are there, in lines `w` and `sw` wide. The outer `post` columns of the front are the posts, as
/// thick as the side is wide there. No piece goes over one of the `cuts`, so that each can have a light of its own.
pub fn ladder(front: &[bool], w: usize, side: &[bool], sw: usize, post: usize, cuts: &[usize]) -> Vec<Face> {
    let run = |line: &[bool], from: usize| {
        let a = line.iter().position(|&p| p)?;
        Some((from + a, from + line.iter().rposition(|&p| p)? + 1))
    };
    // What there is in a line: the two posts, a rung, and the thickness of the posts.
    let line = |y: usize| {
        let (f, s) = (&front[y * w..][..w], &side[y * sw..][..sw]);
        (run(&f[..post], 0), run(&f[w - post..], w - post), run(&f[post..w - post], post), run(s, 0))
    };
    let h = (front.len() / w).min(side.len() / sw);
    let (mut faces, mut y) = (Vec::new(), 0);
    while y < h {
        let here = line(y);
        let to = (y + 1..h).find(|&n| line(n) != here || cuts.contains(&n)).unwrap_or(h);
        let (left, right, rung, thick) = here;
        if let Some(thick) = thick {
            let half = (thick.1 - thick.0) as f32 / 2.0;
            [left, right].into_iter().flatten().for_each(|post| block(&mut faces, w, post, (y, to), half, thick));
        }
        if let Some(rung) = rung {
            block(&mut faces, w, rung, (y, to), RUNG, (0, 1));
        }
        y = to;
    }
    faces
}

fn block(faces: &mut Vec<Face>, w: usize, (a, b): (usize, usize), (top, foot): (usize, usize), z: f32, thick: (usize, usize)) {
    let ([a, b], [s, t], [top, foot]) = ([a, b].map(|v| v as f32), [thick.0, thick.1].map(|v| v as f32), [top, foot].map(|v| v as f32));
    let (w, middle) = (w as f32, w as f32 / 2.0);
    let (l, r) = (a - middle, b - middle);
    let upright = |[x0, z0]: [f32; 2], [x1, z1]: [f32; 2]| [[x0, foot, z0], [x1, foot, z1], [x1, top, z1], [x0, top, z0]];
    let read = |u0: f32, u1: f32| [[u0, foot], [u1, foot], [u1, top], [u0, top]];
    let mut add = |at, picture, read| faces.push(Face { at, picture, read });
    add(upright([l, z], [r, z]), Picture::Front, read(a, b));
    // From behind it looks the same.
    add(upright([r, -z], [l, -z]), Picture::Front, read(w - b, w - a));
    add(upright([r, z], [r, -z]), Picture::Side, read(s, t));
    add(upright([l, -z], [l, z]), Picture::Side, read(s, t));
    let (up, down) = (top + 0.5, foot - 0.5);
    add([[l, top, z], [r, top, z], [r, top, -z], [l, top, -z]], Picture::Front, [[a, up], [b, up], [b, up], [a, up]]);
    add([[l, foot, -z], [r, foot, -z], [r, foot, z], [l, foot, z]], Picture::Front, [[a, down], [b, down], [b, down], [a, down]]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ladder_is_closed_and_as_thick_as_from_the_side() {
        // Two posts of 2, a rung in line 2; the posts 2 thick above and 4 below.
        let front: Vec<bool> = (0..5 * 8).map(|i| !(2..6).contains(&(i % 8)) || i / 8 == 2).collect();
        let side: Vec<bool> = (0..5 * 4).map(|i| i / 4 >= 2 || (1..3).contains(&(i % 4))).collect();
        let faces = ladder(&front, 8, &side, 4, 2, &[4]);
        // Of the posts lines 0-1, 2, 3 and 4; and the rung.
        assert_eq!(faces.len(), 6 * (4 * 2 + 1));
        // Each face looks away from the middle of its block: the sum of area times normal of a closed thing is nothing, its volume is not.
        let (mut sum, mut volume) = ([0.0; 3], 0.0);
        for f in &faces {
            let p = f.at.map(|[x, y, z]| [x, -y, z]);
            let sub = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let (a, b) = (sub(p[1], p[0]), sub(p[3], p[0]));
            let n = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            (0..3).for_each(|c| sum[c] += n[c]);
            volume += (0..3).map(|c| n[c] * p[0][c]).sum::<f32>() / 3.0;
        }
        assert_eq!(sum, [0.0; 3]);
        assert!((volume - (2.0 * (2.0 * 2.0 * 2.0 + 3.0 * 2.0 * 4.0) + 4.0 * 2.0 * RUNG)).abs() < 1e-3, "{volume}");
    }
}
