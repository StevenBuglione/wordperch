use wordperch_audiobooks_api::Chapter;

fn numbered(title: &str) -> Option<(u32, &str)> {
    let digits = title.len() - title.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (number, rest) = title.split_at_checked(digits)?;
    let name = rest.trim_start_matches(|c: char| c.is_whitespace() || ".:)-_–—".contains(c));
    let parted = rest.len() > name.len() && !name.is_empty();
    let decimal = rest.starts_with(['.', ':']) && name.len() + 1 == rest.len() && name.starts_with(char::is_numeric);
    (parted && !decimal).then_some((number.parse().ok()?, name))
}

fn names(chapters: &[&mut Chapter]) -> Option<Vec<String>> {
    let first = numbered(chapters.first()?.title.as_deref()?)?.0;
    if first > 1 || chapters.len() < 2 {
        return None;
    }
    let names = (first..).zip(chapters).map(|(expected, chapter)| {
        let (number, name) = numbered(chapter.title.as_deref()?)?;
        (number == expected).then(|| name.to_owned())
    });
    names.collect()
}

pub(crate) fn without_numbers(mut chapters: Vec<&mut Chapter>) {
    if chapters.first().is_some_and(|chapter| chapter.title.is_none()) {
        chapters.remove(0);
    }
    let names = names(&chapters).unwrap_or_default();
    for (chapter, name) in chapters.into_iter().zip(names) {
        chapter.title = Some(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(titles: &[&str]) -> Vec<String> {
        let mut chapters: Vec<Chapter> = titles
            .iter()
            .map(|title| Chapter {
                title: Some(*title).filter(|title| !title.is_empty()).map(str::to_owned),
                part: 0,
                start_ms: 0,
                end_ms: None,
            })
            .collect();
        without_numbers(chapters.iter_mut().collect());
        chapters
            .into_iter()
            .map(|chapter| chapter.title.unwrap_or_default())
            .collect()
    }

    #[test]
    fn a_number_that_counts_through_the_chapters_is_left_out() {
        for (told, named) in [
            (
                ["01 The Quay", "02 Low Water", "03 Ice"],
                ["The Quay", "Low Water", "Ice"],
            ),
            (
                ["1. The Quay", "2. 100 Lamps", "3 - Ice"],
                ["The Quay", "100 Lamps", "Ice"],
            ),
            (["00_Opening", "01_The Quay", "02_Ice"], ["Opening", "The Quay", "Ice"]),
            (["", "1: The Quay", "2: Ice"], ["", "The Quay", "Ice"]),
        ] {
            assert_eq!(shown(&told), named);
        }
    }

    #[test]
    fn a_number_that_means_something_stays() {
        for told in [
            &["1984 begins", "1985 ends"][..],
            &["01 The Quay", "03 Low Water"],
            &["01 The Quay", "Low Water", "03 Ice"],
            &["01 The Quay", "02 Ice", "01 Lamps"],
            &["01 The Quay", "", "03 Ice"],
            &["1", "2"],
            &["1.5 metres", "2.5 metres"],
            &["1st day", "2nd day"],
            &["1 Lamp"],
        ] {
            assert_eq!(shown(told), told);
        }
    }
}
