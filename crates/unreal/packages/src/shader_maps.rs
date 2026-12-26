// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::ops::Range;

use crate::{property, Export, Frozen, Header, Material, Object};
use urtext_cursor::{Cursor, Refused};

const HEADER: usize = 40;
const NO_INDEX: i32 = -1;

/// A shader map a cooked material keeps inline: where its frozen resource lies in the export's bytes, which hold the
/// hash a shader library names the map by, and each texture its uniform buffer binds by the parameter's name, in the
/// order a shader's resource table counts them (resource `2k` is entry `k`), none for a texture no parameter names.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct InlineMap {
    /// Where its resource lies in the export's bytes.
    pub at: Range<usize>,
    /// Each 2D texture its uniform buffer binds, by its parameter's name.
    pub textures: Vec<Option<String>>,
}

/// The place among a material's inline shader map's textures ([`InlineMap::textures`]) of the material resource
/// `resource` a shader's bind names: each texture's resource is followed by its sampler's, so resource `2k` is texture `k`; none
/// for a sampler's.
pub fn texture_parameter_of(resource: u32) -> Option<usize> {
    resource.is_multiple_of(2).then_some(resource as usize / 2)
}

impl InlineMap {
    /// Every shader map `object` keeps inline, where it is a material or an instance of one; none where it is neither. Refused
    /// where its package's [`crate::Departures`] do not say how its engine froze them.
    pub fn read(object: Object) -> Result<Option<Vec<InlineMap>>, Refused> {
        match object.is_a(Material::CLASSES) {
            true => inline_maps(object.header(), object.export(), object.data()?).map(Some),
            false => Ok(None),
        }
    }
}

fn inline_maps(package: &Header, export: &Export, data: &[u8]) -> Result<Vec<InlineMap>, Refused> {
    let frozen = package.departures().frozen.ok_or(Refused::unsupported("a shader map frozen in a layout not stated"))?;
    package.four()?;
    let mut c = Cursor::new(data);
    property::stated(&mut c, package, property::of(package, export), |_| Ok(()))?;
    if c.bool()? {
        c.skip(16)?;
    }
    if c.at() == data.len() {
        return Ok(Vec::new());
    }
    let resources = c.count()?;
    let names = (0..c.count()?).map(|_| {
        let name = c.named()?.into_owned();
        c.skip(4)?;
        Ok(name)
    });
    let names: Vec<String> = names.collect::<Result<_, Refused>>()?;
    if c.count()? != resources {
        return Err(Refused::Layout("a material's shader maps, located otherwise than counted"));
    }
    let located: Vec<usize> = (0..resources).map(|_| Ok((c.u32()? as usize, c.skip(2)?).0)).collect::<Result<_, Refused>>()?;
    c.skip(8)?;
    let base = c.at();
    let mut starts: Vec<usize> = located.iter().map(|offset| base + offset).collect();
    starts.sort_unstable();
    if starts.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(Refused::Layout("two shader maps in one place"));
    }
    let end = |start: usize| starts.get(starts.partition_point(|&next| next <= start)).copied().unwrap_or(data.len());
    located.into_iter().map(|offset| map(data, base + offset..end(base + offset), &names, &frozen)).collect()
}

fn map(data: &[u8], at: Range<usize>, names: &[String], frozen: &Frozen) -> Result<InlineMap, Refused> {
    let mut c = Cursor::new(data.get(..at.end).ok_or(Refused::Short)?);
    c.seek(at.start)?;
    if c.u32()? != 1 {
        return Err(Refused::Layout("a material resource's header"));
    }
    c.seek(at.start + HEADER)?;
    let size = c.u32()? as usize;
    let content = c.take(size)?;
    let (vtables, scripts) = (c.u32()?, c.u32()?);
    c.skip(4)?;
    for _ in 0..vtables {
        c.skip(8)?;
        let patches = c.u32()? as usize;
        c.skip(patches.checked_mul(8).ok_or(Refused::Short)?)?;
    }
    let (mut spelled, mut patched) = (Vec::new(), Vec::new());
    for at in 0..scripts {
        let (index, number, patches) = (c.u32()? as usize, c.u32()?, c.u32()?);
        let name = names.get(index).ok_or(Refused::Layout("a frozen name outside its map"))?;
        spelled.push(crate::header::spell(name, number));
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
    let first = (pointer & 1 == 1).then(|| frozen.textures as i64 + (pointer >> 1)).and_then(|first| usize::try_from(first).ok());
    let first = first.ok_or(Refused::Layout("a frozen array's pointer"))?;
    let count = usize::try_from(count).map_err(|_| Refused::Layout("a frozen array's count"))?;
    (0..count)
        .map(|k| {
            let at = first + k * frozen.entry;
            c.seek(at + 12)?;
            if c.i32()? != NO_INDEX {
                return Err(Refused::Layout("a texture parameter's index"));
            }
            let patch = patched.get(patched.partition_point(|(place, _)| *place < at)).filter(|(place, _)| *place == at);
            Ok(patch.map(|(_, name)| spelled[*name].to_string()))
        })
        .collect()
}
