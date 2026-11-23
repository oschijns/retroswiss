//! Read the input data and generate tiles.

/// Handle simple static images
pub mod base;

/// Handle animated sprites
pub mod animation;

/// Handle tilesets and maps made with Tiled
pub mod tiled;

use crate::{
    data::{
        flip::Flip,
        palette::{WorkBuffer, make_workbuffer},
        tileset::{Tile, TileSet},
    },
    input_stack::{InputConfig, InputEntry, InputImage, InputStack},
    output_stack::{
        OutError, OutputEntry, OutputImage, OutputStack, OutputStackError,
        animation::AnimationSet,
        tiled::{OutLayer, OutMetaTile},
    },
    process::encode::encode_tiles,
    profile::Profile,
};
use std::collections::{BTreeMap, HashMap};

/// Process the input stack and generate an output stack
pub fn process_stack(input: &InputStack) -> Result<OutputStack, OutputStackError> {
    // Create a builder for the tilemap
    let mut builder = Builder::new(input.config);

    // Store the index maps if some are generated
    let mut out_entries = Vec::with_capacity(input.stack.len());

    // Store errors encountered while processing the stack
    let mut errors = BTreeMap::new();

    // Process each element in the input stack
    for entry in input.stack.iter() {
        match builder.process_entry(&input.profile, entry) {
            Ok(Some(out_entry)) => {
                out_entries.push(out_entry);
            }
            Ok(None) => { /* do nothing */ }
            Err(err) => {
                errors.insert(entry.path.clone(), err);
            }
        }
    }

    // Check if there are any errors and return the appropriate result
    if errors.is_empty() {
        Ok(OutputStack {
            tileset: builder.complete(),
            entries: out_entries.into_boxed_slice(),
        })
    } else {
        Err(OutputStackError { errors })
    }
}

// MARK: Builder

/// Builder that will process multiple input images to compose a tileset
#[derive(Debug)]
struct Builder {
    /// Configuration of this builder
    config: InputConfig,

    /// Empty tile to complete the tileset
    empty_tile: Tile,

    /// For a given index, keep track of the tile associated with it
    index_to_tile: HashMap<usize, Tile>,

    /// For a given tile, keep track of the associated index
    tile_to_index: HashMap<Tile, (usize, Flip)>,

    /// Keep track of the slots that are still vacant
    vacancy: Vec<bool>,

    /// Work buffer for identifying color indexes
    workbuffer: WorkBuffer,
}

impl Builder {
    /// Create a builder with the provided config
    #[inline]
    fn new(config: InputConfig) -> Self {
        let capacity = config.tile_count;
        let mut vacancy = Vec::with_capacity(capacity);
        vacancy.resize(capacity, true);
        Self {
            config,
            empty_tile: Tile::new_empty(config.tile_size),
            index_to_tile: HashMap::with_capacity(capacity),
            tile_to_index: HashMap::with_capacity(capacity),
            vacancy,
            workbuffer: make_workbuffer(config.tile_size),
        }
    }

    /// Store a given tile at the specified index in the tileset
    /// This method assume the tile is in its default orientation
    #[inline]
    #[rustfmt::skip]
    fn set_tile(&mut self, index: usize, tile: Tile) {
        // Associate the index with the provided tile
        self.index_to_tile.insert(index, tile.clone());

        // Make it a bidirectional relationship
        self.tile_to_index.insert(tile.clone(), (index, Flip::None));
        match self.config.flip {
            Flip::None       => { /* nothing to do */ }
            Flip::Horizontal => { self.tile_to_index.insert(tile.flip_horizontal(), (index, Flip::Horizontal)); }
            Flip::Vertical   => { self.tile_to_index.insert(tile.flip_vertical  (), (index, Flip::Vertical  )); }
            Flip::Both       => {
                // Flip the tile along both axes
                self.tile_to_index.insert(tile.flip_horizontal(), (index, Flip::Horizontal));
                self.tile_to_index.insert(tile.flip_vertical  (), (index, Flip::Vertical  ));
                self.tile_to_index.insert(tile.flip_both      (), (index, Flip::Both      ));
            }
        }
        // The slot is no longer vacant
        self.vacancy[index] = false;
    }

    /// Get the list of vacant slots in the tileset
    #[allow(unused)]
    fn get_vacant_slots(&self) -> Vec<usize> {
        let count = self.config.tile_count;

        // Check that all the tiles have been set
        let mut undef = Vec::with_capacity(count);
        for (index, &vacant) in self.vacancy.iter().enumerate() {
            if vacant {
                undef.push(index);
            }
        }
        undef
    }

    /// Complete the tileset to be usable
    fn complete(&self) -> TileSet {
        let count = self.config.tile_count;

        // Fill the final tileset
        let mut tileset = Vec::with_capacity(count);
        for index in 0..count {
            let tile = self.index_to_tile.get(&index).unwrap_or(&self.empty_tile);
            tileset.push(tile.clone());
        }

        TileSet::new(tileset)
    }

    /// Process one entry of the input stack and generate an output entry
    fn process_entry(
        &mut self,
        profile: &Profile,
        entry: &InputEntry,
    ) -> Result<Option<OutputEntry>, OutError> {
        match &entry.image {
            // Input is a common static image
            InputImage::Static(image) => {
                let tile_map = self.process(&image.to_rgba8(), entry.palette.clone())?;
                // Encode the tiles for the target system
                let image = OutputImage::Static(encode_tiles(profile, &tile_map));
                Ok(Some(OutputEntry::new(entry, image)))
            }
            // Input is a character set (or similar)
            InputImage::FixedPosition { image, mapping } => {
                let _ = self.process_fixed(&image.to_rgba8(), entry.palette.clone(), mapping)?;
                Ok(None)
            }
            InputImage::Aseprite(aseprite) => {
                let (sequences, frames) =
                    self.process_animations(aseprite, entry.palette.clone())?;

                // Convert the TileMaps into OutMaps
                let frames = frames.iter().map(|f| encode_tiles(profile, f)).collect();
                let image = OutputImage::Animated(AnimationSet { sequences, frames });
                Ok(Some(OutputEntry::new(entry, image)))
            }
            InputImage::TiledTileset(tileset) => {
                let tiles = self.process_tiled_tileset(tileset, entry.palette.clone())?;

                // Encode the metatiles for the target system
                let tiles = tiles
                    .iter()
                    .map(|(id, tiles)| OutMetaTile {
                        id: *id,
                        map: encode_tiles(profile, tiles),
                    })
                    .collect();
                let image = OutputImage::TiledTileset { tiles };
                Ok(Some(OutputEntry::new(entry, image)))
            }
            InputImage::TiledMap(map) => {
                let ([metatile_width, metatile_height], layers) =
                    self.process_tiled_map(map, entry.palette.clone())?;

                // Encode the layers for the target system
                let layers = layers
                    .into_iter()
                    .map(|layer| OutLayer {
                        name: layer.name,
                        visible: layer.visible,
                        origin_x: layer.origin[0],
                        origin_y: layer.origin[1],
                        map: encode_tiles(profile, &layer.tiles),
                    })
                    .collect();
                let image = OutputImage::TiledMap {
                    metatile_width,
                    metatile_height,
                    layers,
                };
                Ok(Some(OutputEntry::new(entry, image)))
            }
        }
    }
}

/// Check if a tile only contains zeroes
#[inline]
pub fn is_empty_tile(tile: &Tile) -> bool {
    tile.0.iter().all(|&x| x == 0)
}
