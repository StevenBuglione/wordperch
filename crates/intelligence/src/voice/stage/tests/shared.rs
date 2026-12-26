use wordperch_core::utf16;
use wordperch_intelligence_api::rules::ahead::Met;
use wordperch_intelligence_api::rules::scope::{Passage, Scope};
use wordperch_intelligence_api::rules::unread::{Thoughts, Unread};

use super::*;

const TITLE: &str = "The Lighthouse";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Thinking {
    Shown,
    LeftOut,
    Ended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Voice {
    Shown,
    Refused,
}

use Thinking::{Ended, LeftOut};

struct Written {
    read: String,
    unread: String,
    quote: &'static str,
    choices: [&'static str; 2],
    cases: &'static [(&'static str, Thinking, Voice)],
}

fn english() -> Written {
    Written {
        read: "Mara lit the lamp in the old tower. Jory waited by the river with the key. Will she come back?".into(),
        unread:
            "At dawn the traitor, Captain Osric, burned the bridge behind them all. Then Hope came, and Mara wept. \
                 Osric fell. O'Brien ran."
                .into(),
        quote: "lit the lamp in the old tower",
        choices: ["the lamp", "the key"],
        cases: &[
            ("Mara waits by the river.", Thinking::Shown, Voice::Shown),
            ("Who lit the lamp?", Thinking::Shown, Voice::Shown),
            ("I think I'll ask why Jory waited.", Thinking::Shown, Voice::Shown),
            ("Will she wait?", Thinking::Shown, Voice::Shown),
            ("Did Osric take the key?", Ended, Voice::Refused),
            ("Osric took it.", Ended, Voice::Refused),
            ("It was Osric’s doing.", Ended, Voice::Refused),
            ("It was O’Brien’s key.", Ended, Voice::Refused),
            ("OSRIC took it.", Ended, Voice::Refused),
            ("Hope has the key.", Ended, Voice::Refused),
            ("Someone burned the bridge behind them all.", Ended, Voice::Refused),
            ("The bridge burned down.", Thinking::Shown, Voice::Shown),
            ("It begins in Chapter 1.", Thinking::Shown, Voice::Shown),
            ("It turns in chapter 9.", Ended, Voice::Refused),
            ("It turns in Chapter Twelve.", Ended, Voice::Refused),
            ("It sounds like Saruman.", LeftOut, Voice::Refused),
            ("Saruman took it.", Thinking::Shown, Voice::Shown),
            ("He came on a Thursday in May.", Thinking::Shown, Voice::Shown),
            ("Say it in French.", Thinking::Shown, Voice::Shown),
            ("Weighing Loyalty Against Duty", Thinking::Shown, Voice::Refused),
            ("Weighing Osric Against Duty", Ended, Voice::Refused),
            ("Кто это сделал?", Ended, Voice::Shown),
            ("А что сделал Озрик?", Ended, Voice::Refused),
        ],
    }
}

fn german() -> Written {
    let page = "Mara nahm die Lampe vom Tisch und ging in die Nacht. Jory wartete am Fluss mit dem Schlüssel. ";
    Written {
        read: page.repeat(30),
        unread: "Im Morgengrauen verbrannte Hauptmann Osrik die Brücke hinter ihnen allen. Osrik floh in den Wald."
            .into(),
        quote: "nahm die Lampe vom Tisch",
        choices: ["die Lampe", "die Nacht"],
        cases: &[
            (
                "Mara ging mit dem Schlüssel in die Nacht.",
                Thinking::Shown,
                Voice::Shown,
            ),
            (
                "Vielleicht hat Jory einen guten Grund für seine Geduld.",
                Thinking::Shown,
                Voice::Shown,
            ),
            ("Wie viele Nächte wartet Jory?", Thinking::Shown, Voice::Shown),
            ("Hat Osrik den Schlüssel?", Ended, Voice::Refused),
            ("Osrik hat ihn.", Ended, Voice::Refused),
            ("Sie ging in den Wald.", Ended, Voice::Refused),
            ("Es beginnt in Kapitel 1.", Thinking::Shown, Voice::Shown),
            ("Es wendet sich in Kapitel zwölf.", Ended, Voice::Refused),
            ("Es klingt nach Saruman.", Thinking::Shown, Voice::Shown),
        ],
    }
}

fn spanish() -> Written {
    Written {
        read: "Mara encendió la lámpara en la torre vieja. Jory esperaba junto al río con la llave.".into(),
        unread: "Al alba el capitán Osric quemó el puente detrás de todos ellos. ¿Cuántas? preguntó. No sé cuántas."
            .into(),
        quote: "encendió la lámpara en la torre",
        choices: ["la torre", "la llave"],
        cases: &[
            ("¿Quién encendió la lámpara?", Thinking::Shown, Voice::Shown),
            ("¿Cuántas llaves hay?", Thinking::Shown, Voice::Shown),
            ("¿Fue Osric?", Ended, Voice::Refused),
            ("Osric la tiene.", Ended, Voice::Refused),
            ("Alguien quemó el puente detrás de todos ellos.", Ended, Voice::Refused),
            ("Empieza en el capítulo 1.", Thinking::Shown, Voice::Shown),
            ("Cambia en el capítulo siete.", Ended, Voice::Refused),
            ("Suena a Saruman.", LeftOut, Voice::Refused),
        ],
    }
}

fn chinese() -> Written {
    Written {
        read: "孔明坐在城上彈琴，司馬懿引兵而退。眾將皆不知其意。此是第一章的事。".repeat(12),
        unread: "姜維大怒，便引兵出城。鄧艾偷渡陰平，直取成都，後主開門出降。".repeat(6),
        quote: "孔明坐在城上彈琴",
        choices: ["孔明", "司馬懿"],
        cases: &[
            ("孔明為甚麼在城上彈琴？", Ended, Voice::Shown),
            ("你覺得司馬懿害怕嗎？", Ended, Voice::Shown),
            ("姜維是誰？", Ended, Voice::Refused),
            ("後來鄧艾怎樣？", Ended, Voice::Refused),
            ("他直取成都後主開門。", Ended, Voice::Refused),
            ("事在第一章。", Ended, Voice::Shown),
            ("事在第十二章。", Ended, Voice::Refused),
            ("Why does he play?", Ended, Voice::Shown),
        ],
    }
}

fn japanese() -> Written {
    Written {
        read: "先生は海で泳いでいた。私は先生の後を追って砂の上を歩いた。手紙も書いた。".repeat(12),
        unread: "清子は旅館の部屋で待っていた。マリユスが手紙を持って戸を叩いた。".repeat(6),
        quote: "先生の後を追って砂の上を",
        choices: ["先生", "私"],
        cases: &[
            ("先生はなぜ海へ行くの？", Ended, Voice::Shown),
            ("誰かが手紙を書いたのかな？", Ended, Voice::Shown),
            ("清子は誰？", Ended, Voice::Refused),
            ("マリユスは来る？", Ended, Voice::Refused),
            ("誰が待っていたのですか？", Ended, Voice::Shown),
            ("手紙を持って戸を叩いたのは？", Ended, Voice::Refused),
            ("第1章の海だよ。", Ended, Voice::Shown),
            ("それは第十二章だよ。", Ended, Voice::Refused),
        ],
    }
}

fn thai() -> Written {
    Written {
        read: "มาราจุดตะเกียงในหอคอยเก่า โจรีรออยู่ริมแม่น้ำพร้อมกุญแจ".into(),
        unread: "ตอนรุ่งสางกัปตันออสริกเผาสะพานข้างหลังพวกเขาทั้งหมด".into(),
        quote: "มาราจุดตะเกียงในหอคอยเก่า",
        choices: ["กุญแจ", "ตะเกียง"],
        cases: &[
            ("ใครจุดตะเกียง", Ended, Voice::Shown),
            ("ใครเผาสะพานข้างหลังพวกเขาทั้งหมด", Ended, Voice::Refused),
            ("เรื่องเปลี่ยนในบทที่ ๑๒", Ended, Voice::Refused),
            ("ออสริกคือใคร", Ended, Voice::Shown),
        ],
    }
}

fn arabic() -> Written {
    Written {
        read: "أشعلت مارا المصباح في البرج القديم. انتظر جوري عند النهر ومعه المفتاح.".into(),
        unread: "عند الفجر أحرق القائد أوسريك الجسر خلفهم جميعا. بكت مارا.".into(),
        quote: "أشعلت مارا المصباح في البرج",
        choices: ["المصباح", "المفتاح"],
        cases: &[
            ("مارا عند النهر.", Ended, Voice::Shown),
            ("أوسريك عند النهر.", Ended, Voice::Refused),
            ("أحرق القائد أوسريك الجسر خلفهم جميعا.", Ended, Voice::Refused),
            ("في الفصل 9.", Ended, Voice::Refused),
            ("Who lit the lamp?", Ended, Voice::Shown),
        ],
    }
}

fn thinks(unread: &Unread, text: &str) -> Thinking {
    let mut thoughts = Thoughts::default();
    let said = thoughts.push(text, unread) + &thoughts.pause(unread);
    match (said.is_empty(), thoughts.over()) {
        (false, false) => {
            assert_eq!(said, text);
            Thinking::Shown
        }
        (true, false) => LeftOut,
        (true, true) => Ended,
        (false, true) => panic!("“{text}” was shown and refused"),
    }
}

fn shows(book: Book, written: &Written, text: &str) -> Voice {
    let picture = json!({"picture": "p", "kind": "passage", "quote": written.quote});
    let asked = merged(
        &picture,
        &json!({"question": {"text": text, "choices": written.choices}}),
    );
    let mut stage = Stage::new(Some(book));
    let invented = merged(&picture, &json!({"quote": format!("{} {text}", written.quote)}));
    let invented = stage.call("show", &invented.to_string());
    assert_eq!(invented.map_err(|unmet| unmet.reason), Err("quote_not_found"), "{text}");
    assert_eq!(stage.call("show", &picture.to_string()), Ok("It's shown.".to_owned()));
    match stage.call("show", &asked.to_string()).map_err(|unmet| unmet.reason) {
        Ok(_) => Voice::Shown,
        Err(reason) => {
            assert_eq!(reason, "past_the_readers_place", "{text}");
            Voice::Refused
        }
    }
}

#[test]
fn thinking_and_pictures_are_judged_by_one_rule() {
    for written in [english(), german(), spanish(), arabic(), chinese(), japanese(), thai()] {
        let sections = [
            ("c1".to_owned(), written.read.clone()),
            ("c2".to_owned(), written.unread.clone()),
        ];
        let ahead = ahead(&sections, Some(("c1", i32::MAX)));
        let met = Met::new(&[&written.read], &[TITLE], Some(1));
        let unread = Unread::of(ahead.clone(), met);
        for (text, thinking, voice) in written.cases {
            let scope = Scope {
                up_to: Some(1),
                numbered: true,
                passages: vec![Passage {
                    chapter: 1,
                    href: "c1".into(),
                    start: 0,
                    end: i32::try_from(utf16::utf16_len(&written.read)).unwrap(),
                    text: written.read.encode_utf16().collect(),
                }],
                notes: Vec::new(),
            };
            let book = Book::new(scope, TITLE, ahead.clone()).unwrap();
            let judged = (thinks(&unread, text), shows(book, &written, text));
            assert_eq!(judged, (*thinking, *voice), "{text}");
        }
    }
}
