// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// More places than hashes, so that most of what is no hash is told by one look: so many times as many, and never fewer than fit
// in a core's own cache.
const PLACES: usize = 4;
const LEAST: usize = 1 << 16;

/// The hashes of a library's maps, found by their bytes. A file chooses what they are, so they are found by their order, which
/// none can crowd past a search of all by halves.
pub(super) struct Hashes {
    bytes: Vec<u8>,
    width: usize,
    // Each map by its hash's order, beside the first eight bytes of it, and where those of each first few bits begin.
    order: Vec<u32>,
    keys: Vec<u64>,
    starts: Vec<u32>,
    shift: u32,
}

fn key(hash: &[u8]) -> Option<u64> {
    hash.first_chunk().copied().map(u64::from_be_bytes)
}

impl Hashes {
    /// Those `bytes` holds one after another, each of `width`, eight or more.
    pub(super) fn new(bytes: Vec<u8>, width: usize) -> Hashes {
        let mut held: Vec<(u64, u32)> = bytes.chunks_exact(width).zip(0..).filter_map(|(hash, map)| Some((key(hash)?, map))).collect();
        held.sort_unstable_by(|a, b| a.0.cmp(&b.0).then_with(|| of(&bytes, width, a.1).cmp(of(&bytes, width, b.1))).then(a.1.cmp(&b.1)));
        let bits = (held.len() * PLACES).max(LEAST).next_power_of_two().trailing_zeros();
        let shift = u64::BITS - bits;
        let mut starts = Vec::with_capacity((1 << bits) + 1);
        for (n, (key, _)) in held.iter().enumerate() {
            starts.resize(starts.len().max((key >> shift) as usize + 1), n as u32);
        }
        starts.resize((1 << bits) + 1, held.len() as u32);
        let (keys, order) = held.into_iter().unzip();
        Hashes { bytes, width, order, keys, starts, shift }
    }

    pub(super) fn get(&self, map: usize) -> &[u8] {
        &self.bytes[map * self.width..][..self.width]
    }

    /// Each place in `bytes` where the hash of a map lies, and that map.
    pub(super) fn in_bytes<'b>(&'b self, bytes: &'b [u8]) -> impl Iterator<Item = (usize, usize)> + 'b {
        let starts = bytes.len().checked_sub(self.width).map_or(0, |last| last + 1);
        bytes.windows(8).zip(0..starts).filter(|(first, _)| key(first).is_some_and(|key| self.held(key).is_some())).filter_map(|(_, at)| Some((self.find(&bytes[at..][..self.width])?, at)))
    }

    // Which of the keys in their order may be `key`, where any is.
    #[inline]
    fn held(&self, key: u64) -> Option<(usize, usize)> {
        let &[from, to] = self.starts[(key >> self.shift) as usize..].first_chunk()?;
        (from != to).then_some((from as usize, to as usize))
    }

    /// The first map `hash` names.
    pub(super) fn find(&self, hash: &[u8]) -> Option<usize> {
        let key = key(hash).filter(|_| hash.len() == self.width)?;
        let (from, to) = self.held(key)?;
        let keys = &self.keys[from..to];
        let first = from + if keys.len() == 1 { usize::from(keys[0] < key) } else { keys.partition_point(|&held| held < key) };
        if self.keys.get(first) != Some(&key) {
            return None;
        }
        let alike = &self.order[first..to];
        let map = *alike.get(alike.partition_point(|&map| of(&self.bytes, self.width, map) < hash))? as usize;
        (self.get(map) == hash).then_some(map)
    }
}

fn of(bytes: &[u8], width: usize, map: u32) -> &[u8] {
    &bytes[map as usize * width..][..width]
}
