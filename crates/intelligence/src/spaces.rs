mod asked;
mod chats;
mod memory;
mod places;
mod sight;

pub use asked::asked;
pub(crate) use chats::heard;
pub use chats::{answers_ahead, brief, list_chats, name_sources, read_chat, search_chats};
pub(crate) use memory::rehome;
pub use memory::{correct, forget, forget_all, forget_asked, kept_out, remember, shelf, space_of, told_of};
pub use places::{carried, copy_places, fence, furthest, place_new, places, put_places, raise, retitled, unplaced};
pub(crate) use sight::{FENCE, TITLED, VISIBLE, fences, inside, visible};
pub use sight::{books_of, books_of_chat, chat_books, sight};

use std::collections::HashSet;

use rusqlite::{Connection, named_params};
use wordperch_intelligence_api::spaces::{Shut, Space};
use wordperch_store::{CachedReads as _, Result};

use sight::TELLS_SHUT;

const SAID: &str = "m.kept_out=0 AND (m.role='reader' OR m.scope IS NOT NULL)";
const TELLS_PRIVATE: &str = "EXISTS (SELECT 1 FROM ai_private_book b, json_each(m.context) c
    WHERE b.principal_id=m.principal_id AND b.book_id=json_extract(c.value,'$.book'))
    OR (m.role='assistant' AND EXISTS (SELECT 1 FROM ai_private_book b WHERE b.principal_id=m.principal_id
        AND b.since>=coalesce((SELECT max(q.created_at) FROM ai_message q WHERE q.thread_id=m.thread_id
            AND q.role='reader' AND q.seq<(SELECT min(f.seq) FROM ai_message f WHERE f.thread_id=m.thread_id
                AND (f.id=m.id OR f.task_id=m.task_id))), m.created_at)-iif(m.elapsed_ms IS NULL,900000,0)
        AND EXISTS (SELECT 1 FROM ai_message e JOIN ai_thread o ON o.id=e.thread_id
            WHERE e.principal_id=m.principal_id AND e.created_at<=m.created_at
            AND (o.id=m.thread_id OR o.book_id=(SELECT s.book_id FROM ai_thread s WHERE s.id=m.thread_id)
                OR o.project_id=(SELECT s.project_id FROM ai_thread s WHERE s.id=m.thread_id))
            AND (EXISTS (SELECT 1 FROM json_each(e.context) c WHERE json_extract(c.value,'$.book')=b.book_id)
                OR (e.role='assistant' AND (instr(e.parts,'\"search_library\"')>0 OR instr(e.parts,'_page')>0
                    OR json_array_length(e.parts)>=24 OR e.elapsed_ms IS NULL))))))";
const _: () = assert!(crate::tasks::store::MAX_CALLS >= 24);

pub fn private_since(db: &Connection, reader: &str) -> Result<Option<i64>> {
    Ok(db.query_row_cached(
        "SELECT max(since) FROM ai_private_book WHERE principal_id=?",
        [reader],
        |r| r.get(0),
    )?)
}

fn private_items(db: &Connection, reader: &str, space: &Space, shut: &[Shut]) -> Result<HashSet<String>> {
    Ok(db
        .prepare_cached(&format!(
            "SELECT k.id FROM ai_memory k WHERE k.principal_id=:reader AND k.space=:kind AND k.space_id=:space
                AND k.by_reader=0 AND EXISTS (SELECT 1 FROM ai_memory_source l JOIN ai_message a ON a.id=l.message_id
                    JOIN ai_message m ON m.thread_id=a.thread_id AND m.seq>=a.seq AND m.seq<coalesce(
                        (SELECT min(n.seq) FROM ai_message n
                            WHERE n.thread_id=a.thread_id AND n.seq>a.seq AND n.role='reader'), a.seq+1000000)
                    WHERE l.memory_id=k.id AND ({TELLS_PRIVATE} OR {TELLS_SHUT}))"
        ))?
        .query_map(
            named_params! {
                ":reader": reader, ":kind": space.kind(), ":space": space.id(), ":shut": sight::shut(shut),
            },
            |r| r.get(0),
        )?
        .collect::<rusqlite::Result<_>>()?)
}
