const INPUT: u32 = 0x7363_6E72;
const DISPLAY: u32 = 0x6D6E_7472;
const OUTPUT: u32 = 0x7072_7472;
const LINK: u32 = 0x6C69_6E6B;
const COLOUR_SPACE: u32 = 0x7370_6163;
const ABSTRACT: u32 = 0x6162_7374;
const NAMED_COLOUR: u32 = 0x6E6D_636C;
const XYZ: u32 = 0x5859_5A20;
const LAB: u32 = 0x4C61_6220;
const RGB: u32 = 0x5247_4220;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Profile {
    pub class: u32,
    pub colour_space: u32,
}

impl Profile {
    pub(super) fn makes_colour_space(self) -> bool {
        self.class != LINK
    }

    pub(super) fn is_rgb(self) -> bool {
        self.colour_space == RGB
    }
}

fn int(data: &[u8], at: usize) -> Option<i32> {
    data.get(at..)?.first_chunk().map(|bytes| i32::from_be_bytes(*bytes))
}

fn known_colour_space(sig: u32) -> bool {
    const NAMED: [u32; 11] = [
        XYZ,
        LAB,
        0x4C75_7620,
        0x5943_6272,
        0x5978_7920,
        RGB,
        0x4752_4159,
        0x4853_5620,
        0x484C_5320,
        0x434D_594B,
        0x434D_5920,
    ];
    let colours = sig & 0x00FF_FFFF == 0x0043_4C52 && matches!(sig >> 24, 0x32..=0x39 | 0x41..=0x46);
    NAMED.contains(&sig) || colours
}

fn verified(data: &[u8]) -> bool {
    if data.len() < 132 {
        return false;
    }
    let (Some(size), Some(count)) = (int(data, 0), int(data, 128)) else {
        return false;
    };
    if !(0..=100).contains(&count) || size < 132 + count * 12 || usize::try_from(size).is_ok_and(|s| s > data.len()) {
        return false;
    }
    if int(data, 36) != Some(0x6163_7370) {
        return false;
    }
    (0..usize::try_from(count).unwrap_or(0)).all(|i| {
        let (Some(offset), Some(length)) = (int(data, 132 + i * 12 + 4), int(data, 132 + i * 12 + 8)) else {
            return false;
        };
        (132..=size).contains(&offset) && length >= 0 && length <= i32::MAX - offset && length + offset <= size
    })
}

pub(super) fn profile(data: &[u8]) -> Option<Profile> {
    if !verified(data) {
        return None;
    }
    let sig = |at| int(data, at).map(i32::cast_unsigned);
    let (Some(class), Some(colour_space), Some(pcs)) = (sig(12), sig(16), sig(20)) else {
        return None;
    };
    let class_ok = matches!(
        class,
        INPUT | DISPLAY | OUTPUT | LINK | COLOUR_SPACE | ABSTRACT | NAMED_COLOUR
    );
    let pcs_ok = if class == LINK {
        known_colour_space(pcs)
    } else {
        matches!(pcs, XYZ | LAB)
    };
    let intent = u16::from_be_bytes(*data.get(66..)?.first_chunk()?);
    (class_ok && known_colour_space(colour_space) && pcs_ok && intent <= 3).then_some(Profile { class, colour_space })
}
