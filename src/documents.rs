// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The only translation from Stave's file readers into owned snapshot data.

use crate::stamp;
use file_version::Standing;
use stave_doc::{Kind as Node, Parsed, Span};
use stave_records::{File, Kind};

/// Observation of the exact bytes at a path. Even an unsupported file has a revision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Revision {
    /// This operation did not observe the path.
    Unobserved,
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
    /// The caller did not request this document. Its existence is unknown.
    NotSelected,
    /// No document exists. This is normal for optional records.
    Missing,
    /// A source error other than a missing file.
    Access(std::io::ErrorKind),
    /// First invalid UTF-8 byte.
    Encoding(usize),
    /// The document's own version is unsupported, absent or malformed.
    Version {
        /// How the declaration relates to this reader.
        standing: Standing,
        /// Location of a present declaration.
        span: Option<Span>,
    },
    /// A required declaration is absent.
    MissingField(&'static str),
    /// An existing stamp could not be decoded safely.
    Stamp(stamp::Invalid),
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
    read: Result<(Box<str>, T), Issue>,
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
        self.read.as_ref().map(|(text, _)| text.as_ref())
    }

    pub(crate) fn unselected() -> Self {
        Self {
            revision: Revision::Unobserved,
            read: Err(Issue::NotSelected),
        }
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
            .and_then(|text| parse(&text).map(|value| (text.into_boxed_str(), value)));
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
    format: u32,
    id: Option<String>,
    name: Option<String>,
    game: Option<String>,
}

impl Description {
    /// Effective format accepted by this reader.
    pub fn format(&self) -> u32 {
        self.format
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

/// The ID and name at the top of a description, above its first table. Read even where
/// the format is unsupported or the rest of the file is invalid. Use it to identify and
/// label a mod. Nothing else about the description has been checked.
#[derive(Debug, Eq, PartialEq)]
pub struct Header {
    id: Option<String>,
    name: Option<String>,
}

impl Header {
    /// Declared identifier. `None` settles that the mod has none only if its description
    /// is readable. See [`crate::Entry::identified`].
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }
    /// Display name, if declared as a string.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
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
    stamp::checked(text).map_err(Issue::Stamp)
}

/// `None` unless the text settles which ID it declares. A syntax fault above the first
/// table could hide or repeat the ID, so absence cannot be concluded from what remains.
fn header(parsed: &Parsed<'_>) -> Option<Header> {
    let tree = parsed.tree();
    let table = parsed
        .document()
        .nodes()
        .find(|(_, node)| node.kind == Node::Header)
        .map_or(u32::MAX, |(_, node)| node.span.from);
    if tree.faults().iter().any(|fault| fault.span.from < table) {
        return None;
    }
    let string = |key| tree.get(tree.root(), key).map(|at| tree.string(at));
    let id = match string("id") {
        Some(value) => Some(value?.into_owned()),
        None => None,
    };
    Some(Header {
        id: id.filter(|id| crate::declared_id(id).is_some()),
        name: string("name").flatten().map(|name| name.into_owned()),
    })
}

/// The header is reported separately since it can outlive a refused description.
pub(crate) fn description(text: &str, top: &mut Option<Header>) -> Result<Description, Issue> {
    let parsed = Parsed::read(text);
    *top = header(&parsed);
    let versions = stave_schema::FORMATS;
    let tree = parsed.tree();
    let standing = stave_doc::stated_version_in(&versions, tree, "format");
    let format = versions
        .read("format", standing)
        .map_err(|why| Issue::Version {
            standing: why.standing(),
            span: tree.get(tree.root(), "format").map(|id| tree.span(id)),
        })?;
    syntax(&parsed)?;
    if let Some(problem) = stave_schema::validate(parsed.tree()).first() {
        if let stave_schema::Expected::Required(name) = problem.expected {
            return Err(Issue::MissingField(name));
        }
        return Err(Issue::Declaration(parsed.tree().span(problem.at)));
    }
    let intent = stave_intent::Intent::from_parsed(parsed);
    if let Some(&id) = intent.unread.first().or_else(|| intent.ahead.first()) {
        return Err(Issue::Declaration(intent.tree.span(id)));
    }
    let string = |id| intent.string(id).map(|s| s.into_owned());
    Ok(Description {
        format,
        id: intent
            .id
            .and_then(string)
            .filter(|id| crate::declared_id(id).is_some()),
        name: intent.name.and_then(string),
        game: intent.game.and_then(string),
    })
}

fn refused(failure: stave_records::ReadFailure) -> Issue {
    use stave_records::Error;
    match failure.reason {
        Error::Version(e) => Issue::Version {
            standing: e.standing(),
            span: failure.span,
        },
        Error::Syntax(fault) => Issue::Syntax(fault.span),
        _ => failure
            .missing
            .map(Issue::MissingField)
            .or_else(|| failure.span.map(Issue::Declaration))
            .unwrap_or(Issue::InvalidRecord),
    }
}

fn projection_error(file: &File<'_>, error: stave_records::Error) -> Issue {
    match error {
        stave_records::Error::Field(id) => Issue::Declaration(file.tree().span(id)),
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
    let file = File::read_located(Kind::Import, text).map_err(refused)?;
    let import = file.import().map_err(|why| projection_error(&file, why))?;
    complete(&file, &import.unread)?;
    Ok(Provenance {
        version: file.version(),
        derive: import.derive,
    })
}

/// Readable export declarations. Asset availability and semantic validity require further checks.
#[derive(Debug, Eq, PartialEq)]
pub struct ExportInfo(u32);

impl ExportInfo {
    /// Effective export file version.
    pub fn version(&self) -> u32 {
        self.0
    }
}

/// State representation accepted by Stave. Individual choices have not been validated.
#[derive(Debug, Eq, PartialEq)]
pub struct StateInfo(u32);

impl StateInfo {
    /// Effective state version including the owner's default.
    pub fn version(&self) -> u32 {
        self.0
    }
}

/// Profile representation accepted by Stave. No membership or setting is certified.
#[derive(Debug, Eq, PartialEq)]
pub struct ProfileInfo(u32);

impl ProfileInfo {
    /// Effective profile version including the owner's default.
    pub fn version(&self) -> u32 {
        self.0
    }
}

pub(crate) fn export(text: &str) -> Result<ExportInfo, Issue> {
    let file = File::read_located(Kind::Export, text).map_err(refused)?;
    complete(
        &file,
        &file
            .export()
            .map_err(|why| projection_error(&file, why))?
            .unread,
    )?;
    Ok(ExportInfo(file.version()))
}

pub(crate) fn state(text: &str) -> Result<StateInfo, Issue> {
    let file = File::read_legacy_state_located(text).map_err(refused)?;
    Ok(StateInfo(file.version()))
}

pub(crate) fn profile(text: &str) -> Result<ProfileInfo, Issue> {
    let file = File::read_located(Kind::Profile, text).map_err(refused)?;
    Ok(ProfileInfo(file.version()))
}
