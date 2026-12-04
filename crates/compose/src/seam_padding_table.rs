use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::PaddingMaps;
use texturecraft_texel::{TILE, dilate::NONE};

type Tile = (u32, u32);

/// Exact display padding sources in GPU upload order. Rows index sparse records
/// of destination column, island-local source and source across the seam.
#[derive(Debug)]
pub struct SeamPaddingTable {
    size: (u32, u32),
    words: Vec<u32>,
    reads: BTreeMap<Tile, Vec<Tile>>,
    readers: BTreeMap<Tile, Vec<Tile>>,
}

impl SeamPaddingTable {
    pub fn from_maps(maps: &PaddingMaps) -> Option<Self> {
        const MAX_WORDS: usize = (64 << 20) / size_of::<u32>();
        let (width, height) = maps.size();
        let texels = width.checked_mul(height)? as usize;
        if texels == 0 || maps.flat.src.len() != texels || height as usize >= MAX_WORDS {
            return None;
        }

        let header = height as usize + 1;
        let mut words = vec![0; header];
        let mut crossed = maps.crossed.iter().peekable();
        let tile = |index: u32| ((index % width) / TILE, (index / width) / TILE);
        let mut edges = HashSet::new();
        for (y, row) in maps.flat.src.chunks_exact(width as usize).enumerate() {
            words[y] = ((words.len() - header) / 3) as u32;
            for (x, &local) in row.iter().enumerate() {
                let texel = (y as u32) * width + x as u32;
                if local == NONE || local == texel {
                    continue;
                }
                if words.len() + 3 > MAX_WORDS {
                    return None;
                }
                let across = if crossed.peek().is_some_and(|&&(destination, _)| destination == texel) {
                    crossed.next().map_or(local, |&(_, source)| source)
                } else {
                    local
                };
                words.extend_from_slice(&[x as u32, local, across]);
                let destination = (x as u32 / TILE, y as u32 / TILE);
                for source in [local, across].map(tile) {
                    if destination != source {
                        edges.insert((destination, source));
                    }
                }
            }
        }
        words[height as usize] = ((words.len() - header) / 3) as u32;
        let mut edges: Vec<_> = edges.into_iter().collect();
        edges.sort_unstable();
        let mut reads = BTreeMap::<_, Vec<_>>::new();
        let mut readers = BTreeMap::<_, Vec<_>>::new();
        for (destination, source) in edges {
            reads.entry(destination).or_default().push(source);
            readers.entry(source).or_default().push(destination);
        }
        Some(Self { size: (width, height), words, reads, readers })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn words(&self) -> &[u32] {
        &self.words
    }

    /// Covered sources never read other padding, so this is a single reverse lookup.
    pub fn affected_tiles(&self, changed: &BTreeSet<Tile>) -> BTreeSet<Tile> {
        changed.iter().copied().chain(changed.iter().flat_map(|tile| self.readers.get(tile).into_iter().flatten().copied())).collect()
    }

    pub fn source_tiles(&self, destination: Tile) -> impl Iterator<Item = Tile> + '_ {
        self.reads.get(&destination).into_iter().flatten().copied()
    }

    pub fn bytes(&self) -> usize {
        self.words.capacity() * size_of::<u32>()
            + [&self.reads, &self.readers].into_iter().flat_map(|index| index.values()).map(|tiles| size_of::<Tile>() * (tiles.capacity() + 1)).sum::<usize>()
    }
}
