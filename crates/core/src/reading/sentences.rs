use crate::utf16;

pub const SHORTENED: &[&str] = &[
    "Mr", "Mrs", "Ms", "Dr", "St", "Sr", "Sra", "Srta", "Jr", "vs", "Prof", "Rev", "Hon", "Messrs", "Mme", "Mlle",
    "Col", "Capt", "Gen", "Lt", "Sgt", "Maj", "Esq", "Dña", "Ud", "Uds", "etc", "viz",
];

const CLOSERS: [u16; 4] = [0x22, 0x201d, 0x2019, 0x29];

pub fn closes(unit: u16) -> bool {
    CLOSERS.contains(&unit)
}

pub fn is_initial(letter: char) -> bool {
    letter.is_ascii_uppercase() && letter != 'I'
}

pub fn ends_shortened(words: &[u16]) -> bool {
    let from = words
        .iter()
        .rposition(|unit| !utf16::unit_is_letter_or_digit(*unit))
        .map_or(0, |at| at + 1);
    let last = words.get(from..).unwrap_or_default();
    match last {
        [] => false,
        [unit] => char::from_u32(u32::from(*unit)).is_some_and(is_initial),
        _ => SHORTENED
            .iter()
            .any(|word| word.encode_utf16().eq(last.iter().copied())),
    }
}

pub fn is_end(text: &[u16], at: usize) -> bool {
    if !text
        .get(at)
        .is_some_and(|unit| matches!(unit, 0x2e | 0x21 | 0x3f | 0x2026))
    {
        return false;
    }
    let after = text.get(at + 1..).unwrap_or_default();
    let mut left = after.iter().copied().skip_while(|unit| closes(*unit));
    let Some(first) = left.next() else {
        return true;
    };
    white(first)
        && !left
            .find(|unit| !white(*unit))
            .and_then(|unit| char::from_u32(u32::from(unit)))
            .is_some_and(char::is_lowercase)
        && !ends_shortened(text.get(..at).unwrap_or_default())
}

fn white(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(utf16::is_whitespace)
}
