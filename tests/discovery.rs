// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wide discovery, verification and cooperative cancellation.
#![cfg(feature = "inspection")]

use repertoire::{Child, Failure, Resolution, Selection, Source};
use std::collections::HashSet;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::thread::{self, ThreadId};

const WIDTH: usize = 512;
const BODY: &[u8] = b"format = 99\nid = 'same'\n# preserved\r\n";

enum Event {
    None,
    Deny,
    Recover,
    Disappear,
    RemoveMarker,
    ChangeDocument,
    Duplicate,
    Invalid,
    CancelListing(usize),
    CancelRead(usize),
}

struct Tree {
    event: Event,
    width: usize,
    caller: ThreadId,
    pass: AtomicUsize,
    lists: AtomicUsize,
    reads: AtomicUsize,
    requests: AtomicUsize,
    threads: [Mutex<HashSet<ThreadId>>; 2],
    stop: AtomicBool,
}

impl Tree {
    fn new(event: Event) -> Self {
        Self {
            event,
            width: WIDTH,
            caller: thread::current().id(),
            pass: 0.into(),
            lists: 0.into(),
            reads: 0.into(),
            requests: 0.into(),
            threads: Default::default(),
            stop: false.into(),
        }
    }
}

impl Source for Tree {
    fn concurrent_listings(&self) -> Option<&(dyn Source + Sync)> {
        self.requests.fetch_add(1, Relaxed);
        Some(self)
    }

    fn list(&self, at: &Path) -> io::Result<Vec<Child>> {
        self.lists.fetch_add(1, Relaxed);
        if at.as_os_str().is_empty() {
            self.pass.fetch_add(1, Relaxed);
            let mut children = (0..self.width)
                .map(|i| Child::Folder(i.to_string().into()))
                .collect::<Vec<_>>();
            if matches!(self.event, Event::Duplicate) {
                children.push(Child::Folder("0".into()));
            }
            return Ok(children);
        }
        let pass = self.pass.load(Relaxed);
        self.threads[pass - 1]
            .lock()
            .unwrap()
            .insert(thread::current().id());
        // A serial stack visits 511, then 510. Either may finish first.
        if at == Path::new("511") {
            match self.event {
                Event::Deny => return Err(ErrorKind::PermissionDenied.into()),
                Event::Recover if pass == 1 => return Err(ErrorKind::PermissionDenied.into()),
                Event::Disappear if pass == 2 => return Err(ErrorKind::NotFound.into()),
                Event::RemoveMarker if pass == 2 => return Ok(Vec::new()),
                Event::CancelListing(n) if pass == n => {
                    self.stop.store(true, Relaxed);
                    return Err(ErrorKind::Interrupted.into());
                }
                Event::Invalid => return Ok(vec![Child::Folder("../escape".into())]),
                _ => {}
            }
        }
        if at == Path::new("510") && matches!(self.event, Event::Deny) {
            return Err(ErrorKind::InvalidInput.into());
        }
        Ok(vec![Child::File("overtone.mod.toml".into())])
    }

    fn reader(&self, path: &Path) -> io::Result<Box<dyn io::Read + '_>> {
        assert_eq!(thread::current().id(), self.caller);
        assert!(path.ends_with("overtone.mod.toml"));
        let read = self.reads.fetch_add(1, Relaxed) + 1;
        match self.event {
            Event::CancelRead(n) if read == n => self.stop.store(true, Relaxed),
            Event::ChangeDocument if read > self.width => return Ok(Box::new(&b"format = 99"[..])),
            _ => {}
        }
        Ok(Box::new(BODY))
    }
}

#[test]
fn same_rows_and_two_observations_with_bounded_listing_threads() {
    for (width, serial) in [(WIDTH, true), (15, false), (4096, false)] {
        let tree = Tree {
            width,
            ..Tree::new(Event::None)
        };
        let selection = Selection::descriptions();
        let view = if serial {
            selection.serial()
        } else {
            selection
        }
        .inspect(&tree)
        .unwrap();
        assert_eq!(view.entries().len(), width);
        assert!(view.complete_inventory());
        assert!(
            view.entries()
                .windows(2)
                .all(|p| p[0].folder() < p[1].folder())
        );
        assert!(
            view.entries()
                .iter()
                .all(|e| e.description().source().unwrap().as_bytes() == BODY)
        );
        assert!(matches!(view.resolve("same"),Resolution::Ambiguous(v) if v.len()==width));
        assert_eq!(tree.lists.load(Relaxed), 2 * (width + 1));
        assert_eq!(tree.reads.load(Relaxed), 2 * width);
        let split = !serial && width == 4096;
        assert_eq!(tree.requests.load(Relaxed), if split { 2 } else { 0 });
        for pass in tree.threads {
            let ids = pass.into_inner().unwrap();
            assert!((1..=4).contains(&ids.len()));
            if !split {
                assert_eq!(ids, HashSet::from([tree.caller]));
            }
        }
    }
}

#[test]
fn existing_sources_keep_serial_order_on_wide_trees() {
    use std::cell::Cell;

    struct Serial(Cell<usize>);
    impl Source for Serial {
        fn list(&self, at: &Path) -> io::Result<Vec<Child>> {
            let position = self.0.get() % (WIDTH + 1);
            self.0.set(self.0.get() + 1);
            if position == 0 {
                assert!(at.as_os_str().is_empty());
                return Ok((0..WIDTH)
                    .map(|i| Child::Folder(i.to_string().into()))
                    .collect());
            }
            assert_eq!(at, Path::new(&(WIDTH - position).to_string()));
            Ok(vec![Child::File("overtone.mod.toml".into())])
        }

        fn reader(&self, _: &Path) -> io::Result<Box<dyn io::Read + '_>> {
            panic!("inventory must not open documents")
        }
    }

    let source = Serial(Cell::new(0));
    let view = Selection::inventory().inspect(&source).unwrap();
    assert_eq!(view.entries().len(), WIDTH);
    assert_eq!(source.0.get(), 2 * (WIDTH + 1));
}

#[test]
fn failures_have_serial_priority_and_partial_coverage_requires_stable_gaps() {
    for selection in [Selection::inventory(), Selection::inventory().serial()] {
        assert!(matches!(selection.inspect(&Tree::new(Event::Deny)),
            Err(Failure::Discovery(e)) if e.kind()==ErrorKind::PermissionDenied));
        let partial = selection.allow_gaps();
        let view = partial.inspect(&Tree::new(Event::Deny)).unwrap();
        assert!(!view.complete_inventory());
        assert_eq!(view.entries().len(), WIDTH - 2);
        assert_eq!(view.gaps().len(), 2);
        assert_eq!(view.gaps()[0].folder(), Path::new("510"));
        assert_eq!(view.gaps()[1].reason(), ErrorKind::PermissionDenied);
        for event in [Event::Recover, Event::Disappear, Event::RemoveMarker] {
            assert!(matches!(
                partial.inspect(&Tree::new(event)),
                Err(Failure::Stale)
            ));
        }
        for event in [Event::Duplicate, Event::Invalid] {
            assert!(
                matches!(partial.inspect(&Tree::new(event)),Err(Failure::Discovery(e)) if e.kind()==ErrorKind::InvalidData)
            );
        }
    }
    assert!(matches!(
        Selection::descriptions().inspect(&Tree::new(Event::ChangeDocument)),
        Err(Failure::Stale)
    ));
}

#[test]
fn cancellation_never_returns_a_partial_view() {
    let selection = Selection::descriptions().allow_gaps();
    let tree = Tree::new(Event::None);
    tree.stop.store(true, Relaxed);
    assert!(matches!(
        selection.inspect_cancellable(&tree, &tree.stop),
        Err(Failure::Cancelled)
    ));
    assert_eq!(tree.lists.load(Relaxed), 0);
    for pass in [1, 2] {
        let tree = Tree::new(Event::CancelListing(pass));
        assert!(matches!(
            selection.inspect_cancellable(&tree, &tree.stop),
            Err(Failure::Cancelled)
        ));
        assert_eq!(
            tree.reads.load(Relaxed),
            if pass == 1 { 0 } else { 2 * WIDTH }
        );
    }
    for n in [1, WIDTH + 1] {
        let tree = Tree::new(Event::CancelRead(n));
        assert!(matches!(
            selection.inspect_cancellable(&tree, &tree.stop),
            Err(Failure::Cancelled)
        ));
        assert_eq!(tree.reads.load(Relaxed), n);
    }
    let tree = Tree::new(Event::CancelRead(2));
    assert!(matches!(
        selection.at_cancellable(&tree, "1", &tree.stop),
        Err(Failure::Cancelled)
    ));
    assert_eq!(tree.requests.load(Relaxed), 0);
    assert_eq!(tree.lists.load(Relaxed), 2);
}

#[test]
fn directory_keeps_the_same_depth_and_link_boundary_on_wide_walks() {
    use repertoire::Directory;
    use std::fs;

    let root = std::env::temp_dir().join(format!("repertoire-walk-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let library = root.join("library");
    fs::create_dir(&library).unwrap();
    for i in 0..WIDTH {
        fs::create_dir(library.join(i.to_string())).unwrap();
    }
    let deep = library.join("0/a/b/c/d/e/f");
    fs::create_dir_all(deep.join("too-deep")).unwrap();
    fs::write(deep.join("overtone.mod.toml"), BODY).unwrap();
    fs::write(deep.join("too-deep/overtone.mod.toml"), BODY).unwrap();
    for excluded in [".overtone", "__MACOSX", "IMM_TEMP_5"] {
        fs::create_dir(library.join("5").join(excluded)).unwrap();
        fs::write(
            library.join("5").join(excluded).join("overtone.mod.toml"),
            BODY,
        )
        .unwrap();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let outside = root.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("overtone.mod.toml"), BODY).unwrap();
        symlink(&outside, library.join("1/linked")).unwrap();
        symlink(
            outside.join("overtone.mod.toml"),
            library.join("2/overtone.mod.toml"),
        )
        .unwrap();
        assert!(Directory::open(library.join("1/linked")).is_err());
    }
    let source = Directory::open(&library).unwrap();
    for selection in [
        Selection::descriptions(),
        Selection::descriptions().serial(),
    ] {
        let view = selection.inspect(&source).unwrap();
        assert!(view.complete_inventory());
        assert_eq!(view.entries().len(), 1);
        assert_eq!(view.entries()[0].folder(), Path::new("0/a/b/c/d/e/f"));
        assert!(matches!(view.resolve("same"), Resolution::Unique(_)));
    }
    fs::remove_dir_all(&root).unwrap();
}
