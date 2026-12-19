use super::bignum::Big;
use crate::numeric::{Saturate, Wrap};

const EXP_SHIFT: i32 = 52;
const MAX_SMALL_BIN_EXP: i32 = 62;
const MIN_SMALL_BIN_EXP: i32 = -(63 / 3);
const N_5_BITS: [i32; 27] = [
    0, 3, 5, 7, 10, 12, 14, 17, 19, 21, 24, 26, 28, 31, 33, 35, 38, 40, 42, 45, 47, 49, 52, 54, 56, 59, 61,
];
const INSIGNIFICANT_DIGITS: [i32; 64] = [
    0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 6, 7, 7, 7, 8, 8, 8, 9, 9, 9, 9, 10, 10, 10,
    11, 11, 11, 12, 12, 12, 12, 13, 13, 13, 14, 14, 14, 15, 15, 15, 15, 16, 16, 16, 17, 17, 17, 18, 18, 18, 19,
];

const JDK_LOG10_2: f64 = 301_029_995_663_981.0 / 1e15;

const LONG_5_POW: [i64; 27] = {
    let mut table = [0i64; 27];
    let mut rest: &mut [i64] = &mut table;
    let mut value = 1i64;
    while let Some((slot, tail)) = rest.split_first_mut() {
        *slot = value;
        value *= 5;
        rest = tail;
    }
    table
};

pub fn float_to_string(value: f32) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let bits = value.to_bits();
    let negative = bits >> 31 != 0;
    let mantissa = bits & 0x007F_FFFF;
    let mut fract = i64::from(mantissa);
    let mut bin_exp = Wrap::<i32>::wrap((bits >> 23) & 0xFF);
    let significant;
    if bin_exp == 0 {
        if fract == 0 {
            return if negative { "-0.0" } else { "0.0" }.into();
        }
        let leading = Wrap::<i32>::wrap(mantissa.leading_zeros());
        let shift = leading - (31 - 23);
        fract <<= shift;
        bin_exp = 1 - shift;
        significant = 32 - leading;
    } else {
        fract |= 1 << 23;
        significant = 24;
    }
    bin_exp -= 127;
    format(negative, &dtoa(bin_exp, fract << (EXP_SHIFT - 23), significant))
}

pub fn double_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let bits = value.to_bits();
    let negative = bits >> 63 != 0;
    let mut fract = Wrap::<i64>::wrap(bits & ((1 << 52) - 1));
    let mut bin_exp = Wrap::<i32>::wrap((bits >> 52) & 0x7FF);
    let significant;
    if bin_exp == 0 {
        if fract == 0 {
            return if negative { "-0.0" } else { "0.0" }.into();
        }
        let leading = Wrap::<i32>::wrap(fract.leading_zeros());
        let shift = leading - (63 - EXP_SHIFT);
        fract <<= shift;
        bin_exp = 1 - shift;
        significant = 64 - leading;
    } else {
        fract |= 1 << 52;
        significant = 53;
    }
    bin_exp -= 1023;
    format(negative, &dtoa(bin_exp, fract, significant))
}

struct Decimal {
    digits: Vec<u8>,
    exponent: i32,
}

impl Decimal {
    fn round_up(&mut self) {
        let kept = self.digits.iter().rposition(|&digit| digit != b'9');
        let Some(rounded) = kept.and_then(|i| self.digits.get_mut(i..)) else {
            self.exponent += 1;
            if let [first, rest @ ..] = self.digits.as_mut_slice() {
                *first = b'1';
                rest.fill(b'0');
            }
            return;
        };
        if let [digit, rest @ ..] = rounded {
            *digit += 1;
            rest.fill(b'0');
        }
    }
}

fn table_entry<const N: usize, T: Copy>(table: &[T; N], index: i32) -> Option<T> {
    usize::try_from(index).ok().and_then(|i| table.get(i)).copied()
}

fn long_5_pow(n: i32) -> i64 {
    table_entry(&LONG_5_POW, n).unwrap_or(0)
}

fn insignificant_digits_for_pow2(p2: i32) -> i32 {
    if p2 > 1 {
        table_entry(&INSIGNIFICANT_DIGITS, p2).unwrap_or(0)
    } else {
        0
    }
}

fn n5bits(p5: i32) -> i32 {
    table_entry(&N_5_BITS, p5).unwrap_or(p5 * 3)
}

fn estimate_dec_exp(fract_bits: i64, bin_exp: i32) -> i32 {
    let d2 = f64::from_bits((1023u64 << 52) | (Wrap::<u64>::wrap(fract_bits) & ((1 << 52) - 1)));
    let d = (d2 - 1.5) * 0.289_529_654 + 0.176_091_259 + f64::from(bin_exp) * JDK_LOG10_2;
    Saturate::<i32>::saturate(d.floor())
}

fn develop_long_digits(mut lvalue: i64, insignificant: i32) -> Decimal {
    let mut exponent = 0;
    if insignificant != 0 {
        let pow10 = long_5_pow(insignificant) << insignificant;
        let residue = lvalue % pow10;
        lvalue /= pow10;
        exponent += insignificant;
        if residue >= pow10 >> 1 {
            lvalue += 1;
        }
    }
    let mut c = lvalue % 10;
    lvalue /= 10;
    while c == 0 {
        exponent += 1;
        c = lvalue % 10;
        lvalue /= 10;
    }
    let mut reversed = Vec::new();
    while lvalue != 0 {
        reversed.push(b'0' + Wrap::<u8>::wrap(c));
        exponent += 1;
        c = lvalue % 10;
        lvalue /= 10;
    }
    reversed.push(b'0' + Wrap::<u8>::wrap(c));
    reversed.reverse();
    Decimal {
        digits: reversed,
        exponent: exponent + 1,
    }
}

struct Scaled {
    fract: i64,
    n_fract_bits: i32,
    dec_exp: i32,
    b2: i32,
    b5: i32,
    s2: i32,
    s5: i32,
    m2: i32,
    m5: i32,
}

struct Generated {
    digits: Vec<u8>,
    dec_exp: i32,
    low: bool,
    high: bool,
    low_digit_difference: i64,
}

fn dtoa(bin_exp: i32, fract_bits: i64, significant: i32) -> Decimal {
    let tail_zeros = Wrap::<i32>::wrap(fract_bits.trailing_zeros());
    let n_fract_bits = EXP_SHIFT + 1 - tail_zeros;
    let n_tiny_bits = (n_fract_bits - bin_exp - 1).max(0);
    if (MIN_SMALL_BIN_EXP..=MAX_SMALL_BIN_EXP).contains(&bin_exp)
        && n_tiny_bits < 27
        && n_fract_bits + n5bits(n_tiny_bits) < 64
        && n_tiny_bits == 0
    {
        let insignificant = if bin_exp > significant {
            insignificant_digits_for_pow2(bin_exp - significant - 1)
        } else {
            0
        };
        let value = if bin_exp >= EXP_SHIFT {
            fract_bits << (bin_exp - EXP_SHIFT)
        } else {
            Wrap::<i64>::wrap(Wrap::<u64>::wrap(fract_bits) >> (EXP_SHIFT - bin_exp))
        };
        return develop_long_digits(value, insignificant);
    }
    let dec_exp = estimate_dec_exp(fract_bits, bin_exp);
    let b5 = (-dec_exp).max(0);
    let mut b2 = b5 + n_tiny_bits + bin_exp;
    let s5 = dec_exp.max(0);
    let mut s2 = s5 + n_tiny_bits;
    let m5 = b5;
    let mut m2 = b2 - significant;
    let fract = Wrap::<i64>::wrap(Wrap::<u64>::wrap(fract_bits) >> tail_zeros);
    b2 -= n_fract_bits - 1;
    let common = b2.min(s2);
    b2 -= common;
    s2 -= common;
    m2 -= common;
    if n_fract_bits == 1 {
        m2 -= 1;
    }
    if m2 < 0 {
        b2 -= m2;
        s2 -= m2;
        m2 = 0;
    }
    let scaled = Scaled {
        fract,
        n_fract_bits,
        dec_exp,
        b2,
        b5,
        s2,
        s5,
        m2,
        m5,
    };
    let b_bits = n_fract_bits + b2 + n5bits(b5);
    let ten_s_bits = s2 + 1 + n5bits(s5 + 1);
    let generated = if b_bits < 32 && ten_s_bits < 32 {
        generate_i32(&scaled)
    } else if b_bits < 64 && ten_s_bits < 64 {
        generate_i64(&scaled)
    } else {
        generate_big(&scaled)
    };
    round(generated)
}

fn plain_form(dec_exp: i32) -> bool {
    (-3..8).contains(&dec_exp)
}

fn generate_i32(s: &Scaled) -> Generated {
    let pow5 = |n: i32| Wrap::<i32>::wrap(long_5_pow(n));
    let mut b = Wrap::<i32>::wrap(s.fract)
        .wrapping_mul(pow5(s.b5))
        .wrapping_shl(Wrap::<u32>::wrap(s.b2));
    let sv = pow5(s.s5).wrapping_shl(Wrap::<u32>::wrap(s.s2));
    let mut m = pow5(s.m5).wrapping_shl(Wrap::<u32>::wrap(s.m2));
    let tens = sv.wrapping_mul(10);
    let mut digits = Vec::new();
    let mut dec_exp = s.dec_exp;
    let q = b / sv;
    b = (b % sv).wrapping_mul(10);
    m = m.wrapping_mul(10);
    let mut low = b < m;
    let mut high = b.wrapping_add(m) > tens;
    if q == 0 && !high {
        dec_exp -= 1;
    } else {
        digits.push(b'0' + Wrap::<u8>::wrap(q));
    }
    if !plain_form(dec_exp) {
        high = false;
        low = false;
    }
    while !low && !high {
        let q = b / sv;
        b = (b % sv).wrapping_mul(10);
        m = m.wrapping_mul(10);
        if m > 0 {
            low = b < m;
            high = b.wrapping_add(m) > tens;
        } else {
            low = true;
            high = true;
        }
        digits.push(b'0' + Wrap::<u8>::wrap(q));
    }
    let low_digit_difference = i64::from(b.wrapping_shl(1).wrapping_sub(tens));
    Generated {
        digits,
        dec_exp,
        low,
        high,
        low_digit_difference,
    }
}

fn generate_i64(s: &Scaled) -> Generated {
    let mut b = s
        .fract
        .wrapping_mul(long_5_pow(s.b5))
        .wrapping_shl(Wrap::<u32>::wrap(s.b2));
    let sv = long_5_pow(s.s5).wrapping_shl(Wrap::<u32>::wrap(s.s2));
    let mut m = long_5_pow(s.m5).wrapping_shl(Wrap::<u32>::wrap(s.m2));
    let tens = sv.wrapping_mul(10);
    let mut digits = Vec::new();
    let mut dec_exp = s.dec_exp;
    let q = b / sv;
    b = (b % sv).wrapping_mul(10);
    m = m.wrapping_mul(10);
    let mut low = b < m;
    let mut high = b.wrapping_add(m) > tens;
    if q == 0 && !high {
        dec_exp -= 1;
    } else {
        digits.push(b'0' + Wrap::<u8>::wrap(q));
    }
    if !plain_form(dec_exp) {
        high = false;
        low = false;
    }
    while !low && !high {
        let q = b / sv;
        b = (b % sv).wrapping_mul(10);
        m = m.wrapping_mul(10);
        if m > 0 {
            low = b < m;
            high = b.wrapping_add(m) > tens;
        } else {
            low = true;
            high = true;
        }
        digits.push(b'0' + Wrap::<u8>::wrap(q));
    }
    let low_digit_difference = b.wrapping_shl(1).wrapping_sub(tens);
    Generated {
        digits,
        dec_exp,
        low,
        high,
        low_digit_difference,
    }
}

fn generate_big(s: &Scaled) -> Generated {
    let to_u32 = |v: i32| u32::try_from(v).unwrap_or(0);
    let sv = Big::mul_pow52(1, to_u32(s.s5), to_u32(s.s2));
    let mut b = Big::mul_pow52(Wrap::<u64>::wrap(s.fract), to_u32(s.b5), to_u32(s.b2));
    let mut m = Big::mul_pow52(1, to_u32(s.m5 + 1), to_u32(s.m2 + 1));
    let tens = Big::mul_pow52(1, to_u32(s.s5 + 1), to_u32(s.s2 + 1));
    let mut digits = Vec::new();
    let mut dec_exp = s.dec_exp;
    let q = b.quo_rem_by_10(&sv);
    let mut low = b < m;
    let mut high = tens <= b.add(&m);
    if q == 0 && !high {
        dec_exp -= 1;
    } else {
        digits.push(b'0' + Wrap::<u8>::wrap(q));
    }
    if !plain_form(dec_exp) {
        high = false;
        low = false;
    }
    while !low && !high {
        let q = b.quo_rem_by_10(&sv);
        m.mul_small(10);
        low = b < m;
        high = tens <= b.add(&m);
        digits.push(b'0' + Wrap::<u8>::wrap(q));
    }
    let low_digit_difference = if high && low {
        let mut twice = b.clone();
        twice.shl(1);
        match twice.cmp(&tens) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        }
    } else {
        0
    };
    let _ = s.n_fract_bits;
    Generated {
        digits,
        dec_exp,
        low,
        high,
        low_digit_difference,
    }
}

fn round(generated: Generated) -> Decimal {
    let Generated {
        digits,
        dec_exp,
        low,
        high,
        low_digit_difference,
    } = generated;
    let mut decimal = Decimal {
        digits,
        exponent: dec_exp + 1,
    };
    if high {
        let last_odd = decimal.digits.last().is_some_and(|d| (d - b'0') & 1 != 0);
        if !low || low_digit_difference > 0 || (low_digit_difference == 0 && last_odd) {
            decimal.round_up();
        }
    }
    decimal
}

fn format(negative: bool, decimal: &Decimal) -> String {
    let Decimal { digits, exponent } = decimal;
    let digits = std::str::from_utf8(digits).unwrap_or("0");
    let n = digits.len();
    let mut out = String::with_capacity(n + 8);
    if negative {
        out.push('-');
    }
    let exponent = *exponent;
    if exponent > 0 && exponent < 8 {
        let places = Wrap::<usize>::wrap(exponent);
        let (whole, fraction) = digits.split_at_checked(n.min(places)).unwrap_or((digits, ""));
        out.push_str(whole);
        if whole.len() < places {
            push_zeros(&mut out, places - whole.len());
            out.push_str(".0");
        } else {
            out.push('.');
            out.push_str(if fraction.is_empty() { "0" } else { fraction });
        }
    } else if exponent <= 0 && exponent > -3 {
        out.push_str("0.");
        push_zeros(&mut out, Wrap::<usize>::wrap(exponent.unsigned_abs()));
        out.push_str(digits);
    } else {
        let (first, rest) = digits.split_at_checked(1).unwrap_or((digits, ""));
        out.push_str(first);
        out.push('.');
        out.push_str(if rest.is_empty() { "0" } else { rest });
        out.push('E');
        if exponent <= 0 {
            out.push('-');
            out.push_str(&(-exponent + 1).to_string());
        } else {
            out.push_str(&(exponent - 1).to_string());
        }
    }
    out
}

fn push_zeros(out: &mut String, count: usize) {
    out.extend(std::iter::repeat_n('0', count));
}

#[cfg(test)]
mod tests {
    use super::JDK_LOG10_2;

    #[test]
    fn the_jdk_estimate_keeps_its_own_log10_2() {
        assert_eq!(JDK_LOG10_2.to_bits(), 0x3FD3_4413_509F_79FB);
    }
}
