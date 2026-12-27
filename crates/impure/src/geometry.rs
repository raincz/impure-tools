//! Shapes, which all become flat faces, each with a rectangle of texture on it.
//!
//! x goes to the right, y up, z towards who looks at the front. Corners go counter-clockwise as one sees the face from outside.

use crate::Result;
use crate::mesh::Mesh;
use glam::{Quat, Vec2, Vec3, vec2, vec3};
use serde::Deserialize;

/// Flat, or bent around lines that all run the same way, like a sheet of paper. Either way its texture is one flat rectangle.
#[derive(Debug, Clone)]
pub struct Face {
    pub name: String,
    /// Counter-clockwise as seen from outside. Of a bent one all points its edge goes through.
    pub corners: Vec<Vec3>,
    /// The same on the texture.
    outline: Vec<Vec2>,
    /// How wide and high the texture is in space.
    pub size: Vec2,
    /// From left to right on the texture; a flat one has one.
    panels: Vec<Panel>,
    /// One of a stack that stand one behind the other. It hides nothing when pictures are laid on, only when one looks at it, and there
    /// only where something is on it.
    pub sheet: bool,
    /// Its texels are not cut at its edge, but stand out over it or leave a gap, like teeth. So all of the texture's rectangle is drawn, and one
    /// looks through it where nothing is. The [outline](Face::outline) stays what it was.
    pub overhang: bool,
    /// All of it in triangles, on the texture. They go round like the corners, and none lies on two panels.
    pub triangles: Vec<[Vec2; 3]>,
    /// Its texture is seen from behind, as in a mirror.
    mirrored: bool,
}

#[derive(Debug, Clone)]
struct Panel {
    /// Where it begins on the texture.
    from: f32,
    /// The upper end of its left edge, and the directions of the texture there, of length 1.
    origin: Vec3,
    right: Vec3,
    down: Vec3,
}

/// The form of a face in space.
#[derive(Debug, Clone)]
pub enum Form {
    /// Its corners.
    Flat(Vec<Vec3>),
    /// A line with bends, and the way across it, from the upper edge of the texture, which is that line, to the lower one.
    Bent { line: Vec<Vec3>, across: Vec3 },
    /// The corners of a [sheet](Face::sheet).
    Sheet(Vec<Vec3>),
    /// The same as one of these, but `up` is where the texture's upper end is.
    Turned { corners: Vec<Vec3>, up: Vec3, sheet: bool },
    /// The same, with the place of each corner on the texture.
    Laid { corners: Vec<Vec3>, layout: Vec<Vec2>, sheet: bool },
}

impl Face {
    pub fn new(name: String, form: Form) -> Result<Face> {
        let made = match form {
            Form::Flat(corners) => Face::flat(name.clone(), corners, None),
            Form::Bent { line, across } => Face::bent(name.clone(), line, across),
            Form::Sheet(corners) => Face::flat(name.clone(), corners, None).map(|f| Face { sheet: true, ..f }),
            Form::Turned { corners, up, sheet } => Face::flat(name.clone(), corners, Some(up)).map(|f| Face { sheet, ..f }),
            Form::Laid { corners, layout, sheet } => Face::laid(name.clone(), corners, layout).map(|f| Face { sheet, ..f }),
        };
        made.map_err(|e| format!("face {name}: {e}").into())
    }

    /// The texture stands upright. On what lies flat its upper end is the far one, on a ceiling the near one, as one sees them looking
    /// ahead with the head bent down or up. Unless `up` says where it is.
    fn flat(name: String, corners: Vec<Vec3>, up: Option<Vec3>) -> Result<Face> {
        if corners.len() < 3 {
            return Err("needs three corners or more".into());
        }
        let around = || (0..corners.len()).map(|i| (corners[i], corners[(i + 1) % corners.len()]));
        let normal = around().map(|(a, b)| (a - corners[0]).cross(b - corners[0])).sum::<Vec3>();
        let normal = normal.try_normalize().ok_or("has no area")?;
        let large = corners.iter().map(|c| c.distance(corners[0])).fold(0.0, f32::max);
        if corners.iter().any(|&c| (c - corners[0]).dot(normal).abs() > 1e-3 * large) {
            return Err("is not flat".into());
        }
        let usual = if normal.y.abs() > 0.99 { vec3(0.0, 0.0, -normal.y.signum()) } else { Vec3::Y };
        let up = up.unwrap_or(usual);
        let up = (up - normal * up.dot(normal)).try_normalize().ok_or("up leads straight away from it")?;
        let (right, down) = (up.cross(normal), -up);
        let on = |c: &Vec3| vec2(c.dot(right), c.dot(down));
        let least = corners.iter().map(on).fold(Vec2::INFINITY, Vec2::min);
        let most = corners.iter().map(on).fold(Vec2::NEG_INFINITY, Vec2::max);
        let origin = right * least.x + down * least.y + normal * corners[0].dot(normal);
        let outline: Vec<Vec2> = corners.iter().map(|c| on(c) - least).collect();
        let triangles = triangles(&outline).ok_or("its edge crosses itself")?;
        Ok(Face {
            name,
            corners,
            outline,
            size: most - least,
            panels: vec![Panel { from: 0.0, origin, right, down }],
            sheet: false,
            overhang: false,
            triangles,
            mirrored: false,
        })
    }

    /// The layout says where the texture lies. It must not stretch it, but may turn it in any way.
    fn laid(name: String, corners: Vec<Vec3>, layout: Vec<Vec2>) -> Result<Face> {
        let least = layout.iter().copied().fold(Vec2::INFINITY, Vec2::min);
        let places: Vec<Vec2> = layout.iter().map(|&p| p - least).collect();
        let size = places.iter().copied().fold(Vec2::ZERO, Vec2::max);
        // From the three corners that tell it best: how space changes with the place.
        let n = corners.len();
        let wide = |i: usize, j: usize| (places[i] - places[0]).perp_dot(places[j] - places[0]);
        let pairs = (1..n).flat_map(|i| (i + 1..n).map(move |j| (i, j)));
        let (i, j) = pairs.max_by(|a, b| wide(a.0, a.1).abs().total_cmp(&wide(b.0, b.1).abs())).ok_or("needs three corners or more")?;
        let (a, b, p, q) = (places[i] - places[0], places[j] - places[0], corners[i] - corners[0], corners[j] - corners[0]);
        let area = a.perp_dot(b);
        if area.abs() < 1e-12 {
            return Err("its layout has no area".into());
        }
        let (right, down) = ((p * b.y - q * a.y) / area, (q * a.x - p * b.x) / area);
        let origin = corners[0] - right * places[0].x - down * places[0].y;
        let large = size.max_element();
        let off = corners.iter().zip(&places).map(|(c, p)| c.distance(origin + right * p.x + down * p.y)).fold(0.0, f32::max);
        if off > 1e-3 * large || (right.length() - 1.0).abs().max((down.length() - 1.0).abs()).max(right.dot(down).abs()) > 1e-3 {
            return Err("its layout stretches it: places on it are as far apart as in space".into());
        }
        // As the corners themselves say which side is the outer one.
        let usual = Face::flat(name, corners, Some(-down))?;
        if usual.panels[0].right.dot(right) < 0.0 {
            return Err("its layout is turned over, as in a mirror".into());
        }
        let outline = places;
        let triangles = triangles(&outline).ok_or("its edge crosses itself")?;
        Ok(Face { outline, size, triangles, ..usual })
    }

    /// The line goes from left to right as seen from outside.
    fn bent(name: String, line: Vec<Vec3>, across: Vec3) -> Result<Face> {
        let high = across.length();
        let down = across.try_normalize().ok_or("has no height")?;
        let (mut panels, mut wide) = (Vec::new(), 0.0);
        for (a, b) in line.iter().zip(line.iter().skip(1)) {
            let right = (*b - *a).try_normalize().ok_or("has two bends in one place")?;
            if right.dot(down).abs() > 1e-3 {
                return Err("the way across is not square to its line".into());
            }
            panels.push(Panel { from: wide, origin: *a, right, down });
            wide += a.distance(*b);
        }
        if panels.is_empty() {
            return Err("its line needs two points or more".into());
        }
        let ends: Vec<f32> = panels.iter().map(|p| p.from).chain([wide]).collect();
        let outline: Vec<Vec2> = ends.iter().map(|&x| vec2(x, high)).chain(ends.iter().rev().map(|&x| vec2(x, 0.0))).collect();
        let corners = line.iter().map(|&p| p + across).chain(line.iter().rev().copied()).collect();
        let pieces = ends.iter().zip(&ends[1..]).flat_map(|(&l, &r)| {
            let [a, b, c, d] = [vec2(l, high), vec2(r, high), vec2(r, 0.0), vec2(l, 0.0)];
            [[a, b, c], [a, c, d]]
        });
        Ok(Face {
            name,
            corners,
            outline,
            size: vec2(wide, high),
            sheet: false,
            overhang: false,
            triangles: pieces.collect(),
            panels,
            mirrored: false,
        })
    }

    /// The point in space for a place on the texture, measured in space from its upper left corner.
    pub fn at(&self, p: Vec2) -> Vec3 {
        let n = self.panels.iter().rposition(|q| q.from <= p.x).unwrap_or(0);
        let q = &self.panels[n];
        q.origin + q.right * (p.x - q.from) + q.down * p.y
    }

    /// Which way it looks; a bent one at its beginning.
    pub fn normal(&self) -> Vec3 {
        let n = self.panels[0].right.cross(-self.panels[0].down);
        if self.mirrored { -n } else { n }
    }

    /// The same face, turned over at the plane x = 0 if `mirror` says so, then turned around the upright axis, then moved.
    pub fn placed(&self, mirror: bool, turn: Quat, at: Vec3) -> Face {
        let over = |v: Vec3| turn * if mirror { vec3(-v.x, v.y, v.z) } else { v };
        let mut f = self.clone();
        f.corners.iter_mut().for_each(|c| *c = over(*c) + at);
        for p in &mut f.panels {
            (p.origin, p.right, p.down) = (over(p.origin) + at, over(p.right), over(p.down));
        }
        if mirror {
            // Seen from outside it has to go round the same way as before.
            f.corners.reverse();
            f.outline.reverse();
            f.triangles.iter_mut().for_each(|t| t.reverse());
            f.mirrored = !f.mirrored;
        }
        f
    }

    /// Of a flat one the rectangle of its texture in space: the upper left corner, and the ways from there to the upper right and to the lower
    /// left one. The face itself may have fewer or more corners, see [`Face::outline`].
    pub fn frame(&self) -> Option<[Vec3; 3]> {
        let q = self.is_flat().then(|| &self.panels[0])?;
        Some([q.origin, q.right * self.size.x, q.down * self.size.y])
    }

    /// So many times as large, from the origin of space.
    pub fn sized(mut self, by: f32) -> Face {
        self.corners.iter_mut().for_each(|c| *c *= by);
        self.outline.iter_mut().for_each(|p| *p *= by);
        self.triangles.iter_mut().flatten().for_each(|p| *p *= by);
        self.size *= by;
        for p in &mut self.panels {
            (p.from, p.origin) = (p.from * by, p.origin * by);
        }
        self
    }

    /// Its flat pieces as outlines on the texture, from left to right: one, or as many as a bent one has.
    pub fn pieces(&self) -> Vec<Vec<Vec2>> {
        if self.is_flat() {
            return vec![self.outline.clone()];
        }
        let ends: Vec<f32> = self.panels.iter().map(|p| p.from).chain([self.size.x]).collect();
        let high = self.size.y;
        ends.windows(2).map(|x| vec![vec2(x[0], high), vec2(x[1], high), vec2(x[1], 0.0), vec2(x[0], 0.0)]).collect()
    }

    /// With [`Face::overhang`], unless its edge goes along the texels anyway.
    pub(crate) fn overhanging(mut self) -> Face {
        if self.is_flat() && !self.is_rectangle() {
            let [a, b, c, d] = self.rectangle();
            self.triangles = vec![[a, b, c], [a, c, d]];
            self.overhang = true;
        }
        self
    }

    /// The corners of its texture, counter-clockwise from the lower left.
    pub(crate) fn rectangle(&self) -> [Vec2; 4] {
        [vec2(0.0, self.size.y), self.size, vec2(self.size.x, 0.0), Vec2::ZERO]
    }

    /// Whether it is as large as its texture.
    pub fn is_rectangle(&self) -> bool {
        let near = 1e-4 * self.size.max_element();
        self.outline.len() == 4 && self.rectangle().iter().all(|e| self.outline.iter().any(|p| p.distance(*e) < near))
    }

    /// Whether all is on the face for two texels around, so that nothing there can belong to a neighbour. `step`: how large a texel is.
    pub(crate) fn well_within(&self, at: Vec2, step: Vec2) -> bool {
        [-2.0, 0.0, 2.0].iter().all(|&x| [-2.0, 0.0, 2.0].iter().all(|&y| self.has(at + step * vec2(x, y), Vec2::ZERO)))
    }

    /// Whether there are places on its rectangle where one looks past it.
    pub fn see_through(&self) -> bool {
        self.sheet || self.overhang
    }

    /// Whether it hides what is behind this place when pictures are laid on.
    pub(crate) fn hides(&self, on: Vec2) -> bool {
        !self.sheet && (!self.overhang || self.has(on, Vec2::ZERO))
    }

    /// Whether it is flat and lies on a floor, or hangs on a ceiling.
    pub(crate) fn is_level(&self) -> bool {
        self.is_flat() && self.normal().y.abs() > 0.9999
    }

    /// A flat one cannot hide a part of itself.
    pub fn is_flat(&self) -> bool {
        self.panels.len() == 1
    }

    pub fn outline(&self) -> &[Vec2] {
        &self.outline
    }

    /// Whether a place on the texture is on the face, or at most so far outside it.
    pub fn has(&self, p: Vec2, margin: Vec2) -> bool {
        let o = &self.outline;
        let inside = |p: Vec2| {
            let crosses = |i: &usize| {
                let (a, b) = (o[*i], o[(i + 1) % o.len()]);
                (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x)
            };
            (0..o.len()).filter(crosses).count() % 2 == 1
        };
        let around = [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)];
        around.into_iter().take(if margin == Vec2::ZERO { 1 } else { 9 }).any(|(x, y)| inside(p + margin * vec2(x, y)))
    }
}

/// An outline that goes round counter-clockwise, with y down, cut into triangles that go round the same way: again and again a corner is cut
/// off that has no other one inside. None if that comes to no end.
fn triangles(outline: &[Vec2]) -> Option<Vec<[Vec2; 3]>> {
    let turns = |a: Vec2, b: Vec2, c: Vec2| -(b - a).perp_dot(c - b);
    let large = outline.iter().copied().fold(Vec2::ZERO, Vec2::max).length_squared();
    let n = outline.len();
    let apart = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| turns(a, b, c) * turns(a, b, d) < 0.0;
    let edge = |i: usize| (outline[i], outline[(i + 1) % n]);
    let cross = |((a, b), (c, d)): ((Vec2, Vec2), (Vec2, Vec2))| apart(a, b, c, d) && apart(c, d, a, b);
    if (0..n).any(|i| (i + 1..n).any(|j| cross((edge(i), edge(j))))) {
        return None;
    }
    let mut left = outline.to_vec();
    let mut out = Vec::new();
    while left.len() > 3 {
        let at = |i: usize| [left[(i + left.len() - 1) % left.len()], left[i], left[(i + 1) % left.len()]];
        let ear = |i: &usize| {
            let [a, b, c] = at(*i);
            let within = |p: Vec2| turns(a, b, p) >= 0.0 && turns(b, c, p) >= 0.0 && turns(c, a, p) >= 0.0;
            turns(a, b, c) > 1e-7 * large && !left.iter().any(|&p| p != a && p != b && p != c && within(p))
        };
        // The one with the shortest cut, so that there are few long splinters.
        let cut = |i: &usize| at(*i)[0].distance(at(*i)[2]);
        let straight = |i: &usize| turns(at(*i)[0], at(*i)[1], at(*i)[2]).abs() <= 1e-7 * large;
        match (0..left.len()).filter(ear).min_by(|a, b| cut(a).total_cmp(&cut(b))) {
            Some(i) => {
                out.push(at(i));
                left.remove(i);
            }
            // A corner on a straight line has nothing to cut off.
            None => {
                let i = (0..left.len()).find(straight)?;
                left.remove(i);
            }
        }
    }
    let [a, b, c] = left[..] else { return None };
    if turns(a, b, c) > 0.0 {
        out.push([a, b, c]);
    }
    Some(out)
}

/// Everything `by` times as far from a plane as it was, the one through `from` that `along` stands square on. So what has a size along that way
/// is so many times as long, and nothing else changes.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stretch {
    pub along: [f32; 3],
    pub by: f32,
    #[serde(default)]
    pub from: [f32; 3],
}

impl Stretch {
    fn form(&self, form: Form) -> Result<Form> {
        let along = Vec3::from(self.along).try_normalize().ok_or("a stretch needs a way to go: `along` has no length")?;
        // Less than nothing would turn it inside out.
        if !(self.by > 0.0 && self.by.is_finite()) {
            return Err("a stretch must be by more than 0".into());
        }
        let way = |v: Vec3| v + along * v.dot(along) * (self.by - 1.0);
        let from = Vec3::from(self.from);
        let all = |p: Vec<Vec3>| p.into_iter().map(|p| from + way(p - from)).collect::<Vec<_>>();
        Ok(match form {
            Form::Flat(corners) => Form::Flat(all(corners)),
            Form::Sheet(corners) => Form::Sheet(all(corners)),
            Form::Turned { corners, up, sheet } => Form::Turned { corners: all(corners), up: way(up), sheet },
            Form::Laid { corners, layout, sheet } => {
                // Its places are other ones now, but what was up on it stays up.
                let old = Face::laid(String::new(), corners.clone(), layout)?;
                Form::Turned { corners: all(corners), up: way(-old.panels[0].down), sheet }
            }
            Form::Bent { line, across } => {
                let (line, across) = (all(line), way(across));
                let aslant = |w: &[Vec3]| (w[1] - w[0]).normalize_or_zero().dot(across.normalize_or_zero()).abs() > 1e-3;
                if line.windows(2).any(aslant) {
                    return Err("what is bent can only be stretched along its bends or square to them, not aslant".into());
                }
                Form::Bent { line, across }
            }
        })
    }
}

impl Shape {
    /// What it is called in a file if it is one of the kinds the library makes up itself. These will go: a model has to have its own geometry.
    pub fn built_in(&self) -> Option<&'static str> {
        match self {
            Shape::Plane { .. } => Some("plane"),
            Shape::Block { .. } => Some("block"),
            Shape::Gable { .. } => Some("gable"),
            Shape::CrossGable { .. } => Some("cross-gable"),
            Shape::Arch { .. } => Some("arch"),
            Shape::Sheets { .. } => Some("sheets"),
            Shape::Faces { .. } | Shape::Mesh(_) => None,
        }
    }

    /// Its faces, stretched by one after the other.
    pub fn stretched(&self, by: &[Stretch]) -> Result<Vec<(String, Form)>> {
        let one = |(name, form): (String, Form)| {
            let form = by.iter().try_fold(form, |form, s| s.form(form)).map_err(|e| format!("face {name}: {e}"))?;
            Ok((name, form))
        };
        self.faces()?.into_iter().map(one).collect()
    }

    /// The same as geometry that no longer knows how it came about.
    pub fn mesh(&self, by: &[Stretch]) -> Result<Mesh> {
        let faces = self.stretched(by)?.into_iter().map(|(name, form)| Face::new(name, form)).collect::<Result<Vec<_>>>()?;
        Ok(Mesh::of(&faces))
    }
}

/// A side somebody looks at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Facing {
    Front,
    Right,
    Back,
    Left,
    Up,
    Down,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Shape {
    /// One rectangle around its middle. Lying, its second size is its depth.
    Plane { size: [f32; 2], facing: Facing },
    /// Width, height and depth, around the middle of its foot.
    Block { size: [f32; 3] },
    /// A roof with its ridge from front to back, around the middle of its foot: width and depth, how high it is at the sides, and at the ridge.
    Gable { size: [f32; 2], eaves: f32, ridge: f32 },
    /// Two such roofs of the same height that cross over a square.
    CrossGable { size: f32, eaves: f32, ridge: f32 },
    /// A wall with an opening that is round above, around the middle of its front's foot; it goes back from there by `depth`. `opening`: how
    /// wide, and how high in its middle; the upper `rise` of that is curved, in `steps` pieces.
    Arch {
        size: [f32; 2],
        depth: f32,
        opening: [f32; 2],
        rise: f32,
        #[serde(default = "steps")]
        steps: usize,
    },
    /// Something uneven, such as rock or a wood, as flat sheets that look to the front, one behind the other. All are as large, around the
    /// middle of their foot; what is on each is for the pictures' filters to say. `depths`: how far back each stands, the nearest first.
    Sheets { size: [f32; 2], depths: Vec<f32> },
    /// Anything else, face by face.
    Faces { faces: Vec<Piece> },
    /// Geometry of the model's own. What any of the others is kept as, so that it no longer depends on them.
    Mesh(Mesh),
}

fn steps() -> usize {
    16
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    pub name: String,
    /// Of a flat one, counter-clockwise as seen from outside.
    #[serde(default)]
    pub corners: Vec<[f32; 3]>,
    /// Of a bent one, such as a lid: the points it is bent at, from left to right as seen from outside, and the way from there down to its
    /// other edge.
    #[serde(default)]
    pub line: Vec<[f32; 3]>,
    #[serde(default)]
    pub across: [f32; 3],
    /// Of a flat one: which way the upper end of its texture is, if not as usual.
    pub up: Option<[f32; 3]>,
    /// A flat one that is a [sheet](Face::sheet).
    #[serde(default)]
    pub sheet: bool,
}

impl Piece {
    fn form(&self) -> Form {
        let of = |p: &[[f32; 3]]| p.iter().map(|&p| p.into()).collect();
        if !self.line.is_empty() {
            return Form::Bent { line: of(&self.line), across: self.across.into() };
        }
        let corners = of(&self.corners);
        match (self.up, self.sheet) {
            (Some(up), sheet) => Form::Turned { corners, up: up.into(), sheet },
            (None, true) => Form::Sheet(corners),
            (None, false) => Form::Flat(corners),
        }
    }
}

const AROUND: [&str; 4] = ["front", "right", "back", "left"];

impl Shape {
    /// Its faces with their names.
    pub fn faces(&self) -> Result<Vec<(String, Form)>> {
        // As seen from the front, turned around the upright axis by quarters.
        let turned = |k: usize, c: Vec<Vec3>| -> Vec<Vec3> {
            c.into_iter().map(|p| Quat::from_rotation_y(k as f32 * 90f32.to_radians()) * p).collect()
        };
        let quad = |w: f32, low: f32, high: f32, z: f32| {
            vec![vec3(-w / 2.0, low, z), vec3(w / 2.0, low, z), vec3(w / 2.0, high, z), vec3(-w / 2.0, high, z)]
        };
        let lying = |w: f32, d: f32, y: f32, up: bool| {
            let (l, r, n, f) = (-w / 2.0, w / 2.0, d / 2.0, -d / 2.0);
            if up {
                vec![vec3(l, y, n), vec3(r, y, n), vec3(r, y, f), vec3(l, y, f)]
            } else {
                vec![vec3(l, y, f), vec3(r, y, f), vec3(r, y, n), vec3(l, y, n)]
            }
        };
        // The end of a roof. Without any height at the sides it has three corners.
        let end = |w: f32, eaves: f32, ridge: f32, z: f32| {
            let mut c = vec![vec3(-w / 2.0, 0.0, z), vec3(w / 2.0, 0.0, z)];
            if eaves > 0.0 {
                c.push(vec3(w / 2.0, eaves, z));
            }
            c.push(vec3(0.0, ridge, z));
            if eaves > 0.0 {
                c.push(vec3(-w / 2.0, eaves, z));
            }
            c
        };
        let named = |n: &str, c| (n.to_string(), Form::Flat(c));
        Ok(match self {
            &Shape::Plane { size: [w, h], facing } => {
                let upright = |k| turned(k, quad(w, -h / 2.0, h / 2.0, 0.0));
                let (name, c) = match facing {
                    Facing::Front => ("front", upright(0)),
                    Facing::Right => ("right", upright(1)),
                    Facing::Back => ("back", upright(2)),
                    Facing::Left => ("left", upright(3)),
                    Facing::Up => ("top", lying(w, h, 0.0, true)),
                    Facing::Down => ("bottom", lying(w, h, 0.0, false)),
                };
                vec![named(name, c)]
            }
            &Shape::Block { size: [w, h, d] } => {
                let sides = (0..4).map(|k| {
                    let (across, away) = if k % 2 == 0 { (w, d) } else { (d, w) };
                    named(AROUND[k], turned(k, quad(across, 0.0, h, away / 2.0)))
                });
                sides.chain([named("top", lying(w, d, h, true)), named("bottom", lying(w, d, 0.0, false))]).collect()
            }
            &Shape::Gable { size: [w, d], eaves, ridge } => {
                let slope = |w: f32, d: f32| {
                    // As seen from its own side: the lower edge near, the ridge far.
                    vec![
                        vec3(-d / 2.0, eaves, w / 2.0),
                        vec3(d / 2.0, eaves, w / 2.0),
                        vec3(d / 2.0, ridge, 0.0),
                        vec3(-d / 2.0, ridge, 0.0),
                    ]
                };
                let mut out = vec![
                    named("front", end(w, eaves, ridge, d / 2.0)),
                    named("back", turned(2, end(w, eaves, ridge, d / 2.0))),
                    named("right", turned(1, slope(w, d))),
                    named("left", turned(3, slope(w, d))),
                ];
                if eaves > 0.0 {
                    out.push(named("right-side", turned(1, quad(d, 0.0, eaves, w / 2.0))));
                    out.push(named("left-side", turned(3, quad(d, 0.0, eaves, w / 2.0))));
                }
                out
            }
            &Shape::CrossGable { size, eaves, ridge } => {
                let h = size / 2.0;
                let (tip, middle) = (vec3(0.0, ridge, h), vec3(0.0, ridge, 0.0));
                (0..4)
                    .flat_map(|k| {
                        let side = AROUND[k];
                        [
                            named(side, turned(k, end(size, eaves, ridge, h))),
                            named(&format!("{side}-roof-left"), turned(k, vec![vec3(-h, eaves, h), tip, middle])),
                            named(&format!("{side}-roof-right"), turned(k, vec![vec3(h, eaves, h), middle, tip])),
                        ]
                    })
                    .collect()
            }
            &Shape::Arch { size: [w, h], depth, opening: [wide, high], rise, steps } => {
                let (a, spring) = (wide / 2.0, high - rise);
                // From the left foot over to the right one.
                let mut line = vec![vec3(-a, 0.0, 0.0)];
                line.extend((0..=steps).map(|k| {
                    let turn = std::f32::consts::PI * (1.0 - k as f32 / steps.max(1) as f32);
                    vec3(a * turn.cos(), spring + rise * turn.sin(), 0.0)
                }));
                line.push(vec3(a, 0.0, 0.0));
                line.dedup_by(|a, b| a.distance(*b) < 1e-5);
                let mut front = vec![vec3(-w / 2.0, 0.0, 0.0)];
                front.extend(&line);
                front.extend([vec3(w / 2.0, 0.0, 0.0), vec3(w / 2.0, h, 0.0), vec3(-w / 2.0, h, 0.0)]);
                let back = Vec3::NEG_Z * depth;
                let moved = |c: Vec<Vec3>, by: Vec3| c.into_iter().map(|p| p + by).collect();
                let end = |k| moved(turned(k, quad(depth, 0.0, h, w / 2.0)), back / 2.0);
                vec![
                    named("front", front.clone()),
                    named("back", moved(turned(2, front), back)),
                    // Its upper edge is the one at the front.
                    ("lining".into(), Form::Bent { line, across: back }),
                    named("right", end(1)),
                    named("left", end(3)),
                    named("top", moved(lying(w, depth, h, true), back / 2.0)),
                ]
            }
            Shape::Sheets { size: [w, h], depths } => {
                let one = |(k, d): (usize, &f32)| ((k + 1).to_string(), Form::Sheet(quad(*w, 0.0, *h, -d)));
                depths.iter().enumerate().map(one).collect()
            }
            Shape::Faces { faces } => faces.iter().map(|f| (f.name.clone(), f.form())).collect(),
            Shape::Mesh(mesh) => return mesh.forms(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces(s: Shape) -> Vec<Face> {
        s.faces().unwrap().into_iter().map(|(n, c)| Face::new(n, c).unwrap()).collect()
    }

    #[test]
    fn closed_shapes_look_outwards_everywhere() {
        let volume = |s: Shape| -> f32 {
            let of = |f: &Face| f.triangles.iter().map(|t| t.map(|p| f.at(p))).map(|[a, b, c]| a.dot(b.cross(c)) / 6.0).sum::<f32>();
            faces(s).iter().map(of).sum()
        };
        assert!((volume(Shape::Block { size: [2.0, 3.0, 4.0] }) - 24.0).abs() < 1e-4);
        // The bottom is open, but at height 0 it adds nothing.
        assert!((volume(Shape::Gable { size: [2.0, 3.0], eaves: 1.0, ridge: 2.0 }) - 9.0).abs() < 1e-4);
        // The pyramid cut out of both is a third of what lies above the eaves, so two thirds are left.
        assert!((volume(Shape::CrossGable { size: 1.0, eaves: 0.5, ridge: 1.1 }) - (0.5 + 0.6 * 2.0 / 3.0)).abs() < 1e-4);
    }

    #[test]
    fn textures_stand_upright_as_seen_from_outside() {
        for f in faces(Shape::Block { size: [2.0, 3.0, 4.0] }) {
            let outside = (f.corners[1] - f.corners[0]).cross(f.corners[2] - f.corners[1]).normalize();
            let Panel { right, down, .. } = f.panels[0];
            assert!((-down).cross(outside).distance(right) < 1e-5, "{}", f.name);
            assert!(f.has(f.size / 2.0, Vec2::ZERO) && !f.has(f.size * 1.1, Vec2::ZERO), "{}", f.name);
            assert!(f.corners.iter().zip(f.outline()).all(|(&c, &on)| f.at(on).distance(c) < 1e-5));
            if f.name == "right" {
                assert!(right.distance(-Vec3::Z) < 1e-5 && down.distance(-Vec3::Y) < 1e-5);
            }
            if f.name == "top" {
                assert!(right.distance(Vec3::X) < 1e-5 && down.distance(Vec3::Z) < 1e-5);
            }
        }
    }

    #[test]
    fn what_cannot_be_a_face_is_refused() {
        let face = |c: &[[f32; 3]]| Face::new("f".into(), Form::Flat(c.iter().map(|&c| c.into()).collect()));
        assert!(face(&[[0.0; 3], [1.0, 0.0, 0.0]]).is_err());
        assert!(face(&[[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.5]]).is_err(), "bent");
        assert!(face(&[[0.0; 3], [2.0, 2.0, 0.0], [2.0, 0.0, 0.0], [0.0, 1.0, 0.0]]).is_err(), "crossed");
        let hollow = face(&[[0.0; 3], [2.0, 0.0, 0.0], [0.5, 0.5, 0.0], [0.0, 2.0, 0.0]]).unwrap();
        assert!(hollow.triangles.len() == 2 && !hollow.has(vec2(1.0, 1.0), Vec2::ZERO) && hollow.has(vec2(0.3, 1.6), Vec2::ZERO));
    }

    #[test]
    fn an_arch_is_a_wall_without_its_opening_and_its_lining_is_one_sheet() {
        let arch = faces(Shape::Arch { size: [2.0, 2.0], depth: 0.5, opening: [1.0, 1.5], rise: 0.5, steps: 64 });
        let area = |f: &Face| f.triangles.iter().map(|[a, b, c]| (*c - *a).perp_dot(*b - *a) / 2.0).sum::<f32>();
        let [front, back, lining] = [&arch[0], &arch[1], &arch[2]];
        let open = 1.0 + std::f32::consts::PI * 0.125;
        assert!((area(front) - (4.0 - open)).abs() < 1e-3 && (area(back) - area(front)).abs() < 1e-4, "{}", area(front));
        assert!((lining.size.x - (2.0 + std::f32::consts::PI * 0.5)).abs() < 1e-3 && lining.size.y == 0.5);
        assert!(!lining.is_flat() && front.is_flat());
        // It looks into the opening everywhere, and goes from the front's left foot over its top to the right one.
        for [a, b, c] in lining.triangles.iter().map(|t| t.map(|p| lining.at(p))) {
            let middle = (a + b + c) / 3.0;
            assert!((b - a).cross(c - a).dot(vec3(0.0, 0.9, middle.z) - middle) > 0.0);
        }
        assert!(lining.at(Vec2::ZERO).distance(vec3(-0.5, 0.0, 0.0)) < 1e-5);
        assert!(lining.at(vec2(lining.size.x / 2.0, 0.5)).distance(vec3(0.0, 1.5, -0.5)) < 1e-2);
        // All but the foot is closed: with that at height 0 the volume is right.
        let volume = |f: &Face| f.triangles.iter().map(|t| t.map(|p| f.at(p))).map(|[a, b, c]| a.dot(b.cross(c)) / 6.0).sum::<f32>();
        assert!((arch.iter().map(volume).sum::<f32>() - (4.0 - open) * 0.5).abs() < 1e-3);
    }
}
