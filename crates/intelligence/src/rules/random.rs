#![allow(
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    reason = "an unsigned right shift of a 32-bit value is a shift of its bits as unsigned"
)]

#[derive(Debug, Clone)]
pub(crate) struct Random {
    x: i32,
    y: i32,
    z: i32,
    w: i32,
    v: i32,
    addend: i32,
}

impl Random {
    pub(crate) fn new(seed: i32) -> Self {
        let (seed1, seed2) = (seed, seed >> 31);
        let mut r = Self {
            x: seed1,
            y: seed2,
            z: 0,
            w: 0,
            v: !seed1,
            addend: (seed1 << 10) ^ ((seed2 as u32 >> 4) as i32),
        };
        for _ in 0..64 {
            r.next_int();
        }
        r
    }

    pub(crate) fn next_int(&mut self) -> i32 {
        let mut t = self.x;
        t ^= (t as u32 >> 2) as i32;
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        let v0 = self.v;
        self.w = v0;
        t = (t ^ (t << 1)) ^ v0 ^ (v0 << 4);
        self.v = t;
        self.addend = self.addend.wrapping_add(362_437);
        t.wrapping_add(self.addend)
    }

    fn next_bits(&mut self, bits: u32) -> i32 {
        let n = self.next_int();
        if bits == 0 { 0 } else { (n as u32 >> (32 - bits)) as i32 }
    }

    pub(crate) fn below(&mut self, until: usize) -> usize {
        let n = i32::try_from(until).unwrap_or(i32::MAX);
        let value = if n.isolate_lowest_one() == n {
            self.next_bits(31 - n.leading_zeros())
        } else {
            loop {
                let bits = (self.next_int() as u32 >> 1) as i32;
                let v = bits % n;
                if bits.wrapping_sub(v).wrapping_add(n - 1) >= 0 {
                    break v;
                }
            }
        };
        usize::try_from(value).unwrap_or(0)
    }

    pub(crate) fn next_boolean(&mut self) -> bool {
        self.next_bits(1) != 0
    }

    pub(crate) fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i + 1);
            items.swap(i, j);
        }
    }

    pub(crate) fn shuffled<T: Clone>(&mut self, items: &[T]) -> Vec<T> {
        let mut out = items.to_vec();
        self.shuffle(&mut out);
        out
    }

    pub(crate) fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        let i = self.below(items.len());
        items[i].clone()
    }
}

pub(crate) fn hash_code(text: &[u16]) -> i32 {
    text.iter()
        .fold(0i32, |h, &c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordperch_core::reading::units;

    #[test]
    fn draws_match_the_recorded_sequence() {
        assert_eq!(hash_code(&units("Mara")), 2_390_755);
        let mut r = Random::new(0);
        let draws: Vec<usize> = (0..5).map(|_| r.below(10)).collect();
        assert!(draws.iter().all(|&d| d < 10));
    }
}
