// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The versions the README promises are the ones this build reads.

#![cfg(feature = "inspection")]

use stave_records::Kind;

#[test]
fn the_format_table_names_the_versions_stave_reads() {
    let readme = include_str!("../README.md");
    let description = ("format", stave_schema::FORMATS);
    for (path, (key, versions)) in [
        ("overtone.mod.toml", description),
        (".overtone/export.toml", Kind::Export.versions()),
        (".overtone/import.toml", Kind::Import.versions()),
        (".overtone/state.toml", Kind::State.versions()),
        ("overtone.profile.toml", Kind::Profile.versions()),
    ] {
        let current = versions.version();
        let reads = |number: u32| versions.judge(Some(number)).reads();
        let oldest = (1..=current).find(|&number| reads(number)).unwrap();
        let mut row = format!("| `{path}` | `{key} = {oldest}`");
        if oldest < current {
            row += &format!(" to `{current}`");
        }
        if versions.judge(None).reads() {
            row += ", or none stated";
        }
        assert!(readme.contains(&format!("{row} |\n")), "{row}");
    }
}
