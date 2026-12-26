//! Tile and TileSet

use crate::data::{coords::TileSize, flip::Flip};
use core::hash::{Hash, Hasher};
use ndarray::{ArcArray2, Array2, ArrayView1, Axis};
use std::sync::Arc;

/// Define a pixel in a tile
pub type Pix = u8;

/// Tile to serialize in a given binary layout.
/// Pixels are indexed by `(x, y)`, with the X axis mirrored (see [`Tile::new`]).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Tile(pub(crate) ArcArray2<Pix>);

/// Tileset containing tiles
#[derive(Debug, Clone)]
pub struct TileSet {
    /// Width and height of each tile
    pub(crate) size: TileSize,

    /// List of tiles in the tileset
    pub(crate) tiles: Arc<Vec<Tile>>,
}

impl TileSet {
    /// Create a new tileset from raw data
    #[inline]
    pub fn new(size: TileSize, data: Vec<Tile>) -> Self {
        Self {
            size,
            tiles: Arc::new(data),
        }
    }

    /// Get the number of tiles in this tileset
    #[inline]
    pub fn count(&self) -> usize {
        self.tiles.as_ref().len()
    }

    /// Get the total number of pixels in this tileset.
    /// This assumes that all tiles stored have the same size.
    #[inline]
    pub fn pixel_count(&self) -> usize {
        if self.tiles.is_empty() {
            0
        } else {
            self.count() * self.tiles.as_ref()[0].pixel_count()
        }
    }
}

impl Tile {
    /// Create a new tile from pixels indexed by `(x, y)`
    #[inline]
    pub fn new(mut data: Array2<Pix>) -> Self {
        // mirror the rows to be easier to serialize
        data.invert_axis(Axis(0));
        Self(ArcArray2::from(data))
    }

    /// Create a new empty tile
    #[inline]
    pub fn new_empty(tile_size: TileSize) -> Self {
        Self(ArcArray2::zeros(tile_size.ndarray_dim()))
    }

    /// Get the number of pixels in this tile
    #[inline]
    pub fn pixel_count(&self) -> usize {
        self.0.len()
    }

    /// Iterate over the rows of pixels from top to bottom.
    /// Each row goes from right to left.
    #[inline]
    pub fn rows(&self) -> impl Iterator<Item = ArrayView1<'_, Pix>> + Clone {
        // `y` is constant along a column of the matrix
        self.0.columns().into_iter()
    }

    /// Iterate over all the pixels, row by row.
    /// Each row goes from right to left.
    #[inline]
    pub fn pixels(&self) -> impl Iterator<Item = &Pix> {
        self.0.t().into_iter()
    }

    /// Flip the tile horizontally
    #[inline]
    pub fn flip_horizontal(&self) -> Self {
        let mut data = self.0.clone();
        data.invert_axis(Axis(0));
        Self(data)
    }

    /// Flip the tile vertically
    #[inline]
    pub fn flip_vertical(&self) -> Self {
        let mut data = self.0.clone();
        data.invert_axis(Axis(1));
        Self(data)
    }

    /// Flip the tile both ways
    #[inline]
    pub fn flip_both(&self) -> Self {
        let mut data = self.0.clone();
        data.invert_axis(Axis(0));
        data.invert_axis(Axis(1));
        Self(data)
    }

    /// Flip the tile and build a new tile
    pub fn flip(&self, flip: Flip) -> Self {
        match flip {
            Flip::None => self.clone(),
            Flip::Horizontal => self.flip_horizontal(),
            Flip::Vertical => self.flip_vertical(),
            Flip::Both => self.flip_both(),
        }
    }

    /// Compare both tile to deduce if they are identical with possible flipping.
    pub fn similarity(&self, other: &Self, flip_h: bool, flip_v: bool) -> Option<Flip> {
        let ref_tile = &self.0;

        // Check if they are identical as is
        if ref_tile == other.0 {
            return Some(Flip::None);
        }

        // Check if they are identical after a horizontal flip
        if flip_h && ref_tile == other.flip_horizontal().0 {
            return Some(Flip::Horizontal);
        }

        // Check if they are identical after a vertical flip
        if flip_v && ref_tile == other.flip_vertical().0 {
            return Some(Flip::Vertical);
        }

        // Check if they are identical after horizontal and vertical flips
        if flip_h && flip_v && ref_tile == other.flip_both().0 {
            return Some(Flip::Both);
        }

        None
    }
}

impl Hash for Tile {
    /// Generate a hash from the provided tile data
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        self.0.hash(state);
    }
}
