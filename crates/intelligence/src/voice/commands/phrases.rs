use super::words::Word;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Says {
    Pause,
    Continue,
    Back,
    BareBack,
    Forward,
    Numbered,
    NextChapter,
    PreviousChapter,
    ChapterStart,
    Return,
    Bookmark,
    Undo,
    UndoNote,
    UndoBookmark,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Phrase {
    pub(super) says: Says,
    pub(super) pattern: &'static str,
}

const fn says(says: Says, pattern: &'static str) -> Phrase {
    Phrase { says, pattern }
}

pub(super) const FILLERS: [&str; 8] = ["um", "uh", "er", "erm", "hmm", "eh", "mm", "ah"];

pub(super) const COURTESIES: [&str; 31] = [
    "please",
    "wordperch",
    "hey",
    "ok",
    "okay",
    "now",
    "then",
    "and",
    "so",
    "just",
    "thanks",
    "thank you",
    "for me",
    "can you",
    "could you",
    "would you",
    "will you",
    "can we",
    "lets",
    "i want to",
    "i want you to",
    "id like to",
    "id like you to",
    "por favor",
    "gracias",
    "ahora",
    "vale",
    "oye",
    "puedes",
    "podrias",
    "quiero",
];

pub(super) const REFUSING: [&str; 13] = [
    "dont",
    "not",
    "never",
    "no",
    "nope",
    "wait",
    "cancel",
    "nevermind",
    "wont",
    "nunca",
    "espera",
    "cancela",
    "tampoco",
];

pub(super) const NOTES: &[&str] = &[
    "note that",
    "note down that",
    "note here that",
    "make|take|add|write|save|leave a|another|new note that|saying",
    "make|take|add|write|save|leave a|another|new note here that|saying",
    "write|jot down that",
    "anota|apunta|escribe que",
    "anota|apunta aqui que",
    "toma|haz nota de? que",
    "anade|agrega|crea|escribe|guarda|deja una nota que? dice|diga|diciendo que?",
];

pub(super) const BARE_NOTES: &[&str] = &[
    "note",
    "note this|down",
    "make|take|add|write|save|leave a|another|new note here?",
    "nota",
    "anota|apunta esto?",
    "toma|haz nota",
    "anade|agrega|crea|escribe|guarda|deja una nota aqui?",
];

pub(super) const AGREED: &[&str] = &[
    "yes",
    "yeah|yep|sure|ok|okay|confirm|correct",
    "yes|ok|okay save|keep|add it|that?",
    "save|keep|add it|that",
    "save the|my note",
    "yes|ok|okay go there|ahead|on?",
    "go there|ahead",
    "do it",
    "si por? favor?",
    "vale|claro|confirma|correcto",
    "si guardala|guardalo|anadela|adelante|ve|vamos",
    "guardala|guardalo|anadela|adelante",
    "guarda la nota",
];

pub(super) const REFUSED: &[&str] = &[
    "no thanks?",
    "no thank you",
    "nope|cancel|stop|nevermind",
    "no? dont save? it|that?",
    "dont save|keep|add|go? it|that|there?",
    "no? cancel it|that?",
    "never mind",
    "discard|forget it|that?",
    "stay here",
    "no gracias?",
    "cancela|cancelar|descartala|olvidalo|dejalo",
    "no? la|lo guardes",
    "no la|lo? guardes|anadas|vayas",
];

pub(super) const ALL: &[Phrase] = &[
    says(Says::Pause, "pause it|this|here|playback|reading?"),
    says(Says::Pause, "pause the reading|playback|book"),
    says(Says::Pause, "stop reading|playing|playback|here?"),
    says(Says::Pause, "stop reading|playing here|aloud"),
    says(Says::Pause, "pausa|pausalo|pausar la? lectura?"),
    says(Says::Pause, "haz una? pausa"),
    says(Says::Pause, "deja|para de leer"),
    says(Says::Continue, "continue|resume|play reading|playback|playing?"),
    says(Says::Continue, "play|continue|resume it|this|here|the? book?"),
    says(Says::Continue, "keep|start reading|playing aloud?"),
    says(Says::Continue, "read|carry on"),
    says(Says::Continue, "continua|sigue|reanuda la|con? la? lectura?"),
    says(Says::Continue, "continua|sigue|empieza a? leyendo|leer"),
    says(Says::BareBack, "go|move back"),
    says(Says::BareBack, "back up?"),
    says(Says::BareBack, "vuelve|retrocede atras?"),
    says(Says::BareBack, "ve atras"),
    says(
        Says::Back,
        "go|move|jump|skip? back|backward|backwards # paragraph|paragraphs|passage|passages",
    ),
    says(
        Says::Back,
        "go|move|jump|skip? back|backward|backwards by # paragraph|paragraphs|passage|passages",
    ),
    says(
        Says::Back,
        "go|move|jump|skip? back|to? to? the? previous|last paragraph|passage",
    ),
    says(Says::Back, "previous paragraph|passage"),
    says(
        Says::Back,
        "vuelve|ve|retrocede # parrafo|parrafos|pasaje|pasajes atras?",
    ),
    says(Says::Back, "# parrafo|parrafos|pasaje|pasajes atras"),
    says(Says::Back, "vuelve|ve|retrocede? al? parrafo|pasaje anterior"),
    says(Says::Forward, "go|move|jump|skip forward|forwards|ahead"),
    says(
        Says::Forward,
        "go|move|jump|skip? forward|forwards|ahead # paragraph|paragraphs|passage|passages",
    ),
    says(
        Says::Forward,
        "go|move|jump|skip? forward|forwards|ahead by # paragraph|paragraphs|passage|passages",
    ),
    says(Says::Forward, "skip # paragraph|paragraphs|passage|passages"),
    says(Says::Forward, "skip this|the paragraph|passage"),
    says(Says::Forward, "go|move|jump|skip? on? to? the? next paragraph|passage"),
    says(Says::Forward, "avanza|adelanta"),
    says(Says::Forward, "avanza|adelanta|salta # parrafo|parrafos|pasaje|pasajes"),
    says(Says::Forward, "# parrafo|parrafos|pasaje|pasajes adelante"),
    says(Says::Forward, "ve|salta? al? siguiente parrafo|pasaje"),
    says(
        Says::Numbered,
        "go|move|jump|skip|take|turn|open? me? back|ahead|forward? to? chapter number? #",
    ),
    says(
        Says::Numbered,
        "go|move|jump|skip|take|turn|open? me? back|ahead|forward? to? the? @ chapter",
    ),
    says(
        Says::Numbered,
        "ve|vuelve|salta|llevame|abre? al? el? capitulo numero? #",
    ),
    says(Says::Numbered, "ve|vuelve|salta|llevame|abre? al? el? capitulo @"),
    says(Says::Numbered, "ve|vuelve|salta|llevame|abre? al? el? @ capitulo"),
    says(
        Says::NextChapter,
        "go|move|jump|skip? ahead|forward|on? to? the? next chapter",
    ),
    says(Says::NextChapter, "skip this|the chapter"),
    says(Says::NextChapter, "ve|salta|pasa? al? siguiente|proximo capitulo"),
    says(Says::NextChapter, "ve|salta|pasa? al? capitulo siguiente"),
    says(
        Says::PreviousChapter,
        "go|move|jump|skip? back? to? the? previous|last chapter",
    ),
    says(Says::PreviousChapter, "go|move|jump? back # chapter"),
    says(Says::PreviousChapter, "ve|vuelve? al? capitulo anterior"),
    says(
        Says::ChapterStart,
        "go|move|jump? back? to? the? start|beginning|top of the|this chapter",
    ),
    says(Says::ChapterStart, "restart|start the|this chapter over|again?"),
    says(
        Says::ChapterStart,
        "ve|vuelve? al? principio|inicio|comienzo del|de este? capitulo",
    ),
    says(
        Says::Return,
        "go|take|bring|jump me? back to? where i was|left before?|off?",
    ),
    says(Says::Return, "back to where i was"),
    says(
        Says::Return,
        "go|take|return|jump me? back? to my? the? place|spot|last? place|spot?",
    ),
    says(Says::Return, "return there"),
    says(Says::Return, "vuelve|llevame|regresa a? donde estaba|iba antes?"),
    says(Says::Return, "vuelve|regresa a mi lugar|sitio"),
    says(Says::Bookmark, "bookmark this|it|here?"),
    says(
        Says::Bookmark,
        "bookmark|mark this|the page|passage|paragraph|place|spot|point",
    ),
    says(Says::Bookmark, "bookmark my place|spot"),
    says(
        Says::Bookmark,
        "add|put|make|set|save|create|leave|drop a bookmark here?",
    ),
    says(
        Says::Bookmark,
        "add|put|make|set|save|create|leave|drop a bookmark on|at|to this page|passage|paragraph|place|spot",
    ),
    says(Says::Bookmark, "save|mark my|this place|spot"),
    says(Says::Bookmark, "marca esto|aqui"),
    says(
        Says::Bookmark,
        "marca esta|este|la|el pagina|pasaje|parrafo|lugar|sitio",
    ),
    says(Says::Bookmark, "anade|agrega|pon|crea|guarda|deja un marcador aqui?"),
    says(Says::Bookmark, "guarda mi|este lugar|sitio"),
    says(Says::Undo, "undo it|that|this?"),
    says(Says::Undo, "undo the last one|thing|action"),
    says(Says::Undo, "remove|delete that|it"),
    says(Says::Undo, "deshaz|deshazlo|deshacer eso|esto?"),
    says(Says::Undo, "borralo|borrala|quitalo|quitala"),
    says(Says::UndoNote, "undo|remove|delete the|that|my last? note"),
    says(Says::UndoNote, "deshaz|borra|quita la|esa|mi ultima? nota"),
    says(Says::UndoBookmark, "undo|remove|delete the|that|my last? bookmark"),
    says(Says::UndoBookmark, "deshaz|borra|quita el|ese|mi ultimo? marcador"),
];

const PLAYING: &[&[&str]] = &[
    &["and", "play"],
    &["and", "play", "it"],
    &["and", "play", "from", "there"],
    &["and", "start", "reading"],
    &["and", "start", "playing"],
    &["and", "keep", "reading"],
    &["and", "continue"],
    &["and", "continue", "reading"],
    &["and", "resume"],
    &["and", "read"],
    &["and", "read", "it"],
    &["and", "read", "from", "there"],
    &["y", "sigue"],
    &["y", "sigue", "leyendo"],
    &["y", "continua"],
    &["y", "lee"],
    &["y", "reproduce"],
];

pub(super) fn before_playing(words: &[Word]) -> Option<&[Word]> {
    PLAYING.iter().find_map(|tail| {
        let at = words.len().checked_sub(tail.len())?;
        let (before, said) = words.split_at_checked(at)?;
        (!before.is_empty() && said.iter().map(|word| word.text.as_str()).eq(tail.iter().copied())).then_some(before)
    })
}
