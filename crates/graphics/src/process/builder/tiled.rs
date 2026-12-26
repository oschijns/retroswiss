//! Process tilesets (TSX) and maps (TMX) made with the Tiled editor.
//!
//! Every Tiled tile is converted into a small tile map of hardware tiles
//! (a metatile). Maps are then composed by placing those metatiles. Tiled
//! flipping flags (including the diagonal flip) are applied on the pixels
//! before identification, so the builder can reuse existing hardware tiles
//! with hardware flipping whenever the target system allows it.

use super::*;
use crate::{
    data::{
        coords::{Coords, ImgSize, TileMapSize, TileSize},
        palette::Palette,
        tilemap::{TileData, TileMap},
    },
    output_stack::tiled::{TileOfTileSet, TiledError},
};
use ::tiled::{ChunkData, Color, Layer, LayerType, Map, Orientation, TileId, TileLayer, Tileset};
use itertools::iproduct;
use ndarray::{Array2, s};
use retroswiss_common::image::{self, GenericImageView as _, Rgba, RgbaImage, imageops};
use std::{collections::hash_map::Entry, path::PathBuf};

/// Identify a Tiled tile as placed on a map:
/// (tileset index, tile ID, flip horizontal, flip vertical, flip diagonal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CellKey {
    /// Index of the tileset
    tileset: usize,

    /// ID of the tile
    tile_id: TileId,

    /// Flip horizontal
    flip_h: bool,

    /// Flip vertical
    flip_v: bool,

    /// Flip diagonal
    flip_d: bool,
}

impl CellKey {
    /// Create a new cell key
    #[inline]
    const fn new(
        tileset: usize,
        tile_id: TileId,
        flip_h: bool,
        flip_v: bool,
        flip_d: bool,
    ) -> Self {
        Self {
            tileset,
            tile_id,
            flip_h,
            flip_v,
            flip_d,
        }
    }
}

/// Tile layer converted into hardware tiles
pub(super) struct LayerTiles {
    /// Name of the layer
    pub name: String,

    /// Visibility of the layer
    pub visible: bool,

    /// Position of the top-left corner of the layer (in Tiled tiles)
    pub origin: [i32; 2],

    /// Hardware tiles of the layer
    pub tiles: TileMap,
}

impl Builder {
    /// Process a Tiled tileset: each tile is converted into a metatile.
    pub(super) fn process_tiled_tileset(
        &mut self,
        tileset: &Tileset,
        palette: Palette,
    ) -> Result<Vec<(TileId, TileMap)>, TiledError> {
        let tile_size = TileSize::from_img((tileset.tile_width, tileset.tile_height));
        self.check_metatile_size(tile_size)?;

        // Single image tilesets have contiguous IDs,
        // image collections only define the tiles listed.
        let mut ids = Vec::with_capacity(tileset.tilecount as usize);
        if tileset.image.is_some() {
            ids.extend(0..tileset.tilecount);
        } else {
            for (i, _) in tileset.tiles() {
                ids.push(i);
            }
            ids.sort_unstable();
        }

        let mut images = ImageCache::default();
        let mut out = Vec::with_capacity(ids.len());
        let mut errors = Vec::new();

        for id in ids {
            let img = images.tile_image(tileset, id)?;
            check_image_size(tileset, id, &img, tile_size)?;
            match self.process(&img, palette.clone()) {
                Ok(tiles) => out.push((id, tiles)),
                Err(err) => errors.push((format!("tile {id}"), err)),
            }
        }

        if errors.is_empty() {
            Ok(out)
        } else {
            Err(TiledError::Tiles(errors))
        }
    }

    /// Process a Tiled map: each tile layer is converted into a tile map.
    /// Returns the size of a metatile in hardware tiles and the layers.
    pub(super) fn process_tiled_map(
        &mut self,
        map: &Map,
        palette: Palette,
    ) -> Result<(Coords, Vec<LayerTiles>), TiledError> {
        if map.orientation != Orientation::Orthogonal {
            return Err(TiledError::Orientation(map.orientation));
        }
        let tile_size = TileSize::from_img((map.tile_width, map.tile_height));
        let meta = self.check_metatile_size(tile_size)?;

        // Gather the tile layers, including the ones nested in groups
        let mut tile_layers = Vec::new();
        collect_tile_layers(map.layers(), "", true, &mut tile_layers);

        // Each distinct cell is only converted once
        let mut images = ImageCache::default();
        let mut cells = HashMap::<CellKey, TileMap>::new();
        let mut errors = Vec::new();
        let mut out = Vec::with_capacity(tile_layers.len());

        for (name, visible, layer) in tile_layers {
            let [x0, y0, width, height] = layer_bounds(&layer);
            let (width, height) = (width as usize, height as usize);
            // Cells without any tile are left as `empty`
            let mut data = Array2::from_elem(
                (width * meta.width(), height * meta.height()),
                TileData::EMPTY,
            );

            for (cy, cx) in iproduct!(0..height, 0..width) {
                let x = x0 + cx as i32;
                let y = y0 + cy as i32;
                if let Some(t) = layer.get_tile(x, y) {
                    // construct a key to identify the tile
                    let key = CellKey::new(t.tileset_index(), t.id(), t.flip_h, t.flip_v, t.flip_d);

                    // convert the Tiled tile into a hardware metatile
                    // (necessary if the Tiled tile is larger than the target tile format)
                    let metatile = match cells.entry(key) {
                        Entry::Occupied(entry) => entry.into_mut(),
                        Entry::Vacant(entry) => {
                            let img = cell_image(map, &mut images, key, tile_size)?;
                            match self.process(&img, palette.clone()) {
                                Ok(tiles) => entry.insert(tiles),
                                Err(err) => {
                                    // Only report the first occurrence of an invalid tile.
                                    // The placeholder is never output as an error is returned.
                                    errors.push((format!("layer `{name}` at ({x}, {y})"), err));
                                    entry.insert(TileMap::new(Array2::from_elem(
                                        meta.ndarray_dim(),
                                        TileData::EMPTY,
                                    )))
                                }
                            }
                        }
                    };

                    // Copy the metatile at its position in the layer (in hardware tiles)
                    let mx = meta.width();
                    let my = meta.height();
                    let (px, py) = (cx * mx, cy * my);
                    data.slice_mut(s![px..px + mx, py..py + my])
                        .assign(&metatile.0);
                }
            }

            out.push(LayerTiles {
                name,
                visible,
                origin: [x0, y0],
                tiles: TileMap::new(data),
            });
        }

        if errors.is_empty() {
            Ok((meta, out))
        } else {
            Err(TiledError::Tiles(errors))
        }
    }

    /// Check that a Tiled tile can be split into hardware tiles.
    /// Returns the size of the metatile in hardware tiles.
    fn check_metatile_size(&self, meta_size: ImgSize) -> Result<TileMapSize, TiledError> {
        if meta_size.is_multiple_of(self.config.tile_size) {
            Ok(meta_size / self.config.tile_size)
        } else {
            Err(TiledError::TileSize {
                actual: meta_size,
                hardware: self.config.tile_size,
            })
        }
    }
}

/// Recursively collect the tile layers, flattening group layers.
fn collect_tile_layers<'m>(
    layers: impl Iterator<Item = Layer<'m>>,
    prefix: &str,
    visible: bool,
    out: &mut Vec<(String, bool, TileLayer<'m>)>,
) {
    for layer in layers {
        let name = format!("{prefix}{}", layer.name);
        let visible = visible && layer.visible;
        match layer.layer_type() {
            LayerType::Tiles(tiles) => out.push((name, visible, tiles)),
            LayerType::Group(group) => {
                collect_tile_layers(group.layers(), &format!("{name}/"), visible, out)
            }
            LayerType::Objects(_) | LayerType::Image(_) => { /* no tiles */ }
        }
    }
}

/// Get the bounds of a tile layer: `[x, y, width, height]` in Tiled tiles.
fn layer_bounds(layer: &TileLayer<'_>) -> [i32; 4] {
    match layer {
        TileLayer::Finite(finite) => [0, 0, finite.width() as i32, finite.height() as i32],
        TileLayer::Infinite(infinite) => {
            let mut chunks = infinite.chunks().map(|(pos, _)| pos).peekable();
            if chunks.peek().is_none() {
                return [0, 0, 0, 0];
            }
            // Find the boundaries of a layer
            let mut min_x = i32::MAX;
            let mut max_x = i32::MIN;
            let mut min_y = i32::MAX;
            let mut max_y = i32::MIN;

            for (x, y) in chunks {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
            let cw = ChunkData::WIDTH as i32;
            let ch = ChunkData::HEIGHT as i32;
            [
                min_x * cw,
                min_y * ch,
                (max_x - min_x + 1) * cw,
                (max_y - min_y + 1) * ch,
            ]
        }
    }
}

/// Build the image of a map cell, applying the Tiled flipping flags.
fn cell_image(
    map: &Map,
    images: &mut ImageCache,
    key: CellKey,
    tile_size: TileSize,
) -> Result<RgbaImage, TiledError> {
    let tileset = &map.tilesets()[key.tileset];
    let mut img = images.tile_image(tileset, key.tile_id)?;

    // Tiled applies the diagonal flip first, then horizontal and vertical flips
    if key.flip_d {
        img = imageops::flip_horizontal(&imageops::rotate90(&img));
    }
    if key.flip_h {
        imageops::flip_horizontal_in_place(&mut img);
    }
    if key.flip_v {
        imageops::flip_vertical_in_place(&mut img);
    }

    check_image_size(tileset, key.tile_id, &img, tile_size)?;
    Ok(img)
}

/// Check that the image of a tile has the expected size
fn check_image_size(
    tileset: &Tileset,
    id: u32,
    img: &RgbaImage,
    expected: ImgSize,
) -> Result<(), TiledError> {
    let actual = ImgSize::from_img(img.dimensions());
    if actual == expected {
        Ok(())
    } else {
        Err(TiledError::SizeMismatch {
            tile: TileOfTileSet::new(tileset.name.clone(), id),
            actual,
            expected,
        })
    }
}

// MARK: Image cache

/// Cache the images referenced by tilesets
#[derive(Default)]
struct ImageCache(HashMap<PathBuf, RgbaImage>);

impl ImageCache {
    /// Load an image referenced by a tileset (once)
    fn load(&mut self, img: &::tiled::Image) -> Result<&RgbaImage, TiledError> {
        match self.0.entry(img.source.clone()) {
            Entry::Occupied(entry) => Ok(entry.into_mut()),
            Entry::Vacant(entry) => {
                match image::open(&img.source) {
                    Ok(dyn_img) => {
                        let mut rgba = dyn_img.to_rgba8();

                        // Apply the color key if one is specified
                        if let Some(key) = img.transparent_colour {
                            for pix in rgba.pixels_mut() {
                                if same_color(*pix, key) {
                                    pix[3] = 0;
                                }
                            }
                        }
                        Ok(entry.insert(rgba))
                    }
                    Err(error) => Err(TiledError::Image {
                        path: img.source.clone(),
                        error,
                    }),
                }
            }
        }
    }

    /// Extract the pixels of one tile from a tileset
    fn tile_image(&mut self, tileset: &Tileset, id: u32) -> Result<RgbaImage, TiledError> {
        let tile_error = || TileOfTileSet::new(tileset.name.clone(), id);

        // Tile from an image collection
        if let Some(tile) = tileset.get_tile(id)
            && let Some(img) = &tile.image
        {
            let sheet = self.load(img)?;
            let [x, y, w, h] = if let Some(rect) = &tile.image_rect {
                [
                    rect.x as u32,
                    rect.y as u32,
                    rect.width as u32,
                    rect.height as u32,
                ]
            } else {
                [0, 0, sheet.width(), sheet.height()]
            };
            return crop(sheet, [x, y, w, h]).ok_or_else(|| TiledError::OutOfImage(tile_error()));
        }

        // Tile from a single image tileset
        if let Some(img) = &tileset.image
            && id < tileset.tilecount
            && tileset.columns > 0
        {
            let sheet = self.load(img)?;
            let col = id % tileset.columns;
            let row = id / tileset.columns;
            let w = tileset.tile_width;
            let h = tileset.tile_height;
            let x = tileset.margin + col * (w + tileset.spacing);
            let y = tileset.margin + row * (h + tileset.spacing);
            crop(sheet, [x, y, w, h]).ok_or_else(|| TiledError::OutOfImage(tile_error()))
        } else {
            Err(TiledError::MissingTile(tile_error()))
        }
    }
}

/// Copy a sub part of an image, if it lies within the image
fn crop(img: &RgbaImage, [x, y, w, h]: [u32; 4]) -> Option<RgbaImage> {
    let (width, height) = img.dimensions();
    if x.checked_add(w)? <= width && y.checked_add(h)? <= height {
        Some(img.view(x, y, w, h).to_image())
    } else {
        None
    }
}

/// Check if a Tiled color is the same as an `image` color for a set of RGB values
fn same_color(rgba: Rgba<u8>, tiled: Color) -> bool {
    rgba[0] == tiled.red && rgba[1] == tiled.green && rgba[2] == tiled.blue
}
