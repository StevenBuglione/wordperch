use std::collections::HashSet;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::helper::{Helper, HelperError, Job, JobResult, Reply};

mod lines;

pub const RULES_VERSION: i64 = 1;
pub const WIDTH: u32 = 192;
pub const HEIGHT: u32 = 288;
pub const PRINT_BYTES: usize = 12 * 18 * 3;

const ACROSS: usize = 12;
const DOWN: usize = 18;
const SLACK: u8 = 6;
const STRANGERS: usize = 3;
const EDGE: u32 = 24;

pub type Pixel = [u8; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Cover,
    Plain,
    PrintedPage,
    Blank,
}

impl Verdict {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cover => "cover",
            Self::Plain => "plain",
            Self::PrintedPage => "printed_page",
            Self::Blank => "blank",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checked {
    pub verdict: Verdict,
    pub print: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    paper: f64,
    colour: f64,
    rim: f64,
    edges: f64,
    lines: lines::Lines,
}

fn total(pixel: Pixel) -> u32 {
    pixel.into_iter().map(u32::from).sum()
}

fn share(part: u32, whole: u32) -> f64 {
    f64::from(part) / f64::from(whole.max(1))
}

#[derive(Debug, Default)]
struct Tally {
    paper: u32,
    colour: u32,
    rim: u32,
    rim_paper: u32,
    edges: u32,
}

impl Tally {
    fn row(&mut self, y: u32, row: &[Pixel], above: &[Pixel]) -> u32 {
        let mut sum = 0;
        let mut before = None;
        for ((x, &pixel), over) in (0..).zip(row).zip(above) {
            let level = total(pixel);
            sum += level;
            let edge = level.abs_diff(total(*over)) > EDGE || before.is_some_and(|b: u32| level.abs_diff(b) > EDGE);
            self.edges += u32::from(edge);
            before = Some(level);
            self.shade(pixel, x <= 1 || x >= WIDTH - 2 || y <= 1 || y >= HEIGHT - 2);
        }
        sum
    }

    fn shade(&mut self, pixel: Pixel, rim: bool) {
        let most = pixel.into_iter().max().unwrap_or_default();
        let least = pixel.into_iter().min().unwrap_or_default();
        let light = most > 218 && most - least < 34;
        self.paper += u32::from(light);
        self.colour += u32::from(most - least > 52);
        self.rim += u32::from(rim);
        self.rim_paper += u32::from(rim && light);
    }
}

impl Look {
    fn at(pixels: &[Pixel]) -> Self {
        let mut tally = Tally::default();
        let mut rows = Vec::new();
        let mut above: Option<&[Pixel]> = None;
        for (y, row) in (0..).zip(pixels.chunks(across())) {
            let sum = tally.row(y, row, above.unwrap_or(row));
            above = Some(row);
            rows.push(f64::from(sum) / 3.0 / f64::from(WIDTH));
        }
        let all = WIDTH * HEIGHT;
        Self {
            paper: share(tally.paper, all),
            colour: share(tally.colour, all),
            rim: share(tally.rim_paper, tally.rim),
            edges: share(tally.edges, all),
            lines: lines::Lines::of(&rows),
        }
    }

    fn verdict(self) -> Verdict {
        if self.paper > 0.9995 {
            return if self.edges < 0.0005 {
                Verdict::Blank
            } else {
                Verdict::Plain
            };
        }
        if self.paper <= 0.5 || self.colour >= 0.006 || self.rim <= 0.97 {
            return Verdict::Cover;
        }
        if self.lines.count >= 9 && self.lines.even > 0.7 && self.lines.letters < 0.021 {
            Verdict::PrintedPage
        } else {
            Verdict::Plain
        }
    }
}

fn across() -> usize {
    usize::try_from(WIDTH).unwrap_or(usize::MAX)
}

fn print(pixels: &[Pixel]) -> Vec<u8> {
    let mut sums = [[0_u32; 3]; ACROSS * DOWN];
    let mut counts = [0_u32; ACROSS * DOWN];
    let height = pixels.len() / across();
    for (at, pixel) in pixels.iter().enumerate() {
        let (x, y) = (at % across(), at / across());
        let cell = y * DOWN / height.max(1) * ACROSS + x * ACROSS / across();
        if let (Some(sum), Some(count)) = (sums.get_mut(cell), counts.get_mut(cell)) {
            *count += 1;
            for (sum, part) in sum.iter_mut().zip(pixel) {
                *sum += u32::from(*part);
            }
        }
    }
    sums.iter()
        .zip(counts)
        .flat_map(|(sum, count)| sum.map(|part| u8::try_from((part + count / 2) / count.max(1)).unwrap_or(u8::MAX)))
        .collect()
}

pub fn check(pixels: &[Pixel]) -> Checked {
    Checked {
        verdict: Look::at(pixels).verdict(),
        print: print(pixels),
    }
}

pub fn same_picture(one: &[u8], other: &[u8]) -> bool {
    one.len() == other.len() && one.iter().zip(other).all(|(a, b)| a.abs_diff(*b) <= SLACK)
}

#[derive(Debug, Clone, Copy)]
pub struct Owner<'a> {
    pub print: &'a [u8],
    pub author: &'a str,
    pub series: Option<&'a str>,
}

pub fn borrowed(books: &[Owner<'_>]) -> Vec<bool> {
    let mut groups: Vec<(&Owner<'_>, Vec<usize>)> = Vec::new();
    for (at, book) in books.iter().enumerate() {
        match groups
            .iter_mut()
            .find(|(first, _)| same_picture(first.print, book.print))
        {
            Some((_, group)) => group.push(at),
            None => groups.push((book, vec![at])),
        }
    }
    let mut found = vec![false; books.len()];
    for (_, group) in groups {
        let owners = group.iter().filter_map(|&at| books.get(at));
        if strangers(owners) < STRANGERS {
            continue;
        }
        for at in group {
            if let Some(borrowed) = found.get_mut(at) {
                *borrowed = true;
            }
        }
    }
    found
}

fn strangers<'a>(books: impl Iterator<Item = &'a Owner<'a>>) -> usize {
    let (mut writers, mut series) = (HashSet::new(), HashSet::new());
    for book in books {
        if book.series.is_some_and(|name| !series.insert(name)) {
            continue;
        }
        writers.insert(book.author.trim().to_lowercase());
    }
    writers.len()
}

pub fn check_file(helper: &Helper, path: PathBuf) -> Result<Option<Checked>, HelperError> {
    Ok(match helper.run(Job::CoverCheck { path })? {
        Reply::Done {
            result: JobResult::Cover(checked),
        } => Some(checked),
        Reply::Done { .. } | Reply::Failed { .. } => None,
    })
}

#[cfg(test)]
mod tests;
