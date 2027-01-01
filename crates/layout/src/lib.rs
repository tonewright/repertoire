// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relative names and portable discovery rules for an installed library.

use std::ffi::OsStr;

/// Relative to the mod directory.
pub const DESCRIPTION: &str = "overtone.mod.toml";
/// Relative to the mod directory.
pub const EXPORT: &str = ".overtone/export.toml";
/// Relative to the mod directory.
pub const STATE: &str = ".overtone/state.toml";
/// Relative to the mod directory.
pub const IMPORT: &str = ".overtone/import.toml";
/// Relative to the library directory.
pub const PROFILE: &str = "overtone.profile.toml";
/// Relative to the library directory.
pub const LIBRARY_STAMP: &str = ".overtone/library.toml";
/// Maximum depth of an installed mod below the root.
pub const DEEPEST: usize = 7;

/// Whether this file marks an installed mod.
pub fn describes(depth: usize, file: &OsStr) -> bool {
    (1..=DEEPEST).contains(&depth) && file == DESCRIPTION
}

/// Dotted metadata and the system recycle bin.
pub fn reserved(name: &str) -> bool {
    name.starts_with('.') || name.eq_ignore_ascii_case("$RECYCLE.BIN")
}

/// A metadata directory written by the macOS archiver.
pub fn mac_archive(name: &str) -> bool {
    name.eq_ignore_ascii_case("__macosx")
}

/// A backup, staging or restore folder written by Integrated Mod Manager.
pub fn imm_folder(name: &str) -> bool {
    imm_lower(&name.to_ascii_lowercase())
}

fn imm_lower(name: &str) -> bool {
    const STAMP: &[u8] = b"restore-0000-00-00-00-00-00";
    let unprefixed = name
        .strip_prefix("disabled")
        .map_or(name, |rest| rest.trim_start_matches(['_', ' ']));
    let stamped = name
        .len()
        .checked_sub(STAMP.len())
        .and_then(|at| name.as_bytes().get(at..))
        .is_some_and(|tail| {
            tail.iter().zip(STAMP).all(|(&b, &shape)| {
                if shape == b'0' {
                    b.is_ascii_digit()
                } else {
                    b == shape
                }
            })
        });
    unprefixed == "imm_ini_backup"
        || name
            .strip_prefix("imm_temp_")
            .is_some_and(|n| (1..=9).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
        || stamped
}

/// Whether to descend into this folder when walking an installed library.
pub fn content(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    !reserved(&name) && !mac_archive(&name) && !imm_folder(&name)
}
