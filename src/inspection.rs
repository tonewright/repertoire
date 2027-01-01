// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Capture and verify an observation using only the two operations in Source.

use crate::{Description, Document, Header, Provenance, documents, stamp};
use std::{
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

mod discovery;
mod selection;
use crate::{ExportInfo, ProfileInfo, Revision, StateInfo};
pub use discovery::Gap;
use discovery::Inventory;
pub use selection::Selection;

mod directory;
pub use directory::Directory;

use crate::layout::{DESCRIPTION, EXPORT, IMPORT, LIBRARY_STAMP, PROFILE, STATE};

/// A reader bound to one trusted library root. Implementations must not mutate
/// storage, follow links outside the root, create locks or repair missing files.
pub trait Source {
    /// Complete child listing under a relative directory. The empty path means
    /// the root. Omit links, devices and any host-specific excluded directories.
    /// Within this scope, report inaccessible directories as errors. Silently
    /// omitting in-scope entries can give a false uniqueness result.
    fn list(&self, relative: &Path) -> io::Result<Vec<Child>>;
    /// Opt in to concurrent directory listings by returning `Some(self)`.
    /// The returned source must enumerate the same namespace with the same rules.
    /// Only `list` calls can overlap. The default keeps all operations serial.
    fn concurrent_listings(&self) -> Option<&(dyn Source + Sync)> {
        None
    }

    /// Read one relative path. Only an absent file should return `NotFound`.
    fn reader(&self, relative: &Path) -> io::Result<Box<dyn io::Read + '_>>;
}

/// A regular file or directory in a [`Source`] listing. Names are single components.
#[derive(Debug)]
pub enum Child {
    /// A regular file.
    File(std::ffi::OsString),
    /// A directory eligible for discovery.
    Folder(std::ffi::OsString),
}

/// A failure to establish a consistent inventory. Individual document errors stay on their documents.
#[derive(Debug)]
#[non_exhaustive]
pub enum Failure {
    /// The folder list could not be established.
    Discovery(io::Error),
    /// A folder or file changed during inspection. Retry with a fresh view.
    Stale,
    /// Total document bytes exceed the caller’s capture budget.
    Budget,
    /// The caller stopped the observation. No partial view was returned.
    Cancelled,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Discovery(e) => write!(f, "cannot list the library: {e}"),
            Self::Cancelled => f.write_str("library inspection cancelled"),
            Self::Budget => f.write_str("library exceeds the capture budget"),
            Self::Stale => f.write_str("the library changed during inspection"),
        }
    }
}

impl std::error::Error for Failure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Discovery(e) => Some(e),
            Self::Stale | Self::Budget | Self::Cancelled => None,
        }
    }
}

/// One directory and its independent document results. The folder remains
/// identifiable even if the description cannot be read.
#[derive(Debug)]
pub struct Entry {
    folder: PathBuf,
    header: Option<Header>,
    description: Document<Description>,
    export: Document<ExportInfo>,
    state: Document<StateInfo>,
    import: Document<Provenance>,
}

impl Entry {
    /// Location relative to the library.
    pub fn folder(&self) -> &Path {
        &self.folder
    }
    /// The declared ID and name, available even if [`Self::description`] is not.
    /// `None` if the description was not selected, its bytes could not be read as text
    /// or its opening lines do not settle the ID.
    pub fn header(&self) -> Option<&Header> {
        self.header.as_ref()
    }
    /// Whether a lookup can rely on this entry. Either its header declares an ID or its
    /// whole description is readable and declares none. A refused description without an
    /// ID may keep it where this version does not look.
    pub fn identified(&self) -> bool {
        let declared = self.header().is_some_and(|header| header.id().is_some());
        declared || self.description.value().is_ok()
    }
    /// Description metadata, gated by the description's own format.
    pub fn description(&self) -> &Document<Description> {
        &self.description
    }
    /// Export with its effective version.
    pub fn export(&self) -> &Document<ExportInfo> {
        &self.export
    }
    /// State with its effective version.
    pub fn state(&self) -> &Document<StateInfo> {
        &self.state
    }
    /// Import record, if the mod has one.
    pub fn import(&self) -> &Document<Provenance> {
        &self.import
    }
}

/// Resolution across installed descriptions, with uncertainty kept explicit.
#[derive(Debug)]
#[non_exhaustive]
pub enum Resolution<'a> {
    /// A complete inventory contains no such ID.
    Missing,
    /// Exactly one match among all headers in this source’s visible inventory. Its
    /// description may still be unavailable.
    Unique(&'a Entry),
    /// Multiple entries already establish ambiguity.
    Ambiguous(Vec<&'a Entry>),
    /// A limited scope, an entry that is not [`Entry::identified`] or a blank query
    /// prevents a definitive result.
    Indeterminate,
}

/// An owned, verified observation. It conveys no authority for a later write.
#[derive(Debug)]
pub struct Snapshot {
    stamp: Document<stamp::Stamped>,
    profile: Document<ProfileInfo>,
    entries: Vec<Entry>,
    gaps: Vec<Gap>,
    complete_inventory: bool,
    all_identified: bool,
}

impl Snapshot {
    /// Recorded producer and file numbers. These never decide which documents can be inspected.
    pub fn stamp(&self) -> &Document<stamp::Stamped> {
        &self.stamp
    }
    /// Profile and effective version. No default profile is created.
    pub fn profile(&self) -> &Document<ProfileInfo> {
        &self.profile
    }
    /// Entries sorted by relative path.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    /// Unavailable subtrees when partial discovery was requested.
    pub fn gaps(&self) -> &[Gap] {
        &self.gaps
    }

    /// Whether this covers the whole visible inventory. Document errors are independent.
    pub fn complete_inventory(&self) -> bool {
        self.complete_inventory
    }

    /// Resolve across all installed mods without inventing identities. A description that
    /// cannot be used still counts when its header declares an ID.
    pub fn resolve(&self, id: &str) -> Resolution<'_> {
        if crate::declared_id(id).is_none() {
            return Resolution::Indeterminate;
        }
        let mut found = self.matching(id);
        let first = found.next();
        if let (Some(a), Some(b)) = (first, found.next()) {
            let mut many = vec![a, b];
            many.extend(found);
            return Resolution::Ambiguous(many);
        }
        if !self.complete_inventory || !self.all_identified {
            return Resolution::Indeterminate;
        }
        first.map_or(Resolution::Missing, Resolution::Unique)
    }

    /// Every entry whose header declares exactly this nonempty ID, in path order. Check
    /// each description before using it.
    pub fn matching<'a, 'b>(
        &'a self,
        id: &'b str,
    ) -> impl Iterator<Item = &'a Entry> + use<'a, 'b> {
        self.entries
            .iter()
            .filter(move |entry| entry.header().and_then(Header::id) == Some(id))
    }
}

/// Bounds on input bytes. Parser allocations and the directory inventory are additional.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// A larger document is unavailable. Other documents remain readable.
    pub per_file: u32,
    /// Sum of complete inputs in one observation, including malformed documents.
    pub total: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            per_file: 16 << 20,
            total: 256 << 20,
        }
    }
}

/// Capture two observations of each input and the complete folder list. A changed
/// revision invalidates the whole view. Callers choose whether to retry.
/// This detects observed changes without holding a filesystem lock.
pub fn inspect(source: &dyn Source) -> Result<Snapshot, Failure> {
    Selection::all().inspect(source)
}

/// As [`inspect`], setting input budgets. One extra byte distinguishes a complete
/// document from an oversized prefix.
pub fn inspect_with_limits(source: &dyn Source, limits: Limits) -> Result<Snapshot, Failure> {
    Selection::all().with_limits(limits).inspect(source)
}

fn checkpoint(cancel: &AtomicBool) -> Result<(), Failure> {
    if cancel.load(Ordering::Relaxed) {
        Err(Failure::Cancelled)
    } else {
        Ok(())
    }
}

fn capture(
    source: &dyn Source,
    selection: Selection,
    target: Option<&Path>,
    cancel: &AtomicBool,
) -> Result<Snapshot, Failure> {
    use std::io::Read;
    let limits = selection.limits;
    let bytes = limits.per_file;
    let read_file = |path: &Path| -> io::Result<Vec<u8>> {
        let mut contents = Vec::new();
        source
            .reader(path)?
            .take(u64::from(bytes) + 1)
            .read_to_end(&mut contents)?;
        if contents.len() > bytes as usize {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        Ok(contents)
    };
    let discover = || match target {
        Some(folder) => Inventory::target(source, folder, cancel),
        None => Inventory::walk(source, selection.partial, selection.serial, cancel),
    };
    checkpoint(cancel)?;
    let inventory = discover()?;
    checkpoint(cancel)?;
    let mut remaining = limits.total;
    let mut capture = |path: &Path| {
        checkpoint(cancel)?;
        let input = read_file(path);
        checkpoint(cancel)?;
        if let Ok(bytes) = &input {
            remaining = remaining
                .checked_sub(bytes.len() as u64)
                .ok_or(Failure::Budget)?;
        }
        Ok(input)
    };
    let stamp = if selection.stamp {
        Document::read(capture(Path::new(LIBRARY_STAMP))?, documents::library)
    } else {
        Document::unselected()
    };
    let profile = if selection.profile {
        Document::read(capture(Path::new(PROFILE))?, documents::profile)
    } else {
        Document::unselected()
    };
    let mut entries = Vec::with_capacity(inventory.folders.len());
    for folder in &inventory.folders {
        checkpoint(cancel)?;
        let mut read = |name| capture(&folder.join(name));
        let mut header = None;
        let description = if selection.description {
            Document::read(read(DESCRIPTION)?, |text| {
                documents::description(text, &mut header)
            })
        } else {
            Document::unselected()
        };
        if description.revision() == Revision::Missing {
            return Err(Failure::Stale);
        }
        entries.push(Entry {
            header,
            description,
            export: if selection.export {
                Document::read(read(EXPORT)?, documents::export)
            } else {
                Document::unselected()
            },
            state: if selection.state {
                Document::read(read(STATE)?, documents::state)
            } else {
                Document::unselected()
            },
            import: if selection.import {
                Document::read(read(IMPORT)?, documents::import)
            } else {
                Document::unselected()
            },
            folder: folder.clone(),
        });
    }
    let verify = |path: &Path, observed| {
        if observed != Revision::Unobserved {
            checkpoint(cancel)?;
            let revision = documents::revision(&read_file(path));
            checkpoint(cancel)?;
            if revision != observed {
                return Err(Failure::Stale);
            }
        }
        Ok(())
    };
    for entry in &entries {
        checkpoint(cancel)?;
        for (name, observed) in [
            (DESCRIPTION, entry.description.revision()),
            (EXPORT, entry.export.revision()),
            (STATE, entry.state.revision()),
            (IMPORT, entry.import.revision()),
        ] {
            if observed != Revision::Unobserved {
                verify(&entry.folder.join(name), observed)?;
            }
        }
    }
    verify(Path::new(PROFILE), profile.revision())?;
    verify(Path::new(LIBRARY_STAMP), stamp.revision())?;
    match discover() {
        Ok(next) if next == inventory => {}
        Err(Failure::Discovery(why)) if why.kind() == io::ErrorKind::NotFound => {
            return Err(Failure::Stale);
        }
        Err(why) => return Err(why),
        Ok(_) => return Err(Failure::Stale),
    }
    let all_identified = entries.iter().all(Entry::identified);
    checkpoint(cancel)?;
    Ok(Snapshot {
        complete_inventory: target.is_none() && inventory.gaps.is_empty(),
        all_identified,
        gaps: inventory.gaps,
        stamp,
        profile,
        entries,
    })
}
