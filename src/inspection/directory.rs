// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The standard filesystem adapter. Host-specific traversal can implement Source directly.

use super::{Child, Source};
use std::{
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

/// A read-only adapter for a trusted library root. Skips links and reparse points.
/// The owner must prevent hostile directory substitution during the walk.
pub struct Directory {
    root: PathBuf,
}

impl Directory {
    /// Bind an existing directory.
    pub fn open(root: impl AsRef<Path>) -> io::Result<Self> {
        let path = root.as_ref();
        if path.as_os_str().is_empty() || !metadata(path)?.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a library directory",
            ));
        }
        Ok(Self {
            root: path.canonicalize()?,
        })
    }
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

fn metadata(path: &Path) -> io::Result<fs::Metadata> {
    let meta = fs::symlink_metadata(path)?;
    if linked(&meta) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "library link",
        ));
    }
    Ok(meta)
}

impl Source for Directory {
    fn concurrent_listings(&self) -> Option<&(dyn Source + Sync)> {
        Some(self)
    }

    fn list(&self, relative: &Path) -> io::Result<Vec<Child>> {
        let mut path = self.root.clone();
        metadata(&path)?;
        for component in relative.components() {
            let Component::Normal(name) = component else {
                return Err(io::ErrorKind::InvalidInput.into());
            };
            path.push(name);
            metadata(&path)?;
        }
        let mut children = Vec::new();
        for item in fs::read_dir(path)? {
            let item = item?;
            let ty = item.file_type()?;
            if ty.is_symlink() {
                continue;
            }
            #[cfg(windows)]
            if linked(&item.metadata()?) {
                continue;
            }
            if ty.is_dir() {
                children.push(Child::Folder(item.file_name()));
            } else if ty.is_file() {
                children.push(Child::File(item.file_name()));
            }
        }
        Ok(children)
    }

    fn reader(&self, relative: &Path) -> io::Result<Box<dyn Read + '_>> {
        let mut path = self.root.clone();
        metadata(&path)?;
        let mut components = relative.components().peekable();
        while let Some(component) = components.next() {
            let Component::Normal(name) = component else {
                return Err(io::ErrorKind::InvalidInput.into());
            };
            path.push(name);
            let meta = metadata(&path)?;
            if components.peek().is_none() {
                if !meta.is_file() {
                    return Err(io::ErrorKind::InvalidInput.into());
                }
                return Ok(Box::new(fs::File::open(&path)?));
            }
            if !meta.is_dir() {
                return Err(io::ErrorKind::NotADirectory.into());
            }
        }
        Err(io::ErrorKind::InvalidInput.into())
    }
}
