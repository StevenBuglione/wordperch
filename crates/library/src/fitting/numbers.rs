use std::collections::BTreeSet;

use wordperch_core::numeric::Saturate as _;
use wordperch_library_api::fitting::{Numbers, Shelf, ShelfBook};

const WIDEST_GAP: usize = 50;

pub(crate) fn numbers(shelf: &Shelf, series: &str) -> Numbers {
    let books = shelf.books.iter();
    numbers_among(books.filter(|book| book.series.as_deref() == Some(series)))
}

pub(crate) fn numbers_among<'a>(books: impl Iterator<Item = &'a ShelfBook>) -> Numbers {
    let mut held = books
        .filter_map(|book| {
            book.number
                .filter(|n| n.is_finite())
                .map(|number| (number, book.id.as_str()))
        })
        .collect::<Vec<_>>();
    held.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)));
    held.dedup();
    let double = held
        .chunk_by(|a, b| a.0.total_cmp(&b.0).is_eq())
        .filter(|same| same.len() > 1)
        .filter_map(|same| same.first().map(|(number, _)| *number))
        .collect();
    let whole = held
        .iter()
        .filter_map(|(number, _)| whole(*number))
        .collect::<BTreeSet<_>>();
    let missing = match (whole.first(), whole.last()) {
        (Some(first), Some(last)) => (*first..*last)
            .filter(|number| !whole.contains(number))
            .take(WIDEST_GAP + 1)
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    Numbers {
        missing: if missing.len() > WIDEST_GAP {
            Vec::new()
        } else {
            missing
        },
        double,
    }
}

pub(crate) fn whole(number: f64) -> Option<i64> {
    (number.fract().abs() < f64::EPSILON && number.abs() < 1_000_000.0).then(|| number.saturate())
}
