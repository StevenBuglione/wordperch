#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "the format's integer arithmetic: its narrowing casts wrap and truncate exactly as `as` does"
)]

use std::cmp::Ordering;

use crate::java::chars::{compare_to_ignore_case, is_digit_unit};
use crate::java::collections::{ContractViolation, tim_sort};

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

#[expect(clippy::many_single_char_names, reason = "the names of the order's definition")]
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

pub fn sort_pages(names: &[&str]) -> Result<Vec<usize>, ContractViolation> {
    let mut order: Vec<usize> = (0..names.len()).collect();
    tim_sort(&mut order, |&a, &b| natural_order(names[a], names[b]))?;
    Ok(order)
}
