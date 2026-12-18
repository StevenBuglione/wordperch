//! Reading numbers as the Java platform specifies: `Double.parseDouble` and `Float.parseFloat` (JDK 17's
//! `FloatingDecimal`), and whole numbers whose digits are `Character.digit`'s: any decimal digit of
//! JDK 17's Unicode (13.0) in the Basic Multilingual Plane, one UTF-16 unit each.

/// The zero of every run of decimal digits (`Nd`) in Unicode 13.0's Basic Multilingual Plane. Digits added since
/// (Tangsa, Kawi, ...) and those outside the plane (two UTF-16 units each) aren't digits to `Character.digit`.
const ZEROS: [u32; 37] = [
    0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66, 0x0DE6,
    0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40,
    0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
];

/// `Character.digit(c, 10)`.
pub fn digit(c: char) -> Option<u32> {
    let code = u32::from(c);
    ZEROS
        .iter()
        .find(|&&zero| (zero..zero + 10).contains(&code))
        .map(|zero| code - zero)
}

/// A 64-bit whole number, or `None`: an optional sign, then digits of any script ([`digit`]).
pub fn to_long_or_null(text: &str) -> Option<i64> {
    let (negative, digits) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty() {
        return None;
    }
    let mut value: i64 = 0;
    for c in digits.chars() {
        let d = i64::from(digit(c)?);
        value = value.checked_mul(10)?.checked_sub(d)?;
    }
    if negative { Some(value) } else { value.checked_neg() }
}

/// An unsigned 64-bit whole number, or `None`: an optional `+`, then digits of any script, up to 2^64 - 1.
pub fn to_ulong_or_null(text: &str) -> Option<u64> {
    let digits = text.strip_prefix('+').unwrap_or(text);
    if digits.is_empty() {
        return None;
    }
    digits.chars().try_fold(0_u64, |value, c| {
        value.checked_mul(10)?.checked_add(u64::from(digit(c)?))
    })
}

/// A 32-bit whole number, or `None`: as [`to_long_or_null`], within `i32`.
pub fn to_int_or_null(text: &str) -> Option<i32> {
    to_long_or_null(text).and_then(|v| i32::try_from(v).ok())
}

/// `Double.parseDouble`, or `None` where it throws `NumberFormatException`.
pub fn parse_double(text: &str) -> Option<f64> {
    parse(text, false)
}

/// `Float.parseFloat`, or `None` where it throws.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the value was rounded to a Float already"
)]
pub fn parse_float(text: &str) -> Option<f32> {
    parse(text, true).map(|v| v as f32)
}

/// `FloatingDecimal.readJavaFormatString`, rounded once to a `Float` when `single`.
fn parse(text: &str, single: bool) -> Option<f64> {
    // `String.trim()`: every character up to U+0020 at either end.
    let text = text.trim_matches(|c: char| c <= ' ');
    let (negative, rest) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let sign = if negative { -1.0 } else { 1.0 };
    match rest {
        "NaN" => return Some(f64::NAN),
        "Infinity" => return Some(sign * f64::INFINITY),
        _ => {}
    }
    if rest.starts_with("0x") || rest.starts_with("0X") {
        return hex(&rest[2..], single).map(|v| sign * v);
    }
    decimal(rest, single).map(|v| sign * v)
}

/// The decimal form: digits with at most one point (at least one digit), an exponent with at least one digit, and
/// one `f`, `F`, `d` or `D` at the very end.
fn decimal(text: &str, single: bool) -> Option<f64> {
    let body = text.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(text);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(fraction) || whole.len() + fraction.len() == 0 {
        return None;
    }
    let exponent = match exponent {
        None => 0,
        Some(e) => {
            let unsigned = e.strip_prefix(['+', '-']).unwrap_or(e);
            if unsigned.is_empty() || !digits(unsigned) {
                return None;
            }
            // Beyond this the value is infinite or zero either way.
            let value = unsigned.parse::<i64>().unwrap_or(i64::MAX).min(1_000_000);
            if e.starts_with('-') { -value } else { value }
        }
    };
    let canonical = format!("{}.{}e{exponent}", if whole.is_empty() { "0" } else { whole }, fraction);
    if single {
        canonical.parse::<f32>().ok().map(f64::from)
    } else {
        canonical.parse::<f64>().ok()
    }
}

/// `parseHexString`: `hex digits[.hex digits]p[sign]digits`, rounded to nearest, ties to even.
fn hex(text: &str, single: bool) -> Option<f64> {
    let body = text.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(text);
    let (mantissa, exponent) = body.split_once(['p', 'P'])?;
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let hexes = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
    if !hexes(whole) || !hexes(fraction) || whole.len() + fraction.len() == 0 {
        return None;
    }
    let unsigned = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
    if unsigned.is_empty() || !unsigned.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let power = unsigned.parse::<i64>().unwrap_or(i64::MAX).min(1_000_000);
    let power = if exponent.starts_with('-') { -power } else { power };
    let mut significand: u128 = 0;
    let mut sticky = false;
    let mut scale = power - 4 * i64::try_from(fraction.len()).ok()?;
    for b in whole.bytes().chain(fraction.bytes()) {
        let d = u128::from(char::from(b).to_digit(16)?);
        if significand >> 120 == 0 {
            significand = (significand << 4) | d;
        } else {
            sticky |= d != 0;
            scale += 4;
        }
    }
    Some(round(significand, sticky, scale, single))
}

/// `significand × 2^scale` (with `sticky` set when nonzero bits were dropped below it), rounded to a `Double` or a
/// `Float`, subnormals included.
#[expect(clippy::cast_precision_loss, reason = "the kept bits fit a Double exactly")]
fn round(significand: u128, sticky: bool, scale: i64, single: bool) -> f64 {
    if significand == 0 {
        return 0.0;
    }
    let (precision, lowest) = if single { (24, -126) } else { (53, -1022) };
    let bits = i64::from(128 - significand.leading_zeros());
    let top = scale + bits - 1;
    // Below the smallest normal exponent the precision shrinks, one bit per step.
    let kept = if top < lowest {
        precision - (lowest - top)
    } else {
        precision
    };
    let shift = bits - kept;
    if shift <= 0 {
        return scaled(significand as f64, scale);
    }
    if shift > 127 {
        return 0.0;
    }
    let mut value = significand >> shift;
    let rest = significand & ((1u128 << shift) - 1);
    let half = 1u128 << (shift - 1);
    if rest > half || (rest == half && (sticky || value & 1 == 1)) {
        value += 1;
    }
    scaled(value as f64, scale + shift)
}

/// `value × 2^power`, exactly when the result is a `Double`.
fn scaled(mut value: f64, mut power: i64) -> f64 {
    while power < -1000 {
        value *= 2f64.powi(-1000);
        power += 1000;
    }
    while power > 1000 {
        value *= 2f64.powi(1000);
        power -= 1000;
    }
    value * 2f64.powi(i32::try_from(power).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_numbers_as_the_java_spec_does() {
        assert_eq!(parse_double("1d"), Some(1.0));
        assert_eq!(parse_double(" 1.5 "), Some(1.5));
        assert_eq!(parse_double("0x1p3"), Some(8.0));
        assert_eq!(parse_double("0x.8p1"), Some(1.0));
        assert_eq!(parse_double(".5"), Some(0.5));
        assert_eq!(parse_double("5."), Some(5.0));
        assert_eq!(parse_double("-0"), Some(-0.0));
        assert_eq!(parse_double("1e400"), Some(f64::INFINITY));
        assert_eq!(parse_double("0x1p-1074"), Some(5e-324));
        assert_eq!(parse_double("0x1p-1075"), Some(0.0));
        assert_eq!(parse_double("0x1.8p-1074"), Some(1e-323));
        for bad in [
            "", ".", "1e", "1e+", "1.2.3", "0x1", "1ff", "NaNx", "infinity", "1 5", "e5",
        ] {
            assert_eq!(parse_double(bad), None, "{bad}");
        }
        assert_eq!(parse_float("16777217"), Some(16_777_216.0));
        assert_eq!(to_int_or_null("٣٤"), Some(34));
        assert_eq!(to_int_or_null("+１２"), Some(12));
        assert_eq!(to_int_or_null("𝟏"), None);
        assert_eq!(to_long_or_null("-9223372036854775808"), Some(i64::MIN));
        assert_eq!(to_long_or_null("9223372036854775808"), None);
        assert_eq!(to_int_or_null("-"), None);
    }
}
