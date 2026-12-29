//! Pictures drawn in a fixed perspective, turned into textures for real shapes. See `docs/design.md` for the idea and `docs/format.md` for
//! the file that describes a model.
//!
//! [`model`] is what one has: a shape, pictures of it, and how each was projected. [`remap`] makes a texture for every face out of that,
//! and says for every texel where it is from and how dense it was there. [`check`] draws the result through a picture's own projection to
//! compare the two. [`export`] bakes it into a finished one, which is all a game needs.
//!
//! For who works without a window, [`look`] draws pictures, faces and the model with numbers to read places off, [`fit`] finds where a picture
//! was drawn from, and [`judge`] says what does not agree. See `docs/agents.md`.
//!
//! [`object`] puts several models together to an impure: one thing that is something else from each side. One of them may be a
//! [`cutout`] for the others.
//!
//! [`filter`] is what can be done to a picture before that, and [`edit`] changes a model's file and leaves its comments alone.
//!
//! [`imposter`], [`relief`] and [`solid`] were made for one game and carried over, as examples of shapes still to come.
//! Nothing here knows a game.

pub mod align;
pub mod check;
pub mod cutout;
pub mod edit;
pub mod export;
pub mod filter;
pub mod fit;
pub mod flood;
pub mod geometry;
pub mod image;
pub mod imposter;
pub mod judge;
pub mod look;
pub mod mask;
pub mod mesh;
pub mod model;
pub mod object;
pub mod picture;
pub mod projection;
pub mod raster;
pub mod relief;
pub mod remap;
mod seam;
pub mod slice;
pub mod solid;
pub mod stand;
mod step;
pub mod straighten;

pub use glam;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;
