//! Define coordinates

use core::fmt;
use ndarray::{Ix, Ix2};
use std::ops::{Div, DivAssign, Mul, MulAssign};

/// Simple 2D vector composed of two unsigned integers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Vec2(pub [u16; 2]);

/// 2D Coordinates
pub type Coords = Vec2;

/// Size of a tile in pixels
pub type TileSize = Vec2;

/// Size of an image in pixels
pub type ImgSize = Vec2;

/// Size of a tilemap in tiles
pub type TileMapSize = Vec2;

impl Vec2 {
    /// Create a new 2D vector from two components
    #[inline]
    pub const fn new(x: usize, y: usize) -> Self {
        Self([x as u16, y as u16])
    }

    #[inline]
    pub const fn from_img(dim: (u32, u32)) -> Self {
        Self([dim.0 as u16, dim.1 as u16])
    }

    /// X-coordinate
    #[inline]
    pub const fn x(self) -> usize {
        self.0[0] as usize
    }

    /// Y-coordinate
    #[inline]
    pub const fn y(self) -> usize {
        self.0[1] as usize
    }

    /// X-coordinate as 32-bits integer
    #[inline]
    pub const fn x32(self) -> u32 {
        self.0[0] as u32
    }

    /// Y-coordinate as 32-bits integer
    #[inline]
    pub const fn y32(self) -> u32 {
        self.0[1] as u32
    }

    /// Width of something
    #[inline]
    pub const fn width(self) -> usize {
        self.0[0] as usize
    }

    /// Height of something
    #[inline]
    pub const fn height(self) -> usize {
        self.0[1] as usize
    }

    /// Dimensions of a 2D image
    #[inline]
    pub const fn img_dim(self) -> (u32, u32) {
        (self.0[0] as u32, self.0[1] as u32)
    }

    /// Get the matrix dimension to use to store a tile map.
    /// Maps are indexed by `(x, y)`: axis 0 is `x`, axis 1 is `y`.
    #[inline]
    pub fn ndarray_dim(self) -> Ix2 {
        Ix2(self.0[0] as Ix, self.0[1] as Ix)
    }

    /// Get the matrix dimension to use to store the pixels of a tile.
    /// Pixels are stored row by row: axis 0 is `y`, axis 1 is `x`.
    #[inline]
    pub fn pixel_dim(self) -> Ix2 {
        Ix2(self.0[1] as Ix, self.0[0] as Ix)
    }

    /// Return true if the coordinates selected is within bound
    #[inline]
    pub fn contains(self, coords: Self) -> bool {
        (coords.0[0] < self.0[0]) && (coords.0[1] < self.0[1])
    }

    /// Return true if current vector is a multiple of other along both axis
    #[inline]
    pub fn is_multiple_of(self, other: Self) -> bool {
        self.0[0].is_multiple_of(other.0[0]) && self.0[1].is_multiple_of(other.0[1])
    }

    /// Convert index into 2D coordinates
    #[inline]
    pub fn index_to_coords(self, index: usize) -> [usize; 2] {
        let width = self.width();
        [index % width, index / width]
    }

    /// Convert index into 2D coordinates for ndarray matrix
    #[inline]
    pub fn index_to_ix2(self, index: usize) -> Ix2 {
        let [x, y] = self.index_to_coords(index);
        Ix2(x, y)
    }

    /// Convert index into 2D coordinates encoded over 16-bits
    #[inline]
    pub fn index_to_vec2(self, index: usize) -> Self {
        let [x, y] = self.index_to_coords(index);
        Self::new(x, y)
    }
}

impl Mul for Vec2 {
    type Output = Vec2;

    #[inline]
    fn mul(self, other: Self) -> Self::Output {
        Self([self.0[0] * other.0[0], self.0[1] * other.0[1]])
    }
}

impl MulAssign for Vec2 {
    #[inline]
    fn mul_assign(&mut self, other: Self) {
        self.0[0] *= other.0[0];
        self.0[1] *= other.0[1];
    }
}

impl Div for Vec2 {
    type Output = Vec2;

    #[inline]
    fn div(self, other: Self) -> Self::Output {
        Self([self.0[0] / other.0[0], self.0[1] / other.0[1]])
    }
}

impl DivAssign for Vec2 {
    #[inline]
    fn div_assign(&mut self, other: Self) {
        self.0[0] /= other.0[0];
        self.0[1] /= other.0[1];
    }
}

impl fmt::Display for Vec2 {
    /// Print the tile coordinates
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.0[0], self.0[1])
    }
}

/// Dimensions of an input image in tiles
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImgTileDim {
    /// Number of tiles in width and height
    pub map_size: TileMapSize,

    /// Size of an individual tile
    pub tile_size: TileSize,
}

impl ImgTileDim {
    /// Evaludate the number of tiles to process into an image.
    /// Provide the width and height of the image in pixels as well as the size of an individual tile.
    #[inline]
    pub fn new(img_size: ImgSize, tile_size: TileSize) -> Self {
        Self {
            map_size: img_size / tile_size,
            tile_size,
        }
    }

    /// Evaludate the number of tiles to process into an image.
    /// Provide the width and height of the image in pixels as well as the size of an individual tile.
    #[inline]
    pub fn from_img(img_dim: (u32, u32), tile_size: TileSize) -> Self {
        Self::new(TileMapSize::from_img(img_dim), tile_size)
    }

    /// Get the number of tiles to iterate over in this image
    #[inline]
    pub const fn tiles_count(self) -> usize {
        self.map_size.width() * self.map_size.height()
    }

    /// Return true if the coordinates selected is within bound
    #[inline]
    pub fn contains(self, coords: Coords) -> bool {
        self.map_size.contains(coords)
    }

    /// Given the index of the tile along the X and Y axes, get the bounding box
    /// covering the tile in pixels so that it can be used directly with
    /// ImageBuffer::view method.
    pub fn get_img_view(self, coords: Coords) -> [u32; 4] {
        let (sx, sy) = self.tile_size.img_dim();
        let (ix, iy) = coords.img_dim();
        [ix * sx, iy * sy, sx, sy]
    }

    /// While iterating over the image by index, get the coordinates
    /// to use to extract an image view.
    pub fn index_to_img_view(self, index: usize) -> [u32; 4] {
        let coords = self.map_size.index_to_vec2(index);
        self.get_img_view(coords)
    }
}

impl fmt::Display for ImgTileDim {
    /// Print the tile coordinates
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} tiles² of {} pix²", self.map_size, self.tile_size)
    }
}
