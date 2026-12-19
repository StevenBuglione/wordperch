use std::cmp::Ordering;

use wordperch_core::numeric::Wrap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Comparison method violates its general contract!")]
pub struct ContractViolation;

const MIN_MERGE: usize = 32;
const MIN_GALLOP: usize = 7;

fn at<T>(slice: &[T], i: usize) -> Result<&T, ContractViolation> {
    slice.get(i).ok_or(ContractViolation)
}

fn index(i: isize) -> Result<usize, ContractViolation> {
    usize::try_from(i).map_err(|_| ContractViolation)
}

fn at_signed<T>(slice: &[T], i: isize) -> Result<&T, ContractViolation> {
    at(slice, index(i)?)
}

fn signed(i: usize) -> isize {
    i.wrap()
}

fn put<T>(slice: &mut [T], i: usize, value: T) -> Result<(), ContractViolation> {
    *slice.get_mut(i).ok_or(ContractViolation)? = value;
    Ok(())
}

fn part<T>(slice: &[T], start: usize, len: usize) -> Result<&[T], ContractViolation> {
    slice.get(start..start + len).ok_or(ContractViolation)
}

fn part_mut<T>(slice: &mut [T], start: usize, len: usize) -> Result<&mut [T], ContractViolation> {
    slice.get_mut(start..start + len).ok_or(ContractViolation)
}

pub fn tim_sort<T: Copy>(a: &mut [T], mut compare: impl FnMut(&T, &T) -> Ordering) -> Result<(), ContractViolation> {
    let n = a.len();
    if n < 2 {
        return Ok(());
    }
    if n < MIN_MERGE {
        let run = count_run_and_make_ascending(a, 0, n, &mut compare)?;
        binary_sort(a, 0, n, run, &mut compare)?;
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
        let mut run = count_run_and_make_ascending(ts.a, lo, n, &mut ts.compare)?;
        if run < min_run {
            let force = remaining.min(min_run);
            binary_sort(ts.a, lo, lo + force, lo + run, &mut ts.compare)?;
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

fn binary_sort<T: Copy>(
    a: &mut [T],
    lo: usize,
    hi: usize,
    start: usize,
    compare: &mut impl FnMut(&T, &T) -> Ordering,
) -> Result<(), ContractViolation> {
    let start = if start == lo { start + 1 } else { start };
    for i in start..hi {
        let pivot = *at(a, i)?;
        let (mut left, mut right) = (lo, i);
        while left < right {
            let mid = usize::midpoint(left, right);
            if less(compare, &pivot, at(a, mid)?) {
                right = mid;
            } else {
                left = mid + 1;
            }
        }
        a.copy_within(left..i, left + 1);
        put(a, left, pivot)?;
    }
    Ok(())
}

fn count_run_and_make_ascending<T>(
    a: &mut [T],
    lo: usize,
    hi: usize,
    compare: &mut impl FnMut(&T, &T) -> Ordering,
) -> Result<usize, ContractViolation> {
    let mut run_hi = lo + 1;
    if run_hi == hi {
        return Ok(1);
    }
    run_hi += 1;
    if less(compare, at(a, run_hi - 1)?, at(a, lo)?) {
        while run_hi < hi && less(compare, at(a, run_hi)?, at(a, run_hi - 1)?) {
            run_hi += 1;
        }
        a.get_mut(lo..run_hi).ok_or(ContractViolation)?.reverse();
    } else {
        while run_hi < hi && !less(compare, at(a, run_hi)?, at(a, run_hi - 1)?) {
            run_hi += 1;
        }
    }
    Ok(run_hi - lo)
}

fn min_run_length(mut n: usize) -> usize {
    let mut r = 0;
    while n >= MIN_MERGE {
        r |= n & 1;
        n >>= 1;
    }
    n + r
}

fn gallop_left<T>(
    key: &T,
    run: &[T],
    hint: usize,
    compare: &mut impl FnMut(&T, &T) -> Ordering,
) -> Result<usize, ContractViolation> {
    let len = run.len();
    let (mut last, mut ofs): (isize, isize) = (0, 1);
    let h = signed(hint);
    if compare(key, at(run, hint)?) == Ordering::Greater {
        let max = signed(len - hint);
        while ofs < max && compare(key, at_signed(run, h + ofs)?) == Ordering::Greater {
            last = ofs;
            ofs = (ofs << 1) + 1;
        }
        ofs = ofs.min(max);
        last += h;
        ofs += h;
    } else {
        let max = h + 1;
        while ofs < max && compare(key, at_signed(run, h - ofs)?) != Ordering::Greater {
            last = ofs;
            ofs = (ofs << 1) + 1;
        }
        ofs = ofs.min(max);
        (last, ofs) = (h - ofs, h - last);
    }
    last += 1;
    while last < ofs {
        let m = last + ((ofs - last) >> 1);
        if compare(key, at_signed(run, m)?) == Ordering::Greater {
            last = m + 1;
        } else {
            ofs = m;
        }
    }
    Ok(ofs.wrap())
}

fn gallop_right<T>(
    key: &T,
    run: &[T],
    hint: usize,
    compare: &mut impl FnMut(&T, &T) -> Ordering,
) -> Result<usize, ContractViolation> {
    let len = run.len();
    let (mut last, mut ofs): (isize, isize) = (0, 1);
    let h = signed(hint);
    if less(compare, key, at(run, hint)?) {
        let max = h + 1;
        while ofs < max && less(compare, key, at_signed(run, h - ofs)?) {
            last = ofs;
            ofs = (ofs << 1) + 1;
        }
        ofs = ofs.min(max);
        (last, ofs) = (h - ofs, h - last);
    } else {
        let max = signed(len - hint);
        while ofs < max && !less(compare, key, at_signed(run, h + ofs)?) {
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
        if less(compare, key, at_signed(run, m)?) {
            ofs = m;
        } else {
            last = m + 1;
        }
    }
    Ok(ofs.wrap())
}

struct TimSort<'a, T, C> {
    a: &'a mut [T],
    compare: C,
    min_gallop: usize,
    tmp: Vec<T>,
    runs: Vec<(usize, usize)>,
}

struct Lo {
    c1: usize,
    c2: usize,
    dest: usize,
    len1: usize,
    len2: usize,
}

struct Hi {
    c1: isize,
    c2: isize,
    dest: isize,
    len1: usize,
    len2: usize,
}

impl<T: Copy, C: FnMut(&T, &T) -> Ordering> TimSort<'_, T, C> {
    fn len(&self, i: usize) -> Result<usize, ContractViolation> {
        Ok(at(&self.runs, i)?.1)
    }

    fn move_within(&mut self, from: usize, to: usize) -> Result<(), ContractViolation> {
        let value = *at(self.a, from)?;
        put(self.a, to, value)
    }

    fn move_from_tmp(&mut self, from: usize, to: usize) -> Result<(), ContractViolation> {
        put(self.a, to, *at(&self.tmp, from)?)
    }

    fn copy_from_tmp(&mut self, from: usize, to: usize, len: usize) -> Result<(), ContractViolation> {
        part_mut(self.a, to, len)?.copy_from_slice(part(&self.tmp, from, len)?);
        Ok(())
    }

    fn merge_collapse(&mut self) -> Result<(), ContractViolation> {
        while self.runs.len() > 1 {
            let mut n = self.runs.len() - 2;
            let collapse = (n > 0 && self.len(n - 1)? <= self.len(n)? + self.len(n + 1)?)
                || (n > 1 && self.len(n - 2)? <= self.len(n)? + self.len(n - 1)?);
            if collapse && self.len(n - 1)? < self.len(n + 1)? {
                n -= 1;
            } else if !collapse && self.len(n)? > self.len(n + 1)? {
                break;
            }
            self.merge_at(n)?;
        }
        Ok(())
    }

    fn merge_force_collapse(&mut self) -> Result<(), ContractViolation> {
        while self.runs.len() > 1 {
            let mut n = self.runs.len() - 2;
            if n > 0 && self.len(n - 1)? < self.len(n + 1)? {
                n -= 1;
            }
            self.merge_at(n)?;
        }
        Ok(())
    }

    fn merge_at(&mut self, i: usize) -> Result<(), ContractViolation> {
        let (mut base1, mut len1) = *at(&self.runs, i)?;
        let (base2, mut len2) = *at(&self.runs, i + 1)?;
        self.runs.get_mut(i).ok_or(ContractViolation)?.1 = len1 + len2;
        self.runs.remove(i + 1);
        let key = *at(self.a, base2)?;
        let k = gallop_right(&key, part(self.a, base1, len1)?, 0, &mut self.compare)?;
        base1 += k;
        len1 -= k;
        if len1 == 0 {
            return Ok(());
        }
        let key = *at(self.a, base1 + len1 - 1)?;
        len2 = gallop_left(&key, part(self.a, base2, len2)?, len2 - 1, &mut self.compare)?;
        if len2 == 0 {
            return Ok(());
        }
        if len1 <= len2 {
            self.merge_lo(base1, len1, base2, len2)
        } else {
            self.merge_hi(base1, len1, base2, len2)
        }
    }

    fn merge_lo(&mut self, base1: usize, len1: usize, base2: usize, len2: usize) -> Result<(), ContractViolation> {
        self.tmp.clear();
        self.tmp.extend_from_slice(part(self.a, base1, len1)?);
        let mut m = Lo {
            c1: 0,
            c2: base2,
            dest: base1,
            len1,
            len2,
        };
        self.move_within(m.c2, m.dest)?;
        (m.dest, m.c2, m.len2) = (m.dest + 1, m.c2 + 1, m.len2 - 1);
        if m.len2 == 0 {
            return self.copy_from_tmp(m.c1, m.dest, m.len1);
        }
        if m.len1 == 1 {
            self.a.copy_within(m.c2..m.c2 + m.len2, m.dest);
            return self.move_from_tmp(m.c1, m.dest + m.len2);
        }
        let mut min_gallop = self.min_gallop;
        loop {
            if self.lo_one_at_a_time(&mut m, min_gallop)? || self.lo_gallop(&mut m, &mut min_gallop)? {
                break;
            }
            min_gallop += 2;
        }
        self.min_gallop = min_gallop.max(1);
        match m.len1 {
            1 => {
                self.a.copy_within(m.c2..m.c2 + m.len2, m.dest);
                self.move_from_tmp(m.c1, m.dest + m.len2)
            }
            0 => Err(ContractViolation),
            _ => self.copy_from_tmp(m.c1, m.dest, m.len1),
        }
    }

    fn lo_one_at_a_time(&mut self, m: &mut Lo, min_gallop: usize) -> Result<bool, ContractViolation> {
        let (mut count1, mut count2) = (0usize, 0usize);
        loop {
            let second_first = less(&mut self.compare, at(self.a, m.c2)?, at(&self.tmp, m.c1)?);
            if second_first {
                self.move_within(m.c2, m.dest)?;
                (m.dest, m.c2, count2, count1) = (m.dest + 1, m.c2 + 1, count2 + 1, 0);
                m.len2 -= 1;
            } else {
                self.move_from_tmp(m.c1, m.dest)?;
                (m.dest, m.c1, count1, count2) = (m.dest + 1, m.c1 + 1, count1 + 1, 0);
                m.len1 -= 1;
            }
            if (second_first && m.len2 == 0) || (!second_first && m.len1 == 1) {
                return Ok(true);
            }
            if (count1 | count2) >= min_gallop {
                return Ok(false);
            }
        }
    }

    fn lo_gallop(&mut self, m: &mut Lo, min_gallop: &mut usize) -> Result<bool, ContractViolation> {
        loop {
            let key = *at(self.a, m.c2)?;
            let count1 = gallop_right(&key, part(&self.tmp, m.c1, m.len1)?, 0, &mut self.compare)?;
            if count1 != 0 {
                self.copy_from_tmp(m.c1, m.dest, count1)?;
                (m.dest, m.c1, m.len1) = (m.dest + count1, m.c1 + count1, m.len1 - count1);
            }
            if count1 != 0 && m.len1 <= 1 {
                return Ok(true);
            }
            self.move_within(m.c2, m.dest)?;
            (m.dest, m.c2, m.len2) = (m.dest + 1, m.c2 + 1, m.len2 - 1);
            if m.len2 == 0 {
                return Ok(true);
            }
            let key = *at(&self.tmp, m.c1)?;
            let count2 = gallop_left(&key, part(self.a, m.c2, m.len2)?, 0, &mut self.compare)?;
            if count2 != 0 {
                self.a.copy_within(m.c2..m.c2 + count2, m.dest);
                (m.dest, m.c2, m.len2) = (m.dest + count2, m.c2 + count2, m.len2 - count2);
            }
            if count2 != 0 && m.len2 == 0 {
                return Ok(true);
            }
            self.move_from_tmp(m.c1, m.dest)?;
            (m.dest, m.c1, m.len1) = (m.dest + 1, m.c1 + 1, m.len1 - 1);
            if m.len1 == 1 {
                return Ok(true);
            }
            *min_gallop = min_gallop.saturating_sub(1);
            if count1 < MIN_GALLOP && count2 < MIN_GALLOP {
                return Ok(false);
            }
        }
    }

    fn merge_hi(&mut self, base1: usize, len1: usize, base2: usize, len2: usize) -> Result<(), ContractViolation> {
        self.tmp.clear();
        self.tmp.extend_from_slice(part(self.a, base2, len2)?);
        let mut m = Hi {
            c1: signed(base1 + len1) - 1,
            c2: signed(len2) - 1,
            dest: signed(base2 + len2) - 1,
            len1,
            len2,
        };
        self.move_within(index(m.c1)?, index(m.dest)?)?;
        (m.dest, m.c1, m.len1) = (m.dest - 1, m.c1 - 1, m.len1 - 1);
        if m.len1 == 0 {
            return self.hi_rest_of_second(m.dest, m.len2);
        }
        if m.len2 == 1 {
            return self.hi_last_of_second(&m);
        }
        let mut min_gallop = self.min_gallop;
        loop {
            if self.hi_one_at_a_time(&mut m, min_gallop)? || self.hi_gallop(&mut m, base1, &mut min_gallop)? {
                break;
            }
            min_gallop += 2;
        }
        self.min_gallop = min_gallop.max(1);
        match m.len2 {
            1 => self.hi_last_of_second(&m),
            0 => Err(ContractViolation),
            _ => self.hi_rest_of_second(m.dest, m.len2),
        }
    }

    fn hi_one_at_a_time(&mut self, m: &mut Hi, min_gallop: usize) -> Result<bool, ContractViolation> {
        let (mut count1, mut count2) = (0usize, 0usize);
        loop {
            let first_last = less(&mut self.compare, at_signed(&self.tmp, m.c2)?, at_signed(self.a, m.c1)?);
            if first_last {
                self.move_within(index(m.c1)?, index(m.dest)?)?;
                (m.dest, m.c1, count1, count2) = (m.dest - 1, m.c1 - 1, count1 + 1, 0);
                m.len1 -= 1;
            } else {
                self.move_from_tmp(index(m.c2)?, index(m.dest)?)?;
                (m.dest, m.c2, count2, count1) = (m.dest - 1, m.c2 - 1, count2 + 1, 0);
                m.len2 -= 1;
            }
            if (first_last && m.len1 == 0) || (!first_last && m.len2 == 1) {
                return Ok(true);
            }
            if (count1 | count2) >= min_gallop {
                return Ok(false);
            }
        }
    }

    fn hi_gallop(&mut self, m: &mut Hi, base1: usize, min_gallop: &mut usize) -> Result<bool, ContractViolation> {
        loop {
            let key = *at_signed(&self.tmp, m.c2)?;
            let count1 = m.len1 - gallop_right(&key, part(self.a, base1, m.len1)?, m.len1 - 1, &mut self.compare)?;
            if count1 != 0 {
                (m.dest, m.c1, m.len1) = (m.dest - signed(count1), m.c1 - signed(count1), m.len1 - count1);
                let from = index(m.c1 + 1)?;
                self.a.copy_within(from..from + count1, index(m.dest + 1)?);
            }
            if count1 != 0 && m.len1 == 0 {
                return Ok(true);
            }
            self.move_from_tmp(index(m.c2)?, index(m.dest)?)?;
            (m.dest, m.c2, m.len2) = (m.dest - 1, m.c2 - 1, m.len2 - 1);
            if m.len2 == 1 {
                return Ok(true);
            }
            let key = *at_signed(self.a, m.c1)?;
            let first = self.tmp.get(..m.len2).ok_or(ContractViolation)?;
            let count2 = m.len2 - gallop_left(&key, first, m.len2 - 1, &mut self.compare)?;
            if count2 != 0 {
                (m.dest, m.c2, m.len2) = (m.dest - signed(count2), m.c2 - signed(count2), m.len2 - count2);
                self.copy_from_tmp(index(m.c2 + 1)?, index(m.dest + 1)?, count2)?;
            }
            if count2 != 0 && m.len2 <= 1 {
                return Ok(true);
            }
            self.move_within(index(m.c1)?, index(m.dest)?)?;
            (m.dest, m.c1, m.len1) = (m.dest - 1, m.c1 - 1, m.len1 - 1);
            if m.len1 == 0 {
                return Ok(true);
            }
            *min_gallop = min_gallop.saturating_sub(1);
            if count1 < MIN_GALLOP && count2 < MIN_GALLOP {
                return Ok(false);
            }
        }
    }

    fn hi_last_of_second(&mut self, m: &Hi) -> Result<(), ContractViolation> {
        let (dest, c1) = (m.dest - signed(m.len1), m.c1 - signed(m.len1));
        let from = index(c1 + 1)?;
        self.a.copy_within(from..from + m.len1, index(dest + 1)?);
        self.move_from_tmp(index(m.c2)?, index(dest)?)
    }

    fn hi_rest_of_second(&mut self, dest: isize, len2: usize) -> Result<(), ContractViolation> {
        let to = index(dest - (signed(len2) - 1))?;
        self.copy_from_tmp(0, to, len2)
    }
}

pub fn string_hash(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
}

pub fn hash_map_order(keys: &[&str]) -> Vec<usize> {
    let mut capacity = 16usize;
    let mut first: Vec<(usize, u32)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (i, key) in keys.iter().enumerate() {
        if !seen.insert(*key) {
            continue;
        }
        let h = string_hash(key).cast_unsigned();
        let spread = h ^ (h >> 16);
        let mask = bucket_mask(capacity);
        let bin = first.iter().filter(|(_, other)| (other ^ spread) & mask == 0).count();
        first.push((i, spread));
        if bin >= 8 && capacity < 64 {
            capacity *= 2;
        }
        if first.len() > capacity * 3 / 4 {
            capacity *= 2;
        }
    }
    let mask = bucket_mask(capacity);
    let mut order: Vec<(u32, usize)> = first.iter().map(|&(i, spread)| (spread & mask, i)).collect();
    order.sort_unstable();
    order.into_iter().map(|(_, i)| i).collect()
}

fn bucket_mask(capacity: usize) -> u32 {
    u32::try_from(capacity - 1).unwrap_or(u32::MAX)
}
