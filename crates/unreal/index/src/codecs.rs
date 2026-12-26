// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::fmt;

use urtext_blocks::Codec;
use urtext_cursor::Refused;

/// The codecs that a pak or container names, by the number its entries use: 0 for no compression, then each name from
/// 1.
pub struct Codecs(Vec<(String, Option<Codec>)>);

impl fmt::Debug for Codecs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Codecs").finish_non_exhaustive()
    }
}

impl Codecs {
    /// Creates the list from `names`, the first of which gets number 1.
    pub fn new<N: AsRef<str>>(names: impl IntoIterator<Item = N>) -> Codecs {
        Codecs(names.into_iter().map(|name| (name.as_ref().to_string(), named(name.as_ref()))).collect())
    }

    /// Returns codec `n`. Fails with [`Refused::Compression`] if no name has that number or this crate does not know
    /// it.
    pub fn get(&self, n: u32) -> Result<Codec, Refused> {
        let unread = |name: &str| Refused::Compression(name.to_string());
        let (name, codec) = (n as usize).checked_sub(1).and_then(|n| self.0.get(n)).filter(|(name, _)| !name.is_empty()).ok_or_else(|| unread("unnamed"))?;
        codec.ok_or_else(|| unread(name))
    }
}

/// Returns the names in `bytes`, each padded with zeros to `width` bytes. A name may be empty.
pub fn codec_names(bytes: &[u8], width: usize) -> impl Iterator<Item = Cow<'_, str>> {
    bytes.chunks_exact(width.max(1)).map(|name| String::from_utf8_lossy(name.split(|&b| b == 0).next().unwrap_or_default()))
}

fn named(name: &str) -> Option<Codec> {
    let codecs = [("Oodle", Codec::Oodle), ("LZ4", Codec::Lz4), ("Zlib", Codec::Zlib), ("Gzip", Codec::Gzip), ("Zstd", Codec::Zstd)];
    codecs.into_iter().find(|(known, _)| known.eq_ignore_ascii_case(name)).map(|(_, codec)| codec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_codec_is_told_by_its_number_among_those_named_and_one_not_known_is_refused_by_name() {
        let codecs = Codecs::new(codec_names(b"zlib\0\0\0\0\0\0\0\0\0\0\0\0Custom\0\0Oodle\0\0\0", 8));
        let refused = |name: &str| Err(Refused::Compression(name.to_string()));
        assert_eq!([0, 1, 2, 3, 4, 5].map(|n| codecs.get(n)), [refused("unnamed"), Ok(Codec::Zlib), refused("unnamed"), refused("Custom"), Ok(Codec::Oodle), refused("unnamed")]);
    }
}
