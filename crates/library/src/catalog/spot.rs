use wordperch_content::order::{by_number, natural_order};

pub(crate) struct Spot<'a> {
    pub(crate) from: [&'a str; 2],
    pub(crate) number: Option<f64>,
    pub(crate) title: &'a str,
    pub(crate) position: i64,
    pub(crate) book: &'a str,
}

pub(crate) fn in_a_series<T>(held: &mut [T], spot: impl Fn(&T) -> Spot<'_>) {
    let gathered = held.windows(2).any(|two| {
        let [a, b] = two else { return false };
        spot(a).from != spot(b).from
    });
    held.sort_by(|a, b| {
        let (a, b) = (spot(a), spot(b));
        by_number(a.number, b.number)
            .then_with(|| {
                if gathered {
                    natural_order(a.title, b.title)
                } else {
                    a.position.cmp(&b.position)
                }
            })
            .then_with(|| a.position.cmp(&b.position))
            .then_with(|| a.book.cmp(b.book))
    });
}
