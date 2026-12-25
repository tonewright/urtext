// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the reader named over every file of a folder, as a fuzz run left them: for a coverage report, or under Miri.

fn main() -> std::io::Result<()> {
    let mut asked = std::env::args().skip(1);
    let (name, folder) = asked.next().zip(asked.next()).expect("a reader, and a folder of its inputs");
    let (_, reader) = spoilt::READERS.into_iter().find(|(reader, _)| *reader == name).expect("a reader of that name");
    let (mut run, mut read) = (0, 0);
    for file in std::fs::read_dir(folder)? {
        read += usize::from(reader(&std::fs::read(file?.path())?));
        run += 1;
    }
    println!("{name}: {run} run, {read} read");
    Ok(())
}
