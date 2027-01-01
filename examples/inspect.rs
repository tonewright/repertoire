//! List a library and the reason any description is unavailable.

use repertoire::{Directory, Selection};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("supply a library directory")?;
    let snapshot = Selection::descriptions()
        .allow_gaps()
        .inspect(&Directory::open(path)?)?;
    for gap in snapshot.gaps() {
        eprintln!("{}: {:?}", gap.folder().display(), gap.reason());
    }
    for entry in snapshot.entries() {
        let folder = entry.folder().display();
        match entry.description().value() {
            Ok(description) => println!("{folder}\t{}", description.name().unwrap_or("(unnamed)")),
            Err(issue) => println!("{folder}\t{issue:?}"),
        }
    }
    Ok(())
}
