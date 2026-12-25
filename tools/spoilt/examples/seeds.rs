// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes every reader's seeds under the folder named, a folder a reader: where a fuzz run starts.

fn main() -> std::io::Result<()> {
    let folder = std::path::PathBuf::from(std::env::args_os().nth(1).expect("a folder to write to"));
    for (name, _) in spoilt::READERS {
        std::fs::create_dir_all(folder.join(name))?;
        for (n, seed) in spoilt::seeds(name).iter().enumerate() {
            std::fs::write(folder.join(name).join(format!("seed-{n}")), seed)?;
        }
    }
    Ok(())
}
