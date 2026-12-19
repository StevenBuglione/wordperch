use wordperch_library_api::catalog::query::Book;

pub(super) fn in_series_order(mut rows: Vec<Book>) -> Vec<Book> {
    rows.sort_by(|a, b| match (a.number, b.number) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, None) => std::cmp::Ordering::Equal,
    });
    rows
}

pub(super) fn most<T: PartialEq + Clone>(items: impl IntoIterator<Item = T>) -> Option<T> {
    let mut counts: Vec<(T, usize)> = Vec::new();
    for item in items {
        match counts.iter_mut().find(|(known, _)| *known == item) {
            Some((_, n)) => *n += 1,
            None => counts.push((item, 1)),
        }
    }
    let mut best: Option<(T, usize)> = None;
    for (item, n) in counts {
        if best.as_ref().is_none_or(|(_, b)| n > *b) {
            best = Some((item, n));
        }
    }
    best.map(|(item, _)| item)
}

pub(super) fn first_max<T>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> i64) -> Option<T> {
    let mut best: Option<(T, i64)> = None;
    for item in items {
        let k = key(&item);
        if best.as_ref().is_none_or(|(_, b)| k > *b) {
            best = Some((item, k));
        }
    }
    best.map(|(item, _)| item)
}
