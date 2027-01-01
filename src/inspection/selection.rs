// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit observation scope and input budgets.

use super::{Failure, Limits, Snapshot, Source};
use std::{path::Path, sync::atomic::AtomicBool};

/// Documents to capture. Each call creates a fresh immutable observation.
#[derive(Clone, Copy, Debug)]
pub struct Selection {
    pub(super) description: bool,
    pub(super) export: bool,
    pub(super) state: bool,
    pub(super) import: bool,
    pub(super) profile: bool,
    pub(super) stamp: bool,
    pub(super) partial: bool,
    pub(super) serial: bool,
    pub(super) limits: Limits,
}

impl Selection {
    /// Only discover folders. By default an inaccessible subtree fails the walk.
    pub fn inventory() -> Self {
        Self {
            description: false,
            export: false,
            state: false,
            import: false,
            profile: false,
            stamp: false,
            partial: false,
            serial: false,
            limits: Limits::default(),
        }
    }

    /// The inventory and each description. No other document is opened.
    pub fn descriptions() -> Self {
        Self {
            description: true,
            ..Self::inventory()
        }
    }

    /// All library and mod documents.
    pub fn all() -> Self {
        Self::descriptions()
            .with_export()
            .with_state()
            .with_import()
            .with_profile()
            .with_stamp()
    }

    /// Include exports for the selected folders.
    #[must_use]
    pub fn with_export(mut self) -> Self {
        self.export = true;
        self
    }
    /// Include state for the selected folders.
    #[must_use]
    pub fn with_state(mut self) -> Self {
        self.state = true;
        self
    }
    /// Include import provenance for the selected folders.
    #[must_use]
    pub fn with_import(mut self) -> Self {
        self.import = true;
        self
    }
    /// Include the library profile.
    #[must_use]
    pub fn with_profile(mut self) -> Self {
        self.profile = true;
        self
    }
    /// Include the library stamp.
    #[must_use]
    pub fn with_stamp(mut self) -> Self {
        self.stamp = true;
        self
    }
    /// Report stable subtree failures in [`Snapshot::gaps`] while browsing.
    /// Root and direct target failures still fail the call.
    #[must_use]
    pub fn allow_gaps(mut self) -> Self {
        self.partial = true;
        self
    }
    /// Apply bounds only to selected inputs.
    #[must_use]
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Keep discovery on the calling thread even if the source supports parallel listing.
    #[must_use]
    pub fn serial(mut self) -> Self {
        self.serial = true;
        self
    }

    /// Observe the selected documents across the library.
    pub fn inspect(self, source: &dyn Source) -> Result<Snapshot, Failure> {
        self.inspect_cancellable(source, &AtomicBool::new(false))
    }

    /// As [`Self::inspect`], checking the flag between listings and document reads.
    /// Leave the flag set until the call returns. An ongoing I/O operation may finish.
    pub fn inspect_cancellable(
        self,
        source: &dyn Source,
        cancel: &AtomicBool,
    ) -> Result<Snapshot, Failure> {
        super::capture(source, self, None, cancel)
    }

    /// Observe one existing relative folder through its visible ancestors.
    /// This does not establish uniqueness across the library.
    pub fn at(self, source: &dyn Source, folder: impl AsRef<Path>) -> Result<Snapshot, Failure> {
        self.at_cancellable(source, folder, &AtomicBool::new(false))
    }

    /// As [`Self::at`], with the same cancellation rules as [`Self::inspect_cancellable`].
    pub fn at_cancellable(
        self,
        source: &dyn Source,
        folder: impl AsRef<Path>,
        cancel: &AtomicBool,
    ) -> Result<Snapshot, Failure> {
        super::capture(source, self, Some(folder.as_ref()), cancel)
    }
}
