// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

const END: u32 = u32::MAX;

fn table(words: &[u32]) -> Vec<u8> {
    let mut out = (words.len() as u32).to_le_bytes().to_vec();
    words.iter().for_each(|word| out.extend(word.to_le_bytes()));
    out
}

pub(super) fn head(textures: &[u32]) -> Vec<u8> {
    let mut out = 0x11u32.to_le_bytes().to_vec();
    out.extend(table(&[0, 0, END]));
    out.extend(table(&[2, 0, 0x0000_0100, END]));
    out.extend(table(&[]));
    out.extend(table(&[0xaaaa_aaaa, 0xbbbb_bbbb]));
    out.extend(table(textures));
    out
}

pub(super) fn tail(names: &[&str]) -> Vec<u8> {
    let mut entry = (names.len() as u32).to_le_bytes().to_vec();
    for name in names {
        entry.extend((name.len() as u32 + 1).to_le_bytes());
        entry.extend(name.as_bytes());
        entry.push(0);
    }
    let mut out = vec![b'p'];
    out.extend(2u32.to_le_bytes());
    out.extend([7, 11]);
    out.push(b'u');
    out.extend((entry.len() as u32).to_le_bytes());
    out.extend(entry);
    let total = out.len() as u32 + 4;
    out.extend(total.to_le_bytes());
    out
}

fn bind(register: u32, buffer: &str, resource: u32) -> TextureBind {
    TextureBind { register, buffer: buffer.into(), resource }
}

#[test]
fn a_texture_map_binds_each_register_to_its_buffers_resource_past_the_buffers_offsets_and_end_tokens() {
    let map = [0, 2, 0x0100_0000, END, 0x0100_0e07, 0x0100_1008, END];
    let read = texture_binds(&head(&map), &tail(&["View", "Material"])).unwrap();
    assert_eq!(read, [bind(0, "Material", 0), bind(7, "Material", 14), bind(8, "Material", 16)]);
}

#[test]
fn a_shader_whose_tables_stop_short_of_its_container_or_bind_an_unnamed_buffer_is_refused() {
    let mut longer = head(&[0, 0]);
    longer.extend([0; 4]);
    assert!(texture_binds(&longer, &tail(&["View"])).is_err());
    assert!(texture_binds(&head(&[0, 0, 0x0200_0000, END]), &tail(&["View", "Material"])).is_err());
}

#[test]
fn a_shader_binding_no_texture_from_a_buffer_has_none() {
    assert_eq!(texture_binds(&[0; 24], &tail(&[])), Ok(Vec::new()));
}

#[test]
fn a_texture_resource_is_its_inline_maps_entry_at_half_its_place_and_a_samplers_is_none() {
    assert_eq!([0, 14, 15].map(crate::parameter_of), [Some(0), Some(7), None]);
}
