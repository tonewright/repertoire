<h1 align="center">Repertoire</h1>

<p align="center">List the mods in an Overtone library from Rust, without changing a file.</p>

<p align="center">
  <a href="https://github.com/tonewright/repertoire/actions/workflows/check.yml"><img src="https://github.com/tonewright/repertoire/actions/workflows/check.yml/badge.svg?branch=main&amp;event=push" alt="Check Repertoire"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/Rust-1.95%2B-d9c08a?labelColor=161920" alt="Rust 1.95 or later"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-d9c08a?labelColor=161920" alt="GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#list-a-library">Example</a> ·
  <a href="#find-a-mod-by-id">Find a mod</a> ·
  <a href="#formats">Formats</a> ·
  <a href="#performance">Performance</a> ·
  <a href="API.md">API</a>
</p>

Repertoire is for mod browsers, launchers and other tools that work beside
[Overtone](https://overtone.tools). Point it at a library and it lists every
installed mod with its name, ID and file versions.

Overtone updates its files often, and your tool may be older than the library it
opens. Each file is checked on its own, so your tool keeps what it can still read.

| In the library | What your tool can show |
| :--- | :--- |
| A newer Overtone wrote it, file formats unchanged | Everything |
| A mod's export is newer than your tool | The mod's details, and a warning about the export |
| A mod's description is newer, or has a mistake further down | Its name, ID and folder, and the reason the rest is unavailable |

It takes no lock, makes up no ID and repairs nothing. Reading a library never means
that your tool may write to it.

## Install

```toml
[dependencies]
repertoire = { git = "https://github.com/tonewright/repertoire", tag = "v0.3.0" }
```

Repertoire needs Rust 1.95 or later and a C compiler. It is not on crates.io. Before 1.0
a minor version may change the API, and the [changelog](CHANGELOG.md) says how to move.

## List a library

```rust
use repertoire::{Directory, Selection};

let root = std::env::args_os().nth(1).expect("supply a library directory");
let library = Directory::open(root).unwrap();
let view = Selection::descriptions().allow_gaps().inspect(&library).unwrap();
for gap in view.gaps() {
    eprintln!("{}: {:?}", gap.folder().display(), gap.reason());
}
for entry in view.entries() {
    let name = entry.header().and_then(|header| header.name()).unwrap_or("(unnamed)");
    match entry.description().value() {
        Ok(_) => println!("{}  {name}", entry.folder().display()),
        Err(issue) => println!("{}  {name}  {issue:?}", entry.folder().display()),
    }
}
```

With one mod your tool can read and one written for a later format, it prints:

```text
Light  Light Jacket
Rain  Changing Weather  Version { standing: Newer(100), span: Some(Span { from: 9, to: 12 }) }
```

To try it on a library of yours, run the [example](examples/inspect.rs) from a checkout.

```sh
cargo run --locked --example inspect -- path/to/Mods
```

## Find a mod by ID

`view.resolve("some-id")` tells you whether the library holds a mod.

| Answer | Meaning |
| :--- | :--- |
| `Unique` | One mod has this ID |
| `Ambiguous` | Several do, and all of them are returned |
| `Missing` | No installed mod has it |
| `Indeterminate` | The library could not be read well enough to say |

A mod whose description is newer or has a mistake in it still counts, as long as its ID
can be read. The [API guide](API.md#find-a-mod-by-id) says what leads to `Indeterminate`.

## Formats

[Stave](https://github.com/tonewright/stave) reads the files. This version accepts:

| File | Version |
| :--- | :--- |
| `overtone.mod.toml` | `format = 99` |
| `.overtone/export.toml` | `export = 36` |
| `.overtone/import.toml` | `version = 1` to `24` |
| `.overtone/state.toml` | `version = 1`, or none stated |
| `overtone.profile.toml` | `version = 2`, or none stated |
| `.overtone/library.toml` | any numbers |

A mod's name and ID are read at the top of the file, whatever its format number is. For the other details of a
newer format, update Repertoire. The [inspection rules](docs/INSPECTION.md) say which
folders count as mods and what the limits are.

## Performance

The time grows with the number of folders and the files you select. Each selected file is
read twice, to catch a change while the library is being read. Large libraries are listed
on up to four threads.

Choose only the files you need. `Selection::inventory()` opens none, and
`selection.at(&library, folder)` looks at a single mod.

## When to use something else

| You want to | Use |
| :--- | :--- |
| Read or edit a mod's files | [Stave](https://github.com/tonewright/stave) |
| Check a mod for mistakes | [Audition](https://github.com/tonewright/audition) |
| Install or repair Overtone | [Backline](https://github.com/tonewright/backline) |

## Project

[Documentation](DECISIONS.md) · [Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) ·
[Security](SECURITY.md)

Licensed under [GPL-3.0-or-later](LICENSE). A program you distribute with Repertoire in it
must be under the GPL too.
