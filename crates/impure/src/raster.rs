//! Which point of which face one sees at each place of a picture, for any projection.

use crate::geometry::Face;
use crate::projection::View;
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};

#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub face: usize,
    /// On its texture, measured in space.
    pub on: Vec2,
    pub away: f32,
}

pub struct Hits {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Option<Hit>>,
}

impl Hits {
    pub fn get(&self, x: i32, y: i32) -> Option<Hit> {
        let inside = (0..self.w as i32).contains(&x) && (0..self.h as i32).contains(&y);
        inside.then(|| self.px[y as usize * self.w + x as usize]).flatten()
    }
}

/// Projections may bend what is straight, so faces are drawn in small pieces, about so many pixels long.
const PIECE: f32 = 4.0;
const MOST: usize = 160;

/// `scale`: so many places to a pixel of the picture, each way. Only what is seen from outside is there.
pub fn hits(faces: &[Face], view: &View, w: usize, h: usize, scale: usize) -> Hits {
    hits_where(faces, view, w, h, scale, |f, on| faces[f].sheet || faces[f].hides(on))
}

/// Only of what is there: `there` says it for a face and a place on its texture. Elsewhere one looks through it.
pub fn hits_where(faces: &[Face], view: &View, w: usize, h: usize, scale: usize, there: impl Fn(usize, Vec2) -> bool) -> Hits {
    hits_in_order(faces, view, w, h, scale, there, |_| 0)
}

/// Of what lies in the same place, the one with the higher `order` is seen.
pub fn hits_in_order(
    faces: &[Face],
    view: &View,
    w: usize,
    h: usize,
    scale: usize,
    there: impl Fn(usize, Vec2) -> bool,
    order: impl Fn(usize) -> usize,
) -> Hits {
    hits_of(faces, view, [w, h, scale], |_| true, there, order)
}

/// Only of `some` of the faces: nothing is worked out for the others.
pub(crate) fn hits_of(
    faces: &[Face],
    view: &View,
    [w, h, scale]: [usize; 3],
    some: impl Fn(usize) -> bool,
    there: impl Fn(usize, Vec2) -> bool,
    order: impl Fn(usize) -> usize,
) -> Hits {
    let mut out = Hits { w: w * scale, h: h * scale, px: vec![None; w * h * scale * scale] };
    for (n, f) in faces.iter().enumerate().filter(|(n, _)| some(*n)) {
        let place = |on: Vec2| view.place(f.at(on), n, on).map(|p| (p.xy() * scale as f32).extend(p.z));
        for &[a, b, c] in &f.triangles {
            // Turned over, so that it goes round the same way as the picture's axes.
            let (u, v) = (c - a, b - a);
            let ends = [a, a + u, a + v].map(place);
            let long = match ends {
                [Some(a), Some(b), Some(c)] => a.xy().distance(b.xy()).max(b.xy().distance(c.xy())).max(c.xy().distance(a.xy())),
                _ => f32::MAX,
            };
            let steps = ((long / PIECE).ceil() as usize).clamp(8, MOST);
            let on = |i: usize, j: usize| a + (u * i as f32 + v * j as f32) / steps as f32;
            let mut before: Vec<(Vec2, Option<Vec3>)> = Vec::new();
            for j in 0..=steps {
                let row: Vec<_> = (0..=steps - j).map(|i| (on(i, j), place(on(i, j)))).collect();
                for i in 0..row.len() {
                    if j > 0 {
                        piece(&mut out, n, [before[i], before[i + 1], row[i]], &there, &order);
                        if i + 1 < row.len() {
                            piece(&mut out, n, [before[i + 1], row[i + 1], row[i]], &there, &order);
                        }
                    }
                }
                before = row;
            }
        }
    }
    out
}

fn piece(out: &mut Hits, face: usize, p: [(Vec2, Option<Vec3>); 3], there: &impl Fn(usize, Vec2) -> bool, order: &impl Fn(usize) -> usize) {
    let [(oa, Some(a)), (ob, Some(b)), (oc, Some(c))] = p else { return };
    let area = (b.xy() - a.xy()).perp_dot(c.xy() - a.xy());
    if area.is_nan() || area <= 1e-9 {
        return;
    }
    let (least, most) = (a.min(b).min(c), a.max(b).max(c));
    let range =
        |from: f32, to: f32, end: usize| ((from - 0.5).ceil().max(0.0) as usize)..((to + 0.5).floor().clamp(0.0, end as f32) as usize);
    for y in range(least.y, most.y, out.h) {
        for x in range(least.x, most.x, out.w) {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
            let part = |from: Vec3, to: Vec3| (to.xy() - from.xy()).perp_dot(p - from.xy()) / area;
            let (wa, wb, wc) = (part(b, c), part(c, a), part(a, b));
            // Edges belong to both neighbours, so that there is no gap; which one wins there does not matter.
            if wa.min(wb).min(wc) < -1e-4 {
                continue;
            }
            let away = a.z * wa + b.z * wb + c.z * wc;
            let old = &mut out.px[y * out.w + x];
            let on = oa * wa + ob * wb + oc * wc;
            // As near as makes no difference: small pieces are not exact.
            let before = |o: Hit| match order(face).cmp(&order(o.face)) {
                std::cmp::Ordering::Equal => away < o.away,
                std::cmp::Ordering::Greater => away < o.away + 1e-3 * o.away.abs(),
                std::cmp::Ordering::Less => away < o.away - 1e-3 * o.away.abs(),
            };
            if old.is_none_or(before) && there(face, on) {
                *old = Some(Hit { face, on, away });
            }
        }
    }
}
