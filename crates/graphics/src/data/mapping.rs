//! Map a given tile to a target index

use crate::{
    data::coords::{Coords, ImgTileDim},
    manifest::CharacterRange,
};
use std::{collections::HashMap, sync::Arc};

/// Enforce a fixed mapping between a tile position and a target index
#[derive(Default, Debug, Clone)]
pub struct CharacterMapping(pub(crate) Arc<HashMap<Coords, usize>>);

impl CharacterMapping {
    /// Create a new mapping from a hashmap
    #[inline]
    pub fn new(data: HashMap<Coords, usize>) -> Self {
        Self(Arc::new(data))
    }

    /// Create mapping from a list of ranges
    pub fn from_ranges(dimensions: ImgTileDim, ranges: &[CharacterRange]) -> Self {
        // evaluate the number of entries to generate
        let count = ranges.iter().fold(0usize, |acc, range| acc + range.size());

        // Convert the ranges into explicit mapping
        // between a tile position and a target index.
        let mut out = HashMap::with_capacity(count);
        for range in ranges.iter() {
            for i in range.start..range.end {
                let c = dimensions.map_size.index_to_vec2(i);
                out.insert(c, range.target + (i - range.start));
            }
        }

        Self::new(out)
    }
}
