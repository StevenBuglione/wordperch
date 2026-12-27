use std::cmp::Ordering;

use crate::java::chars::{compare_to_ignore_case, is_digit_unit};
use crate::java::collections::{ContractViolation, tim_sort};

fn runs(units: &[u16]) -> Vec<&[u16]> {
    let ascii_digit = |u: u16| (u16::from(b'0')..=u16::from(b'9')).contains(&u);
    units
        .chunk_by(|&left, &right| ascii_digit(left) == ascii_digit(right))
        .collect()
}

fn trim_zeros(run: &[u16]) -> &[u16] {
    let zeros = run.iter().take_while(|&&u| u == u16::from(b'0')).count();
    if zeros == run.len() {
        run.last_chunk::<1>().map_or(run, <[u16; 1]>::as_slice)
    } else {
        run.get(zeros..).unwrap_or(run)
    }
}

fn sign(value: i64) -> Ordering {
    value.cmp(&0)
}

pub fn natural_order(left: &str, right: &str) -> Ordering {
    let left: Vec<u16> = left.encode_utf16().collect();
    let right: Vec<u16> = right.encode_utf16().collect();
    let (left_runs, right_runs) = (runs(&left), runs(&right));
    for (left_run, right_run) in left_runs.iter().zip(&right_runs) {
        let both_digits = matches!(
            (left_run.first(), right_run.first()),
            (Some(&l), Some(&r)) if is_digit_unit(l) && is_digit_unit(r)
        );
        let order = if both_digits {
            let (left_number, right_number) = (trim_zeros(left_run), trim_zeros(right_run));
            if left_number.len() == right_number.len() {
                left_number.cmp(right_number).then(left_run.len().cmp(&right_run.len()))
            } else {
                left_number.len().cmp(&right_number.len())
            }
        } else {
            sign(i64::from(compare_to_ignore_case(left_run, right_run))).then_with(|| left_run.cmp(right_run))
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    left_runs.len().cmp(&right_runs.len())
}

pub fn by_number(left: Option<f64>, right: Option<f64>) -> Ordering {
    match (left, right) {
        (Some(left), Some(right)) => left.total_cmp(&right),
        (left, right) => left.is_none().cmp(&right.is_none()),
    }
}

pub fn sort_pages(names: &[&str]) -> Result<Vec<usize>, ContractViolation> {
    let mut order: Vec<usize> = (0..names.len()).collect();
    tim_sort(&mut order, |&a, &b| {
        natural_order(
            names.get(a).copied().unwrap_or_default(),
            names.get(b).copied().unwrap_or_default(),
        )
    })?;
    Ok(order)
}
