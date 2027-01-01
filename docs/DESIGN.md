# Design decisions

**Status:** built, 2027-01-01. What Repertoire reads for itself, what it leaves to others and why.

## 1. Read each file independently

A producer can change how it derives an export without changing a description.
Refusing the entire library would hide compatible documents. Accepting every
file behind a familiar stamp would expose unknown data.

Repertoire observes the library and translates results from
[Stave](https://github.com/tonewright/stave). Stave owns syntax, declared versions,
schema, intent and record readers. Repertoire retains only the projections needed
for discovery and provenance. Deeper queries can reuse the same source text.
Semantic validation, capability negotiation and migration belong to their
respective callers. No application, transport or game is required.

## 2. Keep observations immutable

A folder is an address within one view. Renaming a folder or editing its
description can change a later view. Resolving duplicate IDs by choosing the
first would make identity depend on traversal order. Report all matches instead.

Opening files again during an individual query could mix observations. Capture
and verify the inputs before returning an owned snapshot. Content revisions
detect same-size edits even with coarse timestamps. The second pass costs
another directory walk and another read of each input. A caller that needs
transactional isolation must supply an isolated source.

## 3. Preserve historical comparisons

A writer may have an established policy for unknown keys, missing stamps and
unreadable numbers. Keep that policy in the writer. The compatibility decoder
retains preamble order, duplicates and unknown names. Invalid UTF-8 is replaced
and an unreadable number is represented by `None`. Comparison delegates number
ordering to Stave and returns the first applicable mismatch.

Inspection also checks the structured document and agreement with the preamble.
A spelling the historical decoder cannot read fails the stamp projection. This
prevents an apparently valid result with a missing number. Other files retain
their own results.

## 4. Separate discovery from storage

The [layout module](../crates/layout/src/lib.rs) owns relative names, exclusions and depth.
A host can reuse those rules in a specialized walk without linking the inspection
reader. A source may narrow the visible inventory. It must enumerate that inventory
completely and keep reads inside its root.

The inspection engine consumes two operations. The filesystem adapter implements
them using regular files and directory listings. There is no operation for locks,
repairs, writes, configuration or machine discovery. The application owns the
choice of root and its trust boundary.

## 5. Select inputs before discovery

A browser can show a description even when unrelated exports exceed its
budget. Declare the input set up front and verify precisely that set. Keep
unobserved, missing and unreadable inputs distinct. A scoped view cannot
prove global uniqueness. A later request for detail creates a new observation
and cannot retroactively extend an earlier one.

## 6. Bound work inside one observation

The host schedules refreshes and decides when to retire an old view.
Repertoire keeps no global pool, cache or background task. A serial walk
can divide an existing stack of disjoint subtrees among scoped workers.
Each uses the same discovery rules and owns its local traversal stack.
A short critical section assigns roots in serial order. Filesystem calls
happen outside it. Each worker holds at most one directory listing at a time.

An error stops work on later subtrees. Earlier ones can still establish a
higher-priority failure. The caller joins every worker before returning.
Membership and gap checks use the same sorted inventories in either mode.
Reading selected documents in path order keeps input budgets deterministic
and avoids multiplying the memory cost of parsing large files.

## 7. Identify a mod apart from validating it

A lookup needs to know which mod each folder holds. It does not need the rest of the
description. Requiring a valid description made one typo in a large library leave every
lookup without an answer.

The ID and name are read from the keys above the first table, without the format gate.
Overtone names a mod the same way before reading the rest. An ID found there counts.
An ID not found there proves nothing unless the whole description is readable, since a
later format may move it and a mistake may hide it. Such an entry leaves the lookup
indeterminate, because a guess could give a false `Missing` or `Unique`.

Accepting a whole description despite unknown keys was the alternative. It would pass
unchecked data to callers that rely on the format gate.
