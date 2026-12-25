//! From a place on a face to the filter that moves it: what a person drags where the fault is seen becomes a stretch where it is.

use crate::filter::Stretch;
use crate::geometry::Face;
use crate::model::Picture;
use glam::{Vec2, Vec3Swizzles};

/// A stretch for the end of the picture's filters, that brings what is at `from` on a face to `to`. Its line lies in the picture as a line
/// straight across the face does, square to the way of the drag. None if the picture does not show that place, or nothing is moved.
pub fn drag(p: &Picture, faces: &[Face], face: usize, from: Vec2, to: Vec2) -> Option<Stretch> {
    let way = (to - from).abs();
    let place = |on: Vec2| p.place(faces, face, on).map(|p| p.xy());
    let size = faces[face].size;
    // Straight across, unless it is around the bends of a bent face: there only a little to both sides.
    let ends = if way.x >= way.y {
        [Vec2::new(from.x, size.y), Vec2::new(from.x, 0.0)]
    } else if faces[face].is_flat() {
        [Vec2::new(0.0, from.y), Vec2::new(size.x, from.y)]
    } else {
        [-0.03, 0.03].map(|d| Vec2::new((from.x + d * size.x).clamp(0.0, size.x), from.y))
    };
    let (at, there) = (place(from)?, place(to)?);
    let [a, b] = ends.map(|e| place(e).unwrap_or(at));
    // From left to right, or up. So a line that is nearly level moves down when it moves on.
    let [a, b] =
        if (b - a).x.abs() > (b - a).y.abs() && b.x < a.x || (b - a).x.abs() <= (b - a).y.abs() && b.y > a.y { [b, a] } else { [a, b] };
    let along = (b - a).try_normalize()?;
    let by = (there - at).dot(along.perp());
    let round = |v: f32| (v * 10.0).round() / 10.0;
    let by = round(by);
    let mut s = Stretch { line: [a, b].map(|p| [round(p.x), round(p.y)]), by, reach: [10.0; 2], fade: 8.0, soft: false };
    s.widen();
    (by != 0.0).then_some(s)
}

impl Stretch {
    /// As far a reach as the move needs, with some to spare.
    pub fn widen(&mut self) {
        let need = (self.by.abs() / self.most() * 1.5).ceil();
        self.reach = self.reach.map(|r| r.max(need));
    }

    /// As it is written in a model.
    pub fn text(&self) -> String {
        let [[ax, ay], [bx, by]] = self.line;
        let soft = if self.soft { ", soft = true" } else { "" };
        format!(
            "{{ kind = \"stretch\", line = [[{ax}, {ay}], [{bx}, {by}]], by = {}, reach = [{}, {}], fade = {}{soft} }}",
            self.by, self.reach[0], self.reach[1], self.fade
        )
    }
}
