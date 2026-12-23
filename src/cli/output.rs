//! What a command writes. A name of a file can hold anything: in a text it never
//! starts a new line, and in JSON one that is not text comes with its bytes.

use super::End;
use crate::wording;
use serde_json::{Map, Value, json};
use std::io::{self, Write};
use std::path::Path;

/// The answer of a command: what goes to the output, what goes to the errors,
/// and the exit code.
#[derive(Debug, PartialEq)]
pub struct Said {
    pub output: String,
    pub error: String,
    pub end: End,
}

impl Said {
    pub fn done(output: impl Into<String>) -> Self {
        Self {
            output: output.into(),
            error: String::new(),
            end: End::Done,
        }
    }

    pub fn error(end: End, error: String) -> Self {
        Self {
            output: String::new(),
            error,
            end,
        }
    }

    pub fn json(value: &Value, end: End) -> Self {
        Self {
            output: format!("{value:#}"),
            error: String::new(),
            end,
        }
    }

    /// Writes it. A reader that leaves early, such as `head`, is not a failure.
    pub fn print(self) -> End {
        let write = |mut to: Box<dyn Write>, text: &str| {
            if text.is_empty() {
                Ok(())
            } else {
                writeln!(to, "{text}")
            }
        };
        let written = write(Box::new(io::stdout().lock()), &self.output);
        // Nowhere is left to tell that the errors cannot be written.
        let _ = write(Box::new(io::stderr().lock()), &self.error);
        match written {
            Err(error) if error.kind() != io::ErrorKind::BrokenPipe => End::Failed,
            _ => self.end,
        }
    }
}

/// An object about a file or a folder.
pub fn about(path: &Path, others: Value) -> Value {
    let mut object = Map::new();
    object.insert("path".into(), path.to_string_lossy().into());
    if path.to_str().is_none() {
        let bytes = path.as_os_str().as_encoded_bytes();
        object.insert("path_bytes".into(), json!(bytes));
    }
    if let Value::Object(others) = others {
        object.extend(others);
    }
    Value::Object(object)
}

/// A list of paths.
pub fn paths<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Value {
    let paths = paths.into_iter().map(|path| about(path, Value::Null));
    paths.collect()
}

/// `2026-12-22T12:00:00Z`.
pub fn date(at: i64) -> Value {
    jiff::Timestamp::from_second(at).map_or(Value::Null, |at| at.to_string().into())
}

/// Lines with a size on the left, one under the other.
pub fn sized(lines: &[(String, String)]) -> String {
    let width = lines.iter().map(|(size, _)| size.chars().count()).max();
    let width = width.unwrap_or(0);
    let lines = lines.iter().map(|(size, text)| {
        let gap = " ".repeat(width - size.chars().count());
        format!("  {gap}{size}  {text}")
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// A size in a column of a terminal, where a no-break space may not be drawn.
pub fn size(bytes: u64) -> String {
    wording::size(bytes).replace('\u{a0}', " ")
}
