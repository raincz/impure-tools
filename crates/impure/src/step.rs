//! What happens while who looks at something moves on, by a step or a turn: from what is there where one stands it goes over to what is there
//! for the next spot. What the movements are called, and where they lead, is for files and games to say; here is only when what comes, and
//! which faces take the place of which.

use crate::geometry::Face;
use crate::object::Show;
use glam::{Quat, Vec3, vec3};
use std::collections::HashMap;

/// A movement that is going on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Movement<'a> {
    /// As `step` of a [`Show`](crate::object::Show) has it. If none has this one, nothing changes: see [`steps`](crate::object::steps).
    pub word: &'a str,
    /// How much of it is done, from 0 to 1.
    pub part: f32,
}

/// From which part of a movement to which something comes, if nothing is said.
pub const DURING: [f32; 2] = [0.25, 0.75];

/// Faces of a model that come at a time of their own.
#[derive(Debug, Clone, PartialEq)]
pub struct Late {
    /// By their numbers.
    pub faces: Vec<usize>,
    pub during: [f32; 2],
}

/// How one spot lies in the space of another: turned over at the plane x = 0 if `mirror` says so, then turned around the upright axis, then moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Way {
    pub mirror: bool,
    /// In degrees.
    pub turn: f32,
    pub at: Vec3,
}

impl Way {
    /// Where one is already.
    pub const HERE: Way = Way { mirror: false, turn: 0.0, at: Vec3::ZERO };

    pub(crate) fn quat(self) -> Quat {
        Quat::from_rotation_y(self.turn.to_radians())
    }

    fn turned(self, p: Vec3) -> Vec3 {
        self.quat() * if self.mirror { vec3(-p.x, p.y, p.z) } else { p }
    }

    pub fn place(self, p: Vec3) -> Vec3 {
        self.turned(p) + self.at
    }

    /// First this one, then the other.
    pub fn then(self, next: Way) -> Way {
        let turn = if next.mirror { -self.turn } else { self.turn };
        Way { mirror: self.mirror != next.mirror, turn: next.turn + turn, at: next.place(self.at) }
    }

    /// The way back.
    pub fn back(self) -> Way {
        let way = Way { turn: if self.mirror { self.turn } else { -self.turn }, at: Vec3::ZERO, ..self };
        Way { at: -way.turned(self.at), ..way }
    }
}

/// For a movement how what is there now lies when it is done: the numbers of what goes and of what comes in its place, and the way from one to the
/// other. These are of the same model and as large; if there are several of one model, the first belongs to the first.
pub fn ways(shows: &[Show], word: &str) -> Vec<([usize; 2], Way)> {
    let of = |s: &Show| Way { mirror: s.mirror, turn: s.turn, at: s.at };
    let all = |model: usize, step: Option<&str>| {
        let step = step.map(String::from);
        (0..shows.len()).filter(move |&n| shows[n].model == model && shows[n].step == step)
    };
    let mut out = Vec::new();
    for (n, goes) in shows.iter().enumerate().filter(|(_, s)| s.step.is_none()) {
        let k = all(goes.model, None).position(|m| m == n).unwrap_or(0);
        if let Some(to) = all(goes.model, Some(word)).nth(k).filter(|&to| shows[to].size == goes.size) {
            out.push(([n, to], of(goes).back().then(of(&shows[to]))));
        }
    }
    out
}

/// Whether there can be such a time.
pub(crate) fn check([from, to]: [f32; 2]) -> Result<(), String> {
    if 0.0 <= from && from <= to && to <= 1.0 {
        Ok(())
    } else {
        Err("during needs two parts of the movement from 0 to 1, the first not after the second".into())
    }
}

/// Slowly at both ends. If these are the same, at once.
fn eased(part: f32, [from, to]: [f32; 2]) -> f32 {
    if from == to {
        return f32::from(part >= from);
    }
    let t = ((part - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of a face that comes is there, from 0 to 1, where another one goes; of that one is the rest. `part`: how much of the movement is
/// done. `during`: what is said of it in the [`Show`](crate::object::Show) that comes. `late`: when the one that goes and the one that comes
/// are there, if they are [`Late`] ones.
///
/// These belong to the spot they are seen from. So one that goes does so as long before the end of the way back as it would come late on the
/// way there. If both are such ones, or if the time is said for all faces, they go over as all others do.
pub fn comes(part: f32, during: Option<[f32; 2]>, late: [Option<[f32; 2]>; 2]) -> f32 {
    match (during, late) {
        (None, [None, Some(comes)]) => eased(part, comes),
        (None, [Some(goes), None]) => 1.0 - eased(1.0 - part, goes),
        _ => eased(part, during.unwrap_or(DURING)),
    }
}

/// Finds what lies near a place without looking at all there is, by the cubes of space it is in.
pub(crate) struct Near<T> {
    size: f32,
    cubes: HashMap<[i32; 3], Vec<(Vec3, T)>>,
}

impl<T: Copy> Near<T> {
    /// `reach`: further away nobody looks for anything.
    pub fn new(reach: f32) -> Near<T> {
        Near { size: 2.0 * reach.max(1e-6), cubes: HashMap::new() }
    }

    fn cube(&self, p: Vec3) -> [i32; 3] {
        (p / self.size).floor().as_ivec3().to_array()
    }

    pub fn put(&mut self, at: Vec3, what: T) {
        self.cubes.entry(self.cube(at)).or_default().push((at, what));
    }

    /// All that may be within `reach` of there, and some that are not.
    pub fn around(&self, at: Vec3, reach: f32) -> impl Iterator<Item = &(Vec3, T)> {
        let ([x, y, z], [r, u, f]) = (self.cube(at - reach), self.cube(at + reach));
        let cubes = (x..=r).flat_map(move |x| (y..=u).flat_map(move |y| (z..=f).map(move |z| [x, y, z])));
        cubes.filter_map(|c| self.cubes.get(&c)).flatten()
    }
}

/// For each face the number of its place: the same for those that have the same corners and look the same way.
pub(crate) fn places(faces: &[Face]) -> Vec<usize> {
    struct Place {
        first: usize,
        /// So far apart corners may be and still be the same.
        little: f32,
        out: Vec3,
    }
    let little = |f: &Face| 0.01 * f.size.min_element();
    let most = faces.iter().map(little).fold(0.0, f32::max);
    let mut all: Vec<Place> = Vec::new();
    let mut middles = Near::new(most);
    let one = |(n, f): (usize, &Face)| {
        let c = &f.corners;
        let middle = c.iter().sum::<Vec3>() / c.len() as f32;
        // Of a bent one as well: which way it goes round.
        let out: Vec3 = (0..c.len()).map(|i| (c[i] - middle).cross(c[(i + 1) % c.len()] - middle)).sum();
        let has = |p: &Place, at: Vec3| {
            let o = &faces[p.first].corners;
            let near = |a: &[Vec3], b: &[Vec3]| a.iter().all(|a| b.iter().any(|b| a.distance(*b) <= p.little));
            at.distance(middle) <= p.little && p.out.dot(out) > 0.0 && near(c, o) && near(o, c)
        };
        let found = middles.around(middle, most).filter(|(at, n)| has(&all[*n], *at)).map(|(_, n)| *n).min();
        found.unwrap_or_else(|| {
            middles.put(middle, all.len());
            all.push(Place { first: n, little: little(f), out });
            all.len() - 1
        })
    };
    faces.iter().enumerate().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_late_goes_early() {
        let late = Some([0.6, 0.9]);
        for part in (0..=20).map(|k| k as f32 / 20.0) {
            let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-5, "{part}: {a} {b}");
            near(comes(part, None, [None, None]), eased(part, DURING));
            near(comes(part, None, [None, late]), eased(part, [0.6, 0.9]));
            // The way back, seen the other way round.
            near(comes(part, None, [late, None]), 1.0 - comes(1.0 - part, None, [None, late]));
            near(comes(part, None, [late, late]), eased(part, DURING));
            near(comes(part, Some([0.3, 0.5]), [None, late]), eased(part, [0.3, 0.5]));
        }
        assert_eq!([0.49, 0.5].map(|p| comes(p, Some([0.5, 0.5]), [None; 2])), [0.0, 1.0]);
        assert!((comes(0.5, None, [None; 2]), comes(0.0, None, [None; 2]), comes(1.0, None, [None, late])) == (0.5, 0.0, 1.0));
    }

    #[test]
    fn ways_can_be_gone_one_after_the_other_and_back() {
        let a = Way { mirror: true, turn: 90.0, at: vec3(-0.5, 0.0, 0.5) };
        let b = Way { mirror: true, turn: 30.0, at: vec3(1.0, 2.0, 3.0) };
        let c = Way { mirror: false, turn: -70.0, at: vec3(0.0, 1.0, -1.0) };
        let p = vec3(0.3, 0.4, 1.5);
        for (a, b) in [(a, b), (b, c), (c, a), (c, c)] {
            assert!(a.then(b).place(p).distance(b.place(a.place(p))) < 1e-5);
            assert!(a.back().place(a.place(p)).distance(p) < 1e-5 && a.then(a.back()).place(p).distance(p) < 1e-5);
        }
    }

    #[test]
    fn a_time_is_within_the_movement() {
        assert!([[0.0, 1.0], [0.5, 0.5], [0.0, 0.0]].iter().all(|&t| check(t).is_ok()));
        assert!([[0.6, 0.5], [-0.1, 0.5], [0.5, 1.1], [f32::NAN, 1.0]].iter().all(|&t| check(t).is_err()));
    }
}
