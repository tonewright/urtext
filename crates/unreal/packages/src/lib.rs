// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Unreal Engine's cooked packages without the engine.
//!
//! A package comes from a pak or an IoStore container. The crate reads its names, imports and exports, any object's
//! properties, and data tables, whose rows are properties. [`Departures`] states what a game changed in its engine.
//!
//! What a class of objects writes after its properties is for its reader, such as those of `urtext-classes`. One is built on
//! [`Body`], which this crate offers to readers and no host needs.

#![warn(missing_debug_implementations)]

mod batch;
mod body;
mod bulk;
mod bundle;
mod departures;
mod header;
mod linked;
mod native;
mod numbers;
mod object;
mod properties;
mod reference;
mod scripts;
mod stated;
mod summary;
mod tag;
mod text;
mod typed;
mod value;
mod versions;

pub use body::Body;
pub use bulk::{Payloads, Place};
pub use bundle::Shared;
pub use departures::{Departures, Frozen};
pub use header::{Export, Header};
pub use numbers::Numbers;
pub use object::{Object, Package};
pub use properties::{find_value, find_value_by, DataTable, Row};
pub use reference::{Name, Reference};
pub use scripts::Scripts;
pub use tag::Tag;
pub use urtext_cursor::Refused;
pub use urtext_fields::Guid;
pub use urtext_ids::PackageId;
pub use urtext_mappings::Mappings;
pub use value::{Property, Value};
pub use versions::{Release, Versions};

#[cfg(test)]
mod tests;
