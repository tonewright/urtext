// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use kraken_fixtures::{chunk, quantum, stream};

mod blocks;
mod lz;
mod refused;
mod streams;

fn decoded(src: &[u8], len: usize) -> Result<Vec<u8>, Corrupt> {
    let mut out = vec![0; len];
    Decoder::default().decode(src, &mut out)?;
    Ok(out)
}
