//! The only translation from Stave's file readers into owned snapshot data.

use crate::stamp;
use file_version::{Standing, Versions};
use stave_doc::{Parsed, Span};
use stave_records::{File, Kind};

/// Observation of the exact bytes at a path. Even an unsupported file has a revision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Revision {
    /// No file at this path.
    Missing,
    /// The source could not supply bytes.
    Unavailable(std::io::ErrorKind),
    /// Content digest in Stave's 16-byte digest representation.
    Content([u8; 16]),
}

/// Why no typed projection is available. Spans are half-open byte ranges in the input.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Issue {
    /// No document exists. This is normal for optional records.
    Missing,
    /// A source error other than a missing file.
    Access(std::io::ErrorKind),
    /// First invalid UTF-8 byte.
    Encoding(usize),
    /// The document's own version is unsupported, absent or malformed.
    Version(Standing),
    /// First syntax fault reported by Stave.
    Syntax(Span),
    /// First unsupported or invalid declaration.
    Declaration(Span),
    /// An owner refused a record, for example an import with no derive.
    InvalidRecord,
}

/// One observed input. Only successfully read files expose text and a projection.
#[derive(Debug)]
pub struct Document<T> {
    revision: Revision,
    read: Result<(String, T), Issue>,
}

impl<T> Document<T> {
    /// Content identity or the absence observed at capture time.
    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// The owner's checked projection or the reason it is unavailable.
    pub fn value(&self) -> Result<&T, &Issue> {
        self.read.as_ref().map(|(_, value)| value)
    }

    /// Exact source text, for a further owner-specific query on the same bytes.
    pub fn source(&self) -> Result<&str, &Issue> {
        self.read.as_ref().map(|(text, _)| text.as_str())
    }

    pub(crate) fn read(
        input: std::io::Result<Vec<u8>>,
        parse: impl FnOnce(&str) -> Result<T, Issue>,
    ) -> Self {
        let revision = revision(&input);
        let read = input
            .map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => Issue::Missing,
                kind => Issue::Access(kind),
            })
            .and_then(|bytes| {
                String::from_utf8(bytes)
                    .map_err(|why| Issue::Encoding(why.utf8_error().valid_up_to()))
            })
            .and_then(|text| parse(&text).map(|value| (text, value)));
        Self { revision, read }
    }
}

pub(crate) fn revision(input: &std::io::Result<Vec<u8>>) -> Revision {
    match input {
        Ok(bytes) => Revision::Content(blake3_digest::of(bytes).bytes()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Revision::Missing,
        Err(e) => Revision::Unavailable(e.kind()),
    }
}

/// Declared identity and display metadata from a supported description.
#[derive(Debug, Eq, PartialEq)]
pub struct Description {
    id: Option<String>,
    name: Option<String>,
    game: Option<String>,
}

impl Description {
    /// Effective format accepted by this reader.
    pub fn format(&self) -> u32 {
        stave_schema::FORMAT
    }
    /// Existing identifier. Inspection never generates one.
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }
    /// Display name, if declared.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    /// Explicit game identifier, without consulting the local machine.
    pub fn game(&self) -> Option<&str> {
        self.game.as_deref()
    }
}

/// Values from an actual import record, independent of the library stamp.
#[derive(Debug, Eq, PartialEq)]
pub struct Provenance {
    version: u32,
    derive: u32,
}

impl Provenance {
    /// Import record version.
    pub fn version(&self) -> u32 {
        self.version
    }
    /// Producer revision that made this import.
    pub fn derive(&self) -> u32 {
        self.derive
    }
}

fn syntax(parsed: &Parsed<'_>) -> Result<(), Issue> {
    match parsed.tree().faults().first() {
        Some(fault) => Err(Issue::Syntax(fault.span)),
        None => Ok(()),
    }
}

pub(crate) fn library(text: &str) -> Result<stamp::Stamped, Issue> {
    let parsed = Parsed::read(text);
    syntax(&parsed)?;
    let tree = parsed.tree();
    let numbers = stamp::numbers(parsed.document());
    let mut projected = numbers.iter();
    for (name, id) in tree.entries(tree.root()) {
        let Some((key, Some(value))) = projected.next() else {
            return Err(Issue::Declaration(tree.span(id)));
        };
        if key != name || tree.integer(id) != Some(i64::from(*value)) {
            return Err(Issue::Declaration(tree.span(id)));
        }
    }
    if projected.next().is_some() {
        return Err(Issue::InvalidRecord);
    }
    Ok(numbers)
}

pub(crate) fn description(text: &str) -> Result<Description, Issue> {
    let parsed = Parsed::read(text);
    let versions = Versions::new(stave_schema::FORMAT, stave_schema::FORMAT);
    let standing = stave_doc::stated_version_in(&versions, parsed.tree(), "format");
    versions
        .read("format", standing)
        .map_err(|e| Issue::Version(e.standing()))?;
    syntax(&parsed)?;
    if let Some(problem) = stave_schema::validate(parsed.tree()).first() {
        return Err(Issue::Declaration(parsed.tree().span(problem.at)));
    }
    let intent = stave_intent::Intent::from_parsed(parsed);
    if let Some(&id) = intent.unread.first().or_else(|| intent.ahead.first()) {
        return Err(Issue::Declaration(intent.tree.span(id)));
    }
    let string = |id| intent.string(id).map(|s| s.into_owned());
    Ok(Description {
        id: intent.id.and_then(string),
        name: intent.name.and_then(string),
        game: intent.game.and_then(string),
    })
}

fn refused(error: stave_records::Error) -> Issue {
    match error {
        stave_records::Error::Version(e) => Issue::Version(e.standing()),
        stave_records::Error::Syntax(fault) => Issue::Syntax(fault.span),
        _ => Issue::InvalidRecord,
    }
}

fn complete(file: &File<'_>, unread: &[stave_doc::Id]) -> Result<(), Issue> {
    match unread.first() {
        Some(&at) => Err(Issue::Declaration(file.tree().span(at))),
        None => Ok(()),
    }
}

pub(crate) fn import(text: &str) -> Result<Provenance, Issue> {
    let file = File::read(Kind::Import, text).map_err(refused)?;
    let import = file.import().map_err(refused)?;
    complete(&file, &import.unread)?;
    Ok(Provenance {
        version: file.version(),
        derive: import.derive,
    })
}

pub(crate) fn export(text: &str) -> Result<u32, Issue> {
    let file = File::read(Kind::Export, text).map_err(refused)?;
    complete(&file, &file.export().map_err(refused)?.unread)?;
    Ok(file.version())
}

pub(crate) fn state(text: &str) -> Result<u32, Issue> {
    let file = File::read_legacy_state(text).map_err(refused)?;
    file.state().map_err(refused)?;
    Ok(file.version())
}

pub(crate) fn profile(text: &str) -> Result<u32, Issue> {
    let file = File::read(Kind::Profile, text).map_err(refused)?;
    file.profile().map_err(refused)?;
    Ok(file.version())
}
