//! A picture that is no file, but the finished texture of another model: a tile that is cut out once, and laid down many times.
//!
//! It is an image like any other. But its texels are not what was drawn, and there are mostly many more of them. So it still knows for each
//! which pixel of the art it is, and how large that is there: all that asks how fine a picture is, or how large its pixels are, goes by those.

use crate::Result;
use crate::export::{Note, remarks};
use crate::image::Image;
use crate::model::Model;
use crate::remap::{Remap, art, remap};
use glam::Mat2;
use std::sync::Arc;

/// What a picture that was cut out of another model has beside its image.
pub struct Cutout {
    /// The name of that model.
    pub of: String,
    wide: usize,
    /// For each of its pixels, where it shows something that was drawn or made.
    art: Vec<Option<Art>>,
    /// What there is to say about that model, for who bakes one that has pictures of it.
    pub(crate) notes: Arc<Vec<Note>>,
}

/// The pixel of the art behind one of a cutout.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Art {
    /// The same for all that show the same one.
    pub pixel: usize,
    /// From a step on the cutout to one in the art, both in pixels.
    pub way: Mat2,
    /// It is from a file, and lies there as it was drawn: neither made up nor straightened for a screen.
    pub drawn: bool,
    /// See [`Picture::keep`](crate::model::Picture::keep).
    pub keep: f32,
}

impl Cutout {
    pub(crate) fn art(&self, [x, y]: [usize; 2]) -> Option<&Art> {
        self.art.get(y * self.wide + x)?.as_ref()
    }

    /// More than the number of any pixel of its art.
    pub(crate) fn pixels(&self) -> usize {
        self.art.iter().flatten().map(|a| a.pixel + 1).max().unwrap_or(0)
    }
}

/// A model that others take their pictures from, with its textures: so it is resolved once, however often they do.
pub(crate) struct Source {
    pub model: Model,
    done: Remap,
    notes: Arc<Vec<Note>>,
    /// For each face, once it is asked for.
    cut: Vec<Option<(Image, Arc<Cutout>)>>,
}

impl Source {
    pub fn new(model: Model) -> Source {
        let done = remap(&model, None);
        let notes = Arc::new(remarks(&model, &done));
        let cut = model.faces.iter().map(|_| None).collect();
        Source { model, done, notes, cut }
    }

    /// `face`: by its name. It may be left out if there is only one.
    pub fn cutout(&mut self, face: Option<&str>) -> Result<(Image, Arc<Cutout>)> {
        let m = &self.model;
        let names = || m.faces.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", ");
        let n = match face {
            Some(face) => {
                m.faces.iter().position(|f| f.name == face).ok_or_else(|| format!("{} has no face {face}, but {}", m.name, names()))?
            }
            None if m.faces.len() == 1 => 0,
            None => return Err(format!("{0} has several faces: say which, as {0}.FACE with one of {1}", m.name, names()).into()),
        };
        let t = &self.done.textures[n];
        if t.moves(m) {
            return Err(format!("{} has several frames, and only what stands still can be a picture of another model", m.name).into());
        }
        let made = self.cut[n].get_or_insert_with(|| {
            let cutout = Cutout { of: m.name.clone(), wide: t.w, art: art(m, n, t), notes: self.notes.clone() };
            (t.image(), Arc::new(cutout))
        });
        Ok(made.clone())
    }
}
