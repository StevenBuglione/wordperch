use std::net::Ipv4Addr;

const KEYS: [&str; 7] = [
    "ghp_",
    "gho_",
    "github_pat_",
    "sk-ant-",
    "sk-or-",
    "sk-proj-",
    "-----BEGIN",
];
const HOMES: [&str; 2] = ["/home/", "/Users/"];
const SAMPLE_MAIL: [&str; 4] = ["example.com", "example.org", "example.test", "users.noreply.github.com"];

fn private_address(word: &str) -> bool {
    word.parse::<Ipv4Addr>().is_ok_and(|address| {
        let [first, second, ..] = address.octets();
        address.is_private() || (first == 100 && (64..128).contains(&second))
    })
}

fn mail(word: &str) -> bool {
    word.split_once('@').is_some_and(|(name, host)| {
        !name.is_empty()
            && host.contains('.')
            && !name.contains('/')
            && name != "git"
            && name != "noreply"
            && !SAMPLE_MAIL.iter().any(|sample| host.ends_with(sample))
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
            && host
                .rsplit('.')
                .next()
                .is_some_and(|end| end.len() > 1 && end.chars().all(|c| c.is_ascii_alphabetic()))
    })
}

pub(crate) fn refuse(text: &str) -> anyhow::Result<()> {
    let separators = |c: char| c.is_whitespace() || "`'\"()[]{}<>,;|=".contains(c);
    let mut found = Vec::new();
    for word in text.split(separators) {
        let word = word.trim_end_matches(['.', ':', '!', '?']);
        let host = word.split_once("://").map_or(word, |(_, rest)| rest);
        let host = host.split(['/', ':']).next().unwrap_or_default();
        let reason = if KEYS.iter().any(|key| word.contains(key)) {
            Some("a key or token")
        } else if host.ends_with(".ts.net") {
            Some("a private hostname")
        } else if private_address(host) {
            Some("a private address")
        } else if HOMES.iter().any(|home| word.contains(home)) {
            Some("a personal folder")
        } else if mail(word) {
            Some("an email address")
        } else {
            None
        };
        found.extend(reason);
    }
    found.dedup();
    anyhow::ensure!(
        found.is_empty(),
        "not sent: issues are public and this text has {}. Reword it",
        found.join(", ")
    );
    Ok(())
}
