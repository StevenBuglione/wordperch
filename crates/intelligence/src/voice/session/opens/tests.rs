use super::*;

const SECOND: Duration = Duration::from_secs(1);

fn opens(purpose: Purpose) -> Opens {
    Opens::with(purpose, true, "en", 10)
}

fn says(opens: &mut Opens, answer: u32, text: &str, seconds: usize, now: Instant) {
    opens.answered(answer, text, false, now);
    opens.sounded(seconds * 48_000, now);
    opens.answered(answer, text, true, now);
}

#[test]
fn silence_after_the_closing_question_ends_without_another_word() {
    let (mut opens, start) = (opens(Purpose::CatchUp), Instant::now());
    assert_eq!(opens.wakes(start), None, "the recap hasn't begun");
    says(&mut opens, 1, "Jory rings the bell. Ready to go on?", 25, start);
    assert_eq!(
        opens.wakes(start),
        Some(SECOND * 35),
        "ten seconds after its last sound"
    );
    assert_eq!(opens.wakes(start + SECOND * 36), Some(Duration::ZERO));
    assert_eq!(opens.offers(), None);
}

#[test]
fn a_recap_that_forgot_to_ask_offers_once() {
    let (mut opens, start) = (opens(Purpose::CatchUp), Instant::now());
    says(&mut opens, 1, "Jory rings the bell.", 25, start);
    assert_eq!(opens.offers(), Some(purpose::SILENT));
    assert_eq!(opens.wakes(start), None, "it waits for that offer to be said");
    says(&mut opens, 2, "We can go on now.", 2, start);
    assert_eq!(opens.offers(), None, "never twice");
}

#[test]
fn an_offer_after_a_silence_keeps_the_language_the_reader_changed_to() {
    let (mut opens, start) = (Opens::with(Purpose::CatchUp, true, "en", 10), Instant::now());
    assert!(opens.lines[0].ends_with("Speak English."));
    says(&mut opens, 1, "Jory rings the bell.", 25, start);
    opens.heard("¿Quién es Jory?", true, start);
    says(&mut opens, 2, "El guardián del puente.", 3, start);
    let offer = opens.offers().unwrap();
    assert!(offer.ends_with("the language the two of you spoke last, not in the language of this note."));
    assert!(!offer.contains("English"), "{offer}");
}

#[test]
fn a_reader_who_is_remembering_gets_longer_and_then_one_offer() {
    let (mut opens, start) = (opens(Purpose::Remember), Instant::now());
    says(&mut opens, 1, "What do you remember?", 2, start);
    assert_eq!(opens.wakes(start), Some(SECOND * 22));
    assert_eq!(opens.offers(), Some(purpose::SILENT));
    says(&mut opens, 2, "Shall we go on?", 2, start);
    assert_eq!(opens.wakes(start), Some(SECOND * 12));
    assert_eq!(opens.offers(), None);
}

#[test]
fn words_stop_the_wait_and_a_noise_starts_it_again() {
    let (mut opens, start) = (opens(Purpose::CatchUp), Instant::now());
    says(&mut opens, 1, "Ready to go on?", 2, start);
    opens.heard("", false, start + SECOND * 5);
    assert_eq!(opens.wakes(start + SECOND * 5), Some(SECOND * 10));
    opens.heard("Who is Jory?", true, start + SECOND * 6);
    assert_eq!(opens.wakes(start + SECOND * 60), None);
}

#[test]
fn an_agent_is_told_the_last_words_that_were_heard() {
    let (mut opens, start) = (opens(Purpose::CatchUp), Instant::now());
    says(&mut opens, 1, "Jory rings the bell while Mara waits.", 4, start);
    let told = opens.heard_to(1, 21).unwrap();
    assert!(told.contains("“Jory rings the bell”"), "{told}");
    assert_eq!(opens.heard_to(1, 37), None, "heard to its end");
    assert!(opens.heard_to(1, 0).unwrap().contains("before they heard any"));
    assert_eq!(opens.heard_to(9, 3), None);
}

#[test]
fn only_a_repeat_of_the_opening_line_is_dropped() {
    let mut opens = opens(Purpose::CatchUp);
    let heard = |text: &str| Output::Heard {
        turn: u32::try_from(text.len()).unwrap(),
        text: text.to_owned(),
        last: true,
    };
    let line = opens.lines[0].clone();
    assert!(opens.echoed(&heard(&line)));
    assert!(!opens.echoed(&heard("Who is Jory?")) && !opens.echoed(&heard("")));
    let begun = Output::Answer {
        answer: 1,
        text: "You left".to_owned(),
        last: false,
    };
    assert!(!opens.echoed(&begun));
    assert!(!opens.echoed(&heard("Catch me up")), "the reader's own words");
    assert!(opens.echoed(&heard(&line)), "however late it comes");
}

#[test]
fn a_voice_that_cannot_begin_waits_for_the_reader_and_is_never_typed_to() {
    let (mut opens, start) = (Opens::with(Purpose::CatchUp, false, "en", 10), Instant::now());
    assert_eq!(opens.lines, Vec::<String>::new());
    assert_eq!(opens.wakes(start), None, "the reader takes their time");
    opens.heard("Catch me up", true, start);
    says(&mut opens, 1, "Jory rings the bell.", 5, start);
    assert_eq!(
        opens.wakes(start),
        Some(SECOND * 25),
        "it forgot to ask, so it waits longer"
    );
    assert_eq!(opens.offers(), None);
    says(&mut opens, 2, "Ready to go on?", 5, start);
    assert_eq!(opens.wakes(start), Some(SECOND * 20));
}
