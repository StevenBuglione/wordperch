const BASE: u32 = 36;
const HEAD: usize = 6;
const STEP: u32 = 1_024;
const MIDDLE: &str = "i";

fn digits(key: &str) -> Vec<u32> {
    key.chars().map(|c| c.to_digit(BASE).unwrap_or(0)).collect()
}

fn text(digits: &[u32]) -> String {
    let used = digits.iter().rposition(|d| *d != 0).map_or(0, |at| at + 1);
    digits
        .iter()
        .take(used)
        .filter_map(|d| char::from_digit(*d, BASE))
        .collect()
}

fn head(key: &str) -> u32 {
    let digits = digits(key);
    (0..HEAD).fold(0, |value, at| value * BASE + digits.get(at).copied().unwrap_or(0))
}

fn headed(mut value: u32) -> String {
    let mut digits = [0; HEAD];
    for digit in digits.iter_mut().rev() {
        *digit = value % BASE;
        value /= BASE;
    }
    text(&digits)
}

fn midpoint(low: &str, high: Option<&str>) -> String {
    let (low, high) = (digits(low), high.map(digits));
    let mut bounded = high.is_some();
    let high = high.unwrap_or_default();
    let mut out = Vec::new();
    for at in 0.. {
        let from = low.get(at).copied().unwrap_or(0);
        let to = if bounded {
            high.get(at).copied().unwrap_or(0)
        } else {
            BASE
        };
        if to > from + 1 {
            out.push(from.midpoint(to));
            break;
        }
        bounded = bounded && to == from;
        out.push(from);
        if at > low.len() + high.len() {
            out.push(1);
            break;
        }
    }
    text(&out)
}

pub(crate) fn between(low: Option<&str>, high: Option<&str>) -> String {
    match (low, high) {
        (None, None) => MIDDLE.to_owned(),
        (Some(last), None) => {
            let next = head(last) + STEP;
            if next < BASE.pow(6) {
                headed(next)
            } else {
                midpoint(last, None)
            }
        }
        (None, Some(first)) => {
            let at = head(first);
            if at > STEP {
                headed(at - STEP)
            } else {
                midpoint("", Some(first))
            }
        }
        (Some(low), Some(high)) => midpoint(low, Some(high)),
    }
}

pub(crate) fn valid(key: &str) -> bool {
    !key.is_empty()
        && !key.ends_with('0')
        && key.len() <= 1_000
        && key.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::between;

    #[test]
    fn a_key_always_fits_between_its_neighbours() {
        let mut keys = vec![between(None, None)];
        let mut seed: usize = 7;
        for _ in 0..4_000 {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) % 2_147_483_648;
            let at = (seed / 7) % (keys.len() + 1);
            let low = at.checked_sub(1).and_then(|before| keys.get(before));
            let key = between(low.map(String::as_str), keys.get(at).map(String::as_str));
            assert!(low.is_none_or(|low| *low < key), "{low:?} {key}");
            assert!(keys.get(at).is_none_or(|high| key < *high), "{key} {:?}", keys.get(at));
            assert!(!key.ends_with('0'));
            keys.insert(at, key);
        }
    }

    #[test]
    fn writing_on_at_the_end_or_the_start_keeps_keys_short() {
        let (mut last, mut first) = (between(None, None), between(None, None));
        for _ in 0..10_000 {
            let next = between(Some(&last), None);
            assert!(next > last && next.len() <= 6);
            last = next;
            let before = between(None, Some(&first));
            assert!(before < first && before.len() <= 6);
            first = before;
        }
    }

    #[test]
    fn dictating_into_one_spot_stays_reasonable() {
        let (mut low, high) = (between(None, None), between(Some("i"), None));
        for _ in 0..2_000 {
            let key = between(Some(&low), Some(&high));
            assert!(low < key && key < high);
            low = key;
        }
        assert!(low.len() < 500, "{}", low.len());
    }
}
