const LONGEST: usize = 40;

fn plain(name: &str) -> bool {
    let safe = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'/');
    (1..=LONGEST).contains(&name.len()) && name.bytes().all(safe)
}

pub fn form(names: &[&str]) -> String {
    let parts: Vec<&str> = names
        .iter()
        .map(|name| if plain(name) { *name } else { "unnamed" })
        .collect();
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::form;

    #[test]
    fn a_form_is_named_by_its_type_and_never_by_its_words() {
        assert_eq!(form(&["system", "ui_invalidate"]), "system/ui_invalidate");
        assert_eq!(form(&["user", "Elinor walked to the harbour"]), "user/unnamed");
        assert_eq!(form(&["user", ""]), "user/unnamed");
        assert_eq!(form(&["line\nbreak", &"a".repeat(41)]), "unnamed/unnamed");
    }
}
