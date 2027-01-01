# Contributing to Repertoire

Install Git, [rustup](https://rustup.rs/), a C toolchain for native dependencies
and Python 3.11 or later. Rustup reads [rust-toolchain.toml](rust-toolchain.toml).
Python runs the packaging and documentation checks.

## Run the checks

```sh
cargo fetch --locked
cargo test --locked --offline
cargo clippy --locked --offline --workspace --all-targets -- -D warnings
cargo doc --locked --offline --workspace --no-deps
python tools/check.py
```

CI also runs `cargo deny --locked check` on the licences and sources of the dependencies.
Run it yourself if you change one. Format Rust code with `cargo fmt`.

The first command downloads the pinned dependencies. The remaining Cargo commands
work offline. Stage any new package files before checking the source archive.

## Propose a change

Read the [design decisions](docs/DESIGN.md) and [inspection rules](docs/INSPECTION.md).
Describe the expected and observed behavior on a synthetic library. Add a row to
[the case table](cases/inspection.tsv) for a new file combination. Extend
[the inspection tests](tests/inspection.rs) for changes during discovery or capture.

Add a line to the [changelog](CHANGELOG.md) for anything a program would notice.
Keep each branch focused on one change. Describe changes to accepted values,
output order, allocations or public API. Include the checks you ran and their
results. See [SECURITY.md](SECURITY.md) for private reporting.
