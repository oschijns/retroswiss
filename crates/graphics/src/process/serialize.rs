//! Define generic strategies for serializing a tile.

use crate::{data::tileset::TileSet, profile::*};
use bitvec::{
    order::{BitOrder, Lsb0, Msb0},
    store::BitStore,
    vec::BitVec,
};
use bytemuck::cast_slice;
use bytes::{BufMut, Bytes, BytesMut};

/// Serialize the generated tileset for the target system profile
pub trait SerializeTileSet {
    /// Serialize the generated tileset for the target system profile
    fn serialize(&self, tileset: &TileSet) -> Bytes;
}

// MARK: System

impl SerializeTileSet for Profile {
    #[rustfmt::skip]
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        match self {
            Self::Famicom     (serial) => serial.serialize(tileset),
            Self::SuperFamicom(serial) => serial.serialize(tileset),
            Self::GameBoy     (serial) => serial.serialize(tileset),
            Self::GameBoyColor(serial) => serial.serialize(tileset),
            Self::VirtualBoy  (serial) => serial.serialize(tileset),
            Self::PcEngine    (serial) => serial.serialize(tileset),
            Self::WonderSwan  (serial) => serial.serialize(tileset),
            Self::MasterSystem(serial) => serial.serialize(tileset),
            Self::MegaDrive   (serial) => serial.serialize(tileset),
            Self::NeoGeoPocket(serial) => serial.serialize(tileset),
            Self::NeoGeo      (serial) => serial.serialize(tileset),
        }
    }
}

impl SerializeTileSet for ProfileFamicom {
    /// Serialize the tileset in a Famicom compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        let bits: BitVec<u8, Lsb0> = match self.bitplane {
            BitplaneFamicom::Bpp1 => SerialMono.serialize(tileset),
            BitplaneFamicom::Bpp2 => SerialTileSplit::new(2).serialize(tileset),
        };
        Bytes::copy_from_slice(bits.as_raw_slice())
    }
}

impl SerializeTileSet for ProfileSuperFamicom {
    /// Serialize the tileset in a Super Famicom compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        #[rustfmt::skip]
        let bits: BitVec<u8, Lsb0> = match self.bitplane {
            BitplaneSuperFamicom::Bpp2  => SerialInterleave::new(2).serialize(tileset),
            BitplaneSuperFamicom::Bpp4  => SerialInterleave::new(4).serialize(tileset),
            BitplaneSuperFamicom::Bpp8  => SerialInterleave::new(8).serialize(tileset),
            BitplaneSuperFamicom::Mode7 => SerialLinear    ::new(8).serialize(tileset),
        };
        Bytes::copy_from_slice(bits.as_raw_slice())
    }
}

impl SerializeTileSet for ProfileGameBoy {
    /// Serialize the tileset in a GameBoy compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        let bits: BitVec<u8, Lsb0> = SerialRowSplit::new(2).serialize(tileset);
        Bytes::copy_from_slice(bits.as_raw_slice())
    }
}

impl SerializeTileSet for ProfileGameBoyColor {
    /// Serialize the tileset in a GameBoy compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        let bits: BitVec<u8, Lsb0> = SerialRowSplit::new(2).serialize(tileset);
        Bytes::copy_from_slice(bits.as_raw_slice())
    }
}

impl SerializeTileSet for ProfileVirtualBoy {
    /// Serialize the tileset in a VirtualBoy compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        let bits: BitVec<u16, Msb0> = SerialLinear::new(2).serialize(tileset);
        Bytes::copy_from_slice(cast_slice(bits.as_raw_slice()))
    }
}

impl SerializeTileSet for ProfilePcEngine {
    /// Serialize the tileset in a PC-Engine compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        match self.mode {
            BgFg::Bg(_) => {
                let bits: BitVec<u8, Lsb0> = SerialInterleave::new(4).serialize(tileset);
                Bytes::copy_from_slice(bits.as_raw_slice())
            }
            BgFg::Fg(_) => {
                let bits: BitVec<u16, Lsb0> = SerialTileSplit::new(4).serialize(tileset);
                Bytes::copy_from_slice(cast_slice(bits.as_raw_slice()))
            }
        }
    }
}

impl SerializeTileSet for ProfileWonderSwan {
    /// Serialize the tileset in a WonderSwan compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        let bits: BitVec<u32, Msb0> = SerialLinear::new(4).serialize(tileset);
        let buffer = Bytes::copy_from_slice(cast_slice(bits.as_raw_slice()));

        // Swap the nybbles of each byte
        let mut wbuffer = BytesMut::with_capacity(buffer.len());
        for &byte in buffer.iter() {
            // swap the two nybbles
            let wbyte = byte.rotate_left(4);
            wbuffer.put_u8(wbyte);
        }

        wbuffer.freeze()
    }
}

impl SerializeTileSet for ProfileMasterSystem {
    /// Serialize the tileset in a MasterSystem compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        let bits: BitVec<u8, Lsb0> = SerialRowSplit::new(4).serialize(tileset);
        Bytes::copy_from_slice(cast_slice(bits.as_raw_slice()))
    }
}

impl SerializeTileSet for ProfileMegaDrive {
    /// Serialize the tileset in a MegaDrive compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        let bits: BitVec<u32, Msb0> = SerialLinear::new(4).serialize(tileset);
        let buffer = Bytes::copy_from_slice(cast_slice(bits.as_raw_slice()));

        // Swap the nybbles of each byte
        let mut wbuffer = BytesMut::with_capacity(buffer.len());
        for &byte in buffer.iter() {
            // swap the two nybbles
            let wbyte = byte.rotate_left(4);
            wbuffer.put_u8(wbyte);
        }

        wbuffer.freeze()
    }
}

impl SerializeTileSet for ProfileNeoGeoPocket {
    /// Serialize the tileset in a NeoGeo Pocket compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        let bits: BitVec<u16, Lsb0> = SerialLinear::new(2).serialize(tileset);
        Bytes::copy_from_slice(cast_slice(bits.as_raw_slice()))
    }
}

impl SerializeTileSet for ProfileNeoGeo {
    /// Serialize the tileset in a NeoGeo compatible layout
    fn serialize(&self, tileset: &TileSet) -> Bytes {
        todo!()
    }
}

// MARK: Strategies

/*
 * How to pick a strategy?
 *
 * "Planar" formats spread the bits of a pixel over multiple bytes (one per plane),
 * "packed" formats keep all the bits of a pixel next to each other.
 *
 * Below, `RxPy` is the byte holding the bits of plane `y` for the 8 pixels of row `x`
 * (plane 0 holds the lowest bit of each color index). For an 8x8 tile in 4bpp:
 *
 * | Strategy         | Type   | Order of the bytes                              |
 * |------------------|--------|-------------------------------------------------|
 * | SerialRowSplit   | planar | R0P0 R0P1 R0P2 R0P3, R1P0 R1P1 R1P2 R1P3, ...   |
 * | SerialInterleave | planar | R0P0 R0P1, R1P0 R1P1, ... then R0P2 R0P3, ...   |
 * | SerialTileSplit  | planar | R0P0 R1P0 ... R7P0, then R0P1 R1P1 ... R7P1, ...|
 * | SerialPlaneSplit | planar | P0 of all the tiles, then P1 of all the tiles...|
 * | SerialLinear     | packed | whole pixels one after the other                |
 * | SerialMono       | 1bpp   | R0 R1 R2 ... R7                                 |
 *
 * In 2bpp, SerialRowSplit and SerialInterleave are identical.
 *
 * `Tile::new` mirrors the rows, so pixels are visited from right to left.
 * With `Lsb0`, the leftmost pixel of a planar row thus ends up in the highest bit.
 */

/// Define a serialization strategy for the tileset
trait SerialStrategy<T, O>
where
    T: BitStore,
    O: BitOrder,
{
    fn serialize(&self, tileset: &TileSet) -> BitVec<T, O>;
}

/// **1 bit per pixel**: the bit is set if the color index is not zero.
///
/// ```text
/// R0 R1 R2 R3 R4 R5 R6 R7
/// ```
///
/// Used by: Famicom (1bpp)
struct SerialMono;

/// **Packed pixels**: all the bits of a pixel are contiguous, there are no bitplanes.
///
/// The bits of each pixel are pushed from the lowest to the highest,
/// and the pixels of a row are pushed from right to left.
///
/// ```text
/// 4bpp: [pixel 7: b0 b1 b2 b3] [pixel 6: b0 b1 b2 b3] ... [pixel 0: b0 b1 b2 b3]
/// ```
///
/// Formats for: Virtual Boy, NeoGeo Pocket (2bpp), WonderSwan Color, MegaDrive (4bpp),
/// Super Famicom Mode 7 (8bpp).
/// They differ by the order of the pixels and of the bits within a pixel.
struct SerialLinear {
    /// How many bits are used to define a pixel
    bits_per_pixel: usize,
}

/// **Planar, split over the whole tileset**: plane 0 of every tile,
/// then plane 1 of every tile, etc.
///
/// ```text
/// tile 0: R0P0 ... R7P0 | tile 1: R0P0 ... R7P0 | ...
/// tile 0: R0P1 ... R7P1 | tile 1: R0P1 ... R7P1 | ...
/// ```
///
/// Not used by any profile.
#[allow(unused)]
struct SerialPlaneSplit {
    /// How many bits are used to define a pixel
    bits_per_pixel: usize,
}

/// **Planar, split per tile**: each tile stores the whole plane 0 (all the rows),
/// then the whole plane 1, etc.
///
/// ```text
/// R0P0 R1P0 R2P0 ... R7P0
/// R0P1 R1P1 R2P1 ... R7P1
/// ...
/// ```
///
/// Formats for: Famicom (2bpp), PC-Engine sprites (4bpp, with 16-bits rows)
struct SerialTileSplit {
    /// How many bits are used to define a pixel
    bits_per_pixel: usize,
}

/// **Planar, split per row**: each row stores all of its planes
/// before moving on to the next row.
///
/// ```text
/// R0P0 R0P1 R0P2 R0P3
/// R1P0 R1P1 R1P2 R1P3
/// ...
/// ```
///
/// Formats for: GameBoy, GameBoy Color (2bpp), Master System (4bpp)
struct SerialRowSplit {
    /// How many bits are used to define a pixel
    bits_per_pixel: usize,
}

/// **Planar, split per pair of planes**: planes 0 and 1 are interleaved row by row
/// for the whole tile, followed by planes 2 and 3, etc.
///
/// ```text
/// R0P0 R0P1 R1P0 R1P1 ... R7P0 R7P1
/// R0P2 R0P3 R1P2 R1P3 ... R7P2 R7P3
/// ...
/// ```
///
/// `bits_per_pixel` must be even.
///
/// Formats for: Super Famicom (2bpp, 4bpp, 8bpp), PC-Engine backgrounds (4bpp)
struct SerialInterleave {
    /// How many bits are used to define a pixel
    bits_per_pixel: usize,
}

impl SerialLinear {
    /// Define linear layout serialization
    #[inline]
    const fn new(bits_per_pixel: usize) -> Self {
        Self { bits_per_pixel }
    }
}

impl SerialPlaneSplit {
    /// Define splitted bitplane layout serialization
    #[allow(unused)]
    #[inline]
    const fn new(bits_per_pixel: usize) -> Self {
        Self { bits_per_pixel }
    }
}

impl SerialTileSplit {
    /// Define splitted tiles layout serialization
    #[inline]
    const fn new(bits_per_pixel: usize) -> Self {
        Self { bits_per_pixel }
    }
}

impl SerialRowSplit {
    /// Define splitted rows layout serialization
    #[inline]
    const fn new(bits_per_pixel: usize) -> Self {
        Self { bits_per_pixel }
    }
}

impl SerialInterleave {
    /// Define interleave layout serialization
    #[inline]
    const fn new(bits_per_pixel: usize) -> Self {
        Self { bits_per_pixel }
    }
}

impl<T, O> SerialStrategy<T, O> for SerialMono
where
    T: BitStore,
    O: BitOrder,
{
    /// Serialize the tileset where one pixel corresponds to one bit
    fn serialize(&self, tileset: &TileSet) -> BitVec<T, O> {
        // The serialization to produce
        let mut serial = BitVec::<T, O>::with_capacity(tileset.pixel_count());

        // iterate over each tile
        for tile in tileset.0.iter() {
            // iterate over each pixel of the tile
            for &pix in tile.0.iter() {
                // Simply store whenever the pixel is OFF or ON
                serial.push(pix != 0);
            }
        }

        serial
    }
}

impl<T, O> SerialStrategy<T, O> for SerialLinear
where
    T: BitStore,
    O: BitOrder,
{
    /// Serialize the tileset where the bits of a pixel are stored linearly
    fn serialize(&self, tileset: &TileSet) -> BitVec<T, O> {
        // The serialization to produce
        let mut serial = BitVec::<T, O>::with_capacity(tileset.pixel_count() * self.bits_per_pixel);

        // iterate over each tile
        for tile in tileset.0.iter() {
            // iterate over each pixel of the tile
            for &pix in tile.0.iter() {
                // for each bit composing the pixel store it
                for bit in 0..self.bits_per_pixel {
                    serial.push(pix & (1 << bit) != 0);
                }
            }
        }

        serial
    }
}

impl<T, O> SerialStrategy<T, O> for SerialPlaneSplit
where
    T: BitStore,
    O: BitOrder,
{
    /// Serialize the tileset as multiple bitplanes
    fn serialize(&self, tileset: &TileSet) -> BitVec<T, O> {
        // The serialization to produce
        let mut serial = BitVec::<T, O>::with_capacity(tileset.pixel_count() * self.bits_per_pixel);

        // for each bitplane to serialize
        for plane in 0..self.bits_per_pixel {
            let mask = 1 << plane;

            // iterate over each tile
            for tile in tileset.0.iter() {
                // iterate over each pixel of the tile
                for &pix in tile.0.iter() {
                    // Store the bit of the bitplane
                    serial.push(pix & mask != 0);
                }
            }
        }

        serial
    }
}

impl<T, O> SerialStrategy<T, O> for SerialTileSplit
where
    T: BitStore,
    O: BitOrder,
{
    /// Serialize the tileset as multiple bitplanes
    fn serialize(&self, tileset: &TileSet) -> BitVec<T, O> {
        // The serialization to produce
        let mut serial = BitVec::<T, O>::with_capacity(tileset.pixel_count() * self.bits_per_pixel);

        // iterate over each tile
        for tile in tileset.0.iter() {
            // for each bitplane to serialize
            for plane in 0..self.bits_per_pixel {
                let mask = 1 << plane;

                // iterate over each pixel of the tile
                for &pix in tile.0.iter() {
                    // Store the bit of the bitplane
                    serial.push(pix & mask != 0);
                }
            }
        }

        serial
    }
}

impl<T, O> SerialStrategy<T, O> for SerialRowSplit
where
    T: BitStore,
    O: BitOrder,
{
    /// Serialize the tileset as multiple bitplanes
    fn serialize(&self, tileset: &TileSet) -> BitVec<T, O> {
        // The serialization to produce
        let mut serial = BitVec::<T, O>::with_capacity(tileset.pixel_count() * self.bits_per_pixel);

        // iterate over each tile
        for tile in tileset.0.iter() {
            for row in tile.0.rows() {
                // for each bitplane to serialize
                for plane in 0..self.bits_per_pixel {
                    let mask = 1 << plane;

                    // iterate over each pixel of the tile
                    for &pix in row.iter() {
                        // Store the bit of the bitplane
                        serial.push(pix & mask != 0);
                    }
                }
            }
        }

        serial
    }
}

impl<T, O> SerialStrategy<T, O> for SerialInterleave
where
    T: BitStore,
    O: BitOrder,
{
    /// Serialize the tileset as multiple bitplanes
    fn serialize(&self, tileset: &TileSet) -> BitVec<T, O> {
        // The serialization to produce
        let mut serial = BitVec::<T, O>::with_capacity(tileset.pixel_count() * self.bits_per_pixel);

        // iterate over each tile
        for tile in tileset.0.iter() {
            // for each bitplane to serialize
            for plane_pair in (0..self.bits_per_pixel).step_by(2) {
                for row in tile.0.rows() {
                    let mask0 = 0b01 << plane_pair;
                    let mask1 = 0b10 << plane_pair;

                    // iterate over each pixel of the tile
                    for &pix in row.iter() {
                        // Store the bit of the bitplane
                        serial.push(pix & mask0 != 0);
                    }

                    // iterate over each pixel of the tile
                    for &pix in row.iter() {
                        // Store the bit of the bitplane
                        serial.push(pix & mask1 != 0);
                    }
                }
            }
        }

        serial
    }
}

// MARK: Tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        data::{coords::TileSize, flip::Flip, tileset::Tile},
        manifest::TileKind::{self, Background, Foreground},
    };
    use ndarray::Array2;
    use retroswiss_common::system::System;

    // MARK: Helpers

    /// Build a tile from a function returning the color index at `(x, y)`,
    /// where `(0, 0)` is the top-left pixel.
    /// The matrix is filled in the same order as in `palette.rs`.
    fn tile(width: usize, height: usize, pixel: impl Fn(usize, usize) -> u8) -> Tile {
        let mut data = Array2::zeros(TileSize::new(width, height).ndarray_dim());
        for (i, out) in data.iter_mut().enumerate() {
            *out = pixel(i % width, i / width);
        }
        Tile::new(data)
    }

    /// Build a square tile from a few rows, all the other rows are filled with zeroes
    fn tile_from_rows<const N: usize>(rows: &[(usize, [u8; N])]) -> Tile {
        tile(N, N, |x, y| {
            rows.iter()
                .find(|(row, _)| *row == y)
                .map_or(0, |(_, pixels)| pixels[x])
        })
    }

    /// 8x8 tile using 2 bits per pixel
    fn tile_2bpp() -> Tile {
        tile_from_rows(&[
            (0, [0, 1, 2, 3, 3, 3, 1, 0]),
            (1, [3, 0, 0, 0, 0, 0, 0, 1]),
            (7, [2, 0, 0, 0, 0, 0, 0, 0]),
        ])
    }

    /// 8x8 tile using 4 bits per pixel
    fn tile_4bpp() -> Tile {
        tile_from_rows(&[
            (0, [0, 1, 2, 3, 4, 5, 6, 7]),
            (1, [15, 8, 0, 0, 0, 0, 0, 1]),
            (7, [4, 0, 0, 0, 0, 0, 0, 0]),
        ])
    }

    /// 8x8 tile using 8 bits per pixel
    fn tile_8bpp() -> Tile {
        tile_from_rows(&[
            (0, [0, 1, 2, 3, 4, 5, 6, 7]),
            (1, [0xFF, 0x10, 0x20, 0x40, 0x80, 0, 0, 1]),
            (7, [0x40, 0, 0, 0, 0, 0, 0, 0]),
        ])
    }

    /// 16x16 tile using 4 bits per pixel
    fn tile_4bpp_16x16() -> Tile {
        tile_from_rows(&[
            (0, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]),
            (1, [15, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]),
            (15, [4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        ])
    }

    /// Serialize tiles for the given target
    fn serialize(
        system: System,
        kind: TileKind,
        bitplane: Option<&str>,
        sprite_size: Option<&str>,
        tiles: Vec<Tile>,
    ) -> Bytes {
        Profile::new(system, kind, bitplane, sprite_size)
            .expect("valid profile")
            .serialize(&TileSet::new(tiles))
    }

    /// Compare the serialized data with the expected data.
    /// `chunks` lists `(offset, bytes)`, all the other bytes must be zeroes.
    #[track_caller]
    fn assert_bytes(actual: &[u8], len: usize, chunks: &[(usize, &[u8])]) {
        let mut expected = vec![0u8; len];
        for (offset, bytes) in chunks {
            expected[*offset..*offset + bytes.len()].copy_from_slice(bytes);
        }
        assert_same(actual, &expected);
    }

    /// Compare the data, displayed as hexadecimal on failure
    #[track_caller]
    fn assert_same(actual: &[u8], expected: &[u8]) {
        assert!(
            actual == expected,
            "serialized data mismatch\n  actual: {actual:02X?}\nexpected: {expected:02X?}"
        );
    }

    /// Check that a large sprite is serialized as a sequence of smaller hardware cells.
    /// `order` lists the `(column, row)` of each cell in the order expected in memory.
    #[track_caller]
    fn assert_cells(
        system: System,
        sprite_size: &str,
        cell_size: usize,
        [columns, rows]: [usize; 2],
        max_color: u8,
        order: &[(usize, usize)],
    ) {
        // Each cell has a distinct content
        let pixel = |x: usize, y: usize| {
            let cell = (y / cell_size) * columns + x / cell_size;
            ((x % cell_size + 3 * (y % cell_size) + cell) as u8) & max_color
        };

        let sprite = tile(columns * cell_size, rows * cell_size, pixel);
        let cells = order
            .iter()
            .map(|&(cx, cy)| {
                tile(cell_size, cell_size, |x, y| {
                    pixel(cx * cell_size + x, cy * cell_size + y)
                })
            })
            .collect();

        // The default sprite size is a single cell
        let expected = serialize(system, Foreground, None, None, cells);
        let actual = serialize(system, Foreground, None, Some(sprite_size), vec![sprite]);
        assert_same(&actual, &expected);
    }

    // MARK: Single tile

    /// 1 byte per row, leftmost pixel in bit 7
    #[test]
    fn famicom_1bpp() {
        let data = serialize(
            System::Famicom,
            Background,
            Some("bpp1"),
            None,
            vec![tile_2bpp()],
        );
        assert_bytes(&data, 8, &[(0, &[0x7E, 0x81]), (7, &[0x80])]);
    }

    /// 8 bytes for plane 0, then 8 bytes for plane 1
    #[test]
    fn famicom_2bpp() {
        let data = serialize(
            System::Famicom,
            Background,
            Some("bpp2"),
            None,
            vec![tile_2bpp()],
        );
        assert_bytes(
            &data,
            16,
            &[(0, &[0x5E, 0x81]), (8, &[0x3C, 0x80]), (15, &[0x80])],
        );
    }

    /// Planes 0 and 1 interleaved on each row (same as the Game Boy)
    #[test]
    fn super_famicom_2bpp() {
        let data = serialize(
            System::SuperFamicom,
            Background,
            Some("bpp2"),
            None,
            vec![tile_2bpp()],
        );
        assert_bytes(
            &data,
            16,
            &[(0, &[0x5E, 0x3C, 0x81, 0x80]), (14, &[0x00, 0x80])],
        );
    }

    /// Planes 0 and 1 interleaved on each row, followed by planes 2 and 3
    #[test]
    fn super_famicom_4bpp() {
        let data = serialize(
            System::SuperFamicom,
            Background,
            Some("bpp4"),
            None,
            vec![tile_4bpp()],
        );
        assert_bytes(
            &data,
            32,
            &[
                (0, &[0x55, 0x33, 0x81, 0x80]),
                (16, &[0x0F, 0x00, 0x80, 0xC0]),
                (30, &[0x80, 0x00]),
            ],
        );
    }

    /// Four consecutive pairs of interleaved planes
    #[test]
    fn super_famicom_8bpp() {
        let data = serialize(
            System::SuperFamicom,
            Background,
            Some("bpp8"),
            None,
            vec![tile_8bpp()],
        );
        assert_bytes(
            &data,
            64,
            &[
                (0, &[0x55, 0x33, 0x81, 0x80]),
                (16, &[0x0F, 0x00, 0x80, 0x80]),
                (32, &[0x00, 0x00, 0xC0, 0xA0]),
                (48, &[0x00, 0x00, 0x90, 0x88]),
                (62, &[0x80, 0x00]),
            ],
        );
    }

    /// 1 byte per pixel, from left to right
    #[test]
    fn super_famicom_mode7() {
        let data = serialize(
            System::SuperFamicom,
            Background,
            Some("mode7"),
            None,
            vec![tile_8bpp()],
        );
        assert_bytes(
            &data,
            64,
            &[
                (0, &[0, 1, 2, 3, 4, 5, 6, 7]),
                (8, &[0xFF, 0x10, 0x20, 0x40, 0x80, 0, 0, 1]),
                (56, &[0x40]),
            ],
        );
    }

    /// Planes 0 and 1 interleaved on each row
    #[test]
    fn game_boy() {
        for system in [System::GameBoy, System::GameBoyColor] {
            let data = serialize(system, Background, None, None, vec![tile_2bpp()]);
            assert_bytes(
                &data,
                16,
                &[(0, &[0x5E, 0x3C, 0x81, 0x80]), (14, &[0x00, 0x80])],
            );
        }
    }

    /// 1 little-endian halfword per row, leftmost pixel in bits 0-1
    #[test]
    fn virtual_boy() {
        let data = serialize(
            System::VirtualBoy,
            Background,
            None,
            None,
            vec![tile_2bpp()],
        );
        assert_bytes(
            &data,
            16,
            &[(0, &[0xE4, 0x1F, 0x03, 0x40]), (14, &[0x02, 0x00])],
        );
    }

    /// Same layout as the Super Famicom in 4bpp
    #[test]
    fn pc_engine_background() {
        let data = serialize(System::PcEngine, Background, None, None, vec![tile_4bpp()]);
        assert_bytes(
            &data,
            32,
            &[
                (0, &[0x55, 0x33, 0x81, 0x80]),
                (16, &[0x0F, 0x00, 0x80, 0xC0]),
                (30, &[0x80, 0x00]),
            ],
        );
    }

    /// 4 consecutive planes of 16 little-endian words, leftmost pixel in bit 15
    #[test]
    fn pc_engine_sprite() {
        let data = serialize(
            System::PcEngine,
            Foreground,
            None,
            None,
            vec![tile_4bpp_16x16()],
        );
        assert_bytes(
            &data,
            128,
            &[
                (0, &[0x55, 0x55, 0x01, 0x80]),
                (32, &[0x33, 0x33, 0x00, 0x80]),
                (64, &[0x0F, 0x0F, 0x00, 0x80]),
                (94, &[0x00, 0x80]),
                (96, &[0xFF, 0x00, 0x00, 0xC0]),
            ],
        );
    }

    /// 4bpp packed (WonderSwan Color): 2 pixels per byte, left pixel in the high nybble
    #[test]
    fn wonder_swan() {
        let data = serialize(
            System::WonderSwan,
            Background,
            None,
            None,
            vec![tile_4bpp()],
        );
        assert_bytes(
            &data,
            32,
            &[
                (0, &[0x01, 0x23, 0x45, 0x67]),
                (4, &[0xF8, 0x00, 0x00, 0x01]),
                (28, &[0x40]),
            ],
        );
    }

    /// 4 bytes per row, one for each plane, leftmost pixel in bit 7
    #[test]
    fn master_system() {
        let data = serialize(
            System::MasterSystem,
            Background,
            None,
            None,
            vec![tile_4bpp()],
        );
        assert_bytes(
            &data,
            32,
            &[
                (0, &[0x55, 0x33, 0x0F, 0x00]),
                (4, &[0x81, 0x80, 0x80, 0xC0]),
                (28, &[0x00, 0x00, 0x80, 0x00]),
            ],
        );
    }

    /// 2 pixels per byte, left pixel in the high nybble
    #[test]
    fn mega_drive() {
        let data = serialize(System::MegaDrive, Background, None, None, vec![tile_4bpp()]);
        assert_bytes(
            &data,
            32,
            &[
                (0, &[0x01, 0x23, 0x45, 0x67]),
                (4, &[0xF8, 0x00, 0x00, 0x01]),
                (28, &[0x40]),
            ],
        );
    }

    /// 1 little-endian word per row, leftmost pixel in bits 14-15
    #[test]
    fn neo_geo_pocket() {
        let data = serialize(
            System::NeoGeoPocket,
            Background,
            None,
            None,
            vec![tile_2bpp()],
        );
        assert_bytes(
            &data,
            16,
            &[(0, &[0xF4, 0x1B, 0x01, 0xC0]), (14, &[0x00, 0x80])],
        );
    }

    /// Right half of the tile (64 bytes) followed by the left half.
    /// 4 bytes per row, leftmost pixel in bit 0.
    ///
    /// This expects the C ROM pair interleaved byte by byte: planes 0, 2, 1, 3
    /// (C1 holds planes 0 and 1, C2 holds planes 2 and 3).
    /// Adapt this test if you choose to output C1 and C2 separately.
    #[test]
    fn neo_geo() {
        let data = serialize(
            System::NeoGeo,
            Foreground,
            None,
            None,
            vec![tile_4bpp_16x16()],
        );
        assert_bytes(
            &data,
            128,
            &[
                (0, &[0xAA, 0xF0, 0xCC, 0xFF]),
                (4, &[0x80, 0x00, 0x00, 0x00]),
                (64, &[0xAA, 0xF0, 0xCC, 0x00]),
                (68, &[0x01, 0x01, 0x01, 0x03]),
                (124, &[0x00, 0x01, 0x00, 0x00]),
            ],
        );
    }

    // MARK: Large sprites

    /// Two complete 8x8 tiles: top then bottom
    #[test]
    fn famicom_sprite_8x16() {
        assert_cells(System::Famicom, "8x16", 8, [1, 2], 0b11, &[(0, 0), (0, 1)]);
    }

    /// Two complete 8x8 tiles: top then bottom
    #[test]
    fn game_boy_sprite_8x16() {
        for system in [System::GameBoy, System::GameBoyColor] {
            assert_cells(system, "8x16", 8, [1, 2], 0b11, &[(0, 0), (0, 1)]);
        }
    }

    /// Two complete 8x8 tiles: top then bottom
    #[test]
    fn master_system_sprite_8x16() {
        assert_cells(
            System::MasterSystem,
            "8x16",
            8,
            [1, 2],
            0b1111,
            &[(0, 0), (0, 1)],
        );
    }

    /// 8x8 cells ordered column by column
    #[test]
    fn mega_drive_sprite_16x16() {
        let order = [(0, 0), (0, 1), (1, 0), (1, 1)];
        assert_cells(System::MegaDrive, "16x16", 8, [2, 2], 0b1111, &order);
    }

    /// 16x16 cells ordered row by row
    #[test]
    fn pc_engine_sprite_32x32() {
        let order = [(0, 0), (1, 0), (0, 1), (1, 1)];
        assert_cells(System::PcEngine, "32x32", 16, [2, 2], 0b1111, &order);
    }

    // MARK: Flipping

    /// Horizontal flip mirrors the columns, vertical flip mirrors the rows
    #[test]
    fn flip_axes() {
        let flipped = |flip| {
            let tile = tile_2bpp().flip(flip);
            serialize(System::GameBoy, Background, None, None, vec![tile])
        };

        assert_bytes(
            &flipped(Flip::Horizontal),
            16,
            &[(0, &[0x7A, 0x3C, 0x81, 0x01]), (14, &[0x00, 0x01])],
        );
        assert_bytes(
            &flipped(Flip::Vertical),
            16,
            &[(0, &[0x00, 0x80]), (12, &[0x81, 0x80, 0x5E, 0x3C])],
        );
    }
}
