use super::{REPLACEMENT, Step, Table, cns};

const ESC: u8 = 0x1B;
const SO: u8 = 0x0E;
const SI: u8 = 0x0F;

#[derive(Debug, Default)]
pub(super) struct Iso2022 {
    jp: Jp,
    jp_before_shift: Jp,
    shifted: bool,
    cns: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Jp {
    #[default]
    Ascii,
    Roman,
    Kana,
    Kanji,
    ShiftOut,
}

impl Iso2022 {
    pub(super) fn jp(&mut self, rest: &[u8]) -> Step {
        let &[b1, ..] = rest else {
            return Step::Short;
        };
        if b1 >= 0x80 {
            return Step::Bad(1);
        }
        match b1 {
            ESC => {
                let [_, b2, b3, ..] = *rest else {
                    return Step::Short;
                };
                self.jp = match (b2, b3) {
                    (b'(', b'B') => Jp::Ascii,
                    (b'(', b'J') => Jp::Roman,
                    (b'(', b'I') => Jp::Kana,
                    (b'$', b'@' | b'B') => Jp::Kanji,
                    (b'(' | b'$', _) => return Step::Bad(3),
                    _ => return Step::Bad(2),
                };
                return Step::Shift(3);
            }
            SO => {
                self.jp_before_shift = self.jp;
                self.jp = Jp::ShiftOut;
                return Step::Shift(1);
            }
            SI => {
                self.jp = self.jp_before_shift;
                return Step::Shift(1);
            }
            _ => {}
        }
        match self.jp {
            Jp::Ascii => Step::Char(u16::from(b1), 1),
            Jp::Roman => Step::Char(
                match b1 {
                    0x5C => 0xA5,
                    0x7E => 0x203E,
                    _ => u16::from(b1),
                },
                1,
            ),
            Jp::Kanji => {
                let Some(&b2) = rest.get(1) else {
                    return Step::Short;
                };
                match Table::Jis0208.pair(b1, b2) {
                    REPLACEMENT => Step::Bad(2),
                    c => Step::Char(c, 2),
                }
            }
            Jp::Kana | Jp::ShiftOut if b1 > 0x5F => Step::Bad(1),
            Jp::Kana | Jp::ShiftOut => Step::Char(u16::from(b1) + 0xFF40, 1),
        }
    }

    pub(super) fn kr(&mut self, rest: &[u8]) -> Step {
        let &[b0, ..] = rest else {
            return Step::Short;
        };
        match b0 {
            SO | SI => {
                self.shifted = b0 == SO;
                Step::Shift(1)
            }
            ESC => match rest {
                [_, b'$', b')', b'C', ..] => Step::Shift(4),
                [_, 0x4E | 0x4F, _, _, ..] => Step::Char(REPLACEMENT, 4),
                [_, _, _, _, ..] => Step::Bad(2),
                _ => Step::Short,
            },
            b1 if !self.shifted => Step::Char(u16::from(b1), 1),
            b1 => match rest.get(1) {
                Some(&b2) => Step::Char(Table::EucKr.pair(b1 | 0x80, b2 | 0x80), 2),
                None => Step::Short,
            },
        }
    }

    pub(super) fn cn(&mut self, rest: &[u8]) -> Step {
        let &[b0, ..] = rest else {
            return Step::Short;
        };
        match b0 {
            SO | SI => {
                self.shifted = b0 == SO;
                Step::Shift(1)
            }
            ESC => self.cn_escape(rest),
            b1 if !self.shifted => Step::Char(u16::from(b1), 1),
            b1 => {
                let Some(&b2) = rest.get(1) else {
                    return Step::Short;
                };
                let c = if self.cns {
                    cns(0, b1 | 0x80, b2 | 0x80)
                } else {
                    Table::Gb2312.pair(b1 | 0x80, b2 | 0x80)
                };
                if c == REPLACEMENT {
                    Step::Bad(2)
                } else {
                    Step::Char(c, 2)
                }
            }
        }
    }

    fn cn_escape(&mut self, rest: &[u8]) -> Step {
        self.cns = false;
        let Some(&b2) = rest.get(1) else {
            return Step::Short;
        };
        match b2 {
            b'$' => self.cn_designation(rest),
            0x4E | 0x4F => {
                let [_, _, b3, b4, ..] = *rest else {
                    return Step::Short;
                };
                match cns(usize::from(b2 - 0x4D), b3 | 0x80, b4 | 0x80) {
                    REPLACEMENT => Step::Bad(4),
                    c => Step::Char(c, 4),
                }
            }
            _ => Step::Bad(2),
        }
    }

    fn cn_designation(&mut self, rest: &[u8]) -> Step {
        let Some(&b3) = rest.get(2) else {
            return Step::Short;
        };
        match b3 {
            b'A' => Step::Shift(3),
            b')' | b'*' | b'+' => {
                let Some(&b4) = rest.get(3) else {
                    return Step::Short;
                };
                match (b3, b4) {
                    (b')', b'A') | (b'*', b'H') | (b'+', b'I') => Step::Shift(4),
                    (b')', b'G') => {
                        self.cns = true;
                        Step::Shift(4)
                    }
                    _ => Step::Bad(4),
                }
            }
            _ => Step::Bad(3),
        }
    }
}
