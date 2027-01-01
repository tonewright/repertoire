//! Capture and verify an observation using only the two operations in Source.

use crate::{Description, Document, Provenance, documents, stamp};
use std::{
    io,
    path::{Component, Path, PathBuf},
};

mod directory;
pub use directory::Directory;

use crate::layout::{self, DESCRIPTION, EXPORT, IMPORT, LIBRARY_STAMP, PROFILE, STATE};

/// A reader bound to one trusted library root. Implementations must not mutate
/// storage, follow links outside the root, create locks or repair missing files.
pub trait Source {
    /// Complete child listing under a relative directory. The empty path means
    /// the root. Omit links, devices and any host-specific excluded directories.
    fn list(&self, relative: &Path) -> io::Result<Vec<Child>>;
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
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Discovery(e) => write!(f, "cannot list the library: {e}"),
            Self::Budget => f.write_str("library exceeds the capture budget"),
            Self::Stale => f.write_str("the library changed during inspection"),
        }
    }
}

impl std::error::Error for Failure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Discovery(e) => Some(e),
            Self::Stale | Self::Budget => None,
        }
    }
}

/// One directory and its independent document results. The folder remains
/// identifiable even if the description cannot be read.
#[derive(Debug)]
pub struct Entry {
    folder: PathBuf,
    description: Document<Description>,
    export: Document<u32>,
    state: Document<u32>,
    import: Document<Provenance>,
}

impl Entry {
    /// Location relative to the library.
    pub fn folder(&self) -> &Path {
        &self.folder
    }
    /// Description metadata, gated by the description's own format.
    pub fn description(&self) -> &Document<Description> {
        &self.description
    }
    /// Export with its effective version.
    pub fn export(&self) -> &Document<u32> {
        &self.export
    }
    /// State with its effective version.
    pub fn state(&self) -> &Document<u32> {
        &self.state
    }
    /// Import record, if the mod has one.
    pub fn import(&self) -> &Document<Provenance> {
        &self.import
    }
}

/// An owned, point-in-time observation. It conveys no authority for a later write.
#[derive(Debug)]
pub struct Snapshot {
    stamp: Document<stamp::Stamped>,
    profile: Document<u32>,
    entries: Vec<Entry>,
}

impl Snapshot {
    /// Recorded producer and file numbers. These never decide which documents can be inspected.
    pub fn stamp(&self) -> &Document<stamp::Stamped> {
        &self.stamp
    }
    /// Profile and effective version. No default profile is created.
    pub fn profile(&self) -> &Document<u32> {
        &self.profile
    }
    /// Entries sorted by relative path.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    /// Every readable description declaring exactly this nonempty ID. A duplicate
    /// stays ambiguous. Unreadable descriptions cannot establish uniqueness.
    pub fn matching<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Entry> {
        self.entries.iter().filter(move |entry| {
            !id.is_empty() && entry.description.value().ok().and_then(Description::id) == Some(id)
        })
    }
}

fn folders(source: &dyn Source) -> Result<Vec<PathBuf>, Failure> {
    let invalid = || {
        Failure::Discovery(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid library listing",
        ))
    };
    let mut list = Vec::new();
    let mut pending = vec![(PathBuf::new(), 0)];
    while let Some((folder, depth)) = pending.pop() {
        let children = source.list(&folder).map_err(Failure::Discovery)?;
        let mut found = false;
        for child in children {
            match child {
                Child::File(name) => found |= layout::describes(depth, &name),
                Child::Folder(name) if depth < layout::DEEPEST => {
                    let path = Path::new(&name);
                    if !matches!(path.components().next(), Some(Component::Normal(n)) if n == name)
                    {
                        return Err(invalid());
                    }
                    if layout::content(&name) {
                        pending.push((folder.join(name), depth + 1));
                    }
                }
                _ => {}
            }
        }
        if found {
            list.push(folder);
        }
    }
    list.sort_unstable();
    if list.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(invalid());
    }
    Ok(list)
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
    inspect_with_limits(source, Limits::default())
}

/// As [`inspect`], setting input budgets. One extra byte distinguishes a complete
/// document from an oversized prefix.
pub fn inspect_with_limits(source: &dyn Source, limits: Limits) -> Result<Snapshot, Failure> {
    use std::io::Read;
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
    let paths = folders(source)?;
    let mut remaining = limits.total;
    let mut capture = |path: &Path| {
        let input = read_file(path);
        if let Ok(bytes) = &input {
            remaining = remaining
                .checked_sub(bytes.len() as u64)
                .ok_or(Failure::Budget)?;
        }
        Ok(input)
    };
    let stamp = Document::read(capture(Path::new(LIBRARY_STAMP))?, documents::library);
    let profile = Document::read(capture(Path::new(PROFILE))?, documents::profile);
    let mut entries = Vec::with_capacity(paths.len());
    for folder in paths {
        let mut read = |name| capture(&folder.join(name));
        let description = Document::read(read(DESCRIPTION)?, documents::description);
        if description.revision() == crate::Revision::Missing {
            return Err(Failure::Stale);
        }
        entries.push(Entry {
            description,
            export: Document::read(read(EXPORT)?, documents::export),
            state: Document::read(read(STATE)?, documents::state),
            import: Document::read(read(IMPORT)?, documents::import),
            folder,
        });
    }
    let changed = |path: &Path, observed| documents::revision(&read_file(path)) != observed;
    for entry in &entries {
        for (name, observed) in [
            (DESCRIPTION, entry.description.revision()),
            (EXPORT, entry.export.revision()),
            (STATE, entry.state.revision()),
            (IMPORT, entry.import.revision()),
        ] {
            if changed(&entry.folder.join(name), observed) {
                return Err(Failure::Stale);
            }
        }
    }
    if changed(Path::new(PROFILE), profile.revision())
        || changed(Path::new(LIBRARY_STAMP), stamp.revision())
        || folders(source)?
            .iter()
            .map(PathBuf::as_path)
            .ne(entries.iter().map(Entry::folder))
    {
        return Err(Failure::Stale);
    }
    Ok(Snapshot {
        stamp,
        profile,
        entries,
    })
}
