use super::check::Shape;
use super::picture::Kind;

pub(super) const CATALOG: &str = "https://wordperch.app/a2ui/stage/1";

pub(super) const EVERY: &[(&str, Shape)] = &[(
    "ask",
    Shape::Row(&[
        ("text", Shape::Text(240)),
        (
            "choices",
            Shape::Rows(4, &[("id", Shape::Text(80)), ("text", Shape::Text(120))]),
        ),
    ]),
)];

const PASSAGE: &[(&str, Shape)] = &[
    ("heading", Shape::Text(80)),
    ("text", Shape::Text(1400)),
    ("quote", Shape::Text(600)),
    ("lifted", Shape::Flag),
    ("lit", Shape::Text(600)),
    ("echo", Shape::Text(600)),
    ("echoFrom", Shape::Text(80)),
];

const EDGE: &[(&str, Shape)] = &[
    ("title", Shape::Text(80)),
    (
        "chapters",
        Shape::Rows(
            400,
            &[
                ("number", Shape::Number(1.0, 10_000.0)),
                ("title", Shape::Text(80)),
                ("size", Shape::Number(0.0, 1.0)),
            ],
        ),
    ),
    (
        "people",
        Shape::Rows(
            2,
            &[
                ("id", Shape::Text(80)),
                ("name", Shape::Text(80)),
                (
                    "on",
                    Shape::Rows(
                        200,
                        &[
                            ("chapter", Shape::Number(1.0, 10_000.0)),
                            ("at", Shape::Number(0.0, 1.0)),
                            ("much", Shape::Number(0.0, 1.0)),
                        ],
                    ),
                ),
            ],
        ),
    ),
    (
        "moments",
        Shape::Rows(
            8,
            &[
                ("id", Shape::Text(80)),
                ("who", Shape::Names(2)),
                ("chapter", Shape::Number(1.0, 10_000.0)),
                ("at", Shape::Number(0.0, 1.0)),
                ("quote", Shape::Text(600)),
            ],
        ),
    ),
    ("open", Shape::Text(80)),
    ("left", Shape::Number(0.0, 1.0)),
];

const TIES: &[(&str, Shape)] = &[
    ("title", Shape::Text(80)),
    (
        "nodes",
        Shape::Rows(
            12,
            &[
                ("id", Shape::Text(80)),
                ("name", Shape::Text(80)),
                ("detail", Shape::Text(160)),
                ("line", Shape::Text(600)),
            ],
        ),
    ),
    (
        "links",
        Shape::Rows(
            16,
            &[
                ("from", Shape::Text(80)),
                ("to", Shape::Text(80)),
                ("label", Shape::Text(80)),
                ("kind", Shape::One(&["tie", "cause"])),
                ("source", Shape::One(&["quoted", "reading", "whatif"])),
            ],
        ),
    ),
    ("focus", Shape::Text(80)),
    ("shape", Shape::One(&["web", "ring"])),
    ("blanks", Shape::Names(12)),
    ("lit", Shape::Names(12)),
];

const PLACE: &[(&str, Shape)] = &[
    ("line", Shape::Text(600)),
    (
        "waters",
        Shape::Rows(4, &[("path", Shape::Path(24)), ("width", Shape::Number(1.0, 100.0))]),
    ),
    (
        "ways",
        Shape::Rows(
            10,
            &[
                ("id", Shape::Text(80)),
                ("path", Shape::Path(24)),
                ("state", Shape::One(&["there", "gone", "imagined"])),
            ],
        ),
    ),
    (
        "places",
        Shape::Rows(
            12,
            &[
                ("id", Shape::Text(80)),
                ("name", Shape::Text(80)),
                ("x", Shape::Number(0.0, 100.0)),
                ("y", Shape::Number(0.0, 130.0)),
            ],
        ),
    ),
    (
        "people",
        Shape::Rows(
            12,
            &[
                ("id", Shape::Text(80)),
                ("name", Shape::Text(80)),
                ("at", Shape::Text(80)),
            ],
        ),
    ),
    ("rise", Shape::Number(0.0, 1.0)),
    ("focus", Shape::Text(80)),
];

const COUNT: &[(&str, Shape)] = &[
    ("line", Shape::Text(600)),
    ("one", Shape::Text(80)),
    ("many", Shape::Text(80)),
    ("start", Shape::Number(-1_000_000_000_000.0, 1_000_000_000_000.0)),
    ("every", Shape::Number(-1_000_000_000_000.0, 1_000_000_000_000.0)),
    ("unit", Shape::Text(80)),
    ("time", Shape::Number(-1_000_000_000_000.0, 1_000_000_000_000.0)),
    ("end", Shape::Number(-1_000_000_000_000.0, 1_000_000_000_000.0)),
    ("kept", Shape::Number(0.0, 1.0)),
    ("hidden", Shape::Flag),
    (
        "control",
        Shape::Row(&[
            ("id", Shape::Text(80)),
            ("label", Shape::Text(80)),
            ("value", Shape::Number(-1_000_000_000_000.0, 1_000_000_000_000.0)),
            ("min", Shape::Number(-1_000_000_000_000.0, 1_000_000_000_000.0)),
            ("max", Shape::Number(-1_000_000_000_000.0, 1_000_000_000_000.0)),
            ("step", Shape::Number(-1_000_000_000_000.0, 1_000_000_000_000.0)),
            ("per", Shape::Number(-1_000_000_000_000.0, 1_000_000_000_000.0)),
        ]),
    ),
];

pub(super) const fn fields(kind: Kind) -> &'static [(&'static str, Shape)] {
    match kind {
        Kind::Passage => PASSAGE,
        Kind::Edge => EDGE,
        Kind::Ties => TIES,
        Kind::Place => PLACE,
        Kind::Count => COUNT,
    }
}

pub(super) const fn told_by_agent(kind: Kind) -> bool {
    matches!(kind, Kind::Place | Kind::Count)
}
