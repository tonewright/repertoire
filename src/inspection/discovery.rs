// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Membership and coverage for a complete walk or one explicitly addressed folder.

use super::{Child, Failure, Source, checkpoint};
use crate::layout;
use std::{
    io,
    path::{Component, Path, PathBuf},
    sync::atomic::AtomicBool,
};

mod workers;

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

#[derive(Debug, Default, PartialEq)]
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

type Folder = (PathBuf, usize);

/// One pass. A worker only enumerates folders, never documents.
#[derive(Clone, Copy)]
struct Walk<'a> {
    source: &'a dyn Source,
    partial: bool,
    cancel: &'a AtomicBool,
}

impl Walk<'_> {
    fn visit(
        &self,
        inventory: &mut Inventory,
        pending: &mut Vec<Folder>,
        (folder, depth): Folder,
    ) -> Result<(), Failure> {
        checkpoint(self.cancel)?;
        let result = self.source.list(&folder);
        checkpoint(self.cancel)?;
        let children = match result {
            Ok(list) => list,
            Err(why) if depth > 0 && why.kind() == io::ErrorKind::NotFound => {
                return Err(Failure::Stale);
            }
            Err(why) if depth > 0 && self.partial => {
                inventory.gaps.push(Gap {
                    folder,
                    reason: why.kind(),
                });
                return Ok(());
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
        Ok(())
    }
}

impl Inventory {
    pub fn walk(
        source: &dyn Source,
        partial: bool,
        serial: bool,
        cancel: &AtomicBool,
    ) -> Result<Self, Failure> {
        let mut inventory = Self::default();
        let mut pending = vec![(PathBuf::new(), 0)];
        let walk = Walk {
            source,
            partial,
            cancel,
        };
        let mut visited = 0;
        let mut consider_parallel = !serial;
        while let Some(folder) = pending.pop() {
            walk.visit(&mut inventory, &mut pending, folder)?;
            visited += 1;
            if consider_parallel && workers::worthwhile(visited, pending.len()) {
                if let Some(shared) = source.concurrent_listings() {
                    workers::finish(shared, partial, cancel, pending, &mut inventory)?;
                    break;
                }
                consider_parallel = false;
            }
        }
        checkpoint(cancel)?;
        inventory.folders.sort_unstable();
        inventory.gaps.sort_unstable();
        if inventory.folders.windows(2).any(|p| p[0] == p[1]) {
            return Err(invalid());
        }
        Ok(inventory)
    }

    pub fn target(source: &dyn Source, path: &Path, cancel: &AtomicBool) -> Result<Self, Failure> {
        let list = |folder: &Path| {
            checkpoint(cancel)?;
            let result = source.list(folder);
            checkpoint(cancel)?;
            result.map_err(Failure::Discovery)
        };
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
            let children = list(&folder)?;
            if !children
                .iter()
                .any(|c| matches!(c, Child::Folder(n) if n==name))
            {
                return Err(missing());
            }
            folder.push(name);
        }
        let children = list(&folder)?;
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
