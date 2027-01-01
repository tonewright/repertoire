# Repertoire API

## Observe a library

Bind a trusted root with `Directory::open` and pass it to `inspect`. A virtual
filesystem can implement `Source` with a complete child listing and a reader for
regular files. Paths are relative to one root. The empty path denotes that root.
Report absent files with `NotFound` and preserve other access failures.

```rust
use repertoire::{Directory, Failure, inspect};

let root = std::env::args_os().nth(1).unwrap();
let library = Directory::open(root).unwrap();
let view = match inspect(&library) {
    Err(Failure::Stale) => inspect(&library), // one bounded retry
    result => result,
}.unwrap();

for entry in view.matching("sample") {
    println!("{}", entry.folder().display());
}
```

A snapshot owns the bytes it can expose. Use the relative folder to identify a row
in that snapshot.

## Find a mod by ID

`Entry::header` gives the ID and name at the top of a description. It is available
even if the description has an unsupported format, an unknown key or a mistake further
down. Use it to label and identify a mod. It says nothing about the rest of the file.

`resolve` compares the IDs of the whole library.

| Answer | When |
| --- | --- |
| `Unique` | One mod has the ID and every other entry is identified |
| `Ambiguous` | Two or more mods have the ID |
| `Missing` | Every entry is identified and none has the ID |
| `Indeterminate` | The ID is blank, or an entry that could hold it is in doubt |

An entry found this way may have an unavailable description. Check `description()`
before using it. An answer is in doubt in any of these cases:

* The view covers one folder or has gaps, so `complete_inventory()` is false.
* The selection leaves out descriptions.
* An entry is not identified. Its description is unavailable and no ID could be read at
  its top. It may be damaged there, or a later format may keep the ID elsewhere. To tell
  a person which mods to look at, list the entries where `identified()` is false.

`matching` returns every entry with the ID in path order and leaves the rest to you.
`declared_id` discards whitespace-only declarations and preserves the exact spelling of
all other IDs.

## Choose the inputs for an operation

Start with `Selection::inventory()` for folders or `Selection::descriptions()` for
a browser. Use `with_export`, `with_state`, `with_import`, `with_stamp` and
`with_profile` to add inputs. `inspect(&library)` is shorthand for
`Selection::all().inspect(&library)`. To inspect a known folder, call
`selection.at(&library, relative_folder)`. This checks its ancestry and
membership without walking siblings. Each observation stands on its own.

A caller can opt into `allow_gaps()` and display each inaccessible subtree from
`gaps()`. Root failures still fail the call. A targeted view and a view with
gaps both report `complete_inventory() == false`. Never silently omit inaccessible
in-scope directories in an adapter.

## Control a scan

`Directory` may overlap directory listings on a broad walk. Use
`selection.serial()` to keep every operation on the calling thread.
Custom sources stay serial unless they explicitly opt in. A thread-safe
source can implement `Source::concurrent_listings` by returning `Some(self)`.
Its listings must have the same coverage and error rules in any call order.
Document reads and direct folder queries always stay serial.

A host can share an `AtomicBool` with its refresh task. Set the flag to
`true` when the result is no longer needed. Keep it set until the call returns.
Use a fresh flag for a new task.

```rust
use repertoire::{Directory, Failure, Selection};
use std::sync::atomic::AtomicBool;

let root = std::env::args_os().nth(1).unwrap();
let library = Directory::open(root).unwrap();
let cancel = AtomicBool::new(false);
match Selection::descriptions().inspect_cancellable(&library, &cancel) {
    Ok(view) => println!("{} entries", view.entries().len()),
    Err(Failure::Cancelled) => {}
    Err(error) => eprintln!("{error}"),
}
```

For a single folder use `selection.at_cancellable(&library, folder, &cancel)`.
Cancellation is cooperative. An ongoing listing, read or parse can finish.
When a check observes cancellation, the operation joins its workers and returns
`Failure::Cancelled` without a snapshot. A host should still discard an obsolete
result if cancellation raced with completion.

## Read the result

| Accessor | Successful value |
| --- | --- |
| `Snapshot::stamp` | Ordered name and number pairs |
| `Snapshot::profile` | Effective profile version |
| `Entry::header` | ID and name, as an `Option` without a source or an issue |
| `Entry::description` | Format and optional ID, display name and game |
| `Entry::export` | Effective export version |
| `Entry::state` | Effective state version |
| `Entry::import` | Import version and recorded producer revision |

Every accessor but `header` returns a `Document<T>`. Its `value()` and `source()` share a result.
The source is the original UTF-8 text. Pass that text directly to a more specialized
reader if you need additional fields. The version alone says nothing about the
presence or validity of any particular referenced asset.

Unselected inputs have `Revision::Unobserved` and `Issue::NotSelected`.
Accessors never perform deferred I/O. For selected inputs, `revision()` distinguishes missing files, unavailable bytes and the digest of
observed bytes. An unsupported document has a digest but no readable source.
An `Issue` identifies the reason, including version standing, a byte offset for
encoding errors, or a half-open byte span for a syntax or declaration error.
An absent optional document is a normal result.

Inventory failures apply to the whole call. Retry `Failure::Stale` with a bounded
policy. Report `Failure::Discovery` with its cause. For `Failure::Budget`, consider
an explicit budget appropriate to the host. See [inspection rules](docs/INSPECTION.md).

## Select a dependency surface

| Cargo features | Public modules and operations |
| --- | --- |
| No default features | `declared_id`, `layout` paths and discovery rules, using only the standard library |
| `stamp` alone | Also `stamp::checked`, `stamp::decode` and `stamp::newer_than` |
| `inspection` (default) | All of the above plus sources, snapshots and document projections |

A host comparing a historical stamp supplies the numbers that apply to the
operation and a policy for unknown names. A host that needs all names should use
`Unknown::Holds`. Use `Passes` only for an explicitly limited projection.

```rust
use repertoire::stamp::{Unknown, checked, newer_than};

let entries = checked("derive = 8\n").unwrap();
let local = |name: &str| (name == "derive").then_some(7);
let newer = newer_than(&entries, &local, Unknown::Holds).unwrap();
assert_eq!(newer.theirs, "8");
```

This comparison cannot establish completeness or authorize a write. See the
[design decisions](docs/DESIGN.md) for the distinction between stamp projections.
