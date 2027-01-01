# Changelog

What a program that uses Repertoire notices in each version, newest first.

## Unreleased

**Description format 99 is the one read.** Bring a description of 98 to 99 before you
inspect it. Until then `description()` answers that its version is behind, and
`Entry::header` still gives its ID and name.

## 0.3.0

**One unusable description no longer blocks every ID lookup.** `resolve` answered
`Indeterminate` for the whole library if any description was unreadable. It now compares
the ID at the top of each description, which can be read even if the rest cannot.

- `Entry::header` gives a mod's ID and name for a newer format, an unknown key or a
  mistake further down the file.
- `resolve` and `matching` now include entries whose description is unavailable. Check
  `description()` before you use an entry they return.
- `Indeterminate` remains for a partial view and for an unavailable description without
  an ID at its top. `Entry::identified` tells which entries those are.

## 0.2.1

- Broad directory trees are listed on up to four threads. `Selection::serial` keeps the
  work on the calling thread, and a custom `Source` stays serial unless it opts in.
- `inspect_cancellable` and `at_cancellable` stop a scan that is no longer needed.
- A snapshot keeps the text of its documents without spare capacity.

## 0.2.0

Choose the files to read with `Selection`, look at one folder with `at` and show a
library with unreadable folders with `allow_gaps`. `resolve` was added.

To move from 0.1:

- Read the effective version with `value()?.version()` on `ExportInfo`,
  `StateInfo` and `ProfileInfo` after handling document errors. These types
  describe readable headers and their file gates. Validate references,
  settings and assets separately before relying on them.
- Match `Issue::Version { standing, span }` and handle missing fields,
  malformed declarations and stamp errors separately. A span indexes the
  original bytes. Keep a fallback for new diagnostics.
- Use `stamp::checked` on strict UTF-8 for existing files. Reserve `decode`
  for reproducing historical comparisons. Handle absence in the storage layer.
  Empty documents, duplicate keys, invalid numbers and sections fail the check.
- Review whitespace-only IDs and code that previously assumed a single
  readable match was conclusive. Use `resolve` for identity decisions.

## 0.1.0

The first version.
