pub fn host(origin: &str) -> Option<String> {
    let s: Vec<char> = origin.chars().collect();
    let n = s.len();
    let colon = scan_until(&s, 0, n, "/?#", ':');
    let mut p = 0;
    if colon < n && s[colon] == ':' {
        let valid_scheme = colon > 0
            && s[0].is_ascii_alphabetic()
            && s[1..colon]
                .iter()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(*c));
        if !valid_scheme || colon + 1 == n {
            return None;
        }
        p = colon + 1;
        if s[p] != '/' {
            return None;
        }
    }
    let mut host = None;
    if at(&s, p, '/') && at(&s, p + 1, '/') {
        p += 2;
        let q = scan_to(&s, p, n, "/?#");
        if q > p {
            host = authority(&s[p..q]).ok()?;
            p = q;
        } else if q == n {
            return None;
        }
    }
    let q = scan_to(&s, p, n, "?#");
    if !checked(&s[p..q], PATH) {
        return None;
    }
    p = q;
    if at(&s, p, '?') {
        let q = scan_to(&s, p + 1, n, "#");
        if !checked(&s[p + 1..q], URIC) {
            return None;
        }
        p = q;
    }
    if at(&s, p, '#') && !checked(&s[p + 1..], URIC) {
        return None;
    }
    host
}

const PATH: &str = "-_.!~*'():@&=+$,;/";
const URIC: &str = "-_.!~*'();/?:@&=+$,[]";
const USERINFO: &str = "-_.!~*'();:&=+$,";
const REG_NAME: &str = "-_.!~*'()$,;:@&=+";
const SERVER: &str = "-_.!~*'();:&=+$,@[]";

struct Thrown;

fn authority(a: &[char]) -> Result<Option<String>, Thrown> {
    if checked(a, SERVER)
        && let Some(host) = server(a)
    {
        return Ok(Some(host));
    }
    if checked(a, REG_NAME) { Ok(None) } else { Err(Thrown) }
}

fn server(a: &[char]) -> Option<String> {
    let n = a.len();
    let mut p = 0;
    let q = scan_until(a, 0, n, "/?#", '@');
    if q < n && a[q] == '@' {
        if !checked(&a[..q], USERINFO) {
            return None;
        }
        p = q + 1;
    }
    let host;
    if at(a, p, '[') {
        let q = scan_until(a, p + 1, n, "/?#", ']');
        if q <= p + 1 || q >= n || a[q] != ']' || !ipv6(&a[p + 1..q]) {
            return None;
        }
        host = a[p..=q].iter().collect::<String>();
        p = q + 1;
    } else {
        let q = ipv4(a, p).or_else(|| hostname(a, p))?;
        host = a[p..q].iter().collect();
        p = q;
    }
    if at(a, p, ':') {
        p += 1;
        let q = p + a[p..].iter().take_while(|c| c.is_ascii_digit()).count();
        if q > p {
            a[p..q].iter().collect::<String>().parse::<i32>().ok()?;
            p = q;
        }
    }
    (p == n).then_some(host)
}

fn ipv6(inside: &[char]) -> bool {
    let (address, scope) = match inside.iter().position(|&c| c == '%') {
        Some(at) => (&inside[..at], Some(&inside[at + 1..])),
        None => (inside, None),
    };
    !address.is_empty()
        && address.contains(&':')
        && address.iter().all(|c| c.is_ascii_hexdigit() || *c == ':' || *c == '.')
        && scope.is_none_or(|s| !s.is_empty() && s.iter().all(|c| c.is_ascii_alphanumeric() || "-_.~".contains(*c)))
}

fn ipv4(a: &[char], start: usize) -> Option<usize> {
    let m = start
        + a[start..]
            .iter()
            .take_while(|c| c.is_ascii_digit() || **c == '.')
            .count();
    let mut p = start;
    for byte in 0..4 {
        if byte > 0 {
            if !at(a, p, '.') || p >= m {
                return None;
            }
            p += 1;
        }
        let q = p + a[p..m].iter().take_while(|c| c.is_ascii_digit()).count();
        let value: String = a[p..q].iter().collect();
        if q == p || value.parse::<u64>().map_or(true, |v| v > 255) {
            return None;
        }
        p = q;
    }
    (p == m && (p == a.len() || a[p] == ':')).then_some(p)
}

fn hostname(a: &[char], start: usize) -> Option<usize> {
    let n = a.len();
    let mut p = start;
    let mut last = None;
    loop {
        let q = p + a[p..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
        if q == p {
            break;
        }
        last = Some(p);
        p = q + a[q..]
            .iter()
            .take_while(|c| c.is_ascii_alphanumeric() || **c == '-')
            .count();
        if a[p - 1] == '-' {
            return None;
        }
        if !at(a, p, '.') {
            break;
        }
        p += 1;
        if p >= n {
            break;
        }
    }
    let last = last?;
    if p < n && a[p] != ':' {
        return None;
    }
    (last == start || a[last].is_ascii_alphabetic()).then_some(p)
}

fn checked(part: &[char], allowed: &str) -> bool {
    let mut i = 0;
    while i < part.len() {
        let c = part[i];
        if c == '%' {
            if !(part.get(i + 1).is_some_and(char::is_ascii_hexdigit)
                && part.get(i + 2).is_some_and(char::is_ascii_hexdigit))
            {
                return false;
            }
            i += 3;
            continue;
        }
        let ok = c.is_ascii_alphanumeric()
            || allowed.contains(c)
            || (!c.is_ascii() && !c.is_control() && !c.is_whitespace());
        if !ok {
            return false;
        }
        i += 1;
    }
    true
}

fn scan_to(s: &[char], p: usize, end: usize, stops: &str) -> usize {
    p + s[p..end].iter().take_while(|c| !stops.contains(**c)).count()
}

fn scan_until(s: &[char], p: usize, end: usize, stops: &str, target: char) -> usize {
    p + s[p..end]
        .iter()
        .take_while(|c| **c != target && !stops.contains(**c))
        .count()
}

fn at(s: &[char], p: usize, c: char) -> bool {
    s.get(p) == Some(&c)
}

#[cfg(test)]
mod tests {
    use super::host;

    #[test]
    fn hosts_are_read_as_java_reads_them() {
        for (origin, expected) in [
            ("http://localhost:8080", Some("localhost")),
            ("https://WordPerch.Example", Some("WordPerch.Example")),
            ("http://127.0.0.1:8785", Some("127.0.0.1")),
            ("http://0127.0.0.001", Some("0127.0.0.001")),
            ("http://[::1]:8785", Some("[::1]")),
            ("http://user:pw@example.com", Some("example.com")),
            ("http://example.com.", Some("example.com.")),
            ("http://example.com:", Some("example.com")),
            ("http://123", Some("123")),
            ("//example.com", Some("example.com")),
            ("http://example.com/a?b#c", Some("example.com")),
            ("null", None),
            ("http:", None),
            ("http://", None),
            ("mailto:a@b", None),
            ("1http://example.com", None),
            ("http://999.1.1.1", None),
            ("http://1.2.3", None),
            ("http://a_b.example", None),
            ("http://-a.example", None),
            ("http://a-.example", None),
            ("http://example.123", None),
            ("http://exämple.com", None),
            ("http://example.com:99999999999", None),
            ("http://example.com:8x", None),
            ("http://[zz]", None),
            ("http://example.com/%zz", None),
            ("http://exa mple.com", None),
            ("http://example.com/\u{a0}", None),
            ("http://127.0.0.1.", None),
            ("http://someone@127.0.0.1:41829", Some("127.0.0.1")),
            ("http://@example.com", Some("example.com")),
            ("http://1.2.3.4.5", None),
            ("http://1.2.3.04x", None),
            ("http://a..b", None),
            ("http://[::1", None),
            ("http://example.com:-1", None),
            ("http://example.com:+80", None),
            ("http://a:b@", None),
        ] {
            assert_eq!(host(origin).as_deref(), expected, "{origin}");
        }
    }
}
