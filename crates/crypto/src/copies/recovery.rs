use std::fmt;

use sha2::{Digest as _, Sha256};
use subtle::ConstantTimeEq as _;
use zeroize::Zeroizing;

use crate::Error;

const LETTERS: [u8; 24] = *b"34679ACDEFGHJKMNPQRTVWXY";
const LENGTH: usize = 32;
const GROUP: usize = 4;
const SECRET: usize = 16;
const WHOLE: usize = 19;
const CHECKED: &[u8] = b"wordperch.backup-copy/v1/recovery-key";

#[derive(Clone)]
pub struct RecoveryKey(pub(super) Zeroizing<[u8; SECRET]>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mistake {
    Length,
    Letter,
    Mistyped,
}

impl fmt::Debug for RecoveryKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryKey(redacted)")
    }
}

fn whole(secret: &[u8; SECRET]) -> Zeroizing<[u8; WHOLE]> {
    let digest = Zeroizing::new(<[u8; 32]>::from(
        Sha256::new().chain_update(CHECKED).chain_update(secret).finalize(),
    ));
    let [a, b, c, ..] = *digest;
    let mut number = Zeroizing::new([0; WHOLE]);
    let (first, last) = number.split_at_mut(SECRET);
    first.copy_from_slice(secret);
    last.copy_from_slice(&[a, b, c & 0b1100_0000]);
    number
}

fn divided(number: &mut [u8; WHOLE], by: u16) -> u16 {
    number.iter_mut().fold(0, |rest, byte| {
        let part = rest * 256 + u16::from(*byte);
        *byte = u8::try_from(part / by).unwrap_or(u8::MAX);
        part % by
    })
}

fn grown(number: &mut [u8; WHOLE], by: u16, add: u16) -> bool {
    let left = number.iter_mut().rev().fold(add, |carried, byte| {
        let part = u16::from(*byte) * by + carried;
        let [high, low] = part.to_be_bytes();
        *byte = low;
        u16::from(high)
    });
    left == 0
}

impl RecoveryKey {
    pub fn generate() -> Result<Self, Error> {
        let mut key = Zeroizing::new([0; SECRET]);
        crate::random(key.as_mut_slice())?;
        Ok(Self(key))
    }

    pub(super) fn as_bytes(&self) -> &[u8] {
        self.0.as_slice()
    }

    pub fn written(&self) -> Zeroizing<String> {
        let mut number = whole(&self.0);
        for _ in 0..6 {
            divided(&mut number, 2);
        }
        let mut letters: Zeroizing<Vec<u8>> = Zeroizing::new(Vec::with_capacity(LENGTH));
        for _ in 0..LENGTH {
            let digit = usize::from(divided(&mut number, 24));
            letters.push(LETTERS.get(digit).copied().unwrap_or_default());
        }
        let mut text = Zeroizing::new(String::with_capacity(LENGTH + LENGTH / GROUP));
        for (at, letter) in letters.iter().rev().enumerate() {
            if at > 0 && at % GROUP == 0 {
                text.push('-');
            }
            text.push(char::from(*letter));
        }
        text
    }

    pub fn typed(text: &str) -> Result<Self, Mistake> {
        let letters: Zeroizing<String> = Zeroizing::new(
            text.chars()
                .filter(|letter| letter.is_alphanumeric())
                .flat_map(char::to_uppercase)
                .collect(),
        );
        let mut number = Zeroizing::new([0; WHOLE]);
        let mut fits = true;
        let mut length = 0;
        for letter in letters.chars() {
            let digit = LETTERS.iter().position(|one| char::from(*one) == letter);
            let digit = digit
                .and_then(|digit| u16::try_from(digit).ok())
                .ok_or(Mistake::Letter)?;
            length += 1;
            if length <= LENGTH {
                fits &= grown(&mut number, 24, digit);
            }
        }
        if length != LENGTH {
            return Err(Mistake::Length);
        }
        fits &= grown(&mut number, 64, 0);
        let (first, _) = number.split_at(SECRET);
        let secret = Zeroizing::new(first.try_into().map_err(|_| Mistake::Mistyped)?);
        let right = bool::from(whole(&secret).as_slice().ct_eq(number.as_slice()));
        (fits && right).then_some(Self(secret)).ok_or(Mistake::Mistyped)
    }

    pub fn end(&self) -> Zeroizing<String> {
        let written = self.written();
        Zeroizing::new(written.rsplit('-').next().unwrap_or_default().to_owned())
    }
}

pub fn same_end(end: &[u8], typed: &str) -> bool {
    let typed: Zeroizing<String> = Zeroizing::new(
        typed
            .chars()
            .filter(|letter| letter.is_alphanumeric())
            .flat_map(char::to_uppercase)
            .collect(),
    );
    !end.is_empty() && bool::from(end.ct_eq(typed.as_bytes()))
}
