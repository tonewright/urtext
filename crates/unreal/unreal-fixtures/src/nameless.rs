// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::W;

/// Returns the header of an object or a struct without property names. Each of `slots` is a property's index,
/// ascending, and whether its value is zero and so left out.
pub fn nameless(slots: &[(u32, bool)]) -> Vec<u8> {
    let (mut runs, mut next): (Vec<(u32, Vec<bool>)>, u32) = (Vec::new(), 0);
    for &(slot, zero) in slots {
        let mut skipped = slot - next;
        while skipped > 127 {
            runs.push((127, Vec::new()));
            skipped -= 127;
        }
        match runs.last_mut() {
            Some((_, held)) if skipped == 0 && held.len() < 127 => held.push(zero),
            _ => runs.push((skipped, vec![zero])),
        }
        next = slot + 1;
    }
    if runs.is_empty() {
        runs.push((0, Vec::new()));
    }
    let (mut w, mut bits, last) = (W::default(), Vec::new(), runs.len() - 1);
    for (n, (skipped, held)) in runs.iter().enumerate() {
        let masked = held.contains(&true);
        w.u16((*skipped | u32::from(masked) << 7 | u32::from(n == last) << 8 | (held.len() as u32) << 9) as u16);
        if masked {
            bits.extend(held);
        }
    }
    let mut mask = vec![0u8; if bits.len() > 16 { 4 * bits.len().div_ceil(32) } else { bits.len().div_ceil(8) }];
    bits.iter().enumerate().filter(|(_, zero)| **zero).for_each(|(n, _)| mask[n / 8] |= 1 << (n % 8));
    w.0.extend(mask);
    w.0
}

/// Writes a property's tag as Unreal 5.4 and later do. Names are indices into the name map. `kinds` is the type: its
/// name and its number of parameters, then the same for each parameter.
pub fn complete(w: &mut W, name: u32, kinds: &[(u32, u32)], size: usize, flags: u8) {
    w.u32(name).u32(0);
    for &(kind, inner) in kinds {
        w.u32(kind).u32(0).u32(inner);
    }
    w.i32(size as i32).u8(flags);
}
