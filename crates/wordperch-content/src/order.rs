//! The order of a comic's pages: Kotlin's `Comic.naturalOrder`, and the sort Kotlin runs it in.
//!
//! `Comic.read` puts the readable pages in a `HashMap` and sorts its keys ([`crate::java::collections::hash_map_order`]
//! then [`sort_pages`]); `Comic.render` sorts every page name in archive order, readable or not. The two can
//! disagree on which picture page `n` is when a picture can't be read; the comic slice decides what to keep.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "a port of JVM arithmetic: Java's narrowing casts wrap and truncate exactly as `as` does"
)]

use std::cmp::Ordering;

use crate::java::chars::{compare_to_ignore_case, is_digit_unit};
use crate::java::collections::{ContractViolation, tim_sort};

/// Runs of ASCII digits and of everything else (`Regex("\\d+|\\D+")`: Java's `\d` is ASCII only).
fn runs(units: &[u16]) -> Vec<&[u16]> {
    let ascii_digit = |u: u16| (u16::from(b'0')..=u16::from(b'9')).contains(&u);
    let mut out = Vec::new();
    let mut start = 0;
    for i in 1..=units.len() {
        if i == units.len() || ascii_digit(units[i]) != ascii_digit(units[start]) {
            if start < units.len() {
                out.push(&units[start..i]);
            }
            start = i;
        }
    }
    out
}

fn trim_zeros(run: &[u16]) -> &[u16] {
    let zeros = run.iter().take_while(|&&u| u == u16::from(b'0')).count();
    if zeros == run.len() {
        &run[run.len() - 1..]
    } else {
        &run[zeros..]
    }
}

fn sign(value: i64) -> Ordering {
    value.cmp(&0)
}

/// `page2` before `page10`: a run of digits against a run of digits compares as a number (then by its leading
/// zeros), anything else without case, then with it. Kotlin's `Char.isDigit` decides what is a number, so a run
/// that starts with a digit of another script counts as one, while Java's `\d` only splits on ASCII digits.
#[allow(clippy::many_single_char_names, reason = "the names `Comic.naturalOrder` uses")]
pub fn natural_order(a: &str, b: &str) -> Ordering {
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    let (x, y) = (runs(&a), runs(&b));
    for (p, q) in x.iter().zip(&y) {
        let c = if is_digit_unit(p[0]) && is_digit_unit(q[0]) {
            let (n, m) = (trim_zeros(p), trim_zeros(q));
            if n.len() == m.len() {
                n.cmp(m).then(p.len().cmp(&q.len()))
            } else {
                n.len().cmp(&m.len())
            }
        } else {
            sign(i64::from(compare_to_ignore_case(p, q))).then_with(|| p.cmp(q))
        };
        if c != Ordering::Equal {
            return c;
        }
    }
    x.len().cmp(&y.len())
}

/// `names.sortedWith(naturalOrder)`: the indices of `names` in page order, sorted by JDK 17's `TimSort` so that names
/// the order is inconsistent for land where Kotlin put them, or refused where Kotlin's sort threw.
pub fn sort_pages(names: &[&str]) -> Result<Vec<usize>, ContractViolation> {
    let mut order: Vec<usize> = (0..names.len()).collect();
    tim_sort(&mut order, |&a, &b| natural_order(names[a], names[b]))?;
    Ok(order)
}
