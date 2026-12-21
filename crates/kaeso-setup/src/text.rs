use std::path::Path;

use crate::{At, Error};

pub(crate) fn decode(bytes: Option<&[u8]>, path: &Path) -> Result<String, Error> {
    match bytes {
        None => Ok(String::new()),
        Some(b) => String::from_utf8(b.to_vec()).map_err(|_| Error::Encoding {
            path: path.to_owned(),
        }),
    }
}

// A file whose lines all end in CR LF, as Windows editors write them.
pub(crate) fn uses_crlf(text: &str) -> bool {
    text.contains("\r\n") && !text.replace("\r\n", "").contains('\n')
}

// Lines a change adds end the way the file's other lines do.
pub(crate) fn line_endings_of(original: &str, changed: String) -> String {
    if uses_crlf(original) {
        changed.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        changed
    }
}

pub(crate) fn split_bom(text: &str) -> (&str, &str) {
    match text.strip_prefix('\u{feff}') {
        Some(rest) => ("\u{feff}", rest),
        None => ("", text),
    }
}

pub(crate) fn position(text: &str, offset: usize) -> At {
    let before = text.get(..offset).unwrap_or(text);
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    At { line, column }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn added_lines_follow_the_files_line_endings() {
        assert_eq!(
            line_endings_of("a\r\nb\r\n", "a\r\nb\r\nc\n".to_owned()),
            "a\r\nb\r\nc\r\n"
        );
        assert_eq!(
            line_endings_of("a\nb\r\n", "a\nb\r\nc\n".to_owned()),
            "a\nb\r\nc\n",
            "mixed endings stay as they are"
        );
        assert_eq!(line_endings_of("", "c\n".to_owned()), "c\n");
    }
}
