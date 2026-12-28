// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::error::Error;

use urtext_unity::{ScrambleTables, Trees};

/// Reads the tables that `URTEXT_TABLES` names, if it is set.
pub fn tables() -> Result<Option<ScrambleTables>, Box<dyn Error>> {
    let text = std::env::var_os("URTEXT_TABLES").map(std::fs::read_to_string).transpose()?;
    Ok(text.map(|text| text.parse()).transpose()?)
}

/// Supplies `trees` with the layouts that `URTEXT_LAYOUTS` names, if it is set.
pub fn layouts(trees: &Trees) -> Result<(), Box<dyn Error>> {
    let Some(layouts) = std::env::var_os("URTEXT_LAYOUTS") else { return Ok(()) };
    for layout in trees.supply(&std::fs::read_to_string(layouts)?)? {
        println!("class {}: {}", layout.kind.class, match layout.matches_hash {
            Some(true) => "has the engine's hash",
            Some(false) => "has not the engine's hash",
            None => "is of a script, whose hash cannot be checked",
        });
    }
    Ok(())
}
