//! The game's data files in YAML, read into typed schemas (assets/README.md,
//! "Format"). One file holds one document, read into one typed value. The library is `serde-saphyr`.
//!
//! The reader is strict, so a mistake fails here with its file and line instead of loading wrong:
//!
//! * **Unknown fields.** Every schema struct and enum carries `#[serde(deny_unknown_fields)]`: the reader cannot add
//!   it, and without it a misspelled field is skipped without a word.
//! * **Duplicate keys** are errors.
//! * **Anchors, aliases and merge keys** (`&name`, `*name`, `<<`) are errors: each value is written out where it is
//!   used, so a file reads the same top to bottom.
//! * **Tabs** in a line's leading whitespace are errors, wherever the line is (block scalars too).
//! * **Tags** other than YAML's own (`!!str` and the like) are errors.
//! * **One document** a file: a second `---` document is an error.
//! * **Types come from the schema** (the YAML 1.2 core schema, no YAML 1.1 guessing). A text field keeps what is
//!   written: `no`, `yes`, `on`, `off`, `010`, `1e3` and `.inf` are text there. A `bool` takes `true` or `false`
//!   only (`yes` is an error). An integer written with a leading zero (`010`) is an error, as is a float that is
//!   not finite (`.inf`, `.nan`, `1e999`).
//! * **Null** (`~`, `null`, or nothing after the colon) is never text: an `Option` field reads it as absent, any
//!   other field refuses it, and the error says to quote it if text was meant.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
/// A value with where it was written (`referenced.line()`, from 1): for a schema field whose line is kept (a mark).
pub use serde_saphyr::Spanned;
use serde_saphyr::budget::BudgetBreach;
use serde_saphyr::{
    Budget, DuplicateKeyPolicy, MergeKeyPolicy, MessageFormatter, NonFiniteFloatPolicy, Options, UserMessageFormatter,
};

/// A data file that did not read: the file, the line and column (1-based; 0 when the file could not be read at
/// all) and what was wrong. Displays as `file:line:col: message`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Error {
    pub file: PathBuf,
    pub line: u64,
    pub column: u64,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}: {}", self.file.display(), self.message)
        } else {
            write!(f, "{}:{}:{}: {}", self.file.display(), self.line, self.column, self.message)
        }
    }
}

impl std::error::Error for Error {}

impl From<Error> for std::io::Error {
    fn from(e: Error) -> Self {
        std::io::Error::other(e.to_string())
    }
}

/// Reads one YAML file into `T`.
pub(crate) fn read<T: DeserializeOwned>(file: &Path) -> Result<T, Error> {
    let text = std::fs::read_to_string(file).map_err(|e| Error {
        file: file.to_path_buf(),
        line: 0,
        column: 0,
        message: e.to_string(),
    })?;
    from_str(file, &text)
}

/// Reads YAML `text` into `T`; `name` is the file the errors name.
pub(crate) fn from_str<T: DeserializeOwned>(name: impl AsRef<Path>, text: &str) -> Result<T, Error> {
    let file = name.as_ref();
    tabs(file, text)?;
    serde_saphyr::from_str_with_options(text, options()).map_err(|e| error(file, &e))
}

/// Refuses a tab in any line's leading whitespace. The library refuses tabs in block indentation too, but after a
/// plain scalar it names the line before; this names the tab's own line. Stricter than YAML: a block scalar's text
/// cannot start with a tab either.
fn tabs(file: &Path, text: &str) -> Result<(), Error> {
    for (n, line) in text.lines().enumerate() {
        let lead = line.len() - line.trim_start_matches([' ', '\t']).len();
        if let Some(at) = line[..lead].find('\t') {
            return Err(Error {
                file: file.to_path_buf(),
                line: n as u64 + 1,
                column: at as u64 + 1,
                message: "a tab in the indentation: indent with spaces".to_string(),
            });
        }
    }
    Ok(())
}

/// The library's options for the game's files (see the module doc).
fn options() -> Options {
    let mut o = Options::default();
    o.duplicate_keys = DuplicateKeyPolicy::Error;
    o.merge_keys = MergeKeyPolicy::Error;
    o.strict_booleans = true;
    o.legacy_octal_numbers = false;
    o.leading_zero_numbers_as_strings = true;
    o.null_as_string = false;
    o.no_schema = false;
    o.non_finite_float_policy = NonFiniteFloatPolicy::Strict;
    o.reject_unsupported_tags = true;
    o.reject_tagged_field_names = true;
    o.strict_indentation = true;
    o.with_snippet = false;
    o.emit_comments = false;
    let mut budget = Budget::default();
    budget.max_anchors = 0;
    budget.max_aliases = 0;
    o.budget = Some(budget);
    o
}

/// The library's error as the game's own: its message without the location, in the game's words where the library's
/// would not say what to do.
fn error(file: &Path, e: &serde_saphyr::Error) -> Error {
    let (line, column) = e.location().map_or((0, 0), |l| (l.line(), l.column()));
    let message = match e.budget_breach() {
        Some(BudgetBreach::Anchors { .. } | BudgetBreach::Aliases { .. }) => {
            "anchors and aliases (`&name`, `*name`) are not allowed: write the value out".to_string()
        }
        _ => {
            let text = UserMessageFormatter.format_message(e);
            let mut m = String::new();
            for c in text.chars() {
                if c.is_control() {
                    m.extend(c.escape_debug());
                } else {
                    m.push(c);
                }
            }
            if m == "null is not allowed here" {
                m.push_str(" (`~`, `null` or an empty value is null: quote it if text is meant)");
            }
            m
        }
    };
    Error { file: file.to_path_buf(), line, column, message }
}

#[cfg(test)]
mod tests;
