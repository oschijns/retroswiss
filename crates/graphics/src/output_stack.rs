/// Structure for generating animation sequence arrays
pub mod animation;

/// Structures for files made with the Tiled editor
pub mod tiled;

use crate::{
    data::{coords::Coords, palette::PaletteUseError, tilemap::TileData, tileset::TileSet},
    input_stack::InputEntry,
    output_stack::{
        animation::AnimationSet,
        tiled::{OutLayer, OutMetaTile, TiledError},
    },
};
use core::{error, fmt};
use ndarray::{ArcArray2, Array2};
use retroswiss_common::{List, Str};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

/// TileSet generated and associated index maps
#[derive(Debug)]
pub struct OutputStack {
    /// Generated tileset
    pub tileset: TileSet,

    /// Entries that have been processed from the input stack
    pub entries: List<OutputEntry>,
}

/// Result of processing a entry from the input stack
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputEntry {
    /// Name of the output entry
    pub name: Str,

    /// Should the output JSON be generated?
    pub output_json: bool,

    /// Path to the template file to use for the output entry
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<PathBuf>,

    /// Main image data for the output entry
    #[serde(flatten)]
    pub image: OutputImage,
}

/// Result of processing a single image from the stack
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
#[serde(rename_all = "snake_case")]
pub enum OutputImage {
    /// Output a single static image
    Static(OutMap),

    /// Output an animated image
    Animated(AnimationSet),

    /// Output the tiles of a Tiled tileset as metatiles
    TiledTileset {
        /// Metatiles ordered by their Tiled ID
        tiles: Vec<OutMetaTile>,
    },

    /// Output the tile layers of a Tiled map
    TiledMap {
        /// Width of a Tiled tile in hardware tiles
        metatile_width: u16,

        /// Height of a Tiled tile in hardware tiles
        metatile_height: u16,

        /// Tile layers in the order they appear in the map
        layers: Vec<OutLayer>,
    },
}

/// Indexes map to reconstruct the pictural data
#[derive(Debug, Clone)]
pub struct OutMap(pub ArcArray2<OutTile>);

/// Indexes to reconstruct the pictural data
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutTile {
    /// Tile data identified
    #[serde(flatten)]
    pub data: TileData,

    /// Tile data encoded for the target system
    #[serde(flatten)]
    pub encoded: EncodedTile,

    /// Position of the tile (in tiles)
    pub position_x: u16,

    /// Position of the tile (in tiles)
    pub position_y: u16,

    /// Indicate if the tile is actually empty
    pub empty: bool,
}

/// Encoded tile for the target system
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncodedTile {
    /// Encoded tile index for the target system
    pub index: u16,

    /// Encoded tile attributes for the target system
    pub attr: u16,
}

impl OutMap {
    /// Create a new index map
    #[inline]
    pub fn new(data: Array2<OutTile>) -> Self {
        Self(ArcArray2::from(data))
    }
}

impl Serialize for OutMap {
    /// Serialize the resulting map using serde
    #[inline]
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.0.t().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for OutMap {
    /// Deserialize a resulting map using serde
    #[inline]
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let mut data: Array2<OutTile> = serde::Deserialize::deserialize(deserializer)?;
        data.permute_axes([1, 0]);
        Ok(OutMap::new(data))
    }
}

impl OutputEntry {
    /// Create an output entry from the input data and the processed image
    #[inline]
    pub fn new(entry: &InputEntry, image: OutputImage) -> Self {
        Self {
            name: entry.name.clone(),
            output_json: entry.output_json,
            template: entry.template.clone(),
            image,
        }
    }
}

// MARK: Error

/// Represents errors that occur during the processing of the input stack
#[derive(Debug)]
pub struct OutputStackError {
    /// List of errors grouped by file path
    pub errors: BTreeMap<PathBuf, OutError>,
}

/// Formats the error message for the output stack error
impl fmt::Display for OutputStackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (path, error) in &self.errors {
            writeln!(f, "{}: {}", path.display(), error)?;
        }
        Ok(())
    }
}

/// Implements the error trait for the output stack error
impl error::Error for OutputStackError {}

/// Error encountered when processing an input image
#[derive(thiserror::Error, Debug)]
pub enum OutError {
    /// If no palette match the given tile
    #[error("Tiles: {0}")]
    Tiles(#[from] TilesError),

    /// Could not identify the flipping flag from an animated sprite
    #[error("Could not parse the flipping flag from an animated sprite: {0}")]
    ParseFlipFlag(#[from] strum::ParseError),

    #[error("Failed to render aseprite image: {0}")]
    Aseprite(#[from] aseprite_loader::loader::LoadImageError),

    /// Failed to process a Tiled file
    #[error("Tiled: {0}")]
    Tiled(#[from] TiledError),
}

/// List of errors when processing the tiles
#[derive(thiserror::Error, Debug)]
pub struct TilesError(pub Vec<(Coords, TileError)>);

impl fmt::Display for TilesError {
    /// Display the list of errors
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for ([x, y], error) in self.0.iter() {
            writeln!(f, "({:>3}, {:>3}): {}", x, y, error)?;
        }
        Ok(())
    }
}

/// Error encountered when processing tile
#[repr(u8)]
#[derive(thiserror::Error, Debug, Clone, Copy)]
pub enum TileError {
    /// If no palette match the given tile
    #[error("Error using the palette")]
    Palette(#[from] PaletteUseError),

    /// There are too many different tiles in the provided image
    #[error("Too many distinct tiles")]
    DistinctOverflow,

    /// The requested tile position is out of the image
    #[error("Requested tile position ({0:>3}, {1:>3}) is out of bound")]
    OutOfBound(u16, u16),

    /// The given index is out of the boundaries of the target tileset
    #[error("Given index 0x{0:0>2x} is already assigned")]
    InvalidIndex(u16),
}
