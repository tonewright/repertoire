// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inspect installed libraries without claiming, repairing or migrating their files.
//!
//! The default feature exposes a read-only source and immutable snapshots. Hosts that
//! only compare existing stamps can select the `stamp` feature alone.

pub use repertoire_layout as layout;

/// Interpret a declared installed ID. Preserve the exact spelling of any nonblank value.
pub fn declared_id(value: &str) -> Option<&str> {
    (!value.trim().is_empty()).then_some(value)
}
#[cfg(feature = "stamp")]
pub mod stamp;

#[cfg(feature = "inspection")]
mod inspection;
#[cfg(feature = "inspection")]
pub use inspection::{
    Child, Directory, Entry, Failure, Gap, Limits, Resolution, Selection, Snapshot, Source,
    inspect, inspect_with_limits,
};
#[cfg(feature = "inspection")]
mod documents;
#[cfg(feature = "inspection")]
pub use documents::{
    Description, Document, ExportInfo, Header, Issue, ProfileInfo, Provenance, Revision, StateInfo,
};

#[cfg(feature = "inspection")]
pub use file_version::Standing;
#[cfg(feature = "inspection")]
pub use stave_doc::Span;
