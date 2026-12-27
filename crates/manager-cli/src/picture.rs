use qrcode::{Color, EcLevel, QrCode};

const QUIET: usize = 4;
const MODULE: usize = 8;
const DARK: u8 = 16;
const LIGHT: u8 = 231;
const LONGEST_BLOCK: usize = 65_535;

pub(crate) struct Picture {
    code: QrCode,
}

impl Picture {
    pub(crate) fn of(link: &str) -> Option<Self> {
        QrCode::with_error_correction_level(link, EcLevel::M)
            .ok()
            .map(|code| Self { code })
    }

    pub(crate) fn width(&self) -> usize {
        self.code.width() + 2 * QUIET
    }

    fn shade(&self, x: usize, y: usize) -> u8 {
        let size = self.code.width();
        let inside = |at: usize| at.checked_sub(QUIET).filter(|at| *at < size);
        match (inside(x), inside(y)) {
            (Some(x), Some(y)) if self.code[(x, y)] == Color::Dark => DARK,
            _ => LIGHT,
        }
    }

    fn row(&self, y: usize) -> String {
        let pairs: Vec<(u8, u8)> = (0..self.width())
            .map(|x| (self.shade(x, y), self.shade(x, y + 1)))
            .collect();
        let runs = pairs.chunk_by(|a, b| a == b).filter_map(|run| {
            let (above, below) = run.first()?;
            let block = if above == below { " " } else { "\u{2584}" };
            let blocks = block.repeat(run.len());
            Some(format!("\u{1b}[38;5;{below};48;5;{above}m{blocks}"))
        });
        runs.chain(["\u{1b}[0m\n".to_owned()]).collect()
    }

    pub(crate) fn text(&self) -> String {
        let is_dark = |x, y| self.shade(x, y) == DARK;
        let line = |y: usize| -> String {
            (0..self.width())
                .map(|x| match (is_dark(x, y), is_dark(x, y + 1)) {
                    (true, true) => '\u{2588}',
                    (true, false) => '\u{2580}',
                    (false, true) => '\u{2584}',
                    (false, false) => ' ',
                })
                .collect()
        };
        let lines: Vec<String> = (0..self.width()).step_by(2).map(line).collect();
        lines.join("\n")
    }

    pub(crate) fn png(&self) -> Option<Vec<u8>> {
        let modules = self.width();
        let side = u32::try_from(modules * MODULE).ok()?.to_be_bytes();
        let mut pixels = Vec::with_capacity(modules * MODULE * (modules + 1));
        for y in 0..modules {
            let line = std::iter::once(0).chain((0..modules).map(|x| if self.shade(x, y) == DARK { 0 } else { 0xff }));
            let line: Vec<u8> = line.collect();
            pixels.extend(line.repeat(MODULE));
        }
        let black_and_white = [1, 0, 0, 0, 0];
        let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
        file.extend(chunk(*b"IHDR", &[&side[..], &side, &black_and_white].concat())?);
        file.extend(chunk(*b"IDAT", &uncompressed(&pixels)?)?);
        file.extend(chunk(*b"IEND", &[])?);
        Some(file)
    }

    pub(crate) fn drawn(&self) -> String {
        (0..self.width()).step_by(2).map(|y| self.row(y)).collect()
    }
}

fn chunk(kind: [u8; 4], data: &[u8]) -> Option<Vec<u8>> {
    let length = u32::try_from(data.len()).ok()?.to_be_bytes();
    let named = [&kind[..], data].concat();
    let sum = checksum(&named).to_be_bytes();
    Some([&length[..], &named, &sum].concat())
}

fn checksum(bytes: &[u8]) -> u32 {
    let sum = bytes.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            if sum & 1 == 1 {
                (sum >> 1) ^ 0xedb8_8320
            } else {
                sum >> 1
            }
        })
    });
    !sum
}

fn uncompressed(bytes: &[u8]) -> Option<Vec<u8>> {
    let blocks = bytes.chunks(LONGEST_BLOCK);
    let last = blocks.len().checked_sub(1)?;
    let mut stream = vec![0x78, 0x01];
    for (at, block) in blocks.enumerate() {
        let length = u16::try_from(block.len()).ok()?;
        stream.push(u8::from(at == last));
        stream.extend(length.to_le_bytes());
        stream.extend((!length).to_le_bytes());
        stream.extend(block);
    }
    let (low, high) = bytes.iter().fold((1_u32, 0_u32), |(low, high), byte| {
        let low = (low + u32::from(*byte)) % 65_521;
        (low, (high + low) % 65_521)
    });
    stream.extend(((high << 16) | low).to_be_bytes());
    Some(stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(drawn: &str) -> Vec<Vec<u8>> {
        let mut rows = Vec::new();
        for line in drawn.lines() {
            let (mut top, mut bottom) = (Vec::new(), Vec::new());
            let line = line.strip_suffix("\u{1b}[0m").unwrap();
            for run in line.split("\u{1b}[38;5;").skip(1) {
                let (colours, blocks) = run.split_once('m').unwrap();
                let (below, above) = colours.split_once(";48;5;").unwrap();
                let count = blocks.chars().count();
                top.extend(vec![above.parse::<u8>().unwrap(); count]);
                bottom.extend(vec![below.parse::<u8>().unwrap(); count]);
            }
            rows.push(top);
            rows.push(bottom);
        }
        rows
    }

    fn seen_in_text(text: &str) -> Vec<Vec<u8>> {
        let shade = |dark| if dark { DARK } else { LIGHT };
        let mut rows = Vec::new();
        for line in text.lines() {
            rows.push(line.chars().map(|c| shade("\u{2588}\u{2580}".contains(c))).collect());
            rows.push(line.chars().map(|c| shade("\u{2588}\u{2584}".contains(c))).collect());
        }
        rows
    }

    fn read(rows: &[Vec<u8>]) -> String {
        const SCALE: usize = 4;
        let (width, height) = (rows[0].len() * SCALE, rows.len() * SCALE);
        let mut image = rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| {
            if rows[y / SCALE][x / SCALE] == DARK { 0 } else { 255 }
        });
        let found = image.detect_grids();
        assert_eq!(found.len(), 1);
        found[0].decode().unwrap().1
    }

    #[test]
    fn a_reader_gets_back_every_link_both_sides_agreed_on() {
        let shared: serde_json::Value =
            serde_json::from_str(include_str!("../../../tests/fixtures/server-links.json")).unwrap();
        for example in shared.as_array().unwrap() {
            let link = example["link"].as_str().unwrap();
            let picture = Picture::of(link).unwrap();
            assert_eq!(read(&seen(&picture.drawn())), link);
            assert_eq!(read(&seen_in_text(&picture.text())), link);
        }
    }

    fn seen_in_png(file: &[u8]) -> Vec<Vec<u8>> {
        let mut reader = png::Decoder::new(std::io::Cursor::new(file)).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!(
            (info.color_type, info.bit_depth),
            (png::ColorType::Grayscale, png::BitDepth::One)
        );
        assert_eq!((info.width, info.height, info.width % 8), (info.height, info.width, 0));
        let bits = |byte: &u8| (0..8).rev().map(|bit| byte >> bit & 1).collect::<Vec<_>>();
        let shade = |bit: u8| if bit == 0 { DARK } else { LIGHT };
        pixels
            .chunks(info.line_size)
            .step_by(MODULE)
            .map(|line| line.iter().flat_map(bits).step_by(MODULE).map(shade).collect())
            .collect()
    }

    #[test]
    fn the_picture_file_holds_the_link_with_its_own_light_edge() {
        for length in [1, 43, 1900] {
            let link = format!("https://books.example.com/reader/#/setup?code={}", "k".repeat(length));
            let rows = seen_in_png(&Picture::of(&link).unwrap().png().unwrap());
            assert_eq!(read(&rows), link);
            let edge = rows.iter().take(QUIET).chain(rows.iter().rev().take(QUIET));
            assert!(edge.flatten().all(|shade| *shade == LIGHT));
            assert!(rows.iter().all(|row| {
                row[..QUIET]
                    .iter()
                    .chain(&row[row.len() - QUIET..])
                    .all(|shade| *shade == LIGHT)
            }));
        }
    }

    #[test]
    fn every_block_names_both_its_colours_so_the_terminals_theme_never_shows() {
        let picture = Picture::of("https://books.example.com/reader/").unwrap();
        let rows = seen(&picture.drawn());
        assert!(rows.iter().all(|row| row.len() == picture.width()));
        assert!(rows.iter().flatten().all(|shade| [DARK, LIGHT].contains(shade)));
        for edge in rows.iter().take(QUIET) {
            assert!(edge.iter().all(|shade| *shade == LIGHT));
        }
    }

    #[test]
    fn only_the_lower_block_is_drawn_because_the_upper_one_leaves_lines_in_many_fonts() {
        let drawn = Picture::of("https://books.example.com/reader/").unwrap().drawn();
        assert!(drawn.contains('\u{2584}'));
        assert!(!drawn.contains(['\u{2580}', '\u{2588}']));
    }

    #[test]
    fn a_long_set_up_link_fits_an_ordinary_window() {
        let link = format!("https://books.example.com/team/reader/#/setup?code={}", "k".repeat(43));
        assert!(Picture::of(&link).unwrap().width() <= 80);
    }
}
