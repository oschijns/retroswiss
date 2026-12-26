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
use bitflags::bitflags;
use itertools::iproduct;
use ndarray::{Array2, Ix2};
use retroswiss_common::{
    image::{self, GenericImageView as _, Rgba, RgbaImage, imageops},
    path::{MutPath, Path},
};
use std::{collections::hash_map::Entry, path::PathBuf};

/// Identify a Tiled tile as placed on a map:
/// (tileset index, tile ID, flip horizontal, flip vertical, flip diagonal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CellKey {
    /// Index of the tileset
    tileset: usize,

    /// ID of the tile
    tile_id: TileId,

    /// Flip flags
    flip: Flip,
}

impl CellKey {
    /// Create a new cell key
    #[inline]
    const fn new(tileset: usize, tile_id: TileId, flip: Flip) -> Self {
        Self {
            tileset,
            tile_id,
            flip,
        }
    }
}

bitflags! {
    /// Flip flags for tiled tiles
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    struct Flip : u8 {
        const DIAG = 0b001;
        const HORI = 0b010;
        const VERT = 0b100;
    }
}

impl Flip {
    pub fn new(flip_d: bool, flip_h: bool, flip_v: bool) -> Self {
        let mut out = Self::empty();
        if flip_d {
            out |= Self::DIAG
        }
        if flip_h {
            out |= Self::HORI
        }
        if flip_v {
            out |= Self::VERT
        }
        out
    }
}

/// Tile layer converted into hardware tiles
pub(super) struct LayerTiles {
    /// Path to the layer
    pub path: Path,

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

    /// Process a Tiled map: each visible tile layer is converted into a tile map.
    /// Returns the size of a metatile in hardware tiles and the layers.
    ///
    /// Three units are used to measure positions and sizes:
    /// - pixels: size of the images (`tile_size` is the size of a Tiled tile)
    /// - cells: one cell of the map holds one Tiled tile
    /// - hardware tiles: one cell covers `meta.width()` x `meta.height()` of them
    ///
    /// For example, on a target using 8x8 tiles, a map made of 16x16 Tiled tiles
    /// has a `meta` of 2x2: the cell `(3, 1)` covers the hardware tiles
    /// `(6, 2)` to `(7, 3)`.
    ///
    /// Cells without any Tiled tile are output as [`TileData::EMPTY`].
    ///
    /// # Errors
    ///
    /// Tiles which cannot be converted (no matching palette, tileset full...) are
    /// all collected to be reported together. Any other error (unsupported
    /// orientation, invalid tile size, missing image...) is returned immediately.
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

        // Gather the visible tile layers, including the ones nested in groups
        let mut tile_layers = Vec::new();
        collect_tile_layers(map.layers(), &mut MutPath::default(), &mut tile_layers);

        // Each distinct cell is only converted once, even across layers
        let mut images = ImageCache::default();
        let mut cells = HashMap::<CellKey, TileMap>::new();
        let mut errors = Vec::new();
        let mut out = Vec::with_capacity(tile_layers.len());

        // Placeholder for the tiles which failed to be converted
        let empty_tile = TileMap::new(Array2::from_elem(meta.ndarray_dim(), TileData::EMPTY));

        for (path, layer) in tile_layers {
            // Area covered by the layer, in cells.
            // The origin may be negative if the map is infinite.
            let [x0, y0, width, height] = layer_bounds(&layer);
            let width = width as usize;
            let height = height as usize;

            // Tile map of the layer, in hardware tiles.
            // Cells without any Tiled tile are never written, so they stay empty.
            let mut data = Array2::from_elem(
                (width * meta.width(), height * meta.height()),
                TileData::EMPTY,
            );

            // Visit the cells row by row. This defines the order in which new tiles are
            // added to the tileset.
            // - `(cx, cy)`: position relative to the layer, starts at zero
            // - `(x, y)`: position in the map, as displayed in Tiled
            for (cy, cx) in iproduct!(0..height, 0..width) {
                let x = x0 + cx as i32;
                let y = y0 + cy as i32;
                if let Some(t) = layer.get_tile(x, y) {
                    // The same tile with different flips gives different metatiles,
                    // so the flags are part of the key.
                    let key = CellKey::new(
                        t.tileset_index(),
                        t.id(),
                        Flip::new(t.flip_d, t.flip_h, t.flip_v),
                    );

                    // Get the hardware tiles composing this cell (a metatile),
                    // convert the Tiled tile if it is encountered for the first time.
                    let metatile = match cells.entry(key) {
                        Entry::Occupied(entry) => entry.into_mut(),
                        Entry::Vacant(entry) => {
                            let img = cell_image(map, &mut images, key, tile_size)?;
                            match self.process(&img, palette.clone()) {
                                Ok(tiles) => entry.insert(tiles),
                                Err(err) => {
                                    // Store a placeholder so that an invalid tile is only
                                    // reported once. It is never output, as `errors` is
                                    // returned instead of the layers.
                                    errors.push((format!("layer `{path}` at ({x}, {y})"), err));
                                    entry.insert(empty_tile.clone())
                                }
                            }
                        }
                    };

                    // Copy the metatile into the layer. `(tx, ty)` is the position of
                    // a hardware tile within the metatile.
                    for ((tx, ty), &tile) in metatile.0.indexed_iter() {
                        let index = Ix2(cx * meta.width() + tx, cy * meta.height() + ty);
                        data[index] = tile;
                    }
                }
            }

            out.push(LayerTiles {
                path,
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

/// Recursively collect the visible tile layers, flattening group layers.
/// Hiding a group in Tiled also hides all the layers it contains.
fn collect_tile_layers<'m>(
    layers: impl Iterator<Item = Layer<'m>>,
    path: &mut MutPath,
    out: &mut Vec<(Path, TileLayer<'m>)>,
) {
    use LayerType::*;

    for layer in layers.filter(|layer| layer.visible) {
        path.push(layer.name.clone());
        match layer.layer_type() {
            Tiles(tiles) => out.push((path.to_path(), tiles)),
            Group(group) => collect_tile_layers(group.layers(), path, out),
            Objects(_) | Image(_) => { /* no tiles */ }
        }
        path.pop();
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
    let img = images.tile_image(tileset, key.tile_id)?;
    let img = flip_image(&img, key.flip);
    check_image_size(tileset, key.tile_id, &img, tile_size)?;
    Ok(img)
}

/// Apply the Tiled flipping flags with a single transformation.
/// Tiled applies the diagonal flip (swap X and Y) first, then the horizontal
/// and vertical flips, so each combination is equivalent to one flip or rotation.
fn flip_image(img: &RgbaImage, flip: Flip) -> RgbaImage {
    let (w, h) = img.dimensions();
    match flip.bits() {
        0b000 => img.clone(),
        0b010 => imageops::flip_horizontal(img),
        0b100 => imageops::flip_vertical(img),
        0b110 => imageops::rotate180(img),
        0b011 => imageops::rotate90(img),
        0b101 => imageops::rotate270(img),
        // Mirror along each diagonal (not provided by `imageops`)
        0b001 => RgbaImage::from_fn(h, w, |x, y| *img.get_pixel(y, x)),
        0b111 => RgbaImage::from_fn(h, w, |x, y| *img.get_pixel(w - 1 - y, h - 1 - x)),
        _ => {
            panic!("Should not happen")
        }
    }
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
