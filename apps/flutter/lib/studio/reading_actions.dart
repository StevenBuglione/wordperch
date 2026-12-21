import '../data/api.dart';
import 'sample_books.dart';
import 'sample_chapter.dart';

class SampleReadingActions {
  final _bookmarks = <String, Json>{};
  final _privacy = <String, Json>{};
  var _serial = 0;

  List<Json> bookmarks(String book) => [
    for (final mark in _bookmarks.values)
      if (mark['bookId'] == book) mark,
  ];

  Json add(String book, Json input) {
    final id = 'sample-${++_serial}';
    final href = input['href'] as String;
    return _bookmarks[id] = {
      'id': id,
      'bookId': book,
      'href': href,
      'offset': input['offset'],
      'excerpt': input['excerpt'],
      if (const ['a', 'b', 'c'].contains(href))
        'chapter': ['a', 'b', 'c'].indexOf(href) + 1,
      'createdAt': 1742400000 + _serial,
    };
  }

  bool remove(String id) => _bookmarks.remove(id) != null;

  Json privacy(String book) =>
      _privacy[book] ?? {'private': false, 'revision': 0};

  Json? change(String book, Json input) {
    final revision = privacy(book)['revision'] as int;
    if (input['revision'] != revision) return null;
    return _privacy[book] = {
      'private': input['private'] as bool,
      'revision': revision + 1,
    };
  }

  Json answer(int index, String question, List<Json> notes) {
    final book = sampleBooks[index];
    final line = book.line;
    final q = question.toLowerCase();
    final aboutNotes = q.contains('my notes');
    final (title, facts, passages) = switch (q) {
      _ when aboutNotes => ('Your notes', <String>[], <String>[]),
      _ when index != 0 => (book.title, [book.summary], [line]),
      _ when q.contains('characters') => (
        'Mara and Jory',
        [
          'Mara compares the map with the river in front of her.',
          'Jory is on the ferry steps when she asks about the second map.',
        ],
        [line, ferryLine],
      ),
      _ when q.contains('chapter by chapter') => (
        'The crossing',
        [
          'First Mara checks the tide. At the bank, she discovers that the bridge is gone. Then she asks Jory about the map.',
        ],
        [line, riverLine, ferryLine],
      ),
      _ when q.contains('glossary') => (
        'A guide to the crossing',
        [
          'Far bank — the opposite shore, where a lamp moves from window to window.',
          'Ferry steps — the landing where Mara finds Jory.',
        ],
        [lampLine, ferryLine],
      ),
      _ when q.contains('mentioned') => (
        'People in this passage',
        [
          'Mara appears in both passages. Jory enters the second at the ferry steps.',
        ],
        [keyLine, ferryLine],
      ),
      _ => ('The crossing', [book.summary], [line]),
    };
    return {
      'question': question,
      'title': title,
      'upTo': 1,
      'facts': facts,
      'components': [
        'Summary',
        q.contains('chapter by chapter') ? 'Trail' : 'Sources',
      ],
      'moments': [
        for (final quote in passages) samplePassage(line, quote),
        if (aboutNotes)
          for (final note in notes)
            if (note['chapter'] == 1 &&
                note['href'] == 'a' &&
                note['quote'] is String &&
                (note['quote'] as String).isNotEmpty)
              {
                for (final key in ['chapter', 'href', 'quote', 'start', 'end'])
                  key: note[key],
              },
      ],
      if (aboutNotes && notes.isEmpty) 'empty': 'No notes for this book yet.',
      if (aboutNotes && notes.isNotEmpty) 'note': notes.first,
    };
  }
}
