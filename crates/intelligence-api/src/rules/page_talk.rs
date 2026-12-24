use wordperch_core::utf16;

const WRITES: &str = "write jot note notes put add save keep file make create start draft \
    change rewrite reword rephrase edit fix correct replace shorten expand update tidy organize organise clean split merge \
    move link connect join rename call title turn undo revert delete remove erase scrap restore bring \
    escribe escribir apunta anota añade agrega pon guarda crea haz cambia corrige mueve enlaza une borra quita deshaz \
    écris écrire note ajoute mets garde crée fais change corrige déplace relie supprime efface annule \
    schreib schreibe notiere notier füge setz setze speichere erstelle mach ändere korrigiere verschiebe verknüpfe \
    lösche entferne \
    scrivi annota aggiungi metti salva crea fai cambia correggi sposta collega cancella togli annulla \
    escreve anota adiciona põe coloca guarda cria faz muda corrige move liga apaga desfaz";
const ALONE: &str = "undo revert jot link enlaza relie verknüpfe collega deshaz annule annulla desfaz";
const WRITTEN: &str = "note notes page pages notebook journal list heading title line lines block down \
    nota notas página páginas cuaderno lista título línea \
    carnet titre ligne \
    notiz notizen seite notizbuch liste überschrift zeile \
    pagina quaderno titolo riga \
    caderno linha";
const LEADS: &str = "please can could would will you just also then and now maybe actually ok okay so yes yeah yep sure \
    right great perfect well oh no wait lets let us i want need like id love to go ahead help me kindly hey \
    por favor puedes podrías y luego quiero que sí bueno \
    sil te vous plaît peux pouvez tu et je veux voudrais que oui \
    bitte kannst könntest du und ich möchte will dass ja \
    puoi potresti e voglio per favore sì \
    pode podes você eu quero sim";
const POLITE: &str = "can could would will puedes podrías peux pouvez kannst könntest puoi potresti pode podes";
const ASKING: &str = "what who whom whose why how when where which is are was were do does did has have had am \
    should shall may might \
    qué quién quiénes cómo cuándo dónde cuál por \
    quoi qui pourquoi comment quand où quel quelle est \
    was wer warum wie wann wo welche ist \
    cosa chi perché come quando dove quale \
    quem como onde qual";
const REFUSES: &str = "dont not never stop nevermind forget cancel leave no nunca jamás para \
    pas jamais arrête nicht nie stopp halt non mai basta não nunca pare";
const AGREES: &str = "yes yeah yep yup sure ok okay please exactly right perfect sí claro oui ja sì sim certo genau";

const KEPT: &str = "note notes notebook rule rules page pages card cards summary summaries quote quotes quotation quotations \
    question questions sentence sentences line lines wording layout \
    nota notas cuaderno regla reglas página páginas tarjeta tarjetas resumen cita citas pregunta preguntas frase frases \
    règle règles carnet fiche fiches résumé citation citations phrase phrases \
    notiz notizen regel regeln seite seiten karte karten zusammenfassung zitat zitate frage fragen satz sätze \
    appunto appunti regola regole pagina pagine scheda schede riassunto citazione citazioni domanda domande frasi \
    regra regras cartão cartões resumo citação citações pergunta perguntas";
const MANNER: &str = "always never only every each just instead from keep make write want like love prefer need use put add start \
    include leave skip avoid stop remove change drop short shorter long longer simple simpler plain more less fewer no \
    siempre nunca solo cada quiero prefiero usa escribe haz pon corto cortas largo largas más menos sin no quita cambia \
    toujours jamais seulement chaque veux préfère utilise écris fais mets court courtes long longues plus moins sans pas enlève change \
    immer nie nur jede jeden will möchte lieber nutze schreib mach kurz kurze lang lange mehr weniger ohne keine nicht entferne ändere \
    sempre mai solo ogni voglio preferisco usa scrivi fai metti corto brevi lungo lunghi più meno senza non togli cambia \
    só cada quero prefiro escreve faz põe curto curtas longo longas mais menos sem não tira muda";
const BACKS_OUT: &str =
    "nevermind forget cancel stop wait olvida cancela para oublie annule vergiss stopp dimentica annulla esquece";

const LONGEST: usize = 4_000;
const TELLS: usize = 3;

struct Sentence {
    words: Vec<String>,
    question: bool,
}

fn among(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|listed| listed == word)
}

fn words(text: &str) -> Vec<String> {
    let plain = text.to_lowercase().replace(['\u{2019}', '\''], "");
    plain
        .split(|c: char| !utf16::is_letter_or_digit(c))
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn sentences(said: &str) -> Vec<Sentence> {
    let said = utf16::take(said, LONGEST);
    let ends = |c: char| matches!(c, '.' | '!' | '?' | ';' | '\n' | '\u{ff1f}' | '\u{3002}' | '\u{ff01}');
    let read = said.split_inclusive(ends).map(|sentence| Sentence {
        words: words(sentence),
        question: sentence.trim_end().ends_with(['?', '\u{ff1f}']),
    });
    read.filter(|sentence| !sentence.words.is_empty()).collect()
}

impl Sentence {
    fn opener(&self) -> Option<&str> {
        let skipped = |word: &&String| among(LEADS, word) && !among(POLITE, word);
        self.words.iter().find(|word| !skipped(word)).map(String::as_str)
    }

    fn cue(&self) -> Option<usize> {
        let at = self.words.iter().position(|word| !among(LEADS, word))?;
        self.words.get(at).is_some_and(|word| among(WRITES, word)).then_some(at)
    }

    fn wonders(&self) -> bool {
        let opener = self.opener().unwrap_or_default();
        let polite = among(POLITE, opener) && self.cue().is_some();
        !polite && (self.question || among(ASKING, opener) || among(POLITE, opener))
    }

    fn refuses(&self) -> bool {
        let negated = |word: &String| among("dont not never nunca pas jamais nicht nie non mai não", word);
        let opener = self
            .words
            .iter()
            .find(|word| !among("please ok okay so well oh and", word));
        let opens = opener.is_some_and(|word| among(REFUSES, word));
        opens && self.cue().is_none_or(|at| self.words.iter().take(at).any(negated))
    }

    fn orders(&self, open: bool) -> bool {
        let Some(at) = self.cue().filter(|_| !self.refuses() && !self.wonders()) else {
            return false;
        };
        let verb = self.words.get(at).map_or("", String::as_str);
        let rest = self.words.get(at + 1..).unwrap_or_default();
        open || among(ALONE, verb) || verb == "note" && !rest.is_empty() || rest.iter().any(|word| among(WRITTEN, word))
    }

    fn tells(&self) -> bool {
        !self.wonders() && !self.refuses() && self.words.len() >= TELLS
    }

    fn agrees(&self) -> bool {
        !self.question && self.words.first().is_some_and(|word| among(AGREES, word))
    }
}

pub fn asks_to_write(said: &str) -> bool {
    settled(&sentences(said), |sentence| sentence.orders(false))
}

pub fn writes_on_a_page(said: &str) -> bool {
    settled(&sentences(said), |sentence| {
        sentence.orders(true) || sentence.tells() || sentence.agrees()
    })
}

pub fn answers_about_writing(asked: &str, question: &str, said: &str) -> bool {
    let wondered = sentences(question).last().is_some_and(|sentence| sentence.question);
    wondered && asks_to_write(asked) && settled(&sentences(said), |sentence| !sentence.wonders())
}

impl Sentence {
    fn holds(&self, list: &str) -> bool {
        self.words.iter().any(|word| among(list, word))
    }

    fn backs_out(&self) -> bool {
        let first = self.words.iter().find(|word| !among("no ok okay oh well please", word));
        let never_mind = self.words.windows(2).any(|pair| pair == ["never", "mind"]);
        never_mind
            || first.is_none()
            || first.is_some_and(|word| among(BACKS_OUT, word))
            || self.words.len() <= TELLS && self.refuses()
    }

    fn keeps_notes(&self) -> bool {
        let polite = self.opener().is_some_and(|opener| among(POLITE, opener));
        (polite || !self.wonders()) && self.holds(KEPT) && self.holds(MANNER) && !self.backs_out()
    }
}

pub fn says_how_notes_are_kept(said: &str) -> bool {
    let said = sentences(said);
    let at = said.iter().rposition(Sentence::keeps_notes);
    at.is_some_and(|at| !said.iter().skip(at + 1).any(Sentence::backs_out))
}

pub fn settles_how_notes_are_kept(asked: &str, question: &str, said: &str) -> bool {
    let question = sentences(question);
    let wondered = question.last().is_some_and(|last| last.question);
    let about_notes = question.iter().any(|sentence| sentence.holds(KEPT)) || says_how_notes_are_kept(asked);
    let said = sentences(said);
    let answers = said.iter().any(|sentence| !sentence.wonders());
    wondered && about_notes && answers && !said.iter().any(Sentence::backs_out)
}

pub fn says_yes(question: &str, said: &str) -> bool {
    let wondered = sentences(question).iter().any(|sentence| sentence.question);
    let agrees = |sentence: &Sentence| sentence.agrees() || sentence.orders(true);
    wondered && settled(&sentences(said), agrees)
}

fn settled(said: &[Sentence], asks: impl Fn(&Sentence) -> bool) -> bool {
    let asked = said.iter().rposition(asks);
    asked.is_some_and(|at| !said.iter().skip(at).any(Sentence::refuses))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_writes_only_when_it_is_told_to() {
        for said in [
            "Write that in my notes.",
            "Can you make a note of that?",
            "Please add this to my page about Mara",
            "I want you to start a page about the lamp.",
            "Note that Mara lied to her brother.",
            "That's good. Put it on the page about the tide.",
            "Undo that.",
            "Move that line under the heading.",
            "Escribe eso en mis notas.",
            "Ajoute ça à la page de Mara.",
            "Schreib das auf die Seite über Mara.",
        ] {
            assert!(asks_to_write(said), "{said}");
        }
        for said in [
            "",
            "Who is Mara?",
            "What did I write in my notes about Mara?",
            "Did you add that to my notes?",
            "I think Mara knew about the ferry.",
            "Don't write that in my notes.",
            "Write that in my notes. No, don't.",
            "Summarise chapter three.",
            "The book says: write it in the notes.",
            "Is there a page about the lamp?",
            "Tell me what the note in the bottle says.",
        ] {
            assert!(!asks_to_write(said), "{said}");
        }
    }

    #[test]
    fn talking_to_an_open_page_tells_it_what_to_say() {
        for said in [
            "I think Mara trusts the map because it was her mother's.",
            "Say clings to, not trusts.",
            "Yes.",
            "Change that line.",
            "Could you move that up?",
            "No, make it shorter.",
            "Undo that",
        ] {
            assert!(writes_on_a_page(said), "{said}");
        }
        for said in [
            "",
            "Mm.",
            "Who is Tomas?",
            "What does the passage say",
            "Can you hear me?",
            "Don't write that down.",
            "Stop.",
            "I think she lied. No, don't write that.",
            "Read me what the note says?",
        ] {
            assert!(!writes_on_a_page(said), "{said}");
        }
    }

    #[test]
    fn a_rule_is_kept_only_when_the_reader_says_how_they_want_their_notes() {
        for said in [
            "Keep my notes short.",
            "Never write about the weather in my notes.",
            "From now on, always keep the exact quote.",
            "I want one idea in each note. That's it.",
            "Can you make my notes simpler?",
            "Don't use long sentences.",
            "Quiero notas más cortas.",
            "Ich will kurze Notizen.",
        ] {
            assert!(says_how_notes_are_kept(said), "{said}");
        }
        for said in [
            "",
            "Who is Mara?",
            "What are my rules?",
            "I think Mara lied.",
            "I don't know how to take notes.",
            "Keep my notes short. No, forget it.",
            "Never mind the notes.",
        ] {
            assert!(!says_how_notes_are_kept(said), "{said}");
        }
        let offer = "One short sentence for each note could suit you. Shall I keep them that way?";
        for said in ["Yes.", "Yes please, that sounds good", "The first one."] {
            assert!(
                settles_how_notes_are_kept("I don't know how to take notes.", offer, said),
                "{said}"
            );
        }
        for said in ["No.", "What would that look like?", "Never mind."] {
            assert!(
                !settles_how_notes_are_kept("I don't know how to take notes.", offer, said),
                "{said}"
            );
        }
        assert!(!settles_how_notes_are_kept(
            "Who is Mara?",
            "Which Mara?",
            "The first one."
        ));
    }

    #[test]
    fn only_a_yes_to_a_question_keeps_what_was_shown() {
        let asked = "It would be one line shorter. Shall I change the page?";
        for said in ["Yes.", "Sure, go ahead", "Keep it.", "Sí"] {
            assert!(says_yes(asked, said), "{said}");
        }
        for said in [
            "No.",
            "What else would change?",
            "Hmm.",
            "Yes. No, stop.",
            "Don't change it.",
        ] {
            assert!(!says_yes(asked, said), "{said}");
        }
        assert!(!says_yes("It would be one line shorter.", "Yes."));
    }

    #[test]
    fn an_answer_to_the_agents_question_finishes_what_was_asked() {
        let asked = "Put that in my notes.";
        assert!(answers_about_writing(asked, "On which page?", "The one about Mara."));
        assert!(!answers_about_writing(asked, "On which page?", "Who is Mara?"));
        assert!(!answers_about_writing(asked, "On which page?", "Never mind."));
        assert!(!answers_about_writing(asked, "Done.", "The one about Mara."));
        assert!(!answers_about_writing("Who is Mara?", "Which one?", "The first one."));
    }
}
