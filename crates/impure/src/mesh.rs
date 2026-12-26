//! Geometry as a model keeps it for good: points, polygons between them, and where the corners of these are on the texture. Every program for
//! 3D models has the same three, so whatever comes from one can be written like this, and nothing that is written so ever changes because a
//! shape does.
//!
//! It can say more than can be given a texture so far: a [face](crate::geometry::Face) is flat and of one polygon, or a strip of them that is
//! bent like a sheet of paper. Everything else is refused, and may come later without any file having to change.

use crate::Result;
use crate::geometry::{Face, Form};
use glam::{Vec2, Vec3};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write;

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mesh {
    pub points: Vec<[f32; 3]>,
    pub faces: Vec<MeshFace>,
}

/// What shares one texture.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeshFace {
    pub name: String,
    /// Each by the numbers of its points, from 0, counter-clockwise as seen from outside.
    pub polygons: Vec<Vec<usize>>,
    /// For each corner of each polygon its place on the texture: to the right and down from the upper left corner, as long as it is in space.
    /// Without it a face of one polygon has its texture upright, as [`Form::Flat`] says.
    pub layout: Option<Vec<Vec<[f32; 2]>>>,
    /// One of a stack, see [`Face::sheet`].
    #[serde(default)]
    pub sheet: bool,
}

/// As fine as one ever sees, and points that meet become the same.
fn round<const N: usize>(v: [f32; N]) -> [f32; N] {
    v.map(|v| ((f64::from(v) * 1e6).round() / 1e6) as f32 + 0.0)
}

impl Mesh {
    pub fn of<'a>(faces: impl IntoIterator<Item = &'a Face>) -> Mesh {
        let mut m = Mesh::default();
        let mut numbers = HashMap::new();
        faces.into_iter().for_each(|f| m.add(f, None, &mut numbers));
        m
    }

    /// `part`: of a flat one other corners, and their places on the texture that belongs to them. `numbers`: of the points there are.
    pub(crate) fn add(&mut self, f: &Face, part: Option<(Vec<Vec3>, Vec<Vec2>)>, numbers: &mut HashMap<[u32; 3], usize>) {
        let mut number = |p: Vec3| {
            let p = round(p.to_array());
            *numbers.entry(p.map(f32::to_bits)).or_insert_with(|| {
                self.points.push(p);
                self.points.len() - 1
            })
        };
        let (polygons, layout) = if f.is_flat() {
            let (corners, places) = part.unwrap_or_else(|| (f.corners.clone(), f.outline().to_vec()));
            let polygon: Vec<usize> = corners.into_iter().map(&mut number).collect();
            let usual = Face::new(String::new(), Form::Flat(polygon.iter().map(|&n| self.points[n].into()).collect()));
            let down = |f: &Face| f.frame().map(|[_, _, down]| down.normalize_or_zero());
            let upright = usual.is_ok_and(|u| down(&u).zip(down(f)).is_some_and(|(a, b)| a.distance(b) < 1e-4));
            let places = places.iter().map(|p| round(p.to_array())).collect();
            (vec![polygon], (!upright).then(|| vec![places]))
        } else {
            // Its lower edge from left to right, and then the upper one back.
            // Laid out anew between the points as they are written, or it would be another one each time.
            let near = |p: Vec3| Vec3::from(round(p.to_array()));
            let all = f.corners.len();
            let line: Vec<Vec3> = f.corners[all / 2..].iter().rev().map(|&p| near(p)).collect();
            let across = near(near(f.corners[0]) - line[0]);
            let laid = Face::new(String::new(), Form::Bent { line, across });
            let f = laid.as_ref().unwrap_or(f);
            let one = |i: usize| [i, i + 1, all - 2 - i, all - 1 - i];
            let polygons = (0..all / 2 - 1).map(|i| one(i).map(|k| number(f.corners[k])).to_vec()).collect();
            (polygons, Some((0..all / 2 - 1).map(|i| one(i).map(|k| round(f.outline()[k].to_array())).to_vec()).collect()))
        };
        self.faces.push(MeshFace { name: f.name.clone(), polygons, layout, sheet: f.see_through() });
    }

    /// Each face in a form that can have a texture.
    pub fn forms(&self) -> Result<Vec<(String, Form)>> {
        self.faces.iter().map(|f| Ok((f.name.clone(), self.form(f).map_err(|e| format!("face {}: {e}", f.name))?))).collect()
    }

    fn form(&self, f: &MeshFace) -> Result<Form> {
        let point = |&n: &usize| self.points.get(n).map(|&p| Vec3::from(p)).ok_or_else(|| format!("there is no point {n}"));
        let polygons = f.polygons.iter().map(|p| p.iter().map(point).collect::<std::result::Result<Vec<_>, _>>());
        let mut polygons = polygons.collect::<std::result::Result<Vec<_>, _>>()?;
        let layout: Option<Vec<Vec<Vec2>>> = f.layout.as_ref().map(|l| l.iter().map(|p| p.iter().map(|&q| q.into()).collect()).collect());
        if layout.as_ref().is_some_and(|l| l.len() != polygons.len() || l.iter().zip(&polygons).any(|(l, p)| l.len() != p.len())) {
            return Err("its layout has a place for each corner of each polygon, and here are more or fewer".into());
        }
        match (polygons.len(), layout) {
            (0, _) => Err("has no polygons".into()),
            (1, None) if f.sheet => Ok(Form::Sheet(polygons.remove(0))),
            (1, None) => Ok(Form::Flat(polygons.remove(0))),
            (1, Some(mut layout)) => Ok(Form::Laid { corners: polygons.remove(0), layout: layout.remove(0), sheet: f.sheet }),
            (_, None) => Err("is of several polygons, so it needs a layout".into()),
            _ if f.sheet => Err("a sheet is one polygon, so far".into()),
            (_, Some(layout)) => strip(&polygons, &layout),
        }
    }

    /// As it stands in a file, after `shape = `.
    pub fn text(&self) -> String {
        let mut t = String::from("{ kind = \"mesh\", points = [\n");
        for p in &self.points {
            let _ = writeln!(t, "    {p:?},");
        }
        t += "], faces = [\n";
        for f in &self.faces {
            let _ = write!(t, "    {{ name = {}, polygons = {:?}", toml::Value::from(f.name.as_str()), f.polygons);
            if let Some(l) = &f.layout {
                let _ = write!(t, ", layout = {l:?}");
            }
            t += if f.sheet { ", sheet = true },\n" } else { " },\n" };
        }
        t + "] }"
    }
}

/// Four-sided polygons side by side, bent only at the lines between them.
fn strip(polygons: &[Vec<Vec3>], layout: &[Vec<Vec2>]) -> Result<Form> {
    const NOT_YET: &str = "several polygons can have one texture only if they are a strip of rectangles that is bent one way, so far";
    let ends = |of: &[Vec2]| (of.iter().copied().fold(Vec2::INFINITY, Vec2::min), of.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max));
    let (from, to) = ends(&layout.concat());
    let near = 1e-3 * (to - from).max_element();
    // Of each: the upper left, upper right and lower left corner, and the last one, with where it begins and ends.
    let mut all = Vec::new();
    for (p, l) in polygons.iter().zip(layout) {
        let (a, b) = ends(l);
        let at = |x: f32, y: f32| l.iter().position(|q| q.distance(Vec2::new(x, y)) < near).map(|i| p[i]);
        let (Some(ul), Some(ur), Some(ll), Some(lr), 4) = (at(a.x, a.y), at(b.x, a.y), at(a.x, b.y), at(b.x, b.y), p.len()) else {
            return Err(NOT_YET.into());
        };
        if (l[1] - l[0]).perp_dot(l[2] - l[1]) >= 0.0 {
            return Err("its layout is turned over, as in a mirror".into());
        }
        if (a.y - from.y).abs() > near || (b.y - to.y).abs() > near {
            return Err(NOT_YET.into());
        }
        if (ul.distance(ur) - (b.x - a.x)).abs() > near || (ul.distance(ll) - (b.y - a.y)).abs() > near {
            return Err("its layout stretches it: places on it are as far apart as in space".into());
        }
        all.push((a.x, b.x, [ul, ur, ll, lr]));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let [ul, _, ll, _] = all[0].2;
    let across = Vec3::from(round((ll - ul).to_array()));
    let even = all.iter().all(|(.., [ul, ur, ll, lr])| (ll - ul).distance(across) < near && (lr - ur).distance(across) < near);
    let joined = all.windows(2).all(|w| (w[0].1 - w[1].0).abs() < near && w[0].2[1].distance(w[1].2[0]) < near);
    if !even || !joined {
        return Err(NOT_YET.into());
    }
    let line = all.iter().map(|a| a.2[0]).chain(all.last().map(|a| a.2[1])).collect();
    Ok(Form::Bent { line, across })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn form(text: &str) -> Result<Form> {
        toml::from_str::<Mesh>(text)?.forms().map(|mut f| f.remove(0).1)
    }

    fn wrong(text: &str) -> String {
        form(text).and_then(|f| Face::new("f".into(), f)).err().unwrap().to_string()
    }

    #[test]
    fn what_cannot_have_a_texture_yet_is_refused_and_says_why() {
        // As other programs have it: a square with a square hole, in four polygons.
        let hole = "points = [[0, 0, 0], [3, 0, 0], [3, 3, 0], [0, 3, 0], [1, 1, 0], [2, 1, 0], [2, 2, 0], [1, 2, 0]]\n\
            faces = [{ name = \"f\", polygons = [[0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]], layout = [\n\
            [[0, 3], [3, 3], [2, 2], [1, 2]], [[3, 3], [3, 0], [2, 1], [2, 2]], [[3, 0], [0, 0], [1, 1], [2, 1]], [[0, 0], [0, 3], [1, 2], [1, 1]]] }]";
        assert!(wrong(hole).contains("so far"), "{}", wrong(hole));
        let one = |more: &str| format!("points = [[0, 0, 0], [2, 0, 0], [2, 1, 0], [0, 1, 0]]\nfaces = [{{ name = \"f\", {more} }}]");
        assert!(form(&one("polygons = [[0, 1, 2, 3]]")).is_ok());
        assert!(wrong(&one("polygons = [[0, 1, 2, 9]]")).contains("no point 9"));
        assert!(wrong(&one("polygons = []")).contains("no polygons"));
        assert!(wrong(&one("polygons = [[0, 1, 2], [0, 2, 3]]")).contains("needs a layout"));
        assert!(wrong(&one("polygons = [[0, 1, 2, 3]], layout = [[[0, 1], [2, 1]]]")).contains("more or fewer"));
        assert!(wrong(&one("polygons = [[0, 1, 2, 3]], layout = [[[0, 1], [1, 1], [1, 0], [0, 0]]]")).contains("stretches"));
        assert!(wrong(&one("polygons = [[0, 1, 2, 3]], layout = [[[2, 1], [0, 1], [0, 0], [2, 0]]]")).contains("mirror"));
    }

    #[test]
    fn a_layout_may_turn_the_texture_any_way() {
        // Upside down, and not beginning at 0.
        let text = "points = [[0, 0, 0], [2, 0, 0], [2, 1, 0], [0, 1, 0]]\n\
            faces = [{ name = \"f\", polygons = [[0, 1, 2, 3]], layout = [[[7, 5], [5, 5], [5, 6], [7, 6]]] }]";
        let f = Face::new("f".into(), form(text).unwrap()).unwrap();
        assert!(f.at(Vec2::ZERO).distance(Vec3::X * 2.0) < 1e-5 && f.at(f.size).distance(Vec3::Y) < 1e-5 && f.size == Vec2::new(2.0, 1.0));
        assert!(f.normal().distance(Vec3::Z) < 1e-5);
        let again = Mesh::of([&f]);
        assert_eq!(again.faces[0].layout, Some(vec![vec![[2.0, 0.0], [0.0, 0.0], [0.0, 1.0], [2.0, 1.0]]]));
        assert_eq!(toml::from_str::<Mesh>("faces = []\npoints = []").unwrap(), Mesh::default());
    }
}
