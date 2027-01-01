// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Divide one pending stack of independent subtrees once per pass.
//! No worker can start more workers. Each has one listing and one local walk.

use super::{Failure, Folder, Inventory, Source, Walk, checkpoint};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};
use std::thread;

const LANES: usize = 4;
const MIN_FOLDERS: usize = 320;
const MIN_PENDING: usize = 4 * LANES;

/// Small and narrow walks avoid worker setup. The stack already contains the
/// remaining roots, so deciding whether to split takes no additional reads.
pub(super) fn worthwhile(visited: usize, pending: usize) -> bool {
    pending >= MIN_PENDING && visited + pending >= MIN_FOLDERS
}

pub(super) fn finish(
    source: &(dyn Source + Sync),
    partial: bool,
    cancel: &AtomicBool,
    pending: Vec<Folder>,
    inventory: &mut Inventory,
) -> Result<(), Failure> {
    // Number the roots in the order a serial pop would visit them. An error
    // stops speculative work after its root, but earlier roots must finish.
    let roots = Mutex::new(pending.into_iter().rev().enumerate());
    let first_error = AtomicUsize::new(usize::MAX);
    let work = || {
        let walk = Walk {
            source,
            partial,
            cancel,
        };
        let mut local = Inventory::default();
        let mut stack = Vec::new();
        loop {
            let Some((index, root)) = roots.lock().unwrap().next() else {
                break;
            };
            stack.push(root);
            while let Some(folder) = stack.pop() {
                if index > first_error.load(Relaxed) {
                    return Ok(local);
                }
                if let Err(why) = walk.visit(&mut local, &mut stack, folder) {
                    first_error.fetch_min(index, Relaxed);
                    return Err((index, why));
                }
            }
        }
        Ok(local)
    };
    thread::scope(|scope| {
        // The caller participates even if the OS cannot create another thread.
        let mut handles = Vec::with_capacity(LANES - 1);
        for _ in 1..LANES {
            let Ok(handle) = thread::Builder::new().spawn_scoped(scope, work) else {
                break;
            };
            handles.push(handle);
        }
        let mut failure = None;
        for result in std::iter::once(work()).chain(handles.into_iter().map(|h| h.join().unwrap()))
        {
            match result {
                Ok(mut local) => {
                    inventory.folders.append(&mut local.folders);
                    inventory.gaps.append(&mut local.gaps);
                }
                Err((index, why)) if failure.as_ref().is_none_or(|(first, _)| index < *first) => {
                    failure = Some((index, why));
                }
                Err(_) => {}
            }
        }
        checkpoint(cancel)?;
        failure.map_or(Ok(()), |(_, why)| Err(why))
    })
}
