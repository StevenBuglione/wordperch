use wordperch_library_provider_api::SeriesRef;

const REMEMBERED: usize = 8;
const REMEMBERED_BYTES: usize = 400;
const PAGES_BACK: usize = 3;
const PAGES_ON: i64 = 10;
const LAST_PAGE: i64 = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct At {
    pub(super) page: i64,
    pub(super) seen: Vec<String>,
    pub(super) total: Option<i32>,
}

impl At {
    pub(super) const fn start() -> Self {
        Self {
            page: 1,
            seen: Vec::new(),
            total: None,
        }
    }
}

pub(super) struct Listed {
    pub(super) rows: Vec<SeriesRef>,
    pub(super) more: bool,
    pub(super) total: Option<i32>,
}

impl Listed {
    fn holds(&self, seen: &[String]) -> bool {
        self.rows.iter().any(|row| seen.contains(&row.id))
    }

    fn leave_out(&mut self, seen: &[String]) {
        if let Some(last) = self.rows.iter().rposition(|row| seen.contains(&row.id)) {
            self.rows.drain(..=last);
        }
    }
}

pub(super) trait Pages: Sync {
    fn page(&self, page: i64) -> impl Future<Output = Result<Listed, &'static str>> + Send;
}

pub(super) async fn onward(at: At, list: &impl Pages) -> Result<(Listed, Option<At>), &'static str> {
    let mut page = at.page;
    let mut listed = list.page(page).await?;
    let still = listed.total.is_some() && listed.total == at.total;
    if !at.seen.is_empty() && !still && !listed.holds(&at.seen) {
        if listed.total > at.total {
            (page, listed) = forward(&at, listed, list).await?;
        } else if let Some(mut skipped) = back(&at, list).await? {
            skipped.append(&mut listed.rows);
            listed.rows = skipped;
        }
    }
    listed.leave_out(&at.seen);
    while listed.rows.is_empty() && listed.more && page < LAST_PAGE {
        page += 1;
        listed = list.page(page).await?;
        listed.leave_out(&at.seen);
    }
    let next = (listed.more && page < LAST_PAGE).then(|| At {
        page: page + 1,
        seen: remembered(at.seen, &listed.rows),
        total: listed.total,
    });
    Ok((listed, next))
}

async fn forward(at: &At, mut listed: Listed, list: &impl Pages) -> Result<(i64, Listed), &'static str> {
    let mut page = at.page;
    while listed.more && page < at.page + PAGES_ON && !listed.holds(&at.seen) {
        page += 1;
        listed = list.page(page).await?;
    }
    Ok((page, listed))
}

async fn back(at: &At, list: &impl Pages) -> Result<Option<Vec<SeriesRef>>, &'static str> {
    let mut skipped = Vec::new();
    for page in (1..at.page).rev().take(PAGES_BACK) {
        let mut found = list.page(page).await?;
        let reached = found.holds(&at.seen);
        found.rows.append(&mut skipped);
        skipped = found.rows;
        if reached {
            return Ok(Some(skipped));
        }
    }
    Ok(None)
}

fn remembered(before: Vec<String>, rows: &[SeriesRef]) -> Vec<String> {
    let all: Vec<String> = before
        .into_iter()
        .chain(rows.iter().map(|row| row.id.clone()))
        .collect();
    let mut bytes = 0;
    let mut kept: Vec<String> = all
        .into_iter()
        .rev()
        .take(REMEMBERED)
        .take_while(|id| {
            bytes += id.len();
            bytes <= REMEMBERED_BYTES
        })
        .collect();
    kept.reverse();
    kept
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    const SIZE: usize = 4;

    fn library(ids: impl IntoIterator<Item = usize>) -> Vec<String> {
        ids.into_iter().map(|id| id.to_string()).collect()
    }

    struct Shelf {
        books: Mutex<Vec<String>>,
        asked: Mutex<usize>,
        told: bool,
    }

    impl Shelf {
        fn shown(&self, page: i64) -> Listed {
            *self.asked.lock().unwrap() += 1;
            let books = self.books.lock().unwrap();
            let skip = usize::try_from(page - 1).unwrap() * SIZE;
            Listed {
                rows: books
                    .iter()
                    .skip(skip)
                    .take(SIZE)
                    .map(|id| SeriesRef {
                        id: id.clone(),
                        section: "1".into(),
                        name: id.clone(),
                    })
                    .collect(),
                more: books.len() > skip + SIZE,
                total: self.told.then(|| i32::try_from(books.len()).unwrap()),
            }
        }
    }

    impl Pages for Shelf {
        fn page(&self, page: i64) -> impl Future<Output = Result<Listed, &'static str>> + Send {
            std::future::ready(Ok(self.shown(page)))
        }
    }

    async fn read(told: bool, change: impl Fn(i64, &mut Vec<String>)) -> (Vec<String>, usize) {
        let shelf = Shelf {
            books: Mutex::new(library((1..=30).rev())),
            asked: Mutex::new(0),
            told,
        };
        let mut at = Some(At::start());
        let mut read = Vec::new();
        let mut turn = 0;
        while let Some(from) = at {
            let (listed, next) = onward(from, &shelf).await.unwrap();
            read.extend(listed.rows.into_iter().map(|row| row.id));
            turn += 1;
            assert!(turn < 40, "paging ends");
            change(turn, &mut shelf.books.lock().unwrap());
            at = next;
        }
        (read, shelf.asked.into_inner().unwrap())
    }

    #[tokio::test]
    async fn an_unchanged_library_is_read_once_with_one_request_a_page() {
        let (read, asked) = read(true, |_, _| ()).await;
        assert_eq!((read, asked), (library((1..=30).rev()), 8));
    }

    async fn read_while(told: bool, change: impl Fn(&mut Vec<String>)) -> Vec<String> {
        let after_the_second = |turn, shelf: &mut Vec<String>| {
            let _: Option<()> = (turn == 2).then(|| change(shelf));
        };
        read(told, after_the_second).await.0
    }

    #[tokio::test]
    async fn a_removed_book_hides_no_other() {
        let all = library((1..=30).rev());
        for (told, gone) in [(true, "30"), (true, "27"), (false, "30"), (false, "27")] {
            let read = read_while(told, |shelf| shelf.retain(|id| id != gone)).await;
            assert_eq!(read, all, "{gone} left after it was shown");
        }
    }

    #[tokio::test]
    async fn more_than_a_page_removed_at_once_hides_no_other() {
        for told in [true, false] {
            let read = read_while(told, |shelf| drop(shelf.drain(1..7))).await;
            assert_eq!(read, library((1..=30).rev()));
        }
    }

    #[tokio::test]
    async fn a_removed_last_book_of_a_page_hides_no_other() {
        let read = read_while(true, |shelf| shelf.retain(|id| id != "23" && id != "24")).await;
        assert_eq!(read, library((1..=30).rev()));
    }

    #[tokio::test]
    async fn new_books_repeat_no_other_however_many_arrive() {
        for (told, many) in [(true, 1), (true, 4), (true, 5), (true, 13), (false, 1), (false, 4)] {
            let new = library((31..31 + many).rev());
            let read = read_while(told, |shelf| drop(shelf.splice(0..0, new.clone()))).await;
            assert_eq!(read, library((1..=30).rev()), "{many} new");
        }
    }

    #[tokio::test]
    async fn books_that_come_and_go_on_every_page_repeat_and_hide_nothing() {
        let (read, _) = read(true, |turn, shelf| {
            shelf.insert(0, (100 + turn).to_string());
            shelf.drain(1..=usize::from(turn % 2 == 0) * 2);
        })
        .await;
        let old: Vec<String> = read.into_iter().filter(|id| id.len() < 3).collect();
        assert_eq!(old, library((1..=30).rev()));
    }

    #[test]
    fn what_is_remembered_fits_in_a_cursor() {
        let rows: Vec<SeriesRef> = (0..20)
            .map(|id| SeriesRef {
                id: format!("{id:0>150}"),
                section: "1".into(),
                name: String::new(),
            })
            .collect();
        assert_eq!(remembered(Vec::new(), &rows).len(), 2);
        assert_eq!(remembered(library(1..4), &[]), library(1..4));
    }
}
