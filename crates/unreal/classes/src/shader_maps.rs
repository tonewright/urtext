// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::ops::Range;

use urtext_cursor::{Cursor, Refused};
use urtext_fields::Fields;
use urtext_names::numbered;
use urtext_packages::{Body, Frozen, Object};

use crate::material::Material;

// The identity and the layout of a map, before the size of its content.
const HEADER: usize = 40;
// Where a parameter has its index, after its name.
const INDEX: usize = 12;
const NO_INDEX: i32 = -1;

/// A shader map that a cooked material keeps inline, in its own bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct InlineMap {
    /// The byte range of its frozen resource in [`Object::data`], which includes the hash a shader library names it by.
    pub at: Range<usize>,
    /// The 2D textures its uniform buffer binds, each by its parameter's name, or `None` if no parameter names it.
    /// [`texture_parameter_of`] finds the entry of a shader's resource.
    pub textures: Vec<Option<String>>,
}

/// Returns the index in [`InlineMap::textures`] of the material resource `resource` that a shader binds. Each texture
/// is followed by its sampler, so resource `2k` is texture `k`. Returns `None` for a sampler.
pub fn texture_parameter_of(resource: u32) -> Option<usize> {
    resource.is_multiple_of(2).then_some(resource as usize / 2)
}

impl InlineMap {
    /// Reads the shader maps that `object` keeps inline. Returns `None` if it is neither a material nor an instance.
    /// Fails if [`Departures::frozen`](urtext_packages::Departures::frozen) is not set, and for a package of Unreal 5.
    pub fn read(object: Object) -> Result<Option<Vec<InlineMap>>, Refused> {
        match object.is_a(Material::CLASSES) {
            true => inline_maps(object).map(Some),
            false => Ok(None),
        }
    }
}

fn inline_maps(object: Object) -> Result<Vec<InlineMap>, Refused> {
    let (mut c, data) = (Body::of(object)?, object.data()?);
    let frozen = c.departures().frozen.ok_or(Refused::unsupported("a material's shader map, unless its layout is given in `Departures::frozen`,"))?;
    // What follows a material's properties is known for Unreal 4 only.
    c.versions().need_four()?;
    c.properties(|_| Ok(()))?;
    if c.left() == 0 {
        return Ok(Vec::new());
    }
    let resources = c.count()?;
    let names = (0..c.count()?).map(|_| {
        let name = c.named()?.into_owned();
        // Two hashes of the name.
        c.skip(4)?;
        Ok(name)
    });
    let names: Vec<String> = names.collect::<Result<_, Refused>>()?;
    if c.count()? != resources {
        return Err(Refused::Malformed("the count of a material's shader maps"));
    }
    // The feature level and the quality follow each place.
    let located: Vec<usize> = (0..resources).map(|_| Ok((c.u32()? as usize, c.skip(2)?).0)).collect::<Result<_, Refused>>()?;
    // Not needed, and not looked into.
    c.skip(8)?;
    let base = c.at();
    let mut starts: Vec<usize> = located.iter().map(|offset| base + offset).collect();
    starts.sort_unstable();
    if starts.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(Refused::Malformed("the place of a shader map that overlaps another"));
    }
    let end = |start: usize| starts.get(starts.partition_point(|&next| next <= start)).copied().unwrap_or(data.len());
    located.into_iter().map(|offset| map(data, base + offset..end(base + offset), &names, &frozen)).collect()
}

fn map(data: &[u8], at: Range<usize>, names: &[String], frozen: &Frozen) -> Result<InlineMap, Refused> {
    let mut c = Cursor::new(data.get(..at.end).ok_or(Refused::Short)?);
    c.seek(at.start)?;
    if c.u32()? != 1 {
        return Err(Refused::Malformed("a material resource's header"));
    }
    c.seek(at.start + HEADER)?;
    let size = c.u32()? as usize;
    let content = c.take(size)?;
    let (vtables, scripts) = (c.u32()?, c.u32()?);
    // The count of a third kind of patch.
    c.skip(4)?;
    for _ in 0..vtables {
        // The hash of a type's name.
        c.skip(8)?;
        let patches = c.u32()? as usize;
        c.skip(patches.checked_mul(8).ok_or(Refused::Short)?)?;
    }
    let (mut spelled, mut patched) = (Vec::new(), Vec::new());
    for at in 0..scripts {
        let (index, number, patches) = (c.u32()? as usize, c.u32()?, c.u32()?);
        let name = names.get(index).ok_or(Refused::Malformed("a frozen name outside its map"))?;
        spelled.push(numbered(name, number));
        for _ in 0..patches {
            patched.push((c.u32()? as usize, at as usize));
        }
    }
    patched.sort_unstable();
    Ok(InlineMap { textures: textures(content, &spelled, &patched, frozen)?, at })
}

fn textures(content: &[u8], spelled: &[Cow<str>], patched: &[(usize, usize)], frozen: &Frozen) -> Result<Vec<Option<String>>, Refused> {
    let mut c = Cursor::new(content);
    c.seek(frozen.textures)?;
    let (pointer, count) = (c.i64()?, c.i32()?);
    if count == 0 {
        return Ok(Vec::new());
    }
    // The lowest bit says that it is frozen, and the others how far from here it points.
    let first = (pointer & 1 == 1).then(|| frozen.textures as i64 + (pointer >> 1)).and_then(|first| usize::try_from(first).ok());
    let first = first.ok_or(Refused::Malformed("a frozen array's pointer"))?;
    let count = usize::try_from(count).map_err(|_| Refused::Malformed("a frozen array's count"))?;
    (0..count)
        .map(|k| {
            let at = first + k * frozen.entry;
            c.seek(at + INDEX)?;
            if c.i32()? != NO_INDEX {
                return Err(Refused::Malformed("a texture parameter's index"));
            }
            let patch = patched.get(patched.partition_point(|(place, _)| *place < at)).filter(|(place, _)| *place == at);
            Ok(patch.map(|(_, name)| spelled[*name].to_string()))
        })
        .collect()
}
