use super::*;

const SECOND: usize = 48_000;

pub(super) fn lamps() -> Value {
    json!({"picture": "bells", "kind": "count", "summary": "the bell rings more each day", "one": "ring", "many": "rings",
        "start": 1, "every": 1, "unit": "days", "end": 9,
        "control": {"label": "rings each day", "value": 2, "min": 1, "max": 9, "step": 1}})
}

#[derive(Default)]
struct Phone {
    answer: u64,
    at: u64,
    sound: u64,
    finished: bool,
    waiting: Vec<Value>,
    seen: Vec<(u64, String)>,
}

fn label(frame: &Value) -> String {
    let data = &frame["messages"][0]["createSurface"]["dataModel"];
    let label = data["links"][0]["label"].as_str().or_else(|| frame["plain"].as_str());
    label.unwrap_or_default().to_owned()
}

impl Phone {
    fn plays(&mut self, at: u64, sound: u64) {
        (self.at, self.sound) = (at, sound);
        self.look();
    }

    fn finishes(&mut self) {
        self.finished = true;
        self.look();
    }

    fn take(&mut self, frame: &Value) {
        let answer = frame["answer"].as_u64().unwrap_or_default();
        match frame["type"].as_str() {
            Some("answer" | "speaking") if answer > self.answer => {
                *self = Self {
                    answer,
                    waiting: std::mem::take(&mut self.waiting),
                    seen: std::mem::take(&mut self.seen),
                    ..Self::default()
                };
            }
            Some("show") if frame.get("messages").is_some() => self.waiting.push(frame.clone()),
            _ => {}
        }
        self.look();
    }

    fn look(&mut self) {
        let answer = self.answer;
        self.waiting.retain(|event| event["answer"].as_u64() >= Some(answer));
        let (at, sound, finished) = (self.at, self.sound, self.finished);
        let due = |event: &mut Value| {
            let reached = |key: &str, now: u64| event[key].as_u64().unwrap_or_default() <= now;
            event["answer"] == answer && (finished || reached("at", at) && reached("sound", sound))
        };
        let shown = self.waiting.extract_if(.., due);
        self.seen.extend(shown.map(|event| (answer, label(&event))));
    }

    fn seen(&self) -> Vec<(u64, &str)> {
        self.seen
            .iter()
            .map(|(answer, label)| (*answer, label.as_str()))
            .collect()
    }
}

impl<W: Stage> Spoken<W> {
    pub(super) fn says(&self, answer: u32, text: &str, last: bool) {
        let text = text.to_owned();
        self.voice.send(Output::Answer { answer, text, last }).unwrap();
    }

    fn sounds(&self, answer: u32, seconds: usize) {
        let pcm = vec![0; seconds * SECOND];
        self.voice.send(Output::Audio { answer, pcm }).unwrap();
    }

    async fn settle(&mut self, phone: &mut Phone) {
        while let Ok(frame) = tokio::time::timeout(Duration::from_millis(150), self.frame()).await {
            phone.take(&frame);
        }
    }

    async fn draws(&mut self, phone: &mut Phone, tool: &'static str, arguments: &Value) {
        let told = self.calls(tool, arguments).await.unwrap();
        assert_eq!(told["isError"], false, "{told}");
        self.settle(phone).await;
    }
}

fn changed(label: &str) -> Value {
    json!({"picture": "web", "links": [{"from": "Jory Vale", "to": "Mara", "label": label}]})
}

fn pictures(spoken: &Spoken, thread: &str) -> Vec<(String, Vec<String>)> {
    let messages = spoken.world.chat(thread).into_iter();
    let kept = messages.map(|(role, parts)| {
        let parts: Vec<Value> = serde_json::from_str(&parts).unwrap();
        let cards = parts.iter().filter(|part| part["type"] == "card");
        (role, cards.map(|card| label(&card["data"])).collect())
    });
    kept.filter(|(_, cards): &(String, Vec<String>)| !cards.is_empty())
        .collect()
}

async fn asked(words: &str) -> (Spoken, Phone, String) {
    let mut spoken = Spoken::saving(World::reading(), None).await;
    spoken.reader_says(words).await;
    let saved = spoken.until("saved").await.pop().unwrap();
    let thread = saved["thread"].as_str().unwrap().to_owned();
    spoken.agent(WorkState::Started).await;
    (spoken, Phone::default(), thread)
}

#[tokio::test]
async fn a_picture_drawn_during_the_filler_is_seen_at_once_and_stays_through_the_answer() {
    let (mut spoken, mut phone, thread) = asked("How do those two know each other?").await;
    spoken.says(1, "Let me check that in what you've read so far. ", false);
    spoken.sounds(1, 3);
    spoken.settle(&mut phone).await;
    phone.plays(4, 300);
    spoken.draws(&mut phone, "show", &ties("rings for her")).await;
    assert_eq!(
        phone.seen(),
        [(1, "rings for her")],
        "while the filler is still being said"
    );

    spoken.says(1, "", true);
    spoken.agent(WorkState::Finished).await;
    spoken.says(
        2,
        "They've been friends for years, and one of them rings the bell. ",
        false,
    );
    spoken.settle(&mut phone).await;
    assert_eq!(phone.seen.last(), Some(&(2, "rings for her".to_owned())), "it stays up");
    spoken.draws(&mut phone, "change", &changed("waits for her")).await;
    assert_eq!(
        phone.seen.last(),
        Some(&(2, "waits for her".to_owned())),
        "before its sound"
    );

    spoken.says(2, "", true);
    phone.finishes();
    spoken.app(json!({"type": "played", "answer": 1, "at": 40})).await;
    spoken.app(json!({"type": "played", "answer": 2, "at": 60})).await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    let one = |label: &str| ("assistant".to_owned(), vec![label.to_owned()]);
    assert_eq!(
        pictures(&spoken, &thread),
        [one("rings for her"), one("waits for her")],
        "every picture that was shown, once"
    );
}

#[tokio::test]
async fn a_picture_drawn_after_its_answer_was_saved_is_still_kept() {
    let (mut spoken, mut phone, thread) = asked("How do those two know each other?").await;
    spoken.says(1, "One moment.", true);
    spoken.settle(&mut phone).await;
    spoken.app(json!({"type": "played", "answer": 1, "at": 11})).await;
    spoken.settle(&mut phone).await;
    assert_eq!(spoken.world.chat(&thread).len(), 2, "the filler is saved");
    spoken.draws(&mut phone, "show", &ties("rings for her")).await;
    spoken.draws(&mut phone, "change", &changed("waits for her")).await;
    assert_eq!(phone.seen(), [(1, "rings for her"), (1, "waits for her")]);
    spoken.agent(WorkState::Finished).await;
    spoken.reader_says("Thanks.").await;
    spoken.app(json!({"type": "end"})).await;
    spoken.until("ended").await;
    assert_eq!(
        pictures(&spoken, &thread),
        [("assistant".to_owned(), vec!["waits for her".to_owned()])]
    );
    let roles: Vec<String> = spoken.world.chat(&thread).into_iter().map(|(role, _)| role).collect();
    assert_eq!(roles, ["reader", "assistant", "assistant", "reader"]);
}

#[tokio::test]
async fn a_noise_keeps_the_picture_and_the_readers_words_drop_it() {
    for (words, kept) in [("", true), ("No, who rings it?", false)] {
        let (mut spoken, mut phone, _) = asked("How do those two know each other?").await;
        spoken.says(1, "One moment.", false);
        spoken.settle(&mut phone).await;
        let heard = |text: &str, last| Output::Heard {
            turn: 2,
            text: text.into(),
            last,
        };
        spoken.voice.send(heard("", false)).unwrap();
        spoken.until("speech").await;
        spoken.draws(&mut phone, "show", &ties("rings for her")).await;
        assert_eq!(phone.seen(), [], "nothing new while the reader may be speaking");
        spoken.voice.send(heard(words, true)).unwrap();
        spoken.says(2, "As I was saying.", true);
        spoken.settle(&mut phone).await;
        let wanted: &[(u64, &str)] = if kept { &[(2, "rings for her")] } else { &[] };
        assert_eq!(phone.seen(), wanted, "{words:?}");
    }
}

#[tokio::test]
async fn an_answer_before_the_words_it_replies_to_drops_the_old_picture() {
    let (mut spoken, mut phone, _) = asked("How do those two know each other?").await;
    spoken.says(1, "One moment.", false);
    spoken.settle(&mut phone).await;
    spoken.draws(&mut phone, "show", &ties("rings for her")).await;
    let heard = |text: &str, last| Output::Heard {
        turn: 2,
        text: text.into(),
        last,
    };
    spoken.voice.send(heard("", false)).unwrap();
    spoken.says(2, "The keeper does.", false);
    spoken.settle(&mut phone).await;
    spoken.voice.send(heard("Who rings it?", true)).unwrap();
    spoken.settle(&mut phone).await;
    assert_eq!(phone.seen(), [(1, "rings for her")]);
    spoken.draws(&mut phone, "show", &ties("rings at dusk")).await;
    assert_eq!(phone.seen.last(), Some(&(2, "rings at dusk".to_owned())));
}
