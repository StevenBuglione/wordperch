//! Orders the JDK gives collections, for when a comparator is not a total order.
//!
//! Kotlin's comic page order compares a run of non-ASCII digits as a number but splits names only on ASCII ones, so
//! for some names it is not transitive. Then the result depends on the sort algorithm and on the order names went
//! in, so both are ported: [`tim_sort`] is `java.util.TimSort` (what `sortedWith` runs), and [`hash_map_order`] is
//! the order a `HashMap<String, _>` hands its keys back in (where `Comic.read` keeps its pages before sorting them).
//! For a total order neither matters: every stable sort agrees.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "a port of JVM arithmetic: Java's narrowing casts wrap and truncate exactly as `as` does"
)]

use std::cmp::Ordering;

/// `IllegalArgumentException("Comparison method violates its general contract!")`, which `TimSort` throws when it
/// notices.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Comparison method violates its general contract!")]
pub struct ContractViolation;

const MIN_MERGE: usize = 32;
const MIN_GALLOP: usize = 7;

/// `Arrays.sort(a, c)`: JDK 17's `TimSort`, step for step, so an inconsistent comparator gives the same order (or the
/// same refusal) as on the JVM.
pub fn tim_sort<T: Copy>(a: &mut [T], mut compare: impl FnMut(&T, &T) -> Ordering) -> Result<(), ContractViolation> {
    let n = a.len();
    if n < 2 {
        return Ok(());
    }
    if n < MIN_MERGE {
        let run = count_run_and_make_ascending(a, 0, n, &mut compare);
        binary_sort(a, 0, n, run, &mut compare);
        return Ok(());
    }
    let mut ts = TimSort {
        a,
        compare,
        min_gallop: MIN_GALLOP,
        tmp: Vec::new(),
        runs: Vec::new(),
    };
    let min_run = min_run_length(n);
    let (mut lo, mut remaining) = (0, n);
    while remaining != 0 {
        let mut run = count_run_and_make_ascending(ts.a, lo, n, &mut ts.compare);
        if run < min_run {
            let force = remaining.min(min_run);
            binary_sort(ts.a, lo, lo + force, lo + run, &mut ts.compare);
            run = force;
        }
        ts.runs.push((lo, run));
        ts.merge_collapse()?;
        lo += run;
        remaining -= run;
    }
    ts.merge_force_collapse()
}

fn less<T>(compare: &mut impl FnMut(&T, &T) -> Ordering, x: &T, y: &T) -> bool {
    compare(x, y) == Ordering::Less
}

fn binary_sort<T: Copy>(a: &mut [T], lo: usize, hi: usize, start: usize, compare: &mut impl FnMut(&T, &T) -> Ordering) {
    let start = if start == lo { start + 1 } else { start };
    for i in start..hi {
        let pivot = a[i];
        let (mut left, mut right) = (lo, i);
        while left < right {
            let mid = usize::midpoint(left, right);
            if less(compare, &pivot, &a[mid]) {
                right = mid;
            } else {
                left = mid + 1;
            }
        }
        a.copy_within(left..i, left + 1);
        a[left] = pivot;
    }
}

fn count_run_and_make_ascending<T>(
    a: &mut [T],
    lo: usize,
    hi: usize,
    compare: &mut impl FnMut(&T, &T) -> Ordering,
) -> usize {
    let mut run_hi = lo + 1;
    if run_hi == hi {
        return 1;
    }
    run_hi += 1;
    if less(compare, &a[run_hi - 1], &a[lo]) {
        while run_hi < hi && less(compare, &a[run_hi], &a[run_hi - 1]) {
            run_hi += 1;
        }
        a[lo..run_hi].reverse();
    } else {
        while run_hi < hi && !less(compare, &a[run_hi], &a[run_hi - 1]) {
            run_hi += 1;
        }
    }
    run_hi - lo
}

fn min_run_length(mut n: usize) -> usize {
    let mut r = 0;
    while n >= MIN_MERGE {
        r |= n & 1;
        n >>= 1;
    }
    n + r
}

/// `gallopLeft`: where `key` goes in the sorted `run`, before any equal element, searching out from `hint`.
fn gallop_left<T>(key: &T, run: &[T], hint: usize, compare: &mut impl FnMut(&T, &T) -> Ordering) -> usize {
    let len = run.len();
    let (mut last, mut ofs): (isize, isize) = (0, 1);
    let h = hint as isize;
    if compare(key, &run[hint]) == Ordering::Greater {
        let max = (len - hint) as isize;
        while ofs < max && compare(key, &run[(h + ofs) as usize]) == Ordering::Greater {
            last = ofs;
            ofs = (ofs << 1) + 1;
        }
        ofs = ofs.min(max);
        last += h;
        ofs += h;
    } else {
        let max = h + 1;
        while ofs < max && compare(key, &run[(h - ofs) as usize]) != Ordering::Greater {
            last = ofs;
            ofs = (ofs << 1) + 1;
        }
        ofs = ofs.min(max);
        (last, ofs) = (h - ofs, h - last);
    }
    last += 1;
    while last < ofs {
        let m = last + ((ofs - last) >> 1);
        if compare(key, &run[m as usize]) == Ordering::Greater {
            last = m + 1;
        } else {
            ofs = m;
        }
    }
    ofs as usize
}

/// `gallopRight`: where `key` goes in the sorted `run`, after any equal element, searching out from `hint`.
fn gallop_right<T>(key: &T, run: &[T], hint: usize, compare: &mut impl FnMut(&T, &T) -> Ordering) -> usize {
    let len = run.len();
    let (mut last, mut ofs): (isize, isize) = (0, 1);
    let h = hint as isize;
    if less(compare, key, &run[hint]) {
        let max = h + 1;
        while ofs < max && less(compare, key, &run[(h - ofs) as usize]) {
            last = ofs;
            ofs = (ofs << 1) + 1;
        }
        ofs = ofs.min(max);
        (last, ofs) = (h - ofs, h - last);
    } else {
        let max = (len - hint) as isize;
        while ofs < max && !less(compare, key, &run[(h + ofs) as usize]) {
            last = ofs;
            ofs = (ofs << 1) + 1;
        }
        ofs = ofs.min(max);
        last += h;
        ofs += h;
    }
    last += 1;
    while last < ofs {
        let m = last + ((ofs - last) >> 1);
        if less(compare, key, &run[m as usize]) {
            ofs = m;
        } else {
            last = m + 1;
        }
    }
    ofs as usize
}

struct TimSort<'a, T, C> {
    a: &'a mut [T],
    compare: C,
    min_gallop: usize,
    tmp: Vec<T>,
    /// Pending runs: where each starts and how long it is.
    runs: Vec<(usize, usize)>,
}

impl<T: Copy, C: FnMut(&T, &T) -> Ordering> TimSort<'_, T, C> {
    fn len(&self, i: usize) -> usize {
        self.runs[i].1
    }

    fn merge_collapse(&mut self) -> Result<(), ContractViolation> {
        while self.runs.len() > 1 {
            let mut n = self.runs.len() - 2;
            if (n > 0 && self.len(n - 1) <= self.len(n) + self.len(n + 1))
                || (n > 1 && self.len(n - 2) <= self.len(n) + self.len(n - 1))
            {
                if self.len(n - 1) < self.len(n + 1) {
                    n -= 1;
                }
            } else if self.len(n) > self.len(n + 1) {
                break;
            }
            self.merge_at(n)?;
        }
        Ok(())
    }

    fn merge_force_collapse(&mut self) -> Result<(), ContractViolation> {
        while self.runs.len() > 1 {
            let mut n = self.runs.len() - 2;
            if n > 0 && self.len(n - 1) < self.len(n + 1) {
                n -= 1;
            }
            self.merge_at(n)?;
        }
        Ok(())
    }

    fn merge_at(&mut self, i: usize) -> Result<(), ContractViolation> {
        let (mut base1, mut len1) = self.runs[i];
        let (base2, mut len2) = self.runs[i + 1];
        self.runs[i].1 = len1 + len2;
        self.runs.remove(i + 1);
        let key = self.a[base2];
        let k = gallop_right(&key, &self.a[base1..base1 + len1], 0, &mut self.compare);
        base1 += k;
        len1 -= k;
        if len1 == 0 {
            return Ok(());
        }
        let key = self.a[base1 + len1 - 1];
        len2 = gallop_left(&key, &self.a[base2..base2 + len2], len2 - 1, &mut self.compare);
        if len2 == 0 {
            return Ok(());
        }
        if len1 <= len2 {
            self.merge_lo(base1, len1, base2, len2)
        } else {
            self.merge_hi(base1, len1, base2, len2)
        }
    }

    /// Merges two adjacent runs, the first no longer than the second, from the low end.
    fn merge_lo(
        &mut self,
        base1: usize,
        mut len1: usize,
        base2: usize,
        mut len2: usize,
    ) -> Result<(), ContractViolation> {
        self.tmp.clear();
        self.tmp.extend_from_slice(&self.a[base1..base1 + len1]);
        let (mut c1, mut c2, mut dest) = (0, base2, base1);
        self.a[dest] = self.a[c2];
        (dest, c2, len2) = (dest + 1, c2 + 1, len2 - 1);
        if len2 == 0 {
            self.a[dest..dest + len1].copy_from_slice(&self.tmp[c1..c1 + len1]);
            return Ok(());
        }
        if len1 == 1 {
            self.a.copy_within(c2..c2 + len2, dest);
            self.a[dest + len2] = self.tmp[c1];
            return Ok(());
        }
        let mut min_gallop = self.min_gallop;
        'outer: loop {
            let (mut count1, mut count2) = (0usize, 0usize);
            loop {
                if less(&mut self.compare, &self.a[c2], &self.tmp[c1]) {
                    self.a[dest] = self.a[c2];
                    (dest, c2, count2, count1) = (dest + 1, c2 + 1, count2 + 1, 0);
                    len2 -= 1;
                    if len2 == 0 {
                        break 'outer;
                    }
                } else {
                    self.a[dest] = self.tmp[c1];
                    (dest, c1, count1, count2) = (dest + 1, c1 + 1, count1 + 1, 0);
                    len1 -= 1;
                    if len1 == 1 {
                        break 'outer;
                    }
                }
                if (count1 | count2) >= min_gallop {
                    break;
                }
            }
            loop {
                let key = self.a[c2];
                count1 = gallop_right(&key, &self.tmp[c1..c1 + len1], 0, &mut self.compare);
                if count1 != 0 {
                    self.a[dest..dest + count1].copy_from_slice(&self.tmp[c1..c1 + count1]);
                    (dest, c1, len1) = (dest + count1, c1 + count1, len1 - count1);
                    if len1 <= 1 {
                        break 'outer;
                    }
                }
                self.a[dest] = self.a[c2];
                (dest, c2, len2) = (dest + 1, c2 + 1, len2 - 1);
                if len2 == 0 {
                    break 'outer;
                }
                let key = self.tmp[c1];
                count2 = gallop_left(&key, &self.a[c2..c2 + len2], 0, &mut self.compare);
                if count2 != 0 {
                    self.a.copy_within(c2..c2 + count2, dest);
                    (dest, c2, len2) = (dest + count2, c2 + count2, len2 - count2);
                    if len2 == 0 {
                        break 'outer;
                    }
                }
                self.a[dest] = self.tmp[c1];
                (dest, c1, len1) = (dest + 1, c1 + 1, len1 - 1);
                if len1 == 1 {
                    break 'outer;
                }
                min_gallop = min_gallop.saturating_sub(1);
                if count1 < MIN_GALLOP && count2 < MIN_GALLOP {
                    break;
                }
            }
            min_gallop += 2;
        }
        self.min_gallop = min_gallop.max(1);
        match len1 {
            1 => {
                self.a.copy_within(c2..c2 + len2, dest);
                self.a[dest + len2] = self.tmp[c1];
            }
            0 => return Err(ContractViolation),
            _ => self.a[dest..dest + len1].copy_from_slice(&self.tmp[c1..c1 + len1]),
        }
        Ok(())
    }

    /// Merges two adjacent runs, the second no longer than the first, from the high end.
    fn merge_hi(
        &mut self,
        base1: usize,
        mut len1: usize,
        base2: usize,
        mut len2: usize,
    ) -> Result<(), ContractViolation> {
        self.tmp.clear();
        self.tmp.extend_from_slice(&self.a[base2..base2 + len2]);
        // Cursors and the destination count down and can pass below zero by one, as in Java: kept signed.
        let (mut c1, mut c2, mut dest) = (
            (base1 + len1) as isize - 1,
            len2 as isize - 1,
            (base2 + len2) as isize - 1,
        );
        let at = |i: isize| i as usize;
        self.a[at(dest)] = self.a[at(c1)];
        (dest, c1, len1) = (dest - 1, c1 - 1, len1 - 1);
        if len1 == 0 {
            self.hi_rest_of_second(dest, len2);
            return Ok(());
        }
        if len2 == 1 {
            self.hi_last_of_second(dest, c1, len1, c2);
            return Ok(());
        }
        let mut min_gallop = self.min_gallop;
        'outer: loop {
            let (mut count1, mut count2) = (0usize, 0usize);
            loop {
                if less(&mut self.compare, &self.tmp[at(c2)], &self.a[at(c1)]) {
                    self.a[at(dest)] = self.a[at(c1)];
                    (dest, c1, count1, count2) = (dest - 1, c1 - 1, count1 + 1, 0);
                    len1 -= 1;
                    if len1 == 0 {
                        break 'outer;
                    }
                } else {
                    self.a[at(dest)] = self.tmp[at(c2)];
                    (dest, c2, count2, count1) = (dest - 1, c2 - 1, count2 + 1, 0);
                    len2 -= 1;
                    if len2 == 1 {
                        break 'outer;
                    }
                }
                if (count1 | count2) >= min_gallop {
                    break;
                }
            }
            loop {
                let key = self.tmp[at(c2)];
                count1 = len1 - gallop_right(&key, &self.a[base1..base1 + len1], len1 - 1, &mut self.compare);
                if count1 != 0 {
                    (dest, c1, len1) = (dest - count1 as isize, c1 - count1 as isize, len1 - count1);
                    self.a.copy_within(at(c1 + 1)..at(c1 + 1) + count1, at(dest + 1));
                    if len1 == 0 {
                        break 'outer;
                    }
                }
                self.a[at(dest)] = self.tmp[at(c2)];
                (dest, c2, len2) = (dest - 1, c2 - 1, len2 - 1);
                if len2 == 1 {
                    break 'outer;
                }
                let key = self.a[at(c1)];
                count2 = len2 - gallop_left(&key, &self.tmp[..len2], len2 - 1, &mut self.compare);
                if count2 != 0 {
                    (dest, c2, len2) = (dest - count2 as isize, c2 - count2 as isize, len2 - count2);
                    let from = at(c2 + 1);
                    self.a[at(dest + 1)..at(dest + 1) + count2].copy_from_slice(&self.tmp[from..from + count2]);
                    if len2 <= 1 {
                        break 'outer;
                    }
                }
                self.a[at(dest)] = self.a[at(c1)];
                (dest, c1, len1) = (dest - 1, c1 - 1, len1 - 1);
                if len1 == 0 {
                    break 'outer;
                }
                min_gallop = min_gallop.saturating_sub(1);
                if count1 < MIN_GALLOP && count2 < MIN_GALLOP {
                    break;
                }
            }
            min_gallop += 2;
        }
        self.min_gallop = min_gallop.max(1);
        match len2 {
            1 => self.hi_last_of_second(dest, c1, len1, c2),
            0 => return Err(ContractViolation),
            _ => self.hi_rest_of_second(dest, len2),
        }
        Ok(())
    }

    /// `mergeHi`'s ending when one element of the second run is left: the first run's rest moves up past it.
    fn hi_last_of_second(&mut self, dest: isize, c1: isize, len1: usize, c2: isize) {
        let (dest, c1) = (dest - len1 as isize, c1 - len1 as isize);
        self.a
            .copy_within((c1 + 1) as usize..(c1 + 1) as usize + len1, (dest + 1) as usize);
        self.a[dest as usize] = self.tmp[c2 as usize];
    }

    /// `mergeHi`'s ending when the first run is used up: the second run's rest goes below `dest`.
    fn hi_rest_of_second(&mut self, dest: isize, len2: usize) {
        let to = (dest - (len2 as isize - 1)) as usize;
        self.a[to..to + len2].copy_from_slice(&self.tmp[..len2]);
    }
}

/// `String.hashCode`.
pub fn string_hash(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
}

/// The order a `HashMap<String, _>` (default capacity and load factor) iterates its keys after `keys` were put in
/// that order, a repeated key keeping its first place.
///
/// Buckets come in index order and keep insertion order inside, across every resize, including the resize that
/// nine keys in one bucket force while the table is under 64. A bucket that large in a bigger table becomes a tree
/// whose order differs; that takes nine names whose hashes collide in their low bits and is not modelled.
pub fn hash_map_order(keys: &[&str]) -> Vec<usize> {
    let mut capacity = 16usize;
    let mut first: Vec<(usize, u32)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (i, key) in keys.iter().enumerate() {
        if !seen.insert(*key) {
            continue;
        }
        let h = string_hash(key) as u32;
        let spread = h ^ (h >> 16);
        let bin = first
            .iter()
            .filter(|(_, other)| (other ^ spread) as usize & (capacity - 1) == 0)
            .count();
        first.push((i, spread));
        if bin >= 8 && capacity < 64 {
            capacity *= 2;
        }
        if first.len() > capacity * 3 / 4 {
            capacity *= 2;
        }
    }
    let mut order: Vec<(usize, usize)> = first
        .iter()
        .map(|&(i, spread)| (spread as usize & (capacity - 1), i))
        .collect();
    order.sort_unstable();
    order.into_iter().map(|(_, i)| i).collect()
}
