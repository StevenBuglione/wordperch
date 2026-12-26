use super::{BookListing, Person, SeriesListing, SeriesRef, library_types};
pub(super) fn reference(s: library_types::SeriesRef) -> SeriesRef {
    SeriesRef {
        id: s.id,
        section: s.section,
        name: s.name,
    }
}

pub(super) fn person(p: library_types::Person) -> Person {
    Person { id: p.id, name: p.name }
}

pub(super) fn listing(s: library_types::SeriesListing) -> SeriesListing {
    SeriesListing {
        id: s.id,
        section: s.section,
        name: s.name,
        sort_name: s.sort_name,
        created_at: s.created_at,
        revision: s.revision,
        word_count: s.word_count,
        pages: s.pages,
        pages_read: s.pages_read,
        last_read_at: s.last_read_at,
    }
}

pub(super) fn book(b: library_types::BookListing) -> BookListing {
    BookListing {
        id: b.id,
        number: b.number,
        volume_name: b.volume_name,
        title: b.title,
        title_name: b.title_name,
        range: b.range,
        special: b.special,
        pages: b.pages,
        pages_read: b.pages_read,
        last_read_at: b.last_read_at,
        summary: b.summary,
        writers: b.writers.into_iter().map(person).collect(),
        genres: b.genres,
        age_rating: b.age_rating,
        release_date: b.release_date,
        language: b.language,
        isbn: b.isbn,
        word_count: b.word_count,
        formats: b.formats,
        created_at: b.created_at,
        tags: b.tags,
    }
}

pub(super) fn size(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
