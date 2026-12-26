// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// Decides for each file name in one folder whether [`Keep`] keeps the file.
pub type KeptNames<'k> = Box<dyn Fn(&str) -> bool + 'k>;

/// Selects the files to keep while an index is read. Any `Fn(&str) -> bool` that takes a file's whole path implements
/// this.
///
/// [`Keep::folder`] is called for a folder, then the function it returns for each file name in that folder. Paks before
/// version 10 list whole paths, so the same folder may be asked for more than once.
pub trait Keep: Sync {
    /// Returns the function that decides the names in `folder`, or `None` to keep nothing in it. `folder` begins with
    /// the mount point and ends with `/`.
    fn folder<'k>(&'k self, folder: &'k str) -> Option<KeptNames<'k>>;
}

/// Keeps every file.
#[derive(Clone, Copy, Debug, Default)]
pub struct All;

impl Keep for All {
    fn folder<'k>(&'k self, _: &'k str) -> Option<KeptNames<'k>> {
        Some(Box::new(|_| true))
    }
}

impl<F: Fn(&str) -> bool + Sync> Keep for F {
    fn folder<'k>(&'k self, folder: &'k str) -> Option<KeptNames<'k>> {
        Some(Box::new(move |name: &str| self(&format!("{folder}{name}"))))
    }
}
