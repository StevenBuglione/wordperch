//! `Float.toString` and `Double.toString` exactly as JDK 17 writes them (`jdk.internal.math.FloatingDecimal`).
//!
//! kotlinx.serialization writes a `Float` or `Double` with `toString()`, so the PDF and comic layouts and a page's
//! words are only byte-identical when these digits are. JDK 17 does not always pick the shortest digits that read
//! back (JDK-4511638, fixed in JDK 19): it stops on a symmetric half-unit test, can round a digit up to a trailing
//! zero (`2.0E-3` is `0.0020`), and keeps two digits in the `E` form. This is a port of that algorithm, branch for
//! branch, including the 32- and 64-bit fast paths whose wrapping arithmetic it relies on.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "a port of JVM arithmetic: Java's narrowing casts wrap and truncate exactly as `as` does"
)]

use super::bignum::Big;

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

const fn pow5_i64(n: usize) -> i64 {
    let mut value = 1i64;
    let mut i = 0;
    while i < n {
        value *= 5;
        i += 1;
    }
    value
}

const LONG_5_POW: [i64; 27] = {
    let mut table = [0i64; 27];
    let mut i = 0;
    while i < 27 {
        table[i] = pow5_i64(i);
        i += 1;
    }
    table
};

/// Java's `Float.toString` on JDK 17.
pub fn float_to_string(value: f32) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let bits = value.to_bits();
    let negative = bits >> 31 != 0;
    let mut fract = i64::from(bits & 0x007F_FFFF);
    let mut bin_exp = ((bits >> 23) & 0xFF) as i32;
    let significant;
    if bin_exp == 0 {
        if fract == 0 {
            return if negative { "-0.0" } else { "0.0" }.into();
        }
        let leading = (fract as u32).leading_zeros() as i32;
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

/// Java's `Double.toString` on JDK 17.
pub fn double_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let bits = value.to_bits();
    let negative = bits >> 63 != 0;
    let mut fract = (bits & ((1 << 52) - 1)) as i64;
    let mut bin_exp = ((bits >> 52) & 0x7FF) as i32;
    let significant;
    if bin_exp == 0 {
        if fract == 0 {
            return if negative { "-0.0" } else { "0.0" }.into();
        }
        let leading = fract.leading_zeros() as i32;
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

/// Decimal digits (ASCII) and the exponent: the value is `0.d₁d₂… × 10^exponent`.
struct Decimal {
    digits: Vec<u8>,
    exponent: i32,
}

impl Decimal {
    fn round_up(&mut self) {
        let mut i = self.digits.len() - 1;
        let mut q = self.digits[i];
        if q == b'9' {
            while q == b'9' && i > 0 {
                self.digits[i] = b'0';
                i -= 1;
                q = self.digits[i];
            }
            if q == b'9' {
                self.exponent += 1;
                self.digits[0] = b'1';
                return;
            }
        }
        self.digits[i] = q + 1;
    }
}

fn insignificant_digits_for_pow2(p2: i32) -> i32 {
    if p2 > 1 && p2 < 64 {
        INSIGNIFICANT_DIGITS[p2 as usize]
    } else {
        0
    }
}

fn n5bits(p5: i32) -> i32 {
    if p5 < 27 { N_5_BITS[p5 as usize] } else { p5 * 3 }
}

fn estimate_dec_exp(fract_bits: i64, bin_exp: i32) -> i32 {
    let d2 = f64::from_bits((1023u64 << 52) | (fract_bits as u64 & ((1 << 52) - 1)));
    // Java's literal, which is a different double from `LOG10_2`.
    #[allow(clippy::approx_constant, reason = "the JDK's own constant, digit for digit")]
    let d = (d2 - 1.5) * 0.289_529_654 + 0.176_091_259 + f64::from(bin_exp) * 0.301_029_995_663_981;
    d.floor() as i32
}

/// An integer value: its digits with trailing zeros dropped, after rounding off digits the binary value can't hold.
fn develop_long_digits(mut lvalue: i64, insignificant: i32) -> Decimal {
    let mut exponent = 0;
    if insignificant != 0 {
        let pow10 = LONG_5_POW[insignificant as usize] << insignificant;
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
        reversed.push(b'0' + c as u8);
        exponent += 1;
        c = lvalue % 10;
        lvalue /= 10;
    }
    reversed.push(b'0' + c as u8);
    reversed.reverse();
    Decimal {
        digits: reversed,
        exponent: exponent + 1,
    }
}

/// The scaled numbers of `dtoa`'s hard case: value `B/S × 10^dec_exp`, half a unit in the last place `M`.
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

/// The digit generation's outcome before rounding: digits, whether it stopped low and/or high, and how the
/// remainder compares with half of the next digit's step.
struct Generated {
    digits: Vec<u8>,
    dec_exp: i32,
    low: bool,
    high: bool,
    low_digit_difference: i64,
}

fn dtoa(bin_exp: i32, fract_bits: i64, significant: i32) -> Decimal {
    let tail_zeros = fract_bits.trailing_zeros() as i32;
    let n_fract_bits = EXP_SHIFT + 1 - tail_zeros;
    let n_tiny_bits = (n_fract_bits - bin_exp - 1).max(0);
    if (MIN_SMALL_BIN_EXP..=MAX_SMALL_BIN_EXP).contains(&bin_exp)
        && n_tiny_bits < 27
        && n_fract_bits + N_5_BITS[n_tiny_bits as usize] < 64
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
            ((fract_bits as u64) >> (EXP_SHIFT - bin_exp)) as i64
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
    let fract = ((fract_bits as u64) >> tail_zeros) as i64;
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

/// Whether to keep generating after the first digit: the `E` form always gets at least two.
fn plain_form(dec_exp: i32) -> bool {
    (-3..8).contains(&dec_exp)
}

fn generate_i32(s: &Scaled) -> Generated {
    let pow5 = |n: i32| LONG_5_POW[n as usize] as i32;
    let mut b = (s.fract as i32).wrapping_mul(pow5(s.b5)).wrapping_shl(s.b2 as u32);
    let sv = pow5(s.s5).wrapping_shl(s.s2 as u32);
    let mut m = pow5(s.m5).wrapping_shl(s.m2 as u32);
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
        digits.push(b'0' + q as u8);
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
        digits.push(b'0' + q as u8);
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
        .wrapping_mul(LONG_5_POW[s.b5 as usize])
        .wrapping_shl(s.b2 as u32);
    let sv = LONG_5_POW[s.s5 as usize].wrapping_shl(s.s2 as u32);
    let mut m = LONG_5_POW[s.m5 as usize].wrapping_shl(s.m2 as u32);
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
        digits.push(b'0' + q as u8);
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
        digits.push(b'0' + q as u8);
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
    let mut b = Big::mul_pow52(s.fract as u64, to_u32(s.b5), to_u32(s.b2));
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
        digits.push(b'0' + q as u8);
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
        digits.push(b'0' + q as u8);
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

/// `BinaryToASCIIBuffer.getChars`: plain from 10⁻³ to below 10⁷, else `d.dddE±n`, always with a fraction digit.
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
        let whole = n.min(exponent as usize);
        out.push_str(&digits[..whole]);
        if whole < exponent as usize {
            out.push_str(&"0".repeat(exponent as usize - whole));
            out.push_str(".0");
        } else {
            out.push('.');
            out.push_str(if whole < n { &digits[whole..] } else { "0" });
        }
    } else if exponent <= 0 && exponent > -3 {
        out.push_str("0.");
        out.push_str(&"0".repeat(exponent.unsigned_abs() as usize));
        out.push_str(digits);
    } else {
        out.push_str(&digits[..1]);
        out.push('.');
        out.push_str(if n > 1 { &digits[1..] } else { "0" });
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
