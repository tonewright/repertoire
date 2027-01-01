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
}

impl Library {
    fn file(&mut self, path: &str, text: &str) {
        self.files.insert(path.into(), text.into());
    }
}

impl Source for Library {
    fn list(&self, at: &Path) -> io::Result<Vec<Child>> {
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
            return Ok(Box::new(&b"format = 98\nname = 'B'"[..]));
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
        assert_eq!(view.profile().value(), Ok(&2));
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
                "newer" => assert_eq!(
                    description.value(),
                    Err(&Issue::Version(Standing::Newer(99)))
                ),
                "behind" => assert_eq!(
                    description.value(),
                    Err(&Issue::Version(Standing::Behind(97)))
                ),
                "syntax" => assert!(matches!(description.value(), Err(Issue::Syntax(_)))),
                _ => panic!("unknown case"),
            }
            if row[4] != "readable" {
                assert!(description.source().is_err());
            }
            match row[2] {
                "37" => assert_eq!(
                    entry.export().value(),
                    Err(&Issue::Version(Standing::Newer(37)))
                ),
                "35" => assert_eq!(
                    entry.export().value(),
                    Err(&Issue::Version(Standing::Behind(35)))
                ),
                "36" => assert_eq!(entry.export().value(), Ok(&36)),
                "-" => assert_eq!(entry.export().revision(), Revision::Missing),
                _ => panic!("unknown export"),
            }
            if row[3] == "-" {
                assert_eq!(entry.import().value(), Err(&Issue::Missing));
            } else {
                assert_eq!(entry.import().value().unwrap().derive().to_string(), row[3]);
            }
            if row[0] == "Current" {
                assert_eq!(entry.state().value(), Ok(&1));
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
        source.file("A/overtone.mod.toml", "format = 98\nname = 'A'");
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
            "format = 98\nid = 'x'",
        );
    }
    source.file("Authored/overtone.mod.toml", "format = 98");
    source.file(
        "Corrupt/overtone.mod.toml",
        "format = 98\nid = 'x'\nname = 3",
    );
    source.file("A/.overtone/import.toml", "version = 24");
    for value in ["1_000", "0x20", "'bad'"] {
        source.file(".overtone/library.toml", &format!("derive = {value}"));
        assert!(matches!(
            inspect(&source).unwrap().stamp().value(),
            Err(Issue::Declaration(_))
        ));
    }
    let view = inspect(&source).unwrap();
    let matches: Vec<_> = view.matching("x").map(|m| m.folder()).collect();
    assert_eq!(matches, [Path::new("A"), Path::new("B")]);
    assert!(view.matching("").next().is_none());
    assert_eq!(view.entries()[1].description().value().unwrap().id(), None);

    assert_eq!(
        view.entries()[0].import().value(),
        Err(&Issue::InvalidRecord)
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
        source.file(&format!("{folder}/overtone.mod.toml"), "format = 98");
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
        source.file(&format!("{folder}overtone.mod.toml"), "format = 98");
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
    source.file("../overtone.mod.toml", "format = 98");
    assert!(matches!(inspect(&source), Err(Failure::Discovery(_))));
}
