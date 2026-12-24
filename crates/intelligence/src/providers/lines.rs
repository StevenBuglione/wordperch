use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};

pub const MAX_LINE: usize = 4 * 1024 * 1024;

#[derive(Debug)]
pub struct Lines<R> {
    reader: BufReader<R>,
    max: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    TooLong,
    Broken,
}

impl<R: AsyncRead + Unpin> Lines<R> {
    pub fn new(stream: R) -> Self {
        Self::bounded(stream, MAX_LINE)
    }

    pub fn bounded(stream: R, max: usize) -> Self {
        Self {
            reader: BufReader::new(stream),
            max,
        }
    }

    pub async fn next(&mut self) -> Result<Option<String>, Stop> {
        let mut line = Vec::new();
        loop {
            let available = self.reader.fill_buf().await.map_err(|_| Stop::Broken)?;
            if available.is_empty() {
                return Ok((!line.is_empty()).then(|| text(line)));
            }
            let (used, ended) = match available.iter().position(|b| *b == b'\n') {
                Some(at) => (at + 1, true),
                None => (available.len(), false),
            };
            line.extend_from_slice(available.get(..used).unwrap_or(available));
            self.reader.consume(used);
            if line.len() > self.max + 2 {
                return Err(Stop::TooLong);
            }
            if ended {
                return ended_line(line, self.max);
            }
        }
    }
}

fn ended_line(mut line: Vec<u8>, max: usize) -> Result<Option<String>, Stop> {
    line.pop();
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    if line.len() > max {
        return Err(Stop::TooLong);
    }
    Ok(Some(text(line)))
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

pub async fn all<R: AsyncRead + Unpin>(mut stream: R, limit: usize) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        match stream.read(&mut buffer).await {
            Ok(0) | Err(_) => return kept,
            Ok(n) => {
                let room = limit.saturating_sub(kept.len()).min(n);
                kept.extend_from_slice(buffer.get(..room).unwrap_or_default());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lines_end_at_breaks_and_refuse_long_ones() {
        let mut lines = Lines::bounded(&b"one\r\ntwo\nthree"[..], 8);
        assert_eq!(lines.next().await, Ok(Some("one".to_owned())));
        assert_eq!(lines.next().await, Ok(Some("two".to_owned())));
        assert_eq!(lines.next().await, Ok(Some("three".to_owned())));
        assert_eq!(lines.next().await, Ok(None));
        let mut long = Lines::bounded(&b"0123456789\n"[..], 8);
        assert_eq!(long.next().await, Err(Stop::TooLong));
        assert_eq!(all(&b"0123456789"[..], 4).await, b"0123");
    }
}
