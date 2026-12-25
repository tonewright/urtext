// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;

use urtext_cursor::{Cursor, Refused};
use urtext_index::{mount_point, Keep, Paths};

const NONE: u32 = u32::MAX;
const FOLDER: usize = 16;
const FILE: usize = 12;
// The engine's own ceiling on a path is 1,024 characters, each of up to three bytes here.
const LONGEST: usize = 3 * 1024;

/// The files a directory index lists and `keep` keeps: their paths, and the chunk each is.
pub(crate) fn walk(bytes: &[u8], chunks: usize, keep: &dyn Keep) -> Result<(Paths, Vec<u32>), Refused> {
    let mut c = Cursor::new(bytes);
    let mount = c.named()?;
    let (folders, files) = (entries::<FOLDER>(&mut c)?, entries::<FILE>(&mut c)?);
    if folders.is_empty() || files.is_empty() {
        return Ok(Default::default());
    }
    let mut folder = mount_point(&mount).ok_or(Refused::Layout("a mount point"))?;
    let mut names: Vec<Cow<str>> = Vec::new();
    for _ in 0..c.count()? {
        names.push(c.named()?);
    }
    let name = |n: u32| names.get(n as usize).map(|name| &name[..]).ok_or(Refused::Layout("a name's number"));

    let (mut paths, mut places) = (Paths::of(bytes.len()), Vec::new());
    let (mut walked, mut listed) = (0, 0);
    // Each folder waits by its number and by how much of the path before it is the folder it lies in.
    let mut waiting = vec![(0, folder.len())];
    while let Some((at, within)) = waiting.pop() {
        walked += 1;
        let [called, child, beside, mut file] = words(folders.get(at as usize).filter(|_| walked <= folders.len()).ok_or(Refused::Layout("a folder's number"))?);
        folder.truncate(within);
        if called != NONE {
            folder.push_str(name(called)?);
            folder.push('/');
        }
        let long = |more: usize| folder.len() + more > LONGEST;
        if long(0) {
            return Err(Refused::Layout("a path's length"));
        }
        let kept = if file == NONE { None } else { keep.folder(&folder) };
        while let (Some(kept), true) = (&kept, file != NONE) {
            listed += 1;
            let [called, next, chunk] = words(files.get(file as usize).filter(|_| listed <= files.len()).ok_or(Refused::Layout("a file's number"))?);
            let name = name(called)?;
            if kept(name) {
                if chunk as usize >= chunks {
                    return Err(Refused::Layout("a file's chunk"));
                }
                if long(name.len()) {
                    return Err(Refused::Layout("a path's length"));
                }
                paths.push(&folder, name)?;
                places.push(chunk);
            }
            file = next;
        }
        if beside != NONE {
            waiting.push((beside, within));
        }
        if child != NONE {
            waiting.push((child, folder.len()));
        }
        drop(kept);
    }
    paths.shrink();
    places.shrink_to_fit();
    Ok((paths, places))
}

fn entries<'a, const N: usize>(c: &mut Cursor<'a>) -> Result<&'a [[u8; N]], Refused> {
    let n = c.count()?;
    Ok(c.take(n.checked_mul(N).ok_or(Refused::Short)?)?.as_chunks().0)
}

fn words<const N: usize, const W: usize>(entry: &[u8; N]) -> [u32; W] {
    std::array::from_fn(|n| u32::from_le_bytes([entry[n * 4], entry[n * 4 + 1], entry[n * 4 + 2], entry[n * 4 + 3]]))
}
