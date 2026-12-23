use rusqlite::OptionalExtension as _;
use wordperch_core::utf16;
use wordperch_store::{Error, Result};

use super::{AccountsOf, Spoken, Threads, UNTITLED, choice_text, clean_title, insert, usable};
use crate::spaces;
use crate::tasks::model::{Event, Message, Part, Role, Thread};

const MODE: &str = "ask";

fn own_words(message: &Message) -> &str {
    let mut texts = message.parts.iter().filter_map(|part| {
        if let Part::Text { text } = part {
            Some(text.as_str())
        } else {
            None
        }
    });
    texts.next().unwrap_or_default()
}

impl Threads {
    pub fn keep(&self, reader: &str, said: Spoken, accounts: AccountsOf<'_>) -> Result<Thread> {
        let Spoken {
            thread,
            book,
            book_title,
            choice,
            mut message,
            answers,
            depends,
        } = said;
        let words = own_words(&message).to_owned();
        let title = clean_title(&words).ok().filter(|_| message.role == Role::Reader);
        let line = utf16::lines(&words)
            .first()
            .map(|line| utf16::take(line, 160).into_owned());
        let line = line.filter(|_| message.role == Role::Assistant);
        let (new, at) = (thread.is_none(), message.created_at);
        let id = thread.map_or_else(wordperch_store::uuid, Ok)?;
        let choice = usable(choice.as_ref())?.as_ref().map(choice_text);
        message.thread.clone_from(&id);
        self.tasks.store().write(|tx| {
            if new {
                tx.execute(
                    "INSERT INTO ai_thread(id,principal_id,title,mode,book_id,book_title,choice,created_at,updated_at)
                        VALUES(?,?,?,?,?,?,?,?,?)",
                    rusqlite::params![
                        id,
                        reader,
                        UNTITLED,
                        MODE,
                        book,
                        book_title.map(|title| utf16::take(&title, 200).into_owned()),
                        choice,
                        at,
                        at
                    ],
                )?;
            }
            let own = "SELECT title FROM ai_thread WHERE id=? AND principal_id=?";
            let titled: Option<String> = tx.query_row(own, [&id, reader], |row| row.get(0)).optional()?;
            let titled = titled.ok_or(Error::Failure("ai_thread_not_found"))?;
            insert(tx, reader, &message)?;
            if let Some(question) = &answers {
                spaces::copy_places(tx, question, &message.id)?;
            }
            spaces::raise(tx, &message.id, depends.as_ref())?;
            tx.execute(
                "UPDATE ai_thread SET updated_at=?, title=?, last_line=coalesce(?,last_line) WHERE id=?",
                rusqlite::params![at, title.filter(|_| titled == UNTITLED).unwrap_or(titled), line, id],
            )?;
            Ok::<_, Error>(())
        })?;
        let kept = self.tasks.store().read(|db| self.thread(db, reader, &id, accounts))?;
        self.tasks.announce(reader, Event::Message(Box::new(message)));
        self.tasks.announce(reader, Event::Thread(Box::new(kept.clone())));
        Ok(kept)
    }
}
