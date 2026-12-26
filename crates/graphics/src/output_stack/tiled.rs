//! Output structures and errors for files made with the Tiled editor

use crate::{
    data::coords::TileSize,
    output_stack::{OutMap, TilesError},
};
use retroswiss_common::{Str, image::ImageError, path::Path};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tiled::TileId;

/// Tile from a Tiled tileset converted into hardware tiles (a metatile).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutMetaTile {
    /// Local ID of the tile in the Tiled tileset
    pub id: TileId,

    /// Hardware tiles composing this tile
    pub map: OutMap,
}

impl OutMetaTile {
    #[inline]
    pub fn new(id: TileId, map: OutMap) -> Self {
        Self { id, map }
    }
}

/// Tile layer from a Tiled map converted into hardware tiles.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutLayer {
    /// Path to the layer (nested layers are named `group/layer`)
    pub path: Path,

    /// Position of the top-left corner of the layer (in Tiled tiles).
    /// Always zero for finite maps, may be negative for infinite maps.
    pub origin_x: i32,

    /// Position of the top-left corner of the layer (in Tiled tiles).
    /// Always zero for finite maps, may be negative for infinite maps.
    pub origin_y: i32,

    /// Hardware tiles composing this layer
    pub map: OutMap,
}

impl OutLayer {
    #[inline]
    pub fn new(path: Path, origin: [i32; 2], map: OutMap) -> Self {
        Self {
            path,
            origin_x: origin[0],
            origin_y: origin[1],
            map,
        }
    }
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
    #[error("{tile} is {actual} pix², expected {expected} pix²")]
    SizeMismatch {
        tile: TileOfTileSet,
        actual: TileSize,
        expected: TileSize,
    },

    /// Failed to load the image referenced by a tileset
    #[error("Failed loading image {path}: {error}")]
    Image { path: PathBuf, error: ImageError },

    /// The tile referenced does not exist in the tileset
    #[error("{0} is not found")]
    MissingTile(TileOfTileSet),

    /// The tile referenced lies outside of the tileset image
    #[error("{0} lies outside of its image")]
    OutOfImage(TileOfTileSet),

    /// Errors encountered when converting tiles, along with their location
    #[error("{}", fmt_tiles_errors(.0))]
    Tiles(Vec<(String, TilesError)>),
}

/// Error related to a tile in a given tileset
#[derive(thiserror::Error, Debug, Clone)]
#[error("Tile {id} of tileset `{tileset}`")]
pub struct TileOfTileSet {
    /// Name of the Tiled tileset
    pub tileset: Str,

    /// ID of the tile
    pub id: TileId,
}

impl TileOfTileSet {
    #[inline]
    pub fn new(tileset: String, id: TileId) -> Self {
        Self {
            tileset: tileset.into_boxed_str(),
            id,
        }
    }
}

/// Format a list of tile errors with their location
fn fmt_tiles_errors(errors: &[(String, TilesError)]) -> String {
    errors
        .iter()
        .map(|(location, error)| format!("{location}:\n{error}"))
        .collect()
}
