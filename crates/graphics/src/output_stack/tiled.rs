//! Output structures and errors for files made with the Tiled editor

use crate::{
    data::coords::TileSize,
    output_stack::{OutMap, TilesError},
};
use retroswiss_common::image::ImageError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Tile from a Tiled tileset converted into hardware tiles (a metatile).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutMetaTile {
    /// Local ID of the tile in the Tiled tileset
    pub id: u32,

    /// Hardware tiles composing this tile
    pub map: OutMap,
}

/// Tile layer from a Tiled map converted into hardware tiles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutLayer {
    /// Name of the layer (nested layers are named `group/layer`)
    pub name: String,

    /// Whether the layer (and all its parent groups) is visible in Tiled
    pub visible: bool,

    /// Position of the top-left corner of the layer (in Tiled tiles).
    /// Always zero for finite maps, may be negative for infinite maps.
    pub origin_x: i32,

    /// Position of the top-left corner of the layer (in Tiled tiles).
    /// Always zero for finite maps, may be negative for infinite maps.
    pub origin_y: i32,

    /// Hardware tiles composing this layer
    pub map: OutMap,
}

/// Error encountered when processing a Tiled file
#[derive(thiserror::Error, Debug)]
pub enum TiledError {
    /// Only orthogonal maps can be converted into hardware tiles
    #[error("Only orthogonal maps are supported (found {0:?})")]
    Orientation(tiled::Orientation),

    /// The Tiled tile size must be a multiple of the hardware tile size
    #[error(
        "Tiled tile size {actual} pix² is not a multiple of the hardware tile size {hardware} pix²"
    )]
    TileSize {
        /// Tiled provided tile size
        actual: TileSize,

        /// Target hardware tile size
        hardware: TileSize,
    },

    /// A tile does not have the expected size
    #[error("Tile {id} of tileset `{tileset}` is {actual} pix², expected {expected} pix²")]
    SizeMismatch {
        tileset: String,
        id: u32,
        actual: TileSize,
        expected: TileSize,
    },

    /// Failed to load the image referenced by a tileset
    #[error("Failed loading image {0}: {1}")]
    Image(PathBuf, ImageError),

    /// The tile referenced does not exist in the tileset
    #[error("Tile {1} not found in tileset `{0}`")]
    MissingTile(String, u32),

    /// The tile referenced lies outside of the tileset image
    #[error("Tile {1} of tileset `{0}` lies outside of its image")]
    OutOfImage(String, u32),

    /// Errors encountered when converting tiles, along with their location
    #[error("{}", fmt_tiles_errors(.0))]
    Tiles(Vec<(String, TilesError)>),
}

/// Format a list of tile errors with their location
fn fmt_tiles_errors(errors: &[(String, TilesError)]) -> String {
    errors
        .iter()
        .map(|(location, error)| format!("{location}:\n{error}"))
        .collect()
}
