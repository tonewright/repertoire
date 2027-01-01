// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Library stamp decoding and comparison for callers that already have a policy.
//!
//! A missing file and a failed read are different. The caller decides how to handle
//! each, and which numbers apply to an operation.

use stave_doc::{Document, Value};

/// Preamble entries in source order. A value of `None` records an unreadable number.
pub type Stamped = Vec<(String, Option<u32>)>;

/// Why an existing stamp cannot be used for a claim.
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Invalid {
    /// A stamp must contain at least one declaration.
    Empty,
    /// Broken syntax, including repeated keys.
    Syntax(stave_doc::Span),
    /// A scalar outside the historical unsigned decimal representation.
    Number(stave_doc::Span),
    /// A section or structure outside the flat stamp dialect.
    Structure(stave_doc::Span),
}

impl std::fmt::Display for Invalid {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (why, span) = match self {
            Self::Empty => return out.write_str("empty library stamp"),
            Self::Syntax(s) => ("invalid stamp syntax", s),
            Self::Number(s) => ("invalid stamp number", s),
            Self::Structure(s) => ("unsupported stamp structure", s),
        };
        write!(out, "{why} at byte {}", span.from)
    }
}

impl std::error::Error for Invalid {}

/// Check an existing UTF-8 stamp before applying a caller's number policy.
/// A missing file is a separate storage outcome. Unknown scalar keys are preserved.
pub fn checked(text: &str) -> Result<Stamped, Invalid> {
    let parsed = stave_doc::Parsed::read(text);
    let tree = parsed.tree();
    if let Some(fault) = tree.faults().first() {
        return Err(Invalid::Syntax(fault.span));
    }
    let entries = numbers(parsed.document());
    let mut legacy = entries.iter();
    for (name, id) in tree.entries(tree.root()) {
        let Some((key, value)) = legacy.next() else {
            return Err(Invalid::Structure(tree.span(id)));
        };
        if key != name || tree.is_table(id) {
            return Err(Invalid::Structure(tree.span(id)));
        }
        if value.is_none() || tree.integer(id) != value.map(i64::from) {
            return Err(Invalid::Number(tree.span(id)));
        }
    }
    if legacy.next().is_some() {
        return Err(Invalid::Structure(tree.span(tree.root())));
    }
    if entries.is_empty() {
        return Err(Invalid::Empty);
    }
    Ok(entries)
}

/// Decode the historical stamp dialect, retaining duplicates and unknown keys.
/// Invalid UTF-8 is replaced, just as in the original stamp reader.
/// This compatibility projection does not establish that the document is valid.
pub fn decode(bytes: &[u8]) -> Stamped {
    let source = String::from_utf8_lossy(bytes);
    numbers(&Document::parse(&source))
}

fn numbers(doc: &Document<'_>) -> Stamped {
    doc.preamble()
        .map(|(_, entry)| (entry.key.to_string(), Value::of(entry.value).as_u32()))
        .collect()
}

/// How to handle names outside the caller's projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unknown {
    /// An unknown number blocks this operation.
    Holds,
    /// Only the specified names apply to this operation.
    Passes,
}

/// The first stamp entry the caller cannot accept.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Newer {
    /// Name from the stamp.
    pub name: String,
    /// Number as decimal text, or `unreadable`.
    pub theirs: String,
    /// Corresponding local number, if known.
    pub ours: Option<u32>,
}

impl std::fmt::Display for Newer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.ours {
            Some(ours) => write!(
                f,
                "a newer build wrote this library ({} {}, this build's {ours})",
                self.name, self.theirs
            ),
            None => write!(
                f,
                "a newer build wrote this library ({} {}, which this build does not know)",
                self.name, self.theirs
            ),
        }
    }
}

/// Compare in source order using Stave's version rule. An unreadable known number blocks.
/// No mismatch here implies neither completeness nor permission to write.
pub fn newer_than(
    entries: &[(String, Option<u32>)],
    ours: &dyn Fn(&str) -> Option<u32>,
    unknown: Unknown,
) -> Option<Newer> {
    entries.iter().find_map(|(name, number)| {
        let local = ours(name);
        match (*number, local) {
            (Some(n), Some(mine))
                if !file_version::Versions::new(mine, mine)
                    .judge(Some(n))
                    .kept() =>
            {
                None
            }
            (_, None) if unknown == Unknown::Passes => None,
            _ => Some(Newer {
                name: name.clone(),
                theirs: number.map_or_else(|| "unreadable".into(), |n| n.to_string()),
                ours: local,
            }),
        }
    })
}
