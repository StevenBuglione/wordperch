//! The few operations on large non-negative integers that `FloatingDecimal`'s slow path needs.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    reason = "a port of JVM arithmetic: Java's narrowing casts wrap and truncate exactly as `as` does"
)]

use std::cmp::Ordering;

/// A non-negative integer, little-endian 32-bit limbs, no leading zero limbs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Big(Vec<u32>);

impl Big {
    pub(crate) fn from_u64(value: u64) -> Self {
        let mut limbs = vec![(value & 0xFFFF_FFFF) as u32, (value >> 32) as u32];
        trim(&mut limbs);
        Self(limbs)
    }

    /// `value × 5^p5 × 2^p2`.
    pub(crate) fn mul_pow52(value: u64, p5: u32, p2: u32) -> Self {
        let mut big = Self::from_u64(value);
        for _ in 0..p5 {
            big.mul_small(5);
        }
        big.shl(p2);
        big
    }

    pub(crate) fn mul_small(&mut self, factor: u32) {
        let mut carry = 0u64;
        for limb in &mut self.0 {
            let product = u64::from(*limb) * u64::from(factor) + carry;
            *limb = (product & 0xFFFF_FFFF) as u32;
            carry = product >> 32;
        }
        if carry != 0 {
            self.0.push(carry as u32);
        }
        trim(&mut self.0);
    }

    pub(crate) fn shl(&mut self, bits: u32) {
        if self.0.is_empty() {
            return;
        }
        let words = (bits / 32) as usize;
        let rest = bits % 32;
        let mut out = vec![0u32; words];
        let mut carry = 0u32;
        for &limb in &self.0 {
            if rest == 0 {
                out.push(limb);
            } else {
                out.push((limb << rest) | carry);
                carry = limb >> (32 - rest);
            }
        }
        if carry != 0 {
            out.push(carry);
        }
        self.0 = out;
    }

    pub(crate) fn add(&self, other: &Self) -> Self {
        let mut out = Vec::with_capacity(self.0.len().max(other.0.len()) + 1);
        let mut carry = 0u64;
        for i in 0..self.0.len().max(other.0.len()) {
            let sum = u64::from(self.0.get(i).copied().unwrap_or(0))
                + u64::from(other.0.get(i).copied().unwrap_or(0))
                + carry;
            out.push((sum & 0xFFFF_FFFF) as u32);
            carry = sum >> 32;
        }
        if carry != 0 {
            out.push(carry as u32);
        }
        trim(&mut out);
        Self(out)
    }

    /// `self - other`, which must not be negative.
    fn sub_assign(&mut self, other: &Self) {
        let mut borrow = 0i64;
        for i in 0..self.0.len() {
            let diff = i64::from(self.0[i]) - i64::from(other.0.get(i).copied().unwrap_or(0)) - borrow;
            if diff < 0 {
                self.0[i] = (diff + (1i64 << 32)) as u32;
                borrow = 1;
            } else {
                self.0[i] = diff as u32;
                borrow = 0;
            }
        }
        trim(&mut self.0);
    }

    /// One step of long division by a divisor no more than ten times smaller: returns the quotient digit and
    /// leaves ten times the remainder, as `FDBigInteger.quoRemIteration` does.
    pub(crate) fn quo_rem_by_10(&mut self, divisor: &Self) -> u32 {
        let mut q = 0;
        while Ord::cmp(&*self, divisor) != Ordering::Less {
            self.sub_assign(divisor);
            q += 1;
        }
        self.mul_small(10);
        q
    }
}

impl PartialOrd for Big {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Big {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
}

fn trim(limbs: &mut Vec<u32>) {
    while limbs.last() == Some(&0) {
        limbs.pop();
    }
}
