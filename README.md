<h1 align="center">Repertoire</h1>

<p align="center">Read installed mod libraries without changing them.</p>

<p align="center">
  <a href="https://github.com/tonewright/repertoire/actions/workflows/check.yml"><img src="https://github.com/tonewright/repertoire/actions/workflows/check.yml/badge.svg?branch=main&amp;event=push" alt="Check Repertoire"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/Rust-1.95%2B-d9c08a?labelColor=161920" alt="Rust 1.95 or later"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-d9c08a?labelColor=161920" alt="GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#inspect-a-library">Example</a> ·
  <a href="API.md">API</a> ·
  <a href="docs/INSPECTION.md">Inspection rules</a> ·
  <a href="cases/inspection.tsv">Test cases</a>
</p>

A newer tool updates a library. Your browser can still show the names of mods
whose descriptions it understands. If one mod uses a newer format, the browser
can show its folder and explain why the description is unavailable.

| Installed files | What the browser can show |
| --- | --- |
| Newer producer, readable description | Name, game and any existing ID |
| Readable description, newer export | Description and a separate export warning |
| Newer description | Folder and the unsupported format number |

Repertoire returns an immutable snapshot. It never creates a mod ID, takes a
lock, recovers a save or upgrades files. A successful read grants no permission
to write.

## Install

Use Rust 1.95 or later. To work from a checkout beside your application, add
the following to your application's `Cargo.toml`.

```toml
[dependencies]
repertoire = { path = "../repertoire" }
```

For reproducible builds from Git, pin a reviewed commit with Cargo's `rev` field
and keep your lockfile under version control.

## Inspect a library

```rust
use repertoire::{Directory, Selection};

let root = std::env::args_os().nth(1).expect("supply a library directory");
let library = Directory::open(root).unwrap();
let view = Selection::descriptions().allow_gaps().inspect(&library).unwrap();
for gap in view.gaps() {
    eprintln!("{}: {:?}", gap.folder().display(), gap.reason());
}
for entry in view.entries() {
    println!("{}  {:?}", entry.folder().display(), entry.description().value());
}
```

Run the [complete example](examples/inspect.rs) from this repository with
a path to an existing library.

```sh
cargo fetch --locked
cargo run --locked --offline --example inspect -- ./Mods
```

## Choosing what to show

Each file has its own result. Use [the API guide](API.md) to look up declared
IDs, handle missing records, cancel a scan and retry a stale view. The [inspection rules](docs/INSPECTION.md)
describe the directory boundary, versions and input limits.

## Contributing

Read the [contribution guide](CONTRIBUTING.md) to run the tests or add a case.
Repertoire is licensed under [GPL-3.0-or-later](LICENSE).
