use crate::data::flip::Flip;
use ndarray::{ArcArray2, Array2, Axis};
use serde::{Deserialize, Serialize};

/// Indexes map to reconstruct the pictural data
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileMap(pub ArcArray2<TileData>);

impl TileMap {
    /// Create a new index map
    #[inline]
    pub fn new(data: Array2<TileData>) -> Self {
        Self(ArcArray2::from(data))
    }

    /// Flip the tile map horizontally
    pub fn flip_h(&self) -> Self {
        // Clone the matrix, flip it along the X-axis
        let mut out_map = self.0.to_owned();
        out_map.invert_axis(Axis(0));

        // Adjust the flipping attribute of each tile
        for tile in out_map.iter_mut() {
            tile.flip = tile.flip.flip_h();
        }
        Self(ArcArray2::from(out_map))
    }

    /// Flip the tile map vertically
    pub fn flip_v(&self) -> Self {
        // Clone the matrix, flip it along the X-axis
        let mut out_map = self.0.to_owned();
        out_map.invert_axis(Axis(1));

        // Adjust the flipping attribute of each tile
        for tile in out_map.iter_mut() {
            tile.flip = tile.flip.flip_v();
        }
        Self(ArcArray2::from(out_map))
    }

    /// Flip the tile map both horizontally and vertically
    pub fn flip_both(&self) -> Self {
        // Clone the matrix, flip it along the X-axis
        let mut out_map = self.0.to_owned();
        out_map.invert_axis(Axis(0));
        out_map.invert_axis(Axis(1));

        // Adjust the flipping attribute of each tile
        for tile in out_map.iter_mut() {
            tile.flip = tile.flip.flip_both();
        }
        Self(ArcArray2::from(out_map))
    }
}

/// Indexes to reconstruct the pictural data
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileData {
    /// Index of the tile
    pub tile_index: u16,

    /// Index of the palette
    pub palette_index: u16,

    /// Flip horizontally and/or vertically
    pub flip: Flip,

    /// Flag the tile as empty
    pub empty: bool,
}

impl TileData {
    /// Nothing is placed at this position
    pub const EMPTY: Self = Self {
        tile_index: 0,
        palette_index: 0,
        flip: Flip::None,
        empty: true,
    };

    /// Create a tile data
    #[inline]
    pub fn new(tile_index: usize, palette_index: usize, flip: Flip) -> Self {
        Self {
            tile_index: tile_index as u16,
            palette_index: palette_index as u16,
            flip,
            empty: false,
        }
    }
}

macro_rules! impl_flip {
    ( $flip:ident ) => {
        impl TileData {
            #[inline]
            pub fn $flip(self) -> Self {
                Self {
                    flip: self.flip.$flip(),
                    ..self
                }
            }
        }
    };
}

impl_flip!(flip_h);
impl_flip!(flip_v);
impl_flip!(flip_both);

/*
 * TODO:
 * The SEGA Master System in the only hardware which does not supports sprite
 * flipping. Eventtually, we could pass a reference to find matching flipped
 * sprite and apply their index. But this is not a priority right now.
 */
