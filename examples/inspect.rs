//! List a library and the reason any description is unavailable.

use repertoire::{Directory, inspect};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("supply a library directory")?;
    let snapshot = inspect(&Directory::open(path)?)?;
    for entry in snapshot.entries() {
        let folder = entry.folder().display();
        match entry.description().value() {
            Ok(description) => println!("{folder}\t{}", description.name().unwrap_or("(unnamed)")),
            Err(issue) => println!("{folder}\t{issue:?}"),
        }
    }
    Ok(())
}
