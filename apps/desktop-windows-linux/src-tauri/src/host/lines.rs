use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};

const MAX_LINE: usize = 1 << 20;

// The lines a program writes, whole ones only: reading one can be given up at any await and taken up again. A line longer
// than any the command writes is left out, so that memory stays bounded.
#[derive(Debug)]
pub(super) struct Lines<R> {
    from: BufReader<R>,
    line: Vec<u8>,
    too_long: bool,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    pub(super) fn new(from: R) -> Self {
        Self {
            from: BufReader::new(from),
            line: Vec::new(),
            too_long: false,
        }
    }

    pub(super) async fn next(&mut self) -> Option<Vec<u8>> {
        loop {
            let read = self.from.fill_buf().await.ok()?;
            if read.is_empty() {
                let last = std::mem::take(&mut self.line);
                return (!last.is_empty() && !self.too_long).then_some(last);
            }
            let end = read.iter().position(|byte| *byte == b'\n');
            let part = end.and_then(|end| read.get(..end)).unwrap_or(read);
            if self.line.len() + part.len() > MAX_LINE {
                self.too_long = true;
                self.line.clear();
            }
            if !self.too_long {
                self.line.extend_from_slice(part);
            }
            let used = part.len() + usize::from(end.is_some());
            self.from.consume(used);
            if end.is_some() && !std::mem::take(&mut self.too_long) {
                return Some(std::mem::take(&mut self.line));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn all(text: &[u8]) -> Vec<String> {
        let mut lines = Lines::new(text);
        let mut all = Vec::new();
        while let Some(line) = lines.next().await {
            all.push(String::from_utf8(line).unwrap());
        }
        all
    }

    #[tokio::test]
    async fn every_line_comes_whole_and_the_last_one_needs_no_end() {
        assert_eq!(all(b"one\n\ntwo\nthree").await, ["one", "", "two", "three"]);
        assert!(all(b"").await.is_empty());
        let long = format!("{}\nshort\n", "x".repeat(100_000));
        assert_eq!(all(long.as_bytes()).await[1], "short");
    }

    #[tokio::test]
    async fn a_line_without_measure_is_left_out_and_the_next_one_isnt() {
        let text = format!("first\n{}\nlast\n", "x".repeat(MAX_LINE + 1));
        assert_eq!(all(text.as_bytes()).await, ["first", "last"]);
        let endless = "x".repeat(MAX_LINE * 2);
        assert!(all(endless.as_bytes()).await.is_empty());
    }
}
