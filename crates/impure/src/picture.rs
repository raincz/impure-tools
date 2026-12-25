//! A picture of numbered colours.

/// The number that stands for see-through.
pub const CLEAR: u8 = 255;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub w: usize,
    pub h: usize,
    /// Line by line from the top, each from the left.
    pub px: Vec<u8>,
}

impl Bitmap {
    pub fn new(w: usize, h: usize, fill: u8) -> Bitmap {
        Bitmap { w, h, px: vec![fill; w * h] }
    }

    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.w + x]
    }
}
