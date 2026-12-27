use super::phrases::REFUSING;
use super::words::{Word, clauses, number, ordinal, plain};
use super::{Asked, Chapter, Command, Unclear, agreed, read, unfinished};

const LONGEST: usize = 16;
const UNCOUNTED: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judged {
    Asked { command: Command, plays: bool, sure: bool },
    Unclear(Unclear),
    NotAsked,
}

type Cue = (&'static str, &'static str);

const PAUSE: &[Cue] = &[
    ("pause pausa hush shush silencio", ""),
    (
        "stop quit hold para deten detente deja",
        "reading playing playback narration audio aloud book voice here leer leyendo lectura audio libro voz",
    ),
];
const CONTINUE: &[Cue] = &[(
    "play read resume continue start keep carry begin lee sigue continua reanuda reproduce empieza",
    "reading aloud read playing play me book narration on leyendo leer lectura libro voz lee leeme",
)];
const BACK: &[Cue] = &[(
    "go move jump skip scoot rewind back step take turn scroll run vuelve ve retrocede regresa salta",
    "back backward backwards previous earlier rewind up atras anterior retrocede",
)];
const FORWARD: &[Cue] = &[(
    "go move jump skip scoot step take turn scroll forward next advance ve avanza adelanta salta pasa",
    "next forward forwards ahead skip advance further siguiente proximo adelante avanza adelanta",
)];
const CHAPTER: &[Cue] = &[(
    "go move jump skip take turn open bring show get start restart back next previous head flip \
     ve vuelve salta llevame abre pasa empieza regresa",
    "chapter chapters beginning start prologue epilogue part section top \
     capitulo principio inicio prologo epilogo parte seccion",
)];
const RETURN: &[Cue] = &[(
    "go take bring put get return jump back send vuelve llevame regresa devuelveme",
    "back return was left place spot before estaba iba antes lugar sitio",
)];
const BOOKMARK: &[Cue] = &[(
    "bookmark mark save add put drop remember keep flag make set leave create marca guarda anade agrega pon deja crea",
    "bookmark mark place spot page here this passage paragraph marcador marca pagina lugar sitio aqui esto pasaje parrafo",
)];
const NOTE: &[Cue] = &[(
    "note write jot add make take save remember record put leave create \
     anota apunta escribe anade agrega toma haz guarda recuerda deja crea",
    "",
)];
const UNDO: &[Cue] = &[(
    "undo remove delete take scrap forget reverse revert erase deshaz borra quita elimina",
    "undo that it this note bookmark last one deshaz eso esto esa ese nota marcador ultima ultimo",
)];

const POLITE: &str = "can could would will puedes podrias";
const JOINING: &str = "and then but y luego despues pero";
const HESITATING: &str = "no nope wait espera";
const LEADING: &str = "yes yeah yep sure right alright great perfect cool well actually maybe oh sorry instead si bueno \
                       perfecto pues claro";
const ONWARD: &str = "next following ahead forward on siguiente proximo";
const BEFORE: &str = "previous last before back anterior";
const TOP: &str = "start beginning top over again restart principio inicio empieza";

#[derive(Debug, Default)]
struct Sentence {
    question: bool,
    clauses: Vec<Vec<Word>>,
}

fn among(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|listed| listed == word)
}

fn any(list: &str, words: &[Word]) -> bool {
    words.iter().any(|word| among(list, &word.text))
}

fn refuses(words: &[Word]) -> bool {
    words.iter().any(|word| REFUSING.contains(&word.text.as_str()))
}

const fn cues(command: &Command) -> &'static [Cue] {
    match command {
        Command::Pause => PAUSE,
        Command::Continue => CONTINUE,
        Command::Back { .. } => BACK,
        Command::Forward { .. } => FORWARD,
        Command::Chapter(_) => CHAPTER,
        Command::Return => RETURN,
        Command::Bookmark => BOOKMARK,
        Command::Note(_) => NOTE,
        Command::Undo(_) => UNDO,
    }
}

fn sentences(line: &str) -> Vec<Sentence> {
    let mut all = vec![Sentence::default()];
    let (mut from, end) = (0, line.len());
    let marks = line.char_indices().filter(|(_, mark)| {
        matches!(
            mark,
            '.' | '!' | '?' | ';' | '\n' | ',' | ':' | '–' | '—' | '(' | ')' | '"' | '“' | '”' | '«' | '»'
        )
    });
    for (at, mark) in marks.chain(std::iter::once((end, '.'))) {
        let words = clauses(line.get(from..at).unwrap_or_default());
        from = (at + mark.len_utf8()).min(end);
        let Some(sentence) = all.last_mut() else { continue };
        let split = words.split(|word| among(JOINING, &word.text));
        sentence
            .clauses
            .extend(split.filter(|clause| !clause.is_empty()).map(<[Word]>::to_vec));
        if matches!(mark, '.' | '!' | '?' | ';' | '\n') {
            sentence.question = mark == '?';
            all.push(Sentence::default());
        }
    }
    all.retain(|sentence| !sentence.clauses.is_empty());
    all
}

fn opening(clause: &[Word]) -> &[Word] {
    let mut words = plain(clause);
    while let Some((first, rest)) = words.split_first()
        && among(LEADING, &first.text)
    {
        words = plain(rest);
    }
    words
}

fn cued(cues: &[Cue], clause: &[Word]) -> bool {
    let words = opening(clause);
    let Some(first) = words.first().filter(|_| words.len() <= LONGEST) else {
        return false;
    };
    cues.iter()
        .any(|(openers, needs)| among(openers, &first.text) && (needs.is_empty() || any(needs, words)))
}

impl Sentence {
    fn wonders(&self, asking: usize) -> bool {
        let politely = |at: usize| {
            let opens = self.clauses.get(at).and_then(|clause| opening_word(clause));
            opens.is_some_and(|word| among(POLITE, word))
        };
        let tagged = self.clauses.last().is_some_and(|clause| clause.len() == 2) && politely(self.clauses.len() - 1);
        self.question && !politely(0) && !politely(asking) && !tagged
    }

    fn asks(&self, cues: &[Cue]) -> bool {
        let asking = self.clauses.iter().position(|clause| cued(cues, clause));
        asking.is_some_and(|at| {
            let (before, asked) = self.clauses.split_at(at);
            let hesitates = |clause: &Vec<Word>| clause.iter().all(|word| among(HESITATING, &word.text));
            !self.wonders(at)
                && !asked.iter().any(|clause| refuses(clause))
                && !before.iter().any(|clause| refuses(clause) && !hesitates(clause))
        })
    }
}

fn opening_word(clause: &[Word]) -> Option<&str> {
    let first = clause.iter().find(|word| !among(LEADING, &word.text));
    first.map(|word| word.text.as_str())
}

fn asks(sentences: &[Sentence], cues: &[Cue]) -> bool {
    let asked = sentences.iter().rposition(|sentence| sentence.asks(cues));
    asked.and_then(|at| sentences.get(at + 1..)).is_some_and(|after| {
        let mut later = after.iter().flat_map(|sentence| &sentence.clauses);
        !later.any(|clause| refuses(clause))
    })
}

fn numbers(words: &[Word]) -> Vec<u32> {
    let mut found = Vec::new();
    let mut left = words;
    while let Some((first, rest)) = left.split_first() {
        let said = (!among("a an un una", &first.text))
            .then(|| number(left).or_else(|| ordinal(left)))
            .flatten();
        left = match said {
            Some((number, used)) => {
                found.push(number);
                left.get(used..).unwrap_or_default()
            }
            None => rest,
        };
    }
    found
}

fn named(command: &Command, words: &[Word]) -> bool {
    match command {
        Command::Back { passages, .. } | Command::Forward { passages } => {
            let said = numbers(words);
            said.contains(passages) || said.is_empty() && *passages <= UNCOUNTED
        }
        Command::Chapter(Chapter::Numbered(number)) => numbers(words).contains(number),
        Command::Chapter(Chapter::Listed(_)) => false,
        Command::Chapter(Chapter::Next) => any(ONWARD, words),
        Command::Chapter(Chapter::Previous) => any(BEFORE, words),
        Command::Chapter(Chapter::Start) => any(TOP, words),
        Command::Pause
        | Command::Continue
        | Command::Return
        | Command::Bookmark
        | Command::Note(_)
        | Command::Undo(_) => true,
    }
}

fn by_number(words: &[Word]) -> Option<u32> {
    let chapter = |word: &Word| matches!(word.text.as_str(), "chapter" | "capitulo");
    let at = words.iter().position(chapter)?;
    let (before, after) = (words.get(..at)?, words.get(at + 1..)?);
    let counted = |word: &Word| !among("a an un una", &word.text);
    let after = after
        .first()
        .filter(|word| counted(word))
        .and_then(|_| number(after).or_else(|| ordinal(after)));
    let before = || ordinal(before.get(at.checked_sub(1)?..)?);
    after.or_else(before).map(|(number, _)| number)
}

fn as_said(wanted: &Command, words: &[Word]) -> Command {
    match (wanted, by_number(words)) {
        (Command::Chapter(Chapter::Listed(_)), Some(number)) => Command::Chapter(Chapter::Numbered(number)),
        _ => wanted.clone(),
    }
}

fn own_words(line: &str, note: &str) -> Judged {
    let (said, wanted) = (clauses(line), clauses(note));
    if wanted.is_empty() {
        return Judged::Unclear(Unclear::Words);
    }
    let same = |run: &[Word]| {
        run.iter()
            .map(|word| &word.text)
            .eq(wanted.iter().map(|word| &word.text))
    };
    let Some(at) = said.windows(wanted.len()).position(same).filter(|at| *at > 0) else {
        return Judged::NotAsked;
    };
    let from = said.get(at - 1).map_or(0, |word| word.end);
    let to = said.get(at + wanted.len() - 1).map_or(line.len(), |word| word.end);
    let before = sentences(line.get(..from).unwrap_or_default());
    if !asks(&before, NOTE) || before.iter().flat_map(|s| &s.clauses).any(|clause| refuses(clause)) {
        return Judged::NotAsked;
    }
    let body = line.get(from..to).unwrap_or_default();
    let body = body.trim_start_matches(|letter: char| !letter.is_alphanumeric());
    Judged::Asked {
        command: Command::Note(body.to_owned()),
        plays: false,
        sure: true,
    }
}

pub fn judge(line: &str, wanted: &Command, plays: bool) -> Judged {
    match read(line, wanted.name()) {
        Asked::Clearly { command, plays } => {
            let either = matches!(command, Command::Back { bare: true, .. }) && *wanted == Command::Return;
            return if either || command.agrees(wanted.name()) {
                Judged::Asked {
                    command,
                    plays,
                    sure: true,
                }
            } else {
                Judged::NotAsked
            };
        }
        Asked::Unclearly(Unclear::Words) => {
            return match wanted {
                Command::Note(_) => Judged::Unclear(Unclear::Words),
                Command::Pause
                | Command::Continue
                | Command::Back { .. }
                | Command::Forward { .. }
                | Command::Chapter(_)
                | Command::Return
                | Command::Bookmark
                | Command::Undo(_) => Judged::NotAsked,
            };
        }
        Asked::Unclearly(_) | Asked::Declined => {}
    }
    if let Command::Note(words) = wanted {
        return own_words(line, words);
    }
    if unfinished(line) {
        return Judged::Unclear(Unclear::Action);
    }
    let said = sentences(line);
    if asks(&said, cues(wanted)) {
        let words = clauses(line);
        let command = as_said(wanted, &words);
        return Judged::Asked {
            plays: plays && command.moves() && asks(&said, CONTINUE),
            sure: named(&command, &words),
            command,
        };
    }
    if agreed(line) == Some(true) {
        return Judged::Asked {
            command: wanted.clone(),
            plays: false,
            sure: false,
        };
    }
    Judged::NotAsked
}
