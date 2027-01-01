// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only snapshot conformance.

#![cfg(feature = "inspection")]

use repertoire::{Child, Failure, Issue, Revision, Source, Standing, inspect};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Default)]
struct Library {
    files: BTreeMap<PathBuf, Vec<u8>>,
    reads: RefCell<Vec<PathBuf>>,
    change: Option<PathBuf>,
    lists: Cell<usize>,
    added: bool,
    denied: Option<PathBuf>,
    recovers: bool,
}

impl Library {
    fn file(&mut self, path: &str, text: &str) {
        self.files.insert(path.into(), text.into());
    }
}

impl Source for Library {
    fn list(&self, at: &Path) -> io::Result<Vec<Child>> {
        if self.denied.as_deref() == Some(at) && !(self.recovers && self.lists.get() > 1) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let mut dirs = BTreeSet::new();
        let mut children = Vec::new();
        for path in self.files.keys() {
            if let Ok(under) = path.strip_prefix(at) {
                let mut parts = under.iter();
                let first = parts.next().unwrap();
                if parts.next().is_none() {
                    children.push(Child::File(first.to_owned()));
                } else {
                    dirs.insert(first);
                }
            }
        }
        if at.as_os_str().is_empty() {
            self.lists.set(self.lists.get() + 1);
            if self.added && self.lists.get() > 1 {
                children.push(Child::Folder("Arrival".into()));
            }
        } else if at == Path::new("Arrival") {
            children.push(Child::File("overtone.mod.toml".into()));
        }
        children.extend(
            dirs.into_iter()
                .rev()
                .map(|name| Child::Folder(name.to_owned())),
        );
        Ok(children)
    }

    fn reader(&self, at: &Path) -> io::Result<Box<dyn io::Read + '_>> {
        let mut reads = self.reads.borrow_mut();
        let again = reads.iter().any(|path| path == at);
        reads.push(at.to_owned());
        if again && self.change.as_deref() == Some(at) {
            return Ok(Box::new(&b"format = 99\nname = 'B'"[..]));
        }
        Ok(Box::new(
            self.files
                .get(at)
                .ok_or(io::ErrorKind::NotFound)?
                .as_slice(),
        ))
    }
}

#[test]
fn inspect_each_document_under_a_newer_producer() {
    let cases: Vec<_> = include_str!("../cases/inspection.tsv")
        .lines()
        .skip(1)
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .collect();
    for revision in [517, 4000000000u32] {
        let mut source = Library::default();
        source.file(
            ".overtone/library.toml",
            &format!("derive = {revision}\nfuture = 1"),
        );
        source.file("overtone.profile.toml", "version = 2\n");
        for row in &cases {
            let folder = row[0];
            let extra = if row[4] == "syntax" {
                "name = 'a'\nname = 'b'"
            } else {
                "name = 'Light'"
            };
            source.file(
                &format!("{folder}/overtone.mod.toml"),
                &format!("format = {}\n{extra}", row[1]),
            );
            if row[2] != "-" {
                source.file(
                    &format!("{folder}/.overtone/export.toml"),
                    &format!("export = {}", row[2]),
                );
            }
            if row[3] != "-" {
                source.file(
                    &format!("{folder}/.overtone/import.toml"),
                    &format!("version = 24\nderive = {}", row[3]),
                );
            }
        }
        source.file("Current/.overtone/state.toml", "version = 1\n");
        let view = inspect(&source).unwrap();
        assert_eq!(view.stamp().value().unwrap()[0].1, Some(revision));
        assert_eq!(view.profile().value().unwrap().version(), 2);
        assert_eq!(view.entries().len(), cases.len());
        assert!(
            view.entries()
                .windows(2)
                .all(|p| p[0].folder() < p[1].folder())
        );
        for row in &cases {
            let entry = view
                .entries()
                .iter()
                .find(|e| e.folder() == Path::new(row[0]))
                .unwrap();
            let description = entry.description();
            match row[4] {
                "readable" => assert_eq!(description.value().unwrap().name(), Some("Light")),
                "newer" => assert!(matches!(
                    description.value(),
                    Err(Issue::Version {
                        standing: Standing::Newer(100),
                        span: Some(_)
                    })
                )),
                "behind" => assert!(matches!(
                    description.value(),
                    Err(Issue::Version {
                        standing: Standing::Behind(97),
                        span: Some(_)
                    })
                )),
                "syntax" => assert!(matches!(description.value(), Err(Issue::Syntax(_)))),
                _ => panic!("unknown case"),
            }
            if row[4] != "readable" {
                assert!(description.source().is_err());
            }
            match row[2] {
                "37" => assert!(matches!(
                    entry.export().value(),
                    Err(Issue::Version {
                        standing: Standing::Newer(37),
                        span: Some(_)
                    })
                )),
                "35" => assert!(matches!(
                    entry.export().value(),
                    Err(Issue::Version {
                        standing: Standing::Behind(35),
                        span: Some(_)
                    })
                )),
                "36" => assert_eq!(entry.export().value().unwrap().version(), 36),
                "-" => assert_eq!(entry.export().revision(), Revision::Missing),
                _ => panic!("unknown export"),
            }
            if row[3] == "-" {
                assert_eq!(entry.import().value(), Err(&Issue::Missing));
            } else {
                assert_eq!(entry.import().value().unwrap().derive().to_string(), row[3]);
            }
            if row[0] == "Current" {
                assert_eq!(entry.state().value().unwrap().version(), 1);
            }
        }
        assert_eq!(source.lists.get(), 2);
        assert_eq!(source.reads.borrow().len(), 2 * (2 + 4 * cases.len()));
    }
}

#[test]
fn observed_changes_invalidate_the_view_even_for_same_size_or_previously_missing_inputs() {
    for changed in [
        "A/overtone.mod.toml",
        "A/.overtone/state.toml",
        ".overtone/library.toml",
        "overtone.profile.toml",
        "",
    ] {
        let mut source = Library::default();
        source.file("A/overtone.mod.toml", "format = 99\nname = 'A'");
        source.change = Some(changed.into());
        source.added = changed.is_empty();
        assert!(matches!(inspect(&source), Err(Failure::Stale)), "{changed}");
        assert!(source.lists.get() <= 2);
    }
}

#[test]
fn identities_are_never_minted_or_silently_disambiguated() {
    let mut source = Library::default();
    for folder in ["B", "A"] {
        source.file(
            &format!("{folder}/overtone.mod.toml"),
            "format = 99\nid = 'x'",
        );
    }
    source.file("Authored/overtone.mod.toml", "format = 99");
    source.file(
        "Corrupt/overtone.mod.toml",
        "format = 99\nid = 'x'\nname = 3",
    );
    source.file("A/.overtone/import.toml", "version = 24");
    for value in ["1_000", "0x20", "'bad'"] {
        source.file(".overtone/library.toml", &format!("derive = {value}"));
        assert!(matches!(
            inspect(&source).unwrap().stamp().value(),
            Err(Issue::Stamp(_))
        ));
    }
    let view = inspect(&source).unwrap();
    let matches: Vec<_> = view.matching("x").map(|m| m.folder()).collect();
    assert_eq!(matches, ["A", "B", "Corrupt"].map(Path::new));
    assert!(view.matching("").next().is_none());
    assert_eq!(view.entries()[1].description().value().unwrap().id(), None);

    assert_eq!(
        view.entries()[0].import().value(),
        Err(&Issue::MissingField("derive"))
    );
    assert!(matches!(
        view.entries()[3].description().value(),
        Err(Issue::Declaration(_))
    ));
}

#[test]
fn file_limits_isolate_the_document_and_total_limits_refuse_the_snapshot() {
    use repertoire::{Limits, inspect_with_limits};
    let mut source = Library::default();
    for folder in ["A", "B"] {
        source.file(&format!("{folder}/overtone.mod.toml"), "format = 99");
    }
    source.file("A/.overtone/export.toml", "export = 36\n");
    let mut limits = Limits {
        per_file: 11,
        total: 22,
    };
    let view = inspect_with_limits(&source, limits).unwrap();
    assert_eq!(
        view.entries()[0].export().value(),
        Err(&Issue::Access(io::ErrorKind::FileTooLarge))
    );
    assert!(
        view.entries()
            .iter()
            .all(|e| e.description().value().is_ok())
    );
    limits.total -= 1;
    assert!(matches!(
        inspect_with_limits(&source, limits),
        Err(Failure::Budget)
    ));
}

#[test]
fn discovery_ignores_metadata_and_backups_and_keeps_real_nested_mods() {
    let mut source = Library::default();
    for folder in [
        "",
        ".hidden/",
        "__MACOSX/",
        "$Recycle.Bin/",
        "DISABLED_IMM_INI_BACKUP/",
        "imm_temp_12/",
        "Old-restore-2026-03-04-00-12-01/",
        "a/b/c/d/e/f/g/h/",
        "a/b/c/d/e/f/g/",
        "imm_temp_name/",
    ] {
        source.file(&format!("{folder}overtone.mod.toml"), "format = 99");
    }
    source
        .files
        .insert("imm_temp_name/.overtone/import.toml".into(), vec![255]);
    let view = inspect(&source).unwrap();
    let folders: Vec<_> = view.entries().iter().map(|e| e.folder()).collect();
    assert_eq!(
        folders,
        [Path::new("a/b/c/d/e/f/g"), Path::new("imm_temp_name")]
    );
    assert_eq!(
        view.entries()[1].import().source(),
        Err(&Issue::Encoding(0))
    );
    source.file("../overtone.mod.toml", "format = 99");
    assert!(matches!(inspect(&source), Err(Failure::Discovery(_))));
}

#[test]
fn the_operation_owns_its_read_set_and_budget() {
    use repertoire::{Limits, Resolution, Selection};
    let mut source = Library::default();
    source.file("A/overtone.mod.toml", "format = 99\nid = 'x'");
    source.file("B/C/overtone.mod.toml", "format = 99\nid = 'y'");
    source.file("B/C/.overtone/export.toml", &"X".repeat(300));
    source.change = Some("B/C/.overtone/export.toml".into());
    let folders = Selection::inventory().inspect(&source).unwrap();
    assert_eq!(folders.entries().len(), 2);
    assert!(source.reads.borrow().is_empty());
    assert_eq!(
        folders.entries()[0].description().value(),
        Err(&Issue::NotSelected)
    );
    assert_eq!(folders.stamp().revision(), Revision::Unobserved);
    assert!(matches!(folders.resolve("x"), Resolution::Indeterminate));
    let limits = Limits {
        per_file: 400,
        total: 250,
    };
    let names = Selection::descriptions()
        .with_limits(limits)
        .inspect(&source)
        .unwrap();
    assert!(matches!(names.resolve("x"), Resolution::Unique(_)));
    assert!(matches!(names.resolve("absent"), Resolution::Missing));
    assert_eq!(source.reads.borrow().len(), 4);
    assert!(
        source
            .reads
            .borrow()
            .iter()
            .all(|p| p.ends_with("overtone.mod.toml"))
    );
    source.reads.borrow_mut().clear();
    let target = Selection::descriptions()
        .with_state()
        .at(&source, "A")
        .unwrap();
    assert_eq!(source.reads.borrow().len(), 4);
    assert!(source.reads.borrow().iter().all(|p| p.starts_with("A")));
    assert_eq!(target.entries()[0].state().value(), Err(&Issue::Missing));
    assert!(matches!(target.resolve("x"), Resolution::Indeterminate));
    for path in ["", "../A", ".overtone", "B", "missing"] {
        assert!(Selection::inventory().at(&source, path).is_err());
    }
    assert!(matches!(
        Selection::inventory()
            .with_export()
            .with_limits(limits)
            .inspect(&source),
        Err(Failure::Budget)
    ));
    source.reads.borrow_mut().clear();
    assert!(matches!(
        Selection::inventory().with_export().at(&source, "B/C"),
        Err(Failure::Stale)
    ));
}

#[test]
fn identity_preserves_spelling_and_accounts_for_gaps_and_unreadable_entries() {
    use repertoire::{Resolution, Selection};
    let mut source = Library::default();
    for (name, id) in [("A", ""), ("B", "  "), ("C", " x ")] {
        source.file(
            &format!("{name}/overtone.mod.toml"),
            &format!("format = 99\nid = '{id}'"),
        );
    }
    let browse = Selection::descriptions().allow_gaps();
    let view = browse.inspect(&source).unwrap();
    assert!(
        view.entries()[..2]
            .iter()
            .all(|e| e.description().value().unwrap().id().is_none())
    );
    assert_eq!(view.matching("  ").count(), 0);
    assert!(matches!(view.resolve(" x "), Resolution::Unique(_)));
    assert!(matches!(view.resolve("x"), Resolution::Missing));
    source.denied = Some("B".into());
    assert!(inspect(&source).is_err());
    let view = browse.inspect(&source).unwrap();
    assert_eq!(view.gaps()[0].folder(), Path::new("B"));
    assert_eq!(view.gaps()[0].reason(), io::ErrorKind::PermissionDenied);
    assert!(matches!(view.resolve(" x "), Resolution::Indeterminate));
    assert!(browse.at(&source, "C").is_ok());
    source.denied = None;
    source.file("D/overtone.mod.toml", "format = 100\nid = 'd'");
    assert!(matches!(
        browse.inspect(&source).unwrap().resolve(" x "),
        Resolution::Unique(_)
    ));
    source.file("E/overtone.mod.toml", "format = 99\nid = ' x '");
    assert!(
        matches!(browse.inspect(&source).unwrap().resolve(" x "),Resolution::Ambiguous(entries) if entries.len()==2)
    );
}

#[test]
fn an_unusable_description_blocks_a_lookup_only_if_its_id_is_in_doubt() {
    use repertoire::{Resolution, Selection};
    let known = [
        "format = 100\nid = 'y'\nname = 'Light'",
        "format = 97\nid = 'y'\nname = 'Light'",
        "id = 'y'\nname = 'Light'",
        "format = 99\nid = 'y'\nname = 'Light'\nauthro = 'x'",
        "format = 99\nid = 'y'\nname = 'Light'\n[option.hood]\nbroken",
        "format = 99\nid = 'y'\nname = 'Light'\n[option.hood]\nid = 3\nid = 4",
    ];
    let doubtful = [
        "format = 99\nid 'y'",
        "format = 99\nid = 'y'\nid = 'z'",
        "format = 99\nid = 3",
        "format = 99\nid = 'y",
        "format = 99\nabout = \"\"\"\nid = 'y'",
        "format = 99\n[id]\nvalue = 'y'",
        "",
        "format = 100\nname = 'Light'",
        "format = 100\n[mod]\nid = 'y'",
        "format = 100\nmod.id = 'y'",
        "format = 99\nID = 'y'",
        "format = 99\n\u{a0}id = 'y'",
        "format = 99\n[id = 'y']",
        "format = 99\n[name] = 'Light'\nid = 'y'",
        "format = 99\n[]\nid = 'y'",
    ];
    for (text, settled) in known
        .map(|text| (text, true))
        .into_iter()
        .chain(doubtful.map(|text| (text, false)))
    {
        let mut source = Library::default();
        source.file("Good/overtone.mod.toml", "format = 99\nid = 'x'");
        source.file("Other/overtone.mod.toml", text);
        let view = Selection::descriptions().inspect(&source).unwrap();
        let other = &view.entries()[1];
        assert!(other.description().value().is_err(), "{text}");
        assert_eq!(other.identified(), settled, "{text}");
        if settled {
            assert_eq!(other.header().unwrap().name(), Some("Light"), "{text}");
            assert!(matches!(view.resolve("x"), Resolution::Unique(_)), "{text}");
            assert!(
                matches!(view.resolve("y"), Resolution::Unique(e) if e.folder() == Path::new("Other")),
                "{text}"
            );
            assert!(matches!(view.resolve("z"), Resolution::Missing), "{text}");
        } else {
            for id in ["x", "y", "z"] {
                assert!(
                    matches!(view.resolve(id), Resolution::Indeterminate),
                    "{text}"
                );
            }
        }
    }
    let mut source = Library::default();
    source
        .files
        .insert("A/overtone.mod.toml".into(), b"id = 'x'\n#\xff".into());
    let view = Selection::descriptions().inspect(&source).unwrap();
    assert!(view.entries()[0].header().is_none());
    assert!(!view.entries()[0].identified());
    assert!(matches!(view.resolve("x"), Resolution::Indeterminate));
}

#[test]
fn record_diagnostics_reference_the_original_bytes() {
    let mut source = Library::default();
    source.file("A/overtone.mod.toml", "format = 99");
    let bad = "version = 24\nderive = 'wrong'";
    source.file("A/.overtone/import.toml", bad);
    let version = "version = 700";
    source.file("overtone.profile.toml", version);
    let snapshot = inspect(&source).unwrap();
    assert!(
        matches!(snapshot.entries()[0].import().value(),Err(Issue::Declaration(at)) if at.of(bad)=="'wrong'")
    );
    assert!(
        matches!(snapshot.profile().value(),Err(Issue::Version{span:Some(at),..}) if at.of(version)=="700")
    );
}

#[test]
fn a_recovered_gap_invalidates_the_view_even_without_a_new_mod() {
    let mut source = Library {
        denied: Some("Other".into()),
        recovers: true,
        ..Library::default()
    };
    source.file("Other/readme.txt", "");
    assert!(matches!(
        repertoire::Selection::inventory()
            .allow_gaps()
            .inspect(&source),
        Err(Failure::Stale)
    ));
}
