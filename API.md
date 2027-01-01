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
in that snapshot. `matching` returns every readable description with the specified
nonempty ID in path order. Empty, missing and unreadable IDs never match.
One match among readable entries cannot establish uniqueness among unreadable ones.

## Read the result

| Accessor | Successful value |
| --- | --- |
| `Snapshot::stamp` | Ordered name and number pairs |
| `Snapshot::profile` | Effective profile version |
| `Entry::description` | Format and optional ID, display name and game |
| `Entry::export` | Effective export version |
| `Entry::state` | Effective state version |
| `Entry::import` | Import version and recorded producer revision |

Each accessor returns a `Document<T>`. Its `value()` and `source()` share a result.
The source is the original UTF-8 text. Pass that text directly to a more specialized
reader if you need additional fields. The version alone says nothing about the
presence or validity of any particular referenced asset.

`revision()` distinguishes missing files, unavailable bytes and the digest of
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
| No default features | `layout` paths and discovery rules, using only the standard library |
| `stamp` alone | Also `stamp::decode` and `stamp::newer_than` |
| `inspection` (default) | All of the above plus sources, snapshots and document projections |

A host comparing a historical stamp supplies the numbers that apply to the
operation and a policy for unknown names. A host that needs all names should use
`Unknown::Holds`. Use `Passes` only for an explicitly limited projection.

```rust
use repertoire::stamp::{Unknown, decode, newer_than};

let entries = decode(b"derive = 8\n");
let local = |name: &str| (name == "derive").then_some(7);
let newer = newer_than(&entries, &local, Unknown::Holds).unwrap();
assert_eq!(newer.theirs, "8");
```

This comparison cannot establish completeness or authorize a write. See the
[design decisions](docs/DESIGN.md) for the distinction between stamp projections.
