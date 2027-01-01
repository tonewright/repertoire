# Working in Repertoire

Repertoire observes an installed library through a read-only source.
Start with the [API](API.md) and [inspection rules](docs/INSPECTION.md).

## Before changing code

1. Check the working tree and preserve changes made by others. Use a separate Git worktree for concurrent work.
2. Follow [DECISIONS.md](DECISIONS.md) to the rule and its tests. Search the existing implementation
   before adding an abstraction.
3. Identify the observable change. Check both readable and refused inputs.

## Architecture

- Dependencies point one way. Layout names the files and discovery rules. Stamp decoding
  preserves historical comparisons. Document readers translate Stave results. Inspection
  assembles and rechecks snapshots. Directory implements Source using the filesystem.
- Keep fields private. A snapshot owns its evidence. Never reopen a file to answer a query.
  No public constructor may attach a projection to unrelated bytes.
- Keep each rule with its owner. Stave reads formats and records. Applications select
  operations and control writes. A producer number alone cannot decide a file's standing.
- Use safe Rust. No application or launcher dependencies, hidden settings, build scripts
  or write operations. Keep platform details behind Source. Keep layout usable with std alone.
- Reject partial projections. Keep missing, inaccessible, malformed and unsupported records
  distinguishable. Preserve ambiguity and test concurrent change without relying on timing.
- A file holds one subject and at most 500 lines of code. Split by responsibility before
  reaching that limit. Keep the module graph acyclic. Use descriptive names for concrete roles.

## Change and review

- Follow [CONTRIBUTING.md](CONTRIBUTING.md). Use one focused change per commit and a short
  present-tense subject. Keep public API examples executable and document failure modes.
- Write a regression case for the changed behavior. Extend a relevant case before adding
  another. Prefer observable outcomes over implementation details. Never assert wall time.
- Check cost where a change affects allocations, ordering or traversal. State the workload,
  baseline and results before making a performance claim.
- Review correctness, architecture, public documentation and cost. A substantial change
  needs independent review. Resolve findings before the final clean pass.
- Update the existing decision and its examples in the same change when a rule moves.
  Keep the index current. Describe alternatives and what callers must do differently.
- Review every file, fixture, commit message and release artifact as public material.
  Exclude local paths, private data, unpublished product details and third-party captures.
  Run [the release checks](RELEASING.md) before tagging.
