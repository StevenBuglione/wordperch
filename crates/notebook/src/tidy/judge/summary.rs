fn counted(count: usize, one: &str, more: &str) -> Option<String> {
    match count {
        0 => None,
        1 => Some(one.to_owned()),
        _ => Some(more.replace('#', &count.to_string())),
    }
}

pub(super) fn summary(made: usize, added_to: usize, answered: usize, told: bool) -> String {
    let parts = [
        counted(made, "made a page", "made # pages"),
        counted(added_to, "added to a page", "added to # pages"),
        counted(answered, "answered a question", "answered # questions"),
        told.then(|| "brought the story up to date".to_owned()),
    ];
    let mut parts: Vec<String> = parts.into_iter().flatten().collect();
    let last = parts.pop().unwrap_or_else(|| "tidied your notes".to_owned());
    if parts.is_empty() {
        format!("WordPerch {last}.")
    } else {
        format!("WordPerch {} and {last}.", parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use wordperch_core::language::Language;

    use super::summary;
    use crate::telling;

    #[test]
    fn every_summary_can_be_told_in_spanish() {
        for at in 0..54 {
            let (made, added_to, answered) = (at % 3, at / 3 % 3, at / 9 % 3);
            let english = summary(made, added_to, answered, at >= 27);
            let spanish = telling::told(english.clone(), Language::Spanish);
            assert_ne!(spanish, english);
            assert!(!spanish.contains(" and "), "{spanish}");
        }
    }
}
