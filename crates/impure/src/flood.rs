//! Filling from somewhere all that is of one colour and hangs together, as the bucket of a paint program does. In sprites of old games that
//! is a background whose colour the thing has as well, a gap in the thing, or the shadow drawn around it.
//!
//! Such a shadow is mostly in the same black as the thing's own outlines, and touches them. So the filling can keep off whatever it does not
//! fill: an outline is one pixel wide beside something lit.

use crate::image::{Image, Rgba};
use serde::Deserialize;

/// One colour, or several.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Colors {
    One([f32; 3]),
    Several(Vec<[f32; 3]>),
}

impl Colors {
    pub fn has(&self, c: Rgba, near: f32) -> bool {
        let is = |own: &[f32; 3]| (0..3).all(|i| (f32::from(c[i]) - own[i]).abs() <= near);
        match self {
            Colors::One(c) => is(c),
            Colors::Several(all) => all.iter().any(is),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    /// The picture's edge, and all that is see-through already.
    Outside,
}

/// Where the filling begins.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Start {
    From(Side),
    /// In pixels of the file.
    Places(Vec<[f32; 2]>),
}

/// Which pixels are filled: those that are `of` the right colour and hang together with where it begins, side by side. `outline`: so many
/// pixels beside anything that is not of that colour are kept. `bridge`: and what is no higher than so many pixels, with something that stays
/// right above and below: a leg that stands in the dark.
pub fn flood(image: &Image, of: impl Fn(Rgba) -> bool, start: &Start, outline: usize, bridge: usize) -> Vec<bool> {
    let (w, h) = (image.w, image.h);
    let there = |i: usize| image.px[i][3] > 0;
    let beside = |i: usize| {
        let (x, y) = (i % w, i / w);
        [(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)]
    };
    let mut could: Vec<bool> = (0..w * h).map(|i| there(i) && of(image.px[i])).collect();
    let mut kept: Vec<usize> = (0..w * h).filter(|&i| there(i) && !could[i]).collect();
    for _ in 0..outline {
        kept = kept.into_iter().flat_map(beside).flatten().filter(|&n| std::mem::replace(&mut could[n], false)).collect();
    }

    let mut next: Vec<usize> = match start {
        Start::From(Side::Outside) => (0..w * h).filter(|&i| could[i] && beside(i).iter().any(|n| n.is_none_or(|n| !there(n)))).collect(),
        Start::Places(all) => {
            let inside = all.iter().filter(|p| p[0] >= 0.0 && p[1] >= 0.0 && p[0] < w as f32 && p[1] < h as f32);
            inside.map(|p| p[1] as usize * w + p[0] as usize).filter(|&i| could[i]).collect()
        }
    };
    let mut out = vec![false; w * h];
    while let Some(i) = next.pop() {
        if !std::mem::replace(&mut out[i], true) {
            next.extend(beside(i).into_iter().flatten().filter(|&n| could[n] && !out[n]));
        }
    }

    let stays = |i: usize| there(i) && !out[i];
    let leg = |&i: &usize| {
        let above = (1..=bridge).map_while(|d| i.checked_sub(d * w)).any(stays);
        above && (1..=bridge).map(|d| i + d * w).take_while(|&n| n < w * h).any(stays)
    };
    let legs: Vec<usize> = (0..w * h).filter(|&i| out[i]).filter(leg).collect();
    legs.into_iter().for_each(|i| out[i] = false);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTSIDE: Start = Start::From(Side::Outside);

    /// `#` lit, `o` black, `.` nothing.
    fn found(rows: &[&str], start: &Start, outline: usize, bridge: usize) -> Vec<String> {
        let color = |c: u8| match c {
            b'#' => [200, 150, 90, 255],
            b'o' => [0, 0, 0, 255],
            _ => [0; 4],
        };
        let image = Image::from_fn(rows[0].len(), rows.len(), |x, y| color(rows[y].as_bytes()[x]));
        let s = flood(&image, |c| c[0] == 0, start, outline, bridge);
        let row = |y: usize| (0..image.w).map(|x| if s[y * image.w + x] { 'S' } else { rows[y].as_bytes()[x] as char }).collect();
        (0..image.h).map(row).collect()
    }

    const TABLE: [&str; 10] = [
        "##########...", //
        "##oooo####...", // a groove within it
        "##oooo####...",
        "##oooo####...",
        "##########...",
        "ooooooooooo..", // the outline below the top
        "o#oooooo#oooo",
        "o#oooooo#oooo",
        "o#oooooo#oooo",
        "o#oooooo#oooo",
    ];

    #[test]
    fn a_shadow_goes_and_the_outline_stays() {
        let shadow = [
            "##########...",
            "##oooo####...",
            "##oooo####...",
            "##oooo####...",
            "##########...",
            "ooooooooooS..",
            "o#oSSSSo#oSSS",
            "o#oSSSSo#oSSS",
            "o#oSSSSo#oSSS",
            "o#oSSSSo#oSSS",
        ];
        assert_eq!(found(&TABLE, &OUTSIDE, 1, 0), shadow);
        // Without keeping off, the outline goes as well; what is enclosed stays all the same.
        let all = found(&TABLE, &OUTSIDE, 0, 0);
        assert_eq!((all[1].as_str(), all[5].as_str(), all[6].as_str()), ("##oooo####...", "SSSSSSSSSSS..", "S#SSSSSS#SSSS"));
        assert_eq!(found(&TABLE, &OUTSIDE, 2, 0)[7], "o#ooSSoo#ooSS");
    }

    #[test]
    fn it_begins_where_one_says() {
        let groove = found(&TABLE, &Start::Places(vec![[3.5, 2.5]]), 0, 0);
        assert_eq!((groove[1].as_str(), groove[2].as_str(), groove[5].as_str()), ("##SSSS####...", "##SSSS####...", "ooooooooooo.."));
        // Beside the picture, on nothing, and on what is of another colour.
        assert_eq!(found(&TABLE, &Start::Places(vec![[99.0, 2.0], [-1.0, 0.0], [12.5, 0.5], [0.5, 0.5]]), 0, 0), TABLE);
    }

    #[test]
    fn a_leg_in_the_dark_stays_if_asked() {
        let stool = [".#####.", ".#####.", "ooooooo", "ooooooo", "ooooooo", "oo###oo", "ooooooo"];
        let leg = |bridge: usize| found(&stool, &OUTSIDE, 1, bridge)[3].clone();
        assert_eq!((leg(0).as_str(), leg(3).as_str()), ("SSSSSSS", "SoooooS"));
    }
}
