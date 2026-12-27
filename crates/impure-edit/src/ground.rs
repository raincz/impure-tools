//! What somebody sees who stands in it: flat faces in a true camera, many of them and near ones as well. The library draws in small pieces, as
//! its projections may bend what is straight. Here nothing bends, so for each line of the screen it is known at once from where to where a face
//! is in it, and that is quick enough to walk.

use impure::geometry::Face;
use impure::glam::{Mat3, Quat, Vec2, Vec3, vec2, vec3};

/// Where the eye is and which way it looks: around in degrees, more is further to the left, and up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}

impl Look {
    /// To the right, down and ahead.
    pub fn axes(&self) -> [Vec3; 3] {
        let turn = Quat::from_rotation_y(self.yaw.to_radians()) * Quat::from_rotation_x(self.pitch.to_radians());
        [turn * Vec3::X, turn * Vec3::NEG_Y, turn * Vec3::NEG_Z]
    }
}

/// A triangle of a face as it is on the screen. What is linear there has three numbers: by x, by y, and at the upper left corner.
struct Piece {
    face: usize,
    /// The place on the texture and 1, all divided by how far away it is.
    on: [Vec3; 3],
    /// Not below 0 on it.
    edges: [Vec3; 3],
    /// Lines of the screen it may be in.
    rows: [f32; 2],
}

/// What one sees at a place of the screen.
#[derive(Clone, Copy)]
pub struct Spot {
    pub face: usize,
    pub on: Vec2,
    /// One divided by how far away it is, along the way one looks.
    near: f32,
}

fn pieces(faces: &[Face], some: impl Fn(usize) -> bool, look: &Look, focal: f32, [w, h]: [usize; 2]) -> Vec<Piece> {
    let [right, down, ahead] = look.axes();
    let (across, along) = (right / focal, down / focal);
    let corner = ahead - across * (w as f32 / 2.0) - along * (h as f32 / 2.0);
    let mut out = Vec::new();
    for (face, f) in faces.iter().enumerate().filter(|(n, _)| some(*n)) {
        for t in &f.triangles {
            // A little further in, or it would be beyond the bend of a bent one.
            let middle = (t[0] + t[1] + t[2]) / 3.0;
            let [a, b, c] = t.map(|p| middle.lerp(p, 0.5));
            let [pa, pb, pc] = [a, b, c].map(|p| f.at(p));
            // Only from outside.
            if (pb - pa).cross(pc - pa).dot(look.eye - pa) <= 0.0 {
                continue;
            }
            let area = (b - a).perp_dot(c - a);
            let (u, v) = (((pb - pa) * (c - a).y - (pc - pa) * (b - a).y) / area, ((pc - pa) * (b - a).x - (pb - pa) * (c - a).x) / area);
            // Any place is `begin + u * x + v * y`, and also so many times the way through a place on the screen.
            let begin = pa - u * a.x - v * a.y - look.eye;
            let to = Mat3::from_cols(u, v, begin).inverse();
            if !to.is_finite() {
                continue;
            }
            let [x, y, first] = [across, along, corner].map(|d| to * d);
            let linear = |by: Vec3| vec3(by.dot(x), by.dot(y), by.dot(first));
            let edges = [0, 1, 2].map(|i| {
                let (from, end, other) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
                let side = (end - from).perp().normalize_or_zero();
                let side = if side.dot(other - from) < 0.0 { -side } else { side };
                // Both neighbours have the edge, so that there is no gap.
                linear(vec3(side.x, side.y, 1e-5 * f.size.max_element() - side.dot(from)))
            });
            let on = [Vec3::X, Vec3::Y, Vec3::Z].map(linear);
            let places = t.map(|p| {
                let to = f.at(middle.lerp(p, 0.999)) - look.eye;
                (to.dot(ahead) > 1e-3).then(|| to.dot(down) / to.dot(ahead) * focal + h as f32 / 2.0)
            });
            // If a part of it is behind the eye it may be anywhere.
            let rows = match places {
                [Some(a), Some(b), Some(c)] => [a.min(b).min(c) - 2.0, a.max(b).max(c) + 2.0],
                _ => [f32::MIN, f32::MAX],
            };
            if rows[1] >= 0.0 && rows[0] <= h as f32 {
                out.push(Piece { face, on, edges, rows });
            }
        }
    }
    out
}

/// So near something may be.
const NEAREST: f32 = 1e-3;

impl Piece {
    /// From which pixel to which it is in this line.
    fn within(&self, y: f32, w: usize) -> std::ops::Range<usize> {
        let (mut from, mut to) = (0.0f32, w as f32);
        let near = self.on[2];
        for e in self.edges.iter().chain([&(near - vec3(0.0, 0.0, 1e-6))]) {
            let there = e.y * y + e.z;
            if e.x.abs() < 1e-12 {
                if there < 0.0 {
                    return 0..0;
                }
            } else if e.x > 0.0 {
                from = from.max(-there / e.x);
            } else {
                to = to.min(-there / e.x);
            }
        }
        // Those whose middle is in it.
        let end = (to + 0.5).floor().clamp(0.0, w as f32) as usize;
        ((from - 0.5).ceil().max(0.0) as usize).min(end)..end
    }
}

/// What is drawn: pictures to be mixed as [`Scene::pictures`](impure::object::Scene::pictures) has them, in this size, for something of width 1
/// at distance 1 `focal` pixels wide.
pub struct Ground<'a> {
    pub faces: &'a [Face],
    pub pictures: &'a [(f32, Vec<bool>)],
    pub look: Look,
    pub focal: f32,
    pub size: [usize; 2],
    /// It vanishes towards so far away, so that one sees no end.
    pub far: f32,
}

impl Ground<'_> {
    /// `solid`: whether something is at a place of a face, or one looks past it. `order`: of what lies in the same place the higher one is on
    /// top. `color`: of a place. How opaque a pixel is says how much of it is not the background.
    pub fn draw(
        &self,
        solid: impl Fn(usize, Vec2) -> bool + Sync,
        order: impl Fn(usize) -> usize + Sync,
        color: impl Fn(usize, Vec2) -> [u8; 4] + Sync,
    ) -> Vec<[u8; 4]> {
        let [w, h] = self.size;
        let all: Vec<(f32, Vec<Piece>)> = self
            .pictures
            .iter()
            .map(|(much, there)| (*much, pieces(self.faces, |n| there[n], &self.look, self.focal, self.size)))
            .collect();
        let mut out = vec![[0; 4]; w * h];
        let line = |y: usize, out: &mut [[u8; 4]]| {
            let mut sums = vec![[0.0f32; 4]; w];
            let mut seen: Vec<Option<Spot>> = vec![None; w];
            let middle = y as f32 + 0.5;
            for (much, pieces) in &all {
                seen.fill(None);
                for p in pieces.iter().filter(|p| p.rows[0] <= middle && middle <= p.rows[1]) {
                    let [u, v, near] = p.on;
                    let first = [u, v, near].map(|l| l.y * middle + l.z);
                    for x in p.within(middle, w) {
                        let at = x as f32 + 0.5;
                        let one = near.x * at + first[2];
                        if !(one > 0.0 && one < 1.0 / NEAREST) {
                            continue;
                        }
                        let before = |o: &Spot| match order(p.face).cmp(&order(o.face)) {
                            std::cmp::Ordering::Equal => one > o.near,
                            // As near as makes no difference.
                            std::cmp::Ordering::Greater => one > o.near * 0.999,
                            std::cmp::Ordering::Less => one > o.near * 1.001,
                        };
                        if !seen[x].as_ref().is_none_or(before) {
                            continue;
                        }
                        let on = vec2(u.x * at + first[0], v.x * at + first[1]) / one;
                        if solid(p.face, on) {
                            seen[x] = Some(Spot { face: p.face, on, near: one });
                        }
                    }
                }
                for (x, (s, sum)) in seen.iter().zip(&mut sums).enumerate() {
                    let Some(s) = s else { continue };
                    let c = color(s.face, s.on);
                    let aside = vec2(x as f32 + 0.5 - w as f32 / 2.0, middle - h as f32 / 2.0) / self.focal;
                    let away = (1.0 + aside.length_squared()).sqrt() / s.near;
                    let there = much * f32::from(c[3]) / 255.0 * ((self.far - away) / (0.4 * self.far)).clamp(0.0, 1.0);
                    (0..3).for_each(|k| sum[k] += there * f32::from(c[k]));
                    sum[3] += there;
                }
            }
            for ([r, g, b, there], out) in sums.into_iter().zip(out).filter(|s| s.0[3] > 0.0) {
                let [r, g, b] = [r, g, b].map(|v| (v / there).round() as u8);
                *out = [r, g, b, (there * 255.0).round() as u8];
            }
        };
        // Each of several takes the next line that nobody has, so none waits for another.
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(16);
        let lines = std::sync::Mutex::new(out.chunks_mut(w.max(1)).enumerate());
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    loop {
                        let next = lines.lock().ok().and_then(|mut l| l.next());
                        let Some((y, out)) = next else { break };
                        line(y, out);
                    }
                });
            }
        });
        out
    }
}
