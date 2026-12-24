use super::*;

const WHITE: Pixel = [0xff; 3];

fn picture(colour: impl Fn(u32, u32) -> Pixel) -> Vec<Pixel> {
    (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .map(|(x, y)| colour(x, y))
        .collect()
}

fn verdict(colour: impl Fn(u32, u32) -> Pixel) -> Verdict {
    check(&picture(colour)).verdict
}

fn within(at: u32, from: u32, to: u32) -> bool {
    at > from && at < to
}

fn titled(x: u32, y: u32) -> bool {
    within(x, 40, 150) && (within(y, 80, 104) || within(y, 240, 248))
}

#[test]
fn a_page_of_running_text_is_not_a_cover() {
    let page = |x, y| {
        if within(x, 24, 168) && within(y, 24, 260) && y % 9 < 3 {
            [0x44; 3]
        } else {
            [0xfd, 0xfd, 0xfb]
        }
    };
    assert_eq!(verdict(page), Verdict::PrintedPage);
}

#[test]
fn an_empty_sheet_is_blank_in_any_shade_of_paper() {
    for paper in [WHITE, [0xfb, 0xfa, 0xf6], [0xf6, 0xf1, 0xe4]] {
        assert_eq!(verdict(|_, _| paper), Verdict::Blank);
    }
    let shaded = |x: u32, _| [u8::try_from(230 + x / 10).unwrap(); 3];
    assert_eq!(verdict(shaded), Verdict::Blank);
}

#[test]
fn a_pale_cover_with_anything_on_it_stays() {
    for ink in [0xe0, 0xe8, 0xf2] {
        let embossed = |x, y| if titled(x, y) { [ink; 3] } else { WHITE };
        assert_eq!(verdict(embossed), Verdict::Plain, "{ink:x}");
    }
    let marked = |x, y| {
        if within(x, 76, 116) && within(y, 120, 160) {
            [0xd0, 0x20, 0x20]
        } else {
            WHITE
        }
    };
    assert_eq!(verdict(marked), Verdict::Cover);
    let title_only = |x, y| if titled(x, y) { [0x11; 3] } else { WHITE };
    assert_eq!(verdict(title_only), Verdict::Plain);
}

#[test]
fn a_dark_cover_stays() {
    assert_eq!(verdict(|_, _| [0x20, 0x24, 0x28]), Verdict::Cover);
}

fn device(noise: u8) -> Vec<u8> {
    let print = check(&picture(|x, y| {
        let sky = if y > 200 {
            [0x40, 0x80, 0xd0]
        } else {
            [0xdc, 0xeb, 0xfd]
        };
        sky.map(|part| if x % 2 == 0 { part - noise } else { part })
    }))
    .print;
    assert_eq!(print.len(), PRINT_BYTES);
    print
}

fn template(title: u32) -> Vec<u8> {
    check(&picture(|x, y| {
        if within(y, 60, 100) && within(x, 24, 60 + title * 28) {
            WHITE
        } else {
            [0x20, 0x30, 0x40]
        }
    }))
    .print
}

fn owned<'a>(books: &[(&'a [u8], &'a str, Option<&'a str>)]) -> Vec<bool> {
    let books: Vec<Owner<'_>> = books
        .iter()
        .map(|&(print, author, series)| Owner { print, author, series })
        .collect();
    borrowed(&books)
}

#[test]
fn one_picture_on_three_strangers_books_belongs_to_none_of_them() {
    let (stock, noisy, own) = (device(0), device(2), template(1));
    let mut books = vec![
        (stock.as_slice(), "Virgil", None),
        (own.as_slice(), "Ada Wren", None),
        (noisy.as_slice(), "Voltaire", None),
    ];
    assert_eq!(owned(&books), [false; 3]);
    books.push((stock.as_slice(), "Marcus Aurelius", None));
    assert_eq!(owned(&books), [true, false, true, true]);
}

#[test]
fn editions_volumes_and_templates_may_look_alike() {
    let stock = device(0);
    assert_eq!(owned(&[(stock.as_slice(), "Mae Linden", None); 5]), [false; 5]);
    let tales = ["A", "B", "C", "D"].map(|author| (stock.as_slice(), author, Some("Collected Tales")));
    assert_eq!(owned(&tales), [false; 4]);
    let covers: Vec<Vec<u8>> = (0..5).map(template).collect();
    let writers = ["A", "B", "C", "D", "E"];
    let books: Vec<_> = covers
        .iter()
        .zip(writers)
        .map(|(print, author)| (print.as_slice(), author, None))
        .collect();
    assert_eq!(owned(&books), [false; 5]);
}
