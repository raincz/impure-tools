//! Where a point of the shape is in a picture. A projection need not be a true perspective: all that is asked of it is a place, and which
//! of two points at the same place is in front. How dense a picture is, and whether a face is seen from outside, follow from the places.

use crate::Result;
use crate::geometry::Face;
use glam::{Mat3, Quat, Vec2, Vec3, vec3};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum From {
    #[default]
    Front,
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Between {
    /// Smaller by the same factor with each part of a step.
    #[default]
    Geometric,
    /// As a true perspective between two known sizes.
    Perspective,
}

/// An edge of a face's texture, as one sees it from outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

/// As it is written in a model. Places in a picture are in its pixels, from its upper left corner; the middle of the first pixel is at 0.5.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Projection {
    /// Without any perspective: so many pixels to a unit of space, and where the origin of the model is.
    Flat {
        pixels: f32,
        origin: [f32; 2],
        #[serde(default)]
        from: From,
    },
    /// The picture as a flat plane that floats beside the model, and its pixels go from there square to it, all the same way, onto whatever they
    /// meet first. `at`: where the middle of the picture is. `turn`, in degrees: around the upright axis, 0 is before the front and 90 on the
    /// right; `tilt`: raised, 90 is straight above; `roll`: turned in itself, against the clock. What is behind the plane gets nothing.
    Plane {
        at: [f32; 3],
        #[serde(default)]
        turn: f32,
        #[serde(default)]
        tilt: f32,
        #[serde(default)]
        roll: f32,
        pixels: f32,
    },
    /// Things are drawn in these sizes, in pixels to a unit, 0, 1, 2... units away; `z` = 0 is where the first one holds. Beyond the last
    /// one, or with only one, each is smaller than the one before by `factor`. Such pictures have a horizon but no place for the eye.
    Steps {
        sizes: Vec<f32>,
        factor: Option<f32>,
        #[serde(default)]
        between: Between,
        /// The vanishing point.
        middle: [f32; 2],
        /// How high the horizon is in space.
        eye: f32,
    },
    /// The same everywhere, as isometric pictures are: the place is `origin` + x * `x` + y * `y` + z * `z`.
    Linear { origin: [f32; 2], x: [f32; 2], y: [f32; 2], z: [f32; 2] },
    /// A true camera. `focal`: how many pixels wide something of width 1 is at distance 1.
    Camera { eye: [f32; 3], to: [f32; 3], focal: f32, middle: [f32; 2] },
    /// A true camera that looks level, neither up nor down. `from`: the side it looks from, in degrees around the upright axis: 0 is the front,
    /// 90 the right. All that goes straight away from it meets at `middle`, which need not be in the picture: sprites are often cut out of a
    /// larger scene.
    Level {
        #[serde(default)]
        from: f32,
        eye: [f32; 3],
        focal: f32,
        middle: [f32; 2],
    },
    /// Laid straight onto each face it is for: the whole picture on the whole texture, whatever way that looks.
    Face {},
    /// One face only, by the places of its four corners, in the order of the face's own.
    Corners { face: String, places: [[f32; 2]; 4] },
    /// A picture that lies on the face `of` once more, folded around an edge of that onto what meets it there: beside the edge both have the
    /// same, and further away what is further in on that face, as in a mirror. `of` may name several faces, such as the pieces of a wall. Without an
    /// `edge` it is wherever faces meet, also within an opening and along a curve.
    Fold { of: String, edge: Option<Edge> },
}

/// Ready to be used.
#[derive(Debug, Clone)]
pub struct View {
    kind: Kind,
    turn: Quat,
    at: Vec3,
    /// How many times as high as wide a pixel is.
    tall: f32,
}

#[derive(Debug, Clone)]
enum Kind {
    Flat {
        pixels: f32,
        origin: Vec2,
        from: From,
    },
    Steps {
        sizes: Vec<f32>,
        between: Between,
        middle: Vec2,
        eye: f32,
    },
    Plane {
        at: Vec3,
        axes: [Vec3; 3],
        pixels: f32,
        middle: Vec2,
    },
    Linear {
        origin: Vec2,
        x: Vec3,
        y: Vec3,
    },
    Camera {
        eye: Vec3,
        axes: Mat3,
        focal: f32,
        middle: Vec2,
    },
    Corners {
        face: usize,
        to: Mat3,
    },
    /// From a place on each face to its pixel.
    Faces(Vec<Mat3>),
    Fold(Box<Fold>),
}

#[derive(Debug, Clone)]
struct Fold {
    /// How the picture lies on the faces it is folded from.
    base: View,
    seams: Vec<Seam>,
    /// How wide the picture is: a fold turns it over.
    wide: f32,
}

/// An edge of a face with a picture on it, where another face meets it.
#[derive(Debug, Clone)]
struct Seam {
    from: Face,
    number: usize,
    /// The other face, and from where to where on its texture its flat piece goes.
    onto: usize,
    piece: [f32; 2],
    /// Where the edge begins and the way along it, in space and on the texture; how long it is, and from where to where the two meet.
    end: Vec3,
    along: Vec3,
    on: Vec2,
    beside: Vec2,
    long: f32,
    meet: [f32; 2],
    /// On the texture: square to the edge, into the face.
    inward: Vec2,
    /// The same at its two ends, and how near to them it turns to that: along a curve there is no jump from one piece to the next.
    ends: [(Vec2, f32); 2],
}

impl Seam {
    fn inward(&self, t: f32) -> Vec2 {
        let [(first, a), (last, b)] = self.ends;
        let part = |far: f32, reach: f32| if reach > 0.0 { (far / reach).clamp(0.0, 1.0) } else { 1.0 };
        let (begin, end) = (part(t, a), part(self.long - t, b));
        if begin < 1.0 {
            first.lerp(self.inward, begin).normalize_or(self.inward)
        } else {
            last.lerp(self.inward, end).normalize_or(self.inward)
        }
    }

    /// How far a place is from where the two meet.
    fn far(&self, p: Vec3) -> f32 {
        let t = (p - self.end).dot(self.along).clamp(self.meet[0], self.meet[1]);
        p.distance(self.end + self.along * t)
    }

    /// The place on the face it is folded from.
    fn place(&self, p: Vec3) -> Vec2 {
        let d = p - self.end;
        let t = d.dot(self.along);
        self.on + self.beside * t + self.inward(t) * (d - self.along * t).length()
    }
}

/// Where other faces meet a flat one, at one of its sides or anywhere. `n`: its number; `not`: those that are not looked at.
fn seams(faces: &[Face], n: usize, edge: Option<Edge>, not: &[usize]) -> Result<Vec<Seam>> {
    let f = &faces[n];
    if !f.is_flat() {
        return Err(format!("{} is bent, and only what is flat can be folded from", f.name).into());
    }
    let near = 1e-3 * f.size.max_element();
    let o = f.outline();
    let k = o.len();
    // From one corner to the next it goes round with the inside at its left, as one sees it.
    let into = |i: usize| (o[(i + 1) % k] - o[i % k]).normalize_or_zero().perp() * -1.0;
    let long = |i: usize| o[i % k].distance(o[(i + 1) % k]);
    let side = |p: Vec2| match edge {
        Some(Edge::Top) => p.y,
        Some(Edge::Bottom) => f.size.y - p.y,
        Some(Edge::Left) => p.x,
        Some(Edge::Right) => f.size.x - p.x,
        None => 0.0,
    };
    let edges: Vec<usize> = (0..k).filter(|&i| side(o[i]) < near && side(o[(i + 1) % k]) < near && long(i) > 0.0).collect();
    if edges.is_empty() {
        return Err(format!("{} has only a corner there and no edge", f.name).into());
    }
    let mut out = Vec::new();
    for i in edges {
        let (on, beside, own) = (o[i], (o[(i + 1) % k] - o[i]) / long(i), into(i));
        let end = f.at(on);
        let along = (f.at(o[(i + 1) % k]) - end) / long(i);
        // A slight bend is one of a curve, and shared by both sides of it, but not further than half of the shorter one.
        let corner = |other: usize| {
            let there = into(other);
            if there.dot(own) > 0.75 && there.dot(own) < 0.9999 {
                ((there + own).normalize(), long(i).min(long(other)) / 2.0)
            } else {
                (own, 0.0)
            }
        };
        let ends = [corner((i + k - 1) % k), corner((i + 1) % k)];
        for (onto, g) in faces.iter().enumerate().filter(|(m, _)| !not.contains(m)) {
            let pieces = g.pieces();
            for (k, outline) in pieces.iter().enumerate() {
                // Beyond the first and the last nothing else is there.
                let begins = |k: usize| pieces[k].iter().map(|p| p.x).fold(f32::MAX, f32::min);
                let piece = [if k > 0 { begins(k) } else { f32::MIN }, if k + 1 < pieces.len() { begins(k + 1) } else { f32::MAX }];
                for (j, &a) in outline.iter().enumerate() {
                    let b = outline[(j + 1) % outline.len()];
                    let [a, b] = [a, b].map(|q| g.at(q) - end);
                    let [s, t] = [a, b].map(|q| q.dot(along));
                    let beside_it = |q: Vec3, t: f32| (q - along * t).length();
                    let meet = [s.min(t).max(0.0), s.max(t).min(long(i))];
                    if beside_it(a, s) < near && beside_it(b, t) < near && meet[1] - meet[0] > near.min(long(i).min((s - t).abs()) / 2.0) {
                        let from = f.clone();
                        out.push(Seam { from, number: n, onto, piece, end, along, on, beside, long: long(i), meet, inward: own, ends });
                    }
                }
            }
        }
    }
    Ok(out)
}

impl View {
    /// `turn` in degrees around the upright axis, then `at`: where the model stands in this picture. `corners`: of the texture of a face, by
    /// its name, with its number.
    pub fn new(p: &Projection, turn: f32, at: [f32; 3], tall: f32, corners: impl Fn(&str) -> Option<(usize, Vec<Vec2>)>) -> Result<View> {
        let positive = |v: f32, what: &str| if v > 0.0 && v.is_finite() { Ok(v) } else { Err(format!("{what} must be more than 0")) };
        let kind = match p {
            Projection::Flat { pixels, origin, from } => {
                Kind::Flat { pixels: positive(*pixels, "pixels")?, origin: (*origin).into(), from: *from }
            }
            Projection::Steps { sizes, factor, between, middle, eye } => {
                let mut sizes = sizes.clone();
                for s in &sizes {
                    positive(*s, "sizes")?;
                }
                let last = *sizes.last().ok_or("steps without sizes")?;
                match factor {
                    Some(f) => sizes.push(last * positive(*f, "factor")?),
                    None if sizes.len() < 2 => return Err("steps need two sizes, or a factor".into()),
                    None => {}
                }
                Kind::Steps { sizes, between: *between, middle: (*middle).into(), eye: *eye }
            }
            Projection::Linear { origin, x, y, z } => {
                Kind::Linear { origin: (*origin).into(), x: vec3(x[0], y[0], z[0]), y: vec3(x[1], y[1], z[1]) }
            }
            Projection::Camera { eye, to, focal, middle } => {
                let (eye, to) = (Vec3::from(*eye), Vec3::from(*to));
                let ahead = (to - eye).try_normalize().ok_or("a camera must look somewhere")?;
                let right = ahead.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
                let axes = Mat3::from_cols(right, ahead.cross(right), ahead).transpose();
                Kind::Camera { eye, axes, focal: positive(*focal, "focal")?, middle: (*middle).into() }
            }
            Projection::Level { from, eye, focal, middle } => {
                let ahead = -axes(*from, 0.0, 0.0)[2];
                let right = ahead.cross(Vec3::Y);
                let axes = Mat3::from_cols(right, ahead.cross(right), ahead).transpose();
                Kind::Camera { eye: (*eye).into(), axes, focal: positive(*focal, "focal")?, middle: (*middle).into() }
            }
            Projection::Plane { .. } => return Err("needs to know how large the picture is".into()),
            Projection::Face {} | Projection::Fold { .. } => return Err("needs to know the faces".into()),
            Projection::Corners { face, places } => {
                let (n, corners) = corners(face).ok_or_else(|| format!("there is no face {face}"))?;
                let corners: [Vec2; 4] = corners.try_into().map_err(|_| format!("{face} has not four corners"))?;
                let to = square_to(places.map(Vec2::from)) * square_to(corners).inverse();
                if !to.is_finite() {
                    return Err(format!("the places for {face} are no four-sided thing").into());
                }
                Kind::Corners { face: n, to }
            }
        };
        Ok(View { kind, turn: Quat::from_rotation_y(turn.to_radians()), at: at.into(), tall })
    }

    /// For [`Projection::Plane`], and a picture of this size.
    pub fn on_plane(p: &Projection, turn: f32, at: [f32; 3], tall: f32, w: usize, h: usize) -> Result<View> {
        let &Projection::Plane { at: middle, turn: around, tilt, roll, pixels } = p else { return Err("this is no plane".into()) };
        if !(pixels > 0.0 && pixels.is_finite()) {
            return Err("pixels must be more than 0".into());
        }
        let kind = Kind::Plane { at: middle.into(), axes: axes(around, tilt, roll), pixels, middle: Vec2::new(w as f32, h as f32) / 2.0 };
        Ok(View { kind, turn: Quat::from_rotation_y(turn.to_radians()), at: at.into(), tall })
    }

    /// For [`Projection::Face`].
    /// `turn`: in degrees, by quarters, against the clock.
    pub fn on_faces(faces: &[Face], w: usize, h: usize, turn: f32) -> Result<View> {
        let quarters = turn / 90.0;
        if (quarters - quarters.round()).abs() > 1e-3 {
            return Err("on a face a picture can only be turned by quarters".into());
        }
        let whole = Vec2::new(w as f32, h as f32);
        // From a place on the face, from 0 to 1, to the pixels: around the middle.
        let one = |f: &Face| {
            let quarter = Mat3::from_cols(Vec3::new(0.0, 1.0, 0.0), Vec3::new(-1.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 1.0));
            let turned = (0..quarters.round().rem_euclid(4.0) as usize).fold(Mat3::IDENTITY, |m, _| quarter * m);
            Mat3::from_scale(whole) * turned * Mat3::from_scale(f.size.recip())
        };
        let kind = Kind::Faces(faces.iter().map(one).collect());
        Ok(View { kind, turn: Quat::IDENTITY, at: Vec3::ZERO, tall: 1.0 })
    }

    /// For [`Projection::Fold`]: from the faces `of`, on which `base` has a picture `wide` pixels wide, onto all others that meet them, at that
    /// edge or anywhere. These are given back too. The picture comes out turned over, so a mirror has to be the last of its filters.
    /// `not`: faces that are none of these others.
    pub fn folded(base: &View, faces: &[Face], of: &[usize], edge: Option<Edge>, not: &[usize], wide: f32) -> Result<(View, Vec<usize>)> {
        let not: Vec<usize> = of.iter().chain(not).copied().collect();
        let seams = of.iter().map(|&n| seams(faces, n, edge, &not)).collect::<Result<Vec<_>>>()?.concat();
        let mut onto: Vec<usize> = seams.iter().map(|s| s.onto).collect();
        onto.sort_unstable();
        onto.dedup();
        if onto.is_empty() {
            return Err("no other face meets that one there".into());
        }
        let fold = Fold { base: base.clone(), seams, wide };
        Ok((View { kind: Kind::Fold(Box::new(fold)), turn: Quat::IDENTITY, at: Vec3::ZERO, tall: 1.0 }, onto))
    }

    /// Whether it is laid straight onto faces, so that nothing is before anything else.
    pub(crate) fn is_laid(&self) -> bool {
        matches!(self.kind, Kind::Faces(_) | Kind::Corners { .. })
    }

    /// Whether the picture lies on two faces that are equally large in the same way.
    pub(crate) fn same_on(&self, a: usize, b: usize) -> bool {
        matches!(&self.kind, Kind::Faces(rates) if rates[a] == rates[b])
    }

    /// Place in the picture, and how far away: a number to compare, not a measure. `face` and `on`: the number of the face the point is on,
    /// and where on its texture. None if it cannot be in the picture at all.
    pub fn place(&self, p: Vec3, face: usize, on: Vec2) -> Option<Vec3> {
        // On these it does not matter where the face is.
        match &self.kind {
            Kind::Faces(rates) => return rates.get(face).map(|to| to.transform_point2(on).extend(0.0)),
            Kind::Corners { face: only, to } => {
                let v = *to * on.extend(1.0);
                return (face == *only && v.z.abs() > 1e-6).then(|| vec3(v.x / v.z, v.y / v.z, 0.0));
            }
            _ => {}
        }
        let p = self.turn * p + self.at;
        let tall = self.tall;
        match &self.kind {
            &Kind::Flat { pixels, origin: o, from } => {
                let (up, away) = match from {
                    From::Front => (p.y, -p.z),
                    From::Above => (-p.z, -p.y),
                    From::Below => (p.z, p.y),
                };
                Some(vec3(o.x + p.x * pixels, o.y - up * pixels / tall, away))
            }
            Kind::Steps { sizes, between, middle, eye } => {
                let away = -p.z;
                let k = away.clamp(0.0, (sizes.len() - 2) as f32).floor() as usize;
                let (t, a, b) = (away - k as f32, sizes[k], sizes[k + 1]);
                let size = match between {
                    Between::Geometric => a * (b / a).powf(t),
                    Between::Perspective => 1.0 / ((1.0 - t) / a + t / b),
                };
                (size > 0.0 && size.is_finite() && size < 1e5)
                    .then(|| vec3(middle.x + p.x * size, middle.y + (eye - p.y) * size / tall, away))
            }
            Kind::Linear { origin, x, y } => Some(vec3(origin.x + p.dot(*x), origin.y + p.dot(*y), p.dot(x.cross(*y)))),
            &Kind::Plane { at, axes: [right, up, back], pixels, middle } => {
                let d = p - at;
                let away = -d.dot(back);
                (away >= 0.0).then(|| vec3(middle.x + d.dot(right) * pixels, middle.y - d.dot(up) * pixels / tall, away))
            }
            Kind::Camera { eye, axes, focal, middle } => {
                let v = *axes * (p - eye);
                (v.z > 1e-3).then(|| vec3(middle.x + v.x / v.z * focal, middle.y + v.y / v.z * focal / tall, v.z))
            }
            Kind::Faces(_) | Kind::Corners { .. } => None,
            Kind::Fold(f) => {
                // Between two edges it belongs to the nearer one.
                let own = f.seams.iter().filter(|s| s.onto == face && s.piece[0] <= on.x && on.x < s.piece[1]);
                let s = own.min_by(|a, b| a.far(p).total_cmp(&b.far(p)))?;
                let from = s.place(p);
                let there = f.base.place(s.from.at(from), s.number, from)?;
                Some(vec3(f.wide - there.x, there.y, 0.0))
            }
        }
    }
}

/// To the right in the picture, up in it, and from the model back to who looks, for a plane that is turned like this.
pub fn axes(turn: f32, tilt: f32, roll: f32) -> [Vec3; 3] {
    let [turn, tilt, roll] = [turn, tilt, roll].map(f32::to_radians);
    let back = vec3(turn.sin() * tilt.cos(), tilt.sin(), turn.cos() * tilt.cos());
    let right = vec3(turn.cos(), 0.0, -turn.sin());
    let up = back.cross(right);
    [right * roll.cos() + up * roll.sin(), up * roll.cos() - right * roll.sin(), back]
}

/// The map from the corners (0 0), (1 0), (1 1), (0 1) to these four places, straight lines staying straight.
fn square_to([a, b, c, d]: [Vec2; 4]) -> Mat3 {
    let (p, q, r) = (b - c, d - c, a - b + c - d);
    let area = p.perp_dot(q);
    let (g, h) = (r.perp_dot(q) / area, p.perp_dot(r) / area);
    Mat3::from_cols((b - a + g * b).extend(g), (d - a + h * d).extend(h), a.extend(1.0))
}

/// How many pixels there are to a texel in the direction where there are fewest: `u` and `v` are the ways in the picture for one step along
/// the texture. Not the area, or a floor seen flat would count as fine. None if it is seen from behind.
pub fn density(u: Vec2, v: Vec2) -> Option<[f32; 2]> {
    let area = u.perp_dot(v);
    let sum = u.length_squared() + v.length_squared();
    let root = (sum * sum - 4.0 * area * area).max(0.0).sqrt();
    let most = ((sum + root) / 2.0).sqrt();
    (area > 0.0).then(|| [area / most, most])
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;

    fn view(p: Projection, tall: f32) -> View {
        View::new(&p, 0.0, [0.0; 3], tall, |_| Some((0, vec![vec2(0.0, 2.0), vec2(3.0, 2.0), vec2(3.0, 0.0), vec2(0.0, 0.0)]))).unwrap()
    }

    fn close(v: &View, p: [f32; 3], place: [f32; 2]) {
        let at = v.place(p.into(), 0, vec2(p[0], p[1])).unwrap();
        assert!(at.truncate().distance(place.into()) < 0.01, "{p:?}: {at} and not {place:?}");
    }

    #[test]
    fn steps_have_the_sizes_given_and_go_on_beyond_them() {
        let steps = |sizes: &[f32], factor, between| {
            view(Projection::Steps { sizes: sizes.into(), factor, between, middle: [100.0, 50.0], eye: 0.5 }, 1.25)
        };
        let v = steps(&[100.0, 60.0, 40.0], None, Between::Geometric);
        close(&v, [0.5, 0.0, 0.0], [150.0, 90.0]);
        close(&v, [0.5, 0.0, -1.0], [130.0, 74.0]);
        close(&v, [0.5, 0.0, -2.0], [120.0, 66.0]);
        close(&v, [1.0, 0.5, -3.0], [126.6667, 50.0]);
        close(&steps(&[100.0], Some(0.25), Between::Geometric), [1.0, 0.5, -0.5], [150.0, 50.0]);
        close(&steps(&[100.0], Some(0.25), Between::Perspective), [1.0, 0.5, -0.5], [140.0, 50.0]);
    }

    #[test]
    fn corners_are_where_they_are_said_to_be() {
        let places = [[10.0, 50.0], [70.0, 60.0], [60.0, 10.0], [20.0, 20.0]];
        let v = view(Projection::Corners { face: "f".into(), places }, 1.0);
        for (on, place) in [[0.0, 2.0], [3.0, 2.0], [3.0, 0.0], [0.0, 0.0]].into_iter().zip(places) {
            close(&v, [on[0], on[1], 0.0], place);
        }
        assert!(v.place(Vec3::ZERO, 1, Vec2::ZERO).is_none(), "another face");
    }

    #[test]
    fn a_camera_sees_up_as_up_and_near_as_near() {
        let v = view(Projection::Camera { eye: [0.0, 1.0, 5.0], to: [0.0, 1.0, 0.0], focal: 100.0, middle: [50.0, 50.0] }, 1.0);
        close(&v, [1.0, 2.0, 0.0], [70.0, 30.0]);
        assert!(v.place(vec3(0.0, 0.0, 6.0), 0, Vec2::ZERO).is_none());
        let away = |z: f32| v.place(vec3(0.0, 0.0, z), 0, Vec2::ZERO).unwrap().z;
        assert!(away(1.0) < away(0.0));
    }

    #[test]
    fn a_level_camera_is_one_that_looks_at_something_as_high_as_itself() {
        let (eye, middle) = ([1.0, 2.0, 5.0], [80.0, -10.0]);
        for (from, to) in
            [(0.0, [1.0, 2.0, -9.0]), (90.0, [-9.0, 2.0, 5.0]), (180.0, [1.0, 2.0, 9.0]), (30.0, [0.0, 2.0, 5.0 - 3f32.sqrt()])]
        {
            let level = view(Projection::Level { from, eye, focal: 90.0, middle }, 1.2);
            let camera = view(Projection::Camera { eye, to, focal: 90.0, middle }, 1.2);
            for p in [vec3(0.3, 0.1, 0.2), vec3(-1.0, 3.0, 9.0), vec3(-4.0, 1.0, 4.0)] {
                match (level.place(p, 0, Vec2::ZERO), camera.place(p, 0, Vec2::ZERO)) {
                    (Some(a), Some(b)) => assert!(a.distance(b) < 0.01, "{from}: {a} {b}"),
                    (a, b) => assert!(a.is_none() && b.is_none()),
                }
            }
        }
    }

    #[test]
    fn linear_looks_from_the_right_side() {
        // From above, in front and to the right, as isometric games do.
        let v = view(Projection::Linear { origin: [0.0; 2], x: [2.0, 1.0], y: [0.0, -2.0], z: [-2.0, 1.0] }, 1.0);
        let away = |p: Vec3| v.place(p, 0, Vec2::ZERO).unwrap().z;
        assert!(away(Vec3::Y) < away(Vec3::ZERO) && away(Vec3::X) < away(Vec3::ZERO) && away(Vec3::Z) < away(Vec3::ZERO));
    }

    #[test]
    fn density_is_that_of_the_worse_direction() {
        let near = |a: Option<[f32; 2]>, b: [f32; 2]| assert!(a.is_some_and(|a| Vec2::from(a).distance(b.into()) < 1e-4), "{a:?}");
        near(density(vec2(1.0, 0.0), vec2(0.0, 1.0)), [1.0, 1.0]);
        near(density(vec2(2.0, 0.0), vec2(0.0, 0.25)), [0.25, 2.0]);
        near(density(vec2(0.0, -3.0), vec2(3.0, 0.0)), [3.0, 3.0]);
        assert!(density(vec2(-1.0, 0.0), vec2(0.0, 1.0)).is_none(), "from behind");
    }
}
