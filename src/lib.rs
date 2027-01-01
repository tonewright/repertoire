//! Inspect installed libraries without claiming, repairing or migrating their files.
//!
//! The default feature exposes a read-only source and immutable snapshots. Hosts that
//! only compare existing stamps can select the `stamp` feature alone.

pub use repertoire_layout as layout;
#[cfg(feature = "stamp")]
pub mod stamp;

#[cfg(feature = "inspection")]
mod inspection;
#[cfg(feature = "inspection")]
pub use inspection::{
    Child, Directory, Entry, Failure, Limits, Snapshot, Source, inspect, inspect_with_limits,
};
#[cfg(feature = "inspection")]
mod documents;
#[cfg(feature = "inspection")]
pub use documents::{Description, Document, Issue, Provenance, Revision};

#[cfg(feature = "inspection")]
pub use file_version::Standing;
#[cfg(feature = "inspection")]
pub use stave_doc::Span;
