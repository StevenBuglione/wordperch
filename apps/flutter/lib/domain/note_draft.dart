import 'study_entry.dart';
import 'wire_values.dart' show Json;

typedef NotePlace = ({String book, String href, int start, int end});

class NoteDraft {
  const NoteDraft({
    required this.id,
    required this.place,
    required this.quote,
    required this.source,
    required this.entry,
    this.revision,
  });

  final String id, quote, source;
  final NotePlace place;
  final StudyEntry entry;
  final int? revision;

  bool get isNew => source.isEmpty && revision == null;
  bool get empty => !entry.changedFrom(source);
  bool changedSince(String body) => body != source;

  static bool valid(Json json) => fromJson(json) != null;

  static NoteDraft? fromJson(Json json) => switch (json) {
    {
      'id': final String id,
      'bookId': final String book,
      'href': final String href,
      'start': final int start,
      'end': final int end,
      'quote': final String quote,
      'source': final String source,
      'format': final String format,
      'front': final String front,
      'back': final String back,
      'suffix': final String suffix,
    }
        when EntryFormat.values.any((it) => it.name == format) =>
      NoteDraft(
        id: id,
        place: (book: book, href: href, start: start, end: end),
        quote: quote,
        source: source,
        revision: json['revision'] as int?,
        entry: StudyEntry(
          EntryFormat.values.byName(format),
          front,
          back: back,
          suffix: suffix,
        ),
      ),
    _ => null,
  };

  Json toJson() => {
    'id': id,
    'bookId': place.book,
    'href': place.href,
    'start': place.start,
    'end': place.end,
    'quote': quote,
    'source': source,
    'revision': ?revision,
    'format': entry.format.name,
    'front': entry.front,
    'back': entry.back,
    'suffix': entry.suffix,
  };
}
