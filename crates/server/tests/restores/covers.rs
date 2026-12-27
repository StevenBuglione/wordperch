use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Rgb, RgbImage};

use super::super::*;
use super::added::{PATH, brought_back, text, volume};
use super::joined;

const RED: [u8; 3] = [200, 20, 20];
const BLUE: [u8; 3] = [20, 20, 200];
const HELPER: &str = "wordperch-content-helper";

pub(super) struct Answer {
    pub(super) status: u16,
    pub(super) body: Vec<u8>,
}

impl Server {
    fn exchanges(&self, method: &str, path: &str, cookie: &str, bytes: &[u8]) -> Answer {
        let mut socket = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        socket.set_read_timeout(Some(PATIENCE)).unwrap();
        let head = format!(
            "{method} /api/v2/{path} HTTP/1.1\r\nhost: 127.0.0.1:{port}\r\norigin: http://127.0.0.1:{port}\r\ncookie: \
             {cookie}\r\ncontent-type: application/octet-stream\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            bytes.len(),
            port = self.port,
        );
        socket.write_all(head.as_bytes()).unwrap();
        socket.write_all(bytes).unwrap();
        let mut answer = Vec::new();
        socket.read_to_end(&mut answer).unwrap();
        let split = answer.windows(4).position(|end| end == b"\r\n\r\n").unwrap();
        let head = std::str::from_utf8(&answer[..split]).unwrap();
        Answer {
            status: head.split(' ').nth(1).unwrap().parse().unwrap(),
            body: answer[split + 4..].to_vec(),
        }
    }

    pub(super) fn chooses(&self, reader: &str, book: &str, picture: &[u8]) -> Value {
        let answer = self.exchanges("PUT", &format!("books/{book}/own-cover"), reader, picture);
        let said = serde_json::from_slice(&answer.body).unwrap_or(Value::Null);
        assert_eq!(answer.status, 200, "{said}");
        said
    }

    pub(super) fn cover(&self, reader: &str, book: &str) -> Answer {
        self.exchanges("GET", &format!("books/{book}/cover"), reader, b"")
    }

    fn own_cover(&self, reader: &str, book: &str) -> Value {
        let detail = self.ask("GET", &format!("books/{book}/detail"), Some(reader), None);
        assert_eq!(detail.status, 200, "{}", detail.body);
        detail.body["ownCover"].clone()
    }
}

pub(super) fn photo(width: u32, height: u32) -> Vec<u8> {
    let picture = RgbImage::from_fn(width, height, |x, _| Rgb(if x < width / 2 { RED } else { BLUE }));
    let mut jpeg = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(picture)
        .write_to(&mut jpeg, ImageFormat::Jpeg)
        .unwrap();
    jpeg.into_inner()
}

fn held_upright(jpeg: &[u8]) -> Vec<u8> {
    let exif = b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
    let length = u16::try_from(exif.len() + 2).unwrap().to_be_bytes();
    let (start, rest) = jpeg.split_at(2);
    [start, &[0xFF, 0xE1], &length, exif, rest].concat()
}

fn close(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 30)
}

#[test]
fn chosen_covers_come_back_on_an_empty_server_for_those_who_may_see_them() {
    let helper = Path::new(plugin::BUILT).with_file_name(HELPER);
    assert!(
        helper.is_file(),
        "this test draws with the real helper: add -p {HELPER}"
    );
    let mut old = Server::begun(plugin::BUILT.into(), |_| {});
    let (bea, carl) = (joined(&old, "bea"), joined(&old, "carl"));
    let shared = old.adds_a_book(&bea, "the-road", &volume("The Lantern Road", 400));
    let path = format!("{PATH}/{}/audience", text(&shared, "id"));
    let everyone = old.ask("PUT", &path, Some(&bea), Some(&json!({"audience": "everyone"})));
    assert_eq!(everyone.status, 200, "{}", everyone.body);
    let own = old.adds_a_book(&bea, "the-diary", &volume("A Diary", 400));
    let (road, diary) = (text(&shared["book"], "id"), text(&own["book"], "id"));

    let phone = held_upright(&photo(8064, 6048));
    println!("a photo of 48 megapixels has {} bytes", phone.len());
    let private = old.chooses(&bea, diary, &phone);
    let drawn = image::load_from_memory(&old.cover(&bea, diary).body).unwrap().to_rgb8();
    assert_eq!(drawn.dimensions(), (1200, 1600));
    assert!(close(drawn.get_pixel(600, 200).0, RED), "the left side is on top");
    assert!(close(drawn.get_pixel(600, 1400).0, BLUE), "the right side is below");
    old.chooses(&bea, road, &photo(300, 450));
    let beyond = old.exchanges("PUT", &format!("books/{diary}/own-cover"), &bea, &photo(12_000, 7600));
    assert_eq!(beyond.status, 422, "more than the helper may hold is refused");
    assert_eq!(old.own_cover(&bea, diary), private, "and changes nothing");
    let kept = [diary, road].map(|book| old.cover(&bea, book).body);
    old.stop();

    let snapshot = old.root.join("snapshot");
    let snapshot = snapshot.to_str().unwrap();
    let mut backup = old.command(&["backup", "create-with-originals", snapshot]);
    assert!(backup.status().unwrap().success());
    let new = brought_back(&old, snapshot);
    let (bea, carl_again) = (new.signs_in("bea"), new.signs_in("carl"));
    assert_ne!(carl, carl_again);
    for (book, picture) in [diary, road].iter().zip(&kept) {
        let found = new.cover(&bea, book);
        assert_eq!(found.status, 200);
        assert!(found.body == *picture, "the same picture");
    }
    assert_eq!(new.own_cover(&bea, diary), private);
    assert!(
        new.cover(&carl_again, road).body == kept[1],
        "everyone has the shared one"
    );
    assert_eq!(new.cover(&carl_again, diary).status, 404);
    assert_eq!(
        new.exchanges(
            "PUT",
            &format!("books/{diary}/own-cover"),
            &carl_again,
            &photo(300, 450)
        )
        .status,
        404
    );
}
