use super::kavita::{KavitaProgress, ProgressLocator, ReadPlace, kavita_place_from, kavita_time};
use crate::utf16;

const SCREEN: i64 = 2_000;
const FRONT_MATTER: i32 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub href: String,
    pub length: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageStart {
    pub href: String,
    pub offset: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryPlace {
    pub place: ReadPlace,
    pub reach: i64,
}

fn size(span: &Span, wordless: bool) -> i64 {
    if wordless { 1 } else { span.length.max(0) }
}

fn wordless(spans: &[Span]) -> bool {
    spans.iter().all(|span| span.length <= 0)
}

fn least(spans: &[Span]) -> i64 {
    if wordless(spans) { 1 } else { SCREEN }
}

fn distance_in(spans: &[Span], href: &str, offset: i32) -> Option<i64> {
    let wordless = wordless(spans);
    let index = spans.iter().position(|span| span.href == href)?;
    let before: i64 = spans.iter().take(index).map(|span| size(span, wordless)).sum();
    Some(if wordless { before } else { before + i64::from(offset) })
}

pub fn apart(spans: &[Span], here: &ReadPlace, there: &ReadPlace) -> Option<i64> {
    let from = distance_in(spans, &here.href, here.offset)?;
    let to = distance_in(spans, &there.href, there.offset)?;
    Some((from - to).abs())
}

fn around(spans: &[Span], href: &str, neighbours: usize) -> i64 {
    let wordless = wordless(spans);
    let Some(index) = spans.iter().position(|span| span.href == href) else {
        return 0;
    };
    spans
        .iter()
        .take(index + neighbours + 1)
        .skip(index.saturating_sub(neighbours))
        .map(|span| size(span, wordless))
        .sum()
}

pub fn place_by_file<E>(
    spans: &[Span],
    progress: &KavitaProgress,
    anchor: Option<&str>,
    text: impl FnOnce(&str) -> Result<Option<String>, E>,
) -> Result<Option<LibraryPlace>, E> {
    if let [only] = spans
        && let Some(target) = share_of_one_file(only, progress)
    {
        let offset = text(&only.href)?.map_or(0, |text| words_start(&text, target));
        let at = kavita_time(progress.last_read_at.as_deref());
        return Ok(Some(LibraryPlace {
            place: ReadPlace::new(only.href.clone(), offset, at),
            reach: (2 * only.length / i64::from(progress.pages)).max(least(spans)),
        }));
    }
    let hrefs: Vec<String> = spans.iter().map(|span| span.href.clone()).collect();
    let at = ProgressLocator {
        section: Some(progress.pages_read),
        anchor: anchor.map(str::to_owned),
        updated_at: progress.last_read_at.clone(),
    };
    let Some(place) = kavita_place_from(&hrefs, Some(progress), Some(&at), text)? else {
        return Ok(None);
    };
    let same_files = usize::try_from(progress.pages).is_ok_and(|pages| pages == spans.len());
    let paragraph = same_files && anchor.is_some_and(|anchor| !utf16::is_blank(anchor));
    let reach = if paragraph {
        least(spans)
    } else {
        around(spans, &place.href, usize::from(!same_files)).max(least(spans))
    };
    Ok(Some(LibraryPlace { place, reach }))
}

fn share_of_one_file(only: &Span, progress: &KavitaProgress) -> Option<i64> {
    let KavitaProgress { pages_read, pages, .. } = *progress;
    (pages > FRONT_MATTER && (1..pages).contains(&pages_read) && only.length > 0)
        .then(|| only.length * i64::from(pages_read) / i64::from(pages))
}

fn words_start(text: &str, target: i64) -> i32 {
    let (mut at, mut paragraph, mut word) = (0_i64, 0_i64, 0_i64);
    let (mut breaks, mut spaced) = (2, true);
    for letter in text.chars() {
        if at > target {
            break;
        }
        if letter.is_whitespace() {
            breaks += i32::from(letter == '\n');
            spaced = true;
        } else {
            if spaced {
                word = at;
            }
            if breaks > 1 {
                paragraph = at;
            }
            (breaks, spaced) = (0, false);
        }
        at += i64::try_from(letter.len_utf16()).unwrap_or(2);
    }
    let near = if target - paragraph <= SCREEN { paragraph } else { word };
    i32::try_from(near).unwrap_or(0)
}

pub fn place_by_page<E>(
    spans: &[Span],
    progress: &KavitaProgress,
    start_of: impl Fn(i32) -> Result<Option<PageStart>, E>,
) -> Result<Option<LibraryPlace>, E> {
    let (Some(last), true) = (spans.last(), progress.pages > 0 && progress.pages_read > 0) else {
        return Ok(None);
    };
    let at = kavita_time(progress.last_read_at.as_deref());
    if progress.pages_read >= progress.pages {
        let place = ReadPlace {
            whole: true,
            ..ReadPlace::new(last.href.clone(), 0, at)
        };
        return Ok(Some(LibraryPlace { place, reach: 0 }));
    }
    let index = progress.pages_read - 1;
    let known = |start: &PageStart| spans.iter().any(|span| span.href == start.href);
    if let Some(start) = start_of(index)?.filter(known) {
        let place = ReadPlace::new(start.href, start.offset, at);
        let next = start_of(index + 1)?.map(|next| ReadPlace::new(next.href, next.offset, at));
        let page = next.and_then(|next| apart(spans, &place, &next)).unwrap_or(0);
        let reach = page.max(least(spans));
        return Ok(Some(LibraryPlace { place, reach }));
    }
    Ok(place_by_share(spans, progress, index, at))
}

fn place_by_share(spans: &[Span], progress: &KavitaProgress, index: i32, at: i64) -> Option<LibraryPlace> {
    let one_each = usize::try_from(progress.pages).is_ok_and(|pages| pages == spans.len());
    let span = if one_each {
        spans.get(usize::try_from(index).ok()?)?
    } else {
        let wordless = wordless(spans);
        let total: i64 = spans.iter().map(|span| size(span, wordless)).sum();
        let target = total * i64::from(index) / i64::from(progress.pages);
        let mut passed = 0;
        spans.iter().find(|span| {
            passed += size(span, wordless);
            passed > target
        })?
    };
    let neighbours = usize::from(!one_each);
    Some(LibraryPlace {
        reach: around(spans, &span.href, neighbours).max(least(spans)),
        place: ReadPlace::new(span.href.clone(), 0, at),
    })
}

pub fn worth_offering(spans: &[Span], ours: &ReadPlace, theirs: &LibraryPlace) -> bool {
    !theirs.place.whole
        && theirs.place.at > ours.at
        && apart(spans, ours, &theirs.place).is_some_and(|distance| distance > theirs.reach)
}
