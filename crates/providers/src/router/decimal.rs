use super::patterns;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    digits: u128,
    scale: i32,
}

impl Decimal {
    pub const ZERO: Self = Self { digits: 0, scale: 0 };

    fn new(mut digits: u128, mut scale: i32) -> Self {
        if digits == 0 {
            return Self::ZERO;
        }
        while digits.is_multiple_of(10) {
            digits /= 10;
            scale -= 1;
        }
        Self { digits, scale }
    }

    pub fn from_int(value: i64) -> Self {
        Self::new(u128::try_from(value.max(0)).unwrap_or(0), 0)
    }

    pub fn parse(text: &str) -> Option<Self> {
        if !patterns::NUMBER.is_match(text) {
            return None;
        }
        Self::lenient(text)
    }

    pub fn lenient(text: &str) -> Option<Self> {
        let text = text.strip_prefix('+').unwrap_or(text);
        let (mantissa, exponent) = match text.split_once(['e', 'E']) {
            Some((m, e)) => (m, e.parse::<i32>().ok()?),
            None => (text, 0),
        };
        let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let all = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
        if whole.len() + fraction.len() == 0 || !all(whole) || !all(fraction) {
            return None;
        }
        let digits: u128 = format!("{whole}{fraction}")
            .trim_start_matches('0')
            .parse()
            .unwrap_or(0);
        Some(Self::new(digits, i32::try_from(fraction.len()).ok()? - exponent))
    }

    pub fn signum(self) -> i32 {
        i32::from(self.digits != 0)
    }

    fn aligned(self, other: Self) -> Option<(u128, u128, i32)> {
        let scale = self.scale.max(other.scale);
        let up = |d: Self| {
            10_u128
                .checked_pow(u32::try_from(scale - d.scale).ok()?)?
                .checked_mul(d.digits)
        };
        Some((up(self)?, up(other)?, scale))
    }

    pub fn plus(self, other: Self) -> Option<Self> {
        let (a, b, scale) = self.aligned(other)?;
        Some(Self::new(a.checked_add(b)?, scale))
    }

    pub fn times(self, other: Self) -> Option<Self> {
        Some(Self::new(
            self.digits.checked_mul(other.digits)?,
            self.scale + other.scale,
        ))
    }

    #[must_use]
    pub fn shifted(self, places: i32) -> Self {
        Self::new(self.digits, self.scale - places)
    }

    pub fn truncated(self) -> Option<i64> {
        if self.scale <= 0 {
            let value = 10_u128
                .checked_pow(u32::try_from(-self.scale).ok()?)?
                .checked_mul(self.digits)?;
            return i64::try_from(value).ok();
        }
        let div = 10_u128
            .checked_pow(u32::try_from(self.scale).ok()?)
            .unwrap_or(u128::MAX);
        i64::try_from(self.digits / div).ok()
    }

    pub fn count(self) -> Option<i64> {
        if self.scale > 0 {
            return None;
        }
        self.truncated().filter(|v| *v < i64::MAX)
    }

    pub fn millionths(self) -> Option<i64> {
        let shifted = self.shifted(6);
        let whole = shifted.truncated()?;
        let exact = shifted.scale <= 0;
        if exact { Some(whole) } else { whole.checked_add(1) }
    }

    pub fn plain(self) -> String {
        let digits = self.digits.to_string();
        if self.scale <= 0 {
            return if self.digits == 0 {
                "0".to_owned()
            } else {
                format!("{digits}{}", "0".repeat(usize::try_from(-self.scale).unwrap_or(0)))
            };
        }
        let scale = usize::try_from(self.scale).unwrap_or(0);
        if digits.len() > scale {
            let (a, b) = digits.split_at(digits.len() - scale);
            format!("{a}.{b}")
        } else {
            format!("0.{}{digits}", "0".repeat(scale - digits.len()))
        }
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        if let Some((a, b, _)) = self.aligned(*other) {
            return a.cmp(&b);
        }
        let magnitude = |d: &Self| i64::try_from(d.digits.to_string().len()).unwrap_or(0) - i64::from(d.scale);
        (self.digits != 0)
            .cmp(&(other.digits != 0))
            .then_with(|| magnitude(self).cmp(&magnitude(other)))
    }
}
