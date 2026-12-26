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
    output_stack::tiled::TiledError,
};
use ::tiled::{ChunkData, Layer, LayerType, Map, Orientation, TileId, TileLayer, Tileset};
use ndarray::{Array2, s};
use retroswiss_common::image::{self, GenericImageView as _, Rgba, RgbaImage, imageops};
use std::{collections::hash_map::Entry, path::PathBuf};

/// Identify a Tiled tile as placed on a map:
/// (tileset index, tile ID, flip horizontal, flip vertical, flip diagonal).
/// `None` represents an empty cell.
type CellKey = Option<(usize, u32, bool, bool, bool)>;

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
        let ids: Vec<TileId> = if tileset.image.is_some() {
            (0..tileset.tilecount).collect()
        } else {
            let mut ids: Vec<TileId> = tileset.tiles().map(|(id, _)| id).collect();
            ids.sort_unstable();
            ids
        };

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
        let mut cells = HashMap::<CellKey, Option<TileMap>>::new();
        let mut errors = Vec::new();
        let mut out = Vec::with_capacity(tile_layers.len());

        for (name, visible, layer) in tile_layers {
            let [x0, y0, width, height] = layer_bounds(&layer);
            let (width, height) = (width as usize, height as usize);
            let mut data =
                Array2::<TileData>::default((width * meta.width(), height * meta.height()));

            for (cy, cx) in (0..height).flat_map(|y| (0..width).map(move |x| (y, x))) {
                let (x, y) = (x0 + cx as i32, y0 + cy as i32);
                let key = layer
                    .get_tile(x, y)
                    .map(|t| (t.tileset_index(), t.id(), t.flip_h, t.flip_v, t.flip_d));

                let metatile = match cells.entry(key) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => {
                        let img = cell_image(map, &mut images, key, tile_size)?;
                        match self.process(&img, palette.clone()) {
                            Ok(tiles) => entry.insert(Some(tiles)),
                            // Empty cells cannot be represented if the palette
                            // has no transparent color, leave the default tile.
                            Err(_) if key.is_none() => entry.insert(None),
                            Err(err) => {
                                // Only report the first occurrence of an invalid tile
                                errors.push((format!("layer `{name}` at ({x}, {y})"), err));
                                entry.insert(None)
                            }
                        }
                    }
                };

                if let Some(metatile) = metatile {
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
        let hardware = self.config.tile_size;
        if !meta_size.is_multiple_of(hardware) {
            return Err(TiledError::TileSize {
                actual: meta_size,
                hardware,
            });
        }
        Ok(meta_size / hardware)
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
            let (mut min_x, mut min_y) = (i32::MAX, i32::MAX);
            let (mut max_x, mut max_y) = (i32::MIN, i32::MIN);
            for (x, y) in chunks {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
            let (cw, ch) = (ChunkData::WIDTH as i32, ChunkData::HEIGHT as i32);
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
    let Some((tileset_index, id, flip_h, flip_v, flip_d)) = key else {
        // Empty cell, filled with the background color of the map (if any)
        let fill = map.background_color.map_or(Rgba([0, 0, 0, 0]), |c| {
            Rgba([c.red, c.green, c.blue, c.alpha])
        });
        return Ok(RgbaImage::from_pixel(
            tile_size.x32(),
            tile_size.y32(),
            fill,
        ));
    };
    let tileset = &map.tilesets()[tileset_index];
    let mut img = images.tile_image(tileset, id)?;

    // Tiled applies the diagonal flip first, then horizontal and vertical flips
    if flip_d {
        img = imageops::flip_horizontal(&imageops::rotate90(&img));
    }
    if flip_h {
        imageops::flip_horizontal_in_place(&mut img);
    }
    if flip_v {
        imageops::flip_vertical_in_place(&mut img);
    }

    check_image_size(tileset, id, &img, tile_size)?;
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
            tileset: tileset.name.clone(),
            id,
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
                let mut rgba = image::open(&img.source)
                    .map_err(|err| TiledError::Image(img.source.clone(), err))?
                    .to_rgba8();

                // Apply the color key if one is specified
                if let Some(key) = img.transparent_colour {
                    for pix in rgba.pixels_mut() {
                        if pix[0] == key.red && pix[1] == key.green && pix[2] == key.blue {
                            pix[3] = 0;
                        }
                    }
                }
                Ok(entry.insert(rgba))
            }
        }
    }

    /// Extract the pixels of one tile from a tileset
    fn tile_image(&mut self, tileset: &Tileset, id: u32) -> Result<RgbaImage, TiledError> {
        let out_of_image = || TiledError::OutOfImage(tileset.name.clone(), id);

        // Tile from an image collection
        if let Some(tile) = tileset.get_tile(id)
            && let Some(img) = &tile.image
        {
            let sheet = self.load(img)?;
            let [x, y, w, h] = match &tile.image_rect {
                Some(r) => [r.x, r.y, r.width, r.height].map(|v| v.max(0) as u32),
                None => [0, 0, sheet.width(), sheet.height()],
            };
            return crop(sheet, [x, y, w, h]).ok_or_else(out_of_image);
        }

        // Tile from a single image tileset
        let Some(img) = &tileset.image else {
            return Err(TiledError::MissingTile(tileset.name.clone(), id));
        };
        if id >= tileset.tilecount || tileset.columns == 0 {
            return Err(TiledError::MissingTile(tileset.name.clone(), id));
        }
        let sheet = self.load(img)?;
        let (col, row) = (id % tileset.columns, id / tileset.columns);
        let (w, h) = (tileset.tile_width, tileset.tile_height);
        let x = tileset.margin + col * (w + tileset.spacing);
        let y = tileset.margin + row * (h + tileset.spacing);
        crop(sheet, [x, y, w, h]).ok_or_else(out_of_image)
    }
}

/// Copy a sub part of an image, if it lies within the image
fn crop(img: &RgbaImage, [x, y, w, h]: [u32; 4]) -> Option<RgbaImage> {
    let (width, height) = img.dimensions();
    (x.checked_add(w)? <= width && y.checked_add(h)? <= height)
        .then(|| img.view(x, y, w, h).to_image())
}
