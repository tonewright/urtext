// SPDX-FileCopyrightText: 2016 Powzix, for ooz
// SPDX-FileCopyrightText: the authors of oozextract
// SPDX-FileCopyrightText: 2026 stringwright, changed
// SPDX-License-Identifier: GPL-3.0-or-later

use super::Head;
use crate::{check, Res};

pub(crate) fn decode(input: &[u8], src: usize, size: usize, dst: &mut [u8], scratch: &mut [u8], depth: u32) -> Res<usize> {
    check(size != 0, "run-length stream")?;
    if size == 1 {
        dst.fill(input[src]);
        return Ok(1);
    }
    let end = src + size;
    if input[src] == 0 {
        unpacked(&input[src + 1..end], dst)?;
        return Ok(size);
    }
    let made = Head::read(input, src, end)?.size;
    check(made <= scratch.len(), "run-length stream")?;
    let (out, nested) = scratch.split_at_mut(made);
    let (used, made) = super::bytes(input, src, end, out, nested, depth)?;
    check(used > 0, "run-length stream")?;
    let raw = size - used;
    check(made + raw <= scratch.len(), "run-length stream")?;
    scratch[made..made + raw].copy_from_slice(&input[src + used..end]);
    unpacked(&scratch[..made + raw], dst)?;
    Ok(size)
}

fn unpacked(cmd: &[u8], dst: &mut [u8]) -> Res<()> {
    let (mut p, mut e, mut d, mut fill) = (0usize, cmd.len(), 0usize, 0u8);
    let mut runs = |d: &mut usize, p: &mut usize, copy: usize, run: usize, fill: u8, e: usize| -> Res<()> {
        check(copy + run <= dst.len() - *d && copy <= e - *p, "run-length stream")?;
        dst[*d..*d + copy].copy_from_slice(&cmd[*p..*p + copy]);
        *p += copy;
        *d += copy;
        dst[*d..*d + run].fill(fill);
        *d += run;
        Ok(())
    };
    while p < e {
        // The last byte is the command, or the high byte of one.
        let c = cmd[e - 1] as usize;
        // A copy of up to 15 bytes, and a run of up to 15.
        if c == 0 || c > 0x2f {
            e -= 1;
            runs(&mut d, &mut p, !c & 0xF, c >> 4, fill, e)?;
        // A copy of up to 63 bytes, and a run of up to 127.
        } else if c >= 0x10 {
            check(e >= p + 2, "run-length stream")?;
            e -= 2;
            let data = u16::from_le_bytes([cmd[e], cmd[e + 1]]) as usize - 0x1000;
            runs(&mut d, &mut p, data & 0x3F, data >> 6, fill, e)?;
        // The byte that runs repeat from here on.
        } else if c == 1 {
            fill = cmd[p];
            p += 1;
            e -= 1;
        // A run, in units of 128 bytes.
        } else if c >= 9 {
            check(e >= p + 2, "run-length stream")?;
            e -= 2;
            let run = (u16::from_le_bytes([cmd[e], cmd[e + 1]]) as usize - (0x900 - 1)) * 128;
            runs(&mut d, &mut p, 0, run, fill, e)?;
        // A copy, in units of 64 bytes.
        } else {
            check(e >= p + 2, "run-length stream")?;
            e -= 2;
            let copy = (u16::from_le_bytes([cmd[e], cmd[e + 1]]) as usize - (0x200 - 1)) * 64;
            runs(&mut d, &mut p, copy, 0, fill, e)?;
        }
    }
    check(p == e && d == dst.len(), "run-length stream")
}
