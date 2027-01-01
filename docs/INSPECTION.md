# Inspection rules

**Status:** built, 2027-01-01. Which folders count as mods, how each file is checked and what a view guarantees.

## Discovery

Walk from the library directory, accepting folders at depths 1 through 7
that contain a regular file named `overtone.mod.toml`. A nested mod has its own row.
Skip dotted directories, the recycle bin, macOS archive metadata and recognized
manager backups and staging folders. The [layout module](../crates/layout/src/lib.rs) specifies
the exact shapes. Use relative native paths in sorted order. Preserve non-UTF-8
path components where the operating system supports them.

The standard adapter checks the root and path components for links and Windows
reparse points. It skips linked children and refuses special files as documents.
Use a trusted root. These checks cannot protect against a hostile process replacing
a directory between the metadata check and the open. Use a protected snapshot or
a stronger host-supplied source when path substitution is possible.

## File gates

| Path | Read rule |
| --- | --- |
| Library `.overtone/library.toml` | Checked unsigned stamp entries, independent of file gates |
| Library `overtone.profile.toml` | Stave profile reader |
| Mod `overtone.mod.toml` | Current Stave description format, syntax, schema and intent |
| Mod `.overtone/export.toml` | Stave export reader with no unread declarations |
| Mod `.overtone/state.toml` | Stave legacy-compatible state reader |
| Mod `.overtone/import.toml` | Stave import reader, including derive, with no unread declarations |

The [case table](../cases/inspection.tsv) records version combinations for this pin.
Its result column describes the description. A dash denotes an absent record.

The ID and name above a description's first table are read before its gate, whatever
the format number. They are unavailable if the text is not UTF-8, the ID is not a
string or a syntax fault lies above the first table.

State and profile report their effective versions under Stave's rules. They do
not certify every setting. An import's own derive is its provenance. A library
stamp cannot supply missing provenance.

## Consistency and cost

Full inspection checks two library documents and four paths per entry.
A selection checks only requested paths in both passes. Folder inventory opens
zero documents. A direct folder query lists just its ancestry and the folder.
Partial discovery records stable failed subtrees by path and error kind. A
changed gap invalidates the view even when no mod appears. The first pass collects projections. The verification pass
compares file observations and checks membership again. A changed digest, a
transition to or from missing, a changed access error or changed membership
invalidates the view. No automatic retry occurs. A change that is undone between
observations or that happens after a path's last check can go undetected.

The directory adapter may list up to four folders concurrently per observation,
including the calling thread. It divides pending subtrees at most once per pass.
A worker finishes its current listing before it can observe cancellation.
Small and narrow walks avoid worker setup. Worker creation failure reduces
concurrency. Results remain sorted by path. For a fixed listing order, a strict
walk reports the same first failing subtree as a serial walk.

Successful documents retain their exact UTF-8 bytes without spare buffer capacity.
Transient read buffers, parser storage, directory listings and thread stacks
still contribute to peak memory. A refresh that retains the previous observation
needs space for both views.

By default, the limit is 16 MiB per file and 256 MiB across complete inputs in
the first pass, including malformed selected files. One extra byte detects oversize files.
An oversized document reports an access issue with `FileTooLarge`. The aggregate
limit fails the whole call. Use `inspect_with_limits` to set both bounds. Inventory,
parser allocations and projection storage are additional. A digest covers the
exact observed bytes and serves only as a change detector.

See the [API](../API.md) for error handling and [design decisions](DESIGN.md) for
the difference between inspection and historical comparisons.
