// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// What decides each name of a folder a `Keep` keeps.
pub type KeptNames<'k> = Box<dyn Fn(&str) -> bool + 'k>;

/// What a walk of an index keeps, asked once of each folder and then of each name in it, and again where an index that
/// lists whole paths, a pak's before version 10, comes back to a folder; any `Fn(&str) -> bool` over a file's whole
/// path is one.
pub trait Keep: Sync {
    /// What decides the names of `folder`, the mount point and the folder with its `/`; none where it keeps none.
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
