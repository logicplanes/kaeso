use std::fmt;
use std::ops::Range;

/// One mistake, where it stands in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.message
        )
    }
}

/// What a file gets wrong, in the order of the file. Errors keep it from being used; a warning
/// names what is clear but does nothing, or what the model data says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Problems {
    pub errors: Vec<Problem>,
    pub warnings: Vec<Problem>,
}

impl fmt::Display for Problems {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, error) in self.errors.iter().enumerate() {
            if i > 0 {
                f.write_str("\n")?;
            }
            error.fmt(f)?;
        }
        Ok(())
    }
}

impl std::error::Error for Problems {}

#[derive(Debug, Default)]
pub(crate) struct Notes {
    errors: Vec<(usize, String)>,
    warnings: Vec<(usize, String)>,
}

impl Notes {
    pub(crate) fn error(&mut self, at: &Range<usize>, message: impl Into<String>) {
        self.errors.push((at.start, message.into()));
    }

    pub(crate) fn warning(&mut self, at: &Range<usize>, message: impl Into<String>) {
        self.warnings.push((at.start, message.into()));
    }

    pub(crate) fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }

    pub(crate) fn placed(self, text: &str) -> Problems {
        Problems {
            errors: placed(text, self.errors),
            warnings: placed(text, self.warnings),
        }
    }
}

// One walk through the text for all of them, so a file with thousands of mistakes on one line
// isn't read thousands of times.
fn placed(text: &str, mut found: Vec<(usize, String)>) -> Vec<Problem> {
    found.sort_by_key(|(at, _)| *at);
    found.dedup();
    let mut chars = text.char_indices().peekable();
    let (mut line, mut column) = (1, 1);
    found
        .into_iter()
        .map(|(at, message)| {
            while let Some((_, c)) = chars.next_if(|(i, _)| *i < at) {
                match c {
                    '\n' => (line, column) = (line + 1, 1),
                    '\u{feff}' => {}
                    _ => column += 1,
                }
            }
            Problem {
                line,
                column,
                message,
            }
        })
        .collect()
}
