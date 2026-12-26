// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use urtext_unreal_fixtures::shader;

const END: u32 = u32::MAX;

fn binds(textures: &[u32], buffers: &[&str]) -> Result<Vec<TextureBind>, Refused> {
    let (head, tail) = shader(textures, buffers);
    texture_binds(&head, &tail)
}

fn bind(register: u32, buffer: &str, resource: u32) -> TextureBind {
    TextureBind { register, buffer: buffer.into(), resource }
}

#[test]
fn a_texture_map_binds_each_register_to_its_buffers_resource_past_the_buffers_offsets_and_end_tokens() {
    let map = [0, 2, 0x0100_0000, END, 0x0100_0e07, 0x0100_1008, END];
    let read = binds(&map, &["View", "Material"]).unwrap();
    assert_eq!(read, [bind(0, "Material", 0), bind(7, "Material", 14), bind(8, "Material", 16)]);
}

#[test]
fn a_shader_whose_tables_stop_short_of_its_container_or_bind_an_unnamed_buffer_is_refused() {
    let (mut longer, tail) = shader(&[0, 0], &["View"]);
    longer.extend([0; 4]);
    assert!(texture_binds(&longer, &tail).is_err());
    assert!(binds(&[0, 0, 0x0200_0000, END], &["View", "Material"]).is_err());
}

#[test]
fn a_shader_binding_no_texture_from_a_buffer_has_none() {
    assert_eq!(texture_binds(&[0; 24], &shader(&[], &[]).1), Ok(Vec::new()));
}
