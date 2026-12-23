pub const ALBUM: &str = "Harbour";
pub const ARTIST: &str = "The Tones";
pub const PLAYLIST: &str = "Evening";
pub const GENRE: &str = "Ambient";
pub const YEAR: u32 = 2024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Song {
    pub id: &'static str,
    pub title: &'static str,
    pub pitch: u32,
}

pub const SONGS: [Song; 3] = [
    Song {
        id: "tide",
        title: "Tide",
        pitch: 220,
    },
    Song {
        id: "fog",
        title: "Fog",
        pitch: 330,
    },
    Song {
        id: "lamp",
        title: "Lamp",
        pitch: 440,
    },
];

const RATE: u32 = 8000;
const SAMPLES: u32 = RATE * 3;

fn chunk(name: [u8; 4], body: &[u8]) -> Vec<u8> {
    let length = u32::try_from(body.len()).unwrap_or(u32::MAX);
    let mut out = Vec::from(name);
    out.extend(length.to_le_bytes());
    out.extend(body);
    if !body.len().is_multiple_of(2) {
        out.push(0);
    }
    out
}

pub fn wav(song: &Song) -> Vec<u8> {
    let number = SONGS.iter().position(|one| one == song).map_or(1, |index| index + 1);
    let mut format = Vec::new();
    format.extend(1_u16.to_le_bytes());
    format.extend(1_u16.to_le_bytes());
    format.extend(RATE.to_le_bytes());
    format.extend((RATE * 2).to_le_bytes());
    format.extend(2_u16.to_le_bytes());
    format.extend(16_u16.to_le_bytes());
    let mut tags = Vec::from(b"INFO");
    for (name, value) in [
        (b"INAM", song.title.to_owned()),
        (b"IART", ARTIST.to_owned()),
        (b"IPRD", ALBUM.to_owned()),
        (b"IPRT", number.to_string()),
        (b"IGNR", GENRE.to_owned()),
        (b"ICRD", YEAR.to_string()),
    ] {
        let mut text = value.into_bytes();
        text.push(0);
        tags.extend(chunk(*name, &text));
    }
    let half = (RATE / song.pitch / 2).max(1);
    let sound: Vec<u8> = (0..SAMPLES)
        .flat_map(|at| if (at / half).is_multiple_of(2) { 3000_i16 } else { -3000 }.to_le_bytes())
        .collect();
    let mut body = Vec::from(b"WAVE");
    body.extend(chunk(*b"fmt ", &format));
    body.extend(chunk(*b"LIST", &tags));
    body.extend(chunk(*b"data", &sound));
    chunk(*b"RIFF", &body)
}
