use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Read, Seek as _, SeekFrom};
use std::path::Path;

use wordperch_content::audiobook::{MOST_MARKS, Mark};

use super::four;
use crate::audio;

const MOST_BLOCKS: usize = 1024;
const COMMENTS: u8 = 4;

fn after_other_tags(file: &mut BufReader<File>) -> Option<()> {
    let mut head = [0; 10];
    file.read_exact(&mut head).ok()?;
    let start = if head.starts_with(b"ID3") {
        let size = head
            .iter()
            .skip(6)
            .fold(0, |size, byte| (size << 7) | u64::from(byte & 0x7f));
        10 + size
    } else {
        0
    };
    file.seek(SeekFrom::Start(start)).ok()?;
    (&four(file)? == b"fLaC").then_some(())
}

fn comments(path: &Path) -> Option<Vec<u8>> {
    let mut file = BufReader::new(File::open(path).ok()?);
    after_other_tags(&mut file)?;
    for _ in 0..MOST_BLOCKS {
        let [kind, size @ ..] = four(&mut file)?;
        let size = size.iter().fold(0, |size, byte| (size << 8) | u64::from(*byte));
        if kind & 0x7f == COMMENTS {
            let mut block = Vec::new();
            file.take(size).read_to_end(&mut block).ok()?;
            return Some(block);
        }
        if kind & 0x80 != 0 {
            return None;
        }
        file.seek_relative(i64::try_from(size).ok()?).ok()?;
    }
    None
}

fn entry<'a>(from: &mut &'a [u8]) -> Option<&'a [u8]> {
    let size = usize::try_from(u32::from_le_bytes(four(from)?)).ok()?;
    let (entry, rest) = from.split_at_checked(size)?;
    *from = rest;
    Some(entry)
}

fn time(written: &str) -> Option<u64> {
    let (hours, rest) = written.trim().split_once(':')?;
    let (minutes, seconds) = rest.split_once(':')?;
    let (seconds, part) = seconds.split_once('.').unwrap_or((seconds, ""));
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(part) {
        return None;
    }
    let part: String = part.chars().chain("000".chars()).take(3).collect();
    let whole = |text: &str| text.parse::<u32>().ok().map(u64::from);
    let minutes = whole(minutes).filter(|minutes| *minutes < 60)?;
    let seconds = whole(seconds).filter(|seconds| *seconds < 60)?;
    Some(((whole(hours)? * 60 + minutes) * 60 + seconds) * 1000 + whole(&part)?)
}

fn told(comments: &[u8]) -> Option<Vec<Mark>> {
    let mut rest = comments;
    entry(&mut rest)?;
    let count = u32::from_le_bytes(four(&mut rest)?);
    let mut found: BTreeMap<u32, (Option<u64>, Option<String>)> = BTreeMap::new();
    for _ in 0..count {
        let Some(comment) = entry(&mut rest) else {
            break;
        };
        let comment = String::from_utf8_lossy(comment);
        let Some((key, value)) = comment.split_once('=') else {
            continue;
        };
        let key = key.to_ascii_uppercase();
        let Some(key) = key.strip_prefix("CHAPTER") else {
            continue;
        };
        let (number, named) = key.strip_suffix("NAME").map_or((key, false), |number| (number, true));
        let Ok(number) = number.parse::<u32>() else {
            continue;
        };
        if found.len() == MOST_MARKS && !found.contains_key(&number) {
            break;
        }
        let chapter = found.entry(number).or_default();
        if named {
            chapter.1 = audio::text(value);
        } else {
            chapter.0 = time(value);
        }
    }
    let marks = found.into_values().filter_map(|(start, title)| {
        Some(Mark {
            title,
            start_ms: start?,
            end_ms: None,
        })
    });
    Some(marks.collect())
}

pub(super) fn marks(path: &Path) -> Vec<Mark> {
    comments(path).and_then(|comments| told(&comments)).unwrap_or_default()
}
