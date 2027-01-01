//! Membership and coverage for a complete walk or one explicitly addressed folder.

use super::{Child, Failure, Source};
use crate::layout;
use std::{
    io,
    path::{Component, Path, PathBuf},
};

/// A subtree that could not be enumerated. The inventory may omit mods below it.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Gap {
    folder: PathBuf,
    reason: io::ErrorKind,
}

impl Gap {
    /// Relative path at which enumeration failed.
    pub fn folder(&self) -> &Path {
        &self.folder
    }
    /// Cause reported by the source.
    pub fn reason(&self) -> io::ErrorKind {
        self.reason
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Inventory {
    pub folders: Vec<PathBuf>,
    pub gaps: Vec<Gap>,
}

fn invalid() -> Failure {
    Failure::Discovery(io::Error::new(
        io::ErrorKind::InvalidData,
        "invalid library listing",
    ))
}

fn normal(name: &std::ffi::OsStr) -> bool {
    matches!(Path::new(name).components().next(), Some(Component::Normal(n)) if n == name)
}

impl Inventory {
    pub fn walk(source: &dyn Source, partial: bool) -> Result<Self, Failure> {
        let mut inventory = Self {
            folders: Vec::new(),
            gaps: Vec::new(),
        };
        let mut pending = vec![(PathBuf::new(), 0)];
        while let Some((folder, depth)) = pending.pop() {
            let children = match source.list(&folder) {
                Ok(list) => list,
                Err(why) if depth > 0 && why.kind() == io::ErrorKind::NotFound => {
                    return Err(Failure::Stale);
                }
                Err(why) if depth > 0 && partial => {
                    inventory.gaps.push(Gap {
                        folder,
                        reason: why.kind(),
                    });
                    continue;
                }
                Err(why) => return Err(Failure::Discovery(why)),
            };
            let mut found = false;
            for child in children {
                match child {
                    Child::File(name) => found |= layout::describes(depth, &name),
                    Child::Folder(name) if depth < layout::DEEPEST => {
                        if !normal(&name) {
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
                inventory.folders.push(folder);
            }
        }
        inventory.folders.sort_unstable();
        inventory.gaps.sort_unstable();
        if inventory.folders.windows(2).any(|p| p[0] == p[1]) {
            return Err(invalid());
        }
        Ok(inventory)
    }

    pub fn target(source: &dyn Source, path: &Path) -> Result<Self, Failure> {
        let mut folder = PathBuf::new();
        let missing = || Failure::Discovery(io::ErrorKind::NotFound.into());
        let depth = path.components().count();
        if !(1..=layout::DEEPEST).contains(&depth) {
            return Err(invalid());
        }
        for part in path.components() {
            let Component::Normal(name) = part else {
                return Err(invalid());
            };
            if !normal(name) || !layout::content(name) {
                return Err(invalid());
            }
            let children = source.list(&folder).map_err(Failure::Discovery)?;
            if !children
                .iter()
                .any(|c| matches!(c, Child::Folder(n) if n==name))
            {
                return Err(missing());
            }
            folder.push(name);
        }
        let children = source.list(&folder).map_err(Failure::Discovery)?;
        if !children
            .iter()
            .any(|c| matches!(c, Child::File(n) if layout::describes(depth,n)))
        {
            return Err(missing());
        }
        Ok(Self {
            folders: vec![folder],
            gaps: Vec::new(),
        })
    }
}
