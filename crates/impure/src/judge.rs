//! How good a mapping is, for who cannot trust their eyes alone. A picture that is laid on and drawn back is always like itself, so that is
//! not asked. What is: how far the places that were tied together are apart before anything is bent, whether the shape covers what is drawn,
//! whether the picture is folded over, and whether other pictures of the same places agree. Whether lines go on from one face to the next is
//! for the eye: a number for that could not tell a model that is right from one that is not.

use crate::check::Check;
use crate::filter::Chain;
use crate::model::{Glance, Model, apart};
use crate::remap::{Remap, Sight, Source, each};
use glam::{Vec2, vec2};

pub struct Verdict {
    pub picture: usize,
    /// For each anchor how far apart its ends are without the help of the anchors, in pixels, by the worst of them. None: not in the picture.
    pub anchors: Vec<Option<f32>>,
    /// For each face with anchors how far apart these are on average, and how many things were measured there: one for each point, two for each
    /// piece of a line.
    pub faces: Vec<(usize, f32, usize)>,
    /// Pixels that are drawn where there is no shape, and the other way round, in parts of all there are.
    pub missing: f32,
    pub extra: f32,
    /// How much of what the shape covers is folded over or squeezed to nothing by the anchors, which pull in ways that cannot all be.
    pub folded: f32,
    /// The middle of what is folded, in the picture's file, and the two anchors nearest to it.
    pub fold: Option<(Vec2, Vec<usize>)>,
    /// How far the colours are from what the other pictures make of the same places, from 0 to 1, and how many pixels could be compared.
    pub others: (f32, usize),
}

pub fn pictures(m: &Model, r: &Remap) -> Vec<Verdict> {
    let on: Vec<usize> = (0..m.pictures.len()).filter(|&p| m.pictures[p].tells()).collect();
    let sight = Sight::new(m);
    each(&on, |_, &p| one(m, r, &sight, p))
}

fn one(m: &Model, r: &Remap, sight: &Sight, n: usize) -> Verdict {
    let p = &m.pictures[n];
    let mut faces: Vec<(usize, f32, usize)> = Vec::new();
    let mut anchors = Vec::new();
    for (l, ends) in p.anchors.iter().zip(p.ends(&m.faces)) {
        let of = ends.map(|(drawn, model)| apart(&drawn, &model).iter().map(|v| v.length()).collect::<Vec<f32>>());
        anchors.push(of.as_ref().map(|v| v.iter().copied().fold(0.0, f32::max)));
        let Some(of) = of else { continue };
        let k = faces.iter().position(|f| f.0 == l.face).unwrap_or_else(|| {
            faces.push((l.face, 0.0, 0));
            faces.len() - 1
        });
        faces[k].1 += of.iter().sum::<f32>();
        faces[k].2 += of.len();
    }
    faces.iter_mut().for_each(|f| f.1 /= f.2.max(1) as f32);

    let own = Check::new(m, r, p);
    let sum = own.sum();
    let all = (sum.compared + sum.bare + sum.missing + sum.extra).max(1) as f32;
    let plain = p.filters.without_anchors();
    let covered: Vec<(usize, Vec2)> = own
        .hits
        .px
        .iter()
        .enumerate()
        .filter_map(|(i, h)| Some((h.as_ref()?.face, i)))
        .map(|(f, i)| (f, vec2((i % p.image.w) as f32 + 0.5, (i / p.image.w) as f32 + 0.5)))
        .collect();
    let area = |c: &Chain, face: usize, at: Vec2| {
        let back = |d: Vec2| c.back(Some(face), at + d, p.image.w as f32);
        (back(Vec2::X * 0.5) - back(Vec2::X * -0.5)).perp_dot(back(Vec2::Y * 0.5) - back(Vec2::Y * -0.5))
    };
    let folds: Vec<Vec2> = covered
        .iter()
        .filter(|&&(f, at)| area(&p.filters, f, at) / area(&plain, f, at) < 0.02)
        .map(|&(f, at)| p.filters.back(Some(f), at, p.image.w as f32))
        .collect();
    // There may be several: around the one most others are near to.
    let near = |a: Vec2| folds.iter().filter(move |b| b.distance(a) < 4.0);
    let fold = folds.iter().max_by_key(|&&a| near(a).count()).map(|&a| {
        let at = near(a).sum::<Vec2>() / near(a).count() as f32;
        let far = |l: &crate::model::Anchor| {
            let piece = |i: usize| {
                let (a, b) = (l.at[i], l.at[(i + 1).min(l.at.len() - 1)]);
                let along = b - a;
                at.distance(a + along * ((at - a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0))
            };
            (0..l.at.len().max(2) - 1).map(piece).fold(f32::MAX, f32::min)
        };
        let mut by: Vec<(f32, usize)> = p.anchors.iter().map(far).zip(0..).collect();
        by.sort_by(|a, b| a.0.total_cmp(&b.0));
        (at, by.into_iter().take(2).map(|l| l.1).collect())
    });
    let others = Check::by_the_others(m, sight, n).sum();
    Verdict {
        picture: n,
        anchors,
        faces,
        missing: sum.missing as f32 / all,
        extra: sum.extra as f32 / all,
        folded: folds.len() as f32 / covered.len().max(1) as f32,
        fold,
        others: (others.apart, others.compared),
    }
}

/// Pictures that show nothing of a face they are said to be for, by `shows` or `from`: the picture, the face, and what is there instead. If that
/// is [`Glance::There`], something hides it, or it is seen from its edge.
pub fn unseen(m: &Model, r: &Remap) -> Vec<(usize, usize, Glance)> {
    const PLACES: usize = 16;
    if m.resolved {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (k, p) in m.pictures.iter().enumerate().filter(|(_, p)| !p.off) {
        for (n, f) in m.faces.iter().enumerate() {
            let (shows, from) = (p.shows.as_ref().map(|s| s.contains(&n)), m.wishes[n].from.as_ref().map(|s| s.contains(&k)));
            let said = (shows == Some(true) || from == Some(true)) && shows != Some(false) && from != Some(false);
            if !said || m.wishes[n].same.is_some() || r.textures[n].scores[k].shows > 0.0 {
                continue;
            }
            let places = (0..PLACES * PLACES).map(|i| vec2((i % PLACES) as f32 + 0.5, (i / PLACES) as f32 + 0.5) / PLACES as f32 * f.size);
            let all: Vec<Glance> = places.filter(|&on| f.has(on, Vec2::ZERO)).map(|on| p.sight(&m.faces, n, on, f.size / 256.0)).collect();
            let count = |g: Glance| all.iter().filter(|a| **a == g).count();
            let most = [Glance::Behind, Glance::Beyond, Glance::Empty, Glance::There].into_iter().rev().max_by_key(|&g| count(g));
            out.extend(most.map(|g| (k, n, g)));
        }
    }
    out
}

/// Texels that no picture gives anything to, on faces that have something.
pub struct Holes {
    pub face: usize,
    /// How many, and in parts of the face.
    pub count: usize,
    pub share: f32,
    /// Around where most of them are, from 0 to 1.
    pub at: Vec2,
}

pub fn holes(m: &Model, r: &Remap) -> Vec<Holes> {
    let one = |(n, t): (usize, &crate::remap::Texture)| {
        let place = |i: usize| t.middle(&m.faces[n], i) / m.faces[n].size;
        let open: Vec<Vec2> = (0..t.px.len()).filter(|&i| t.px[i].source == Source::Open).map(place).collect();
        // A large face has very many: a few to begin from will do.
        let near = |a: Vec2| open.iter().filter(move |b| b.distance(a) < 0.1);
        let from = open.iter().step_by(open.len() / 200 + 1).max_by_key(|&&a| near(a).count())?;
        let at = near(*from).sum::<Vec2>() / near(*from).count() as f32;
        (!m.faces[n].sheet && t.same.is_none()).then(|| Holes {
            face: n,
            count: open.len(),
            share: t.share(|t| t.source == Source::Open),
            at,
        })
    };
    r.textures.iter().enumerate().filter_map(one).collect()
}
