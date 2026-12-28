import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/kept_entries.dart';

const _notes = 'notes.waiting.reader';
Map<String, Object?> _note(String id, String body) => {
  'kind': 'change',
  'id': id,
  'bookId': 'book',
  'body': body,
};
String _rows(List<Map<String, Object?>> rows) => jsonEncode(rows);
List<Object?> _bodies(KeptEntry entry) => [
  for (final row in jsonDecode(entry.value ?? '[]') as List)
    (row as Map)['body'],
];

void main() {
  final a = _note('a', 'first'), b = _note('b', 'second');

  KeptEntry kept(List<List<Map<String, Object?>>> turns) {
    KeptEntry? entry;
    for (final (i, rows) in turns.indexed) {
      entry = KeptEntry.written(
        _notes,
        entry,
        rows.isEmpty ? null : _rows(rows),
        i + 1,
      );
    }
    return entry!;
  }

  KeptEntry back(KeptEntry held, String? copy, {required int reached}) =>
      KeptEntry.carried(_notes, held, copy, reached: reached, now: 10);

  test('only what must outlive a crash is kept in the database', () {
    for (final key in [
      'notes.waiting',
      'notes.waiting.reader',
      'notes.drafts.reader',
      'notes.words.reader',
      'cards.waiting.reader',
      'places.left.finished.reader',
      'reader.waiting.reader',
      'chat.drafts.reader',
      'notebook.page.reader.one',
      'saved.books',
      'saved.recordings',
    ]) {
      expect(isKeptEntry(key), isTrue, reason: key);
    }
    for (final key in ['search.recent', 'notes.lastReader', 'reader.wpm']) {
      expect(isKeptEntry(key), isFalse, reason: key);
    }
  });

  test('an entry survives being stored', () {
    final entry = kept([
      [a],
      [a, b],
      [b],
    ]);
    final read = KeptEntry.decode(entry.encode());
    expect(read.value, entry.value);
    expect(read.at, 3);
    expect(read.rows, {'change b book': 2});
    expect(read.gone, {'change a book': 3});
  });

  test('what an older build kept is carried over as it is', () {
    final entry = KeptEntry.carried(
      _notes,
      null,
      _rows([a]),
      reached: 0,
      now: 1,
    );
    expect(_bodies(entry), ['first']);
  });

  test('an older build that saw everything has the last word', () {
    final held = kept([
      [a, b],
    ]);
    expect(_bodies(back(held, _rows([b]), reached: 1)), ['second']);
    expect(_bodies(back(held, null, reached: 1)), isEmpty);
  });

  test('a note the older build never saw is not lost', () {
    final held = kept([
      [a],
      [a, b],
    ]);
    expect(_bodies(back(held, _rows([a]), reached: 1)), ['first', 'second']);
  });

  test('a note the older build sent is not sent again', () {
    final held = kept([
      [a],
      [a, b],
    ]);
    expect(_bodies(back(held, null, reached: 1)), ['second']);
  });

  test('a note that was sent or deleted does not come back', () {
    final held = kept([
      [a, b],
      [b],
    ]);
    expect(_bodies(back(held, _rows([a, b]), reached: 1)), ['second']);
  });

  test('a note written in the older build is kept beside the others', () {
    final held = kept([
      [a],
      [b],
    ]);
    final c = _note('c', 'third');
    expect(_bodies(back(held, _rows([a, c]), reached: 1)), ['second', 'third']);
  });

  test('the version the older build could not see wins, else its own', () {
    final newer = _note('a', 'rewritten'), older = _note('a', 'on the old one');
    final unseen = kept([
      [a],
      [newer],
    ]);
    expect(_bodies(back(unseen, _rows([older]), reached: 1)), ['rewritten']);
    final seen = kept([
      [a],
      [a, b],
    ]);
    expect(_bodies(back(seen, _rows([older]), reached: 1)), [
      'on the old one',
      'second',
    ]);
  });

  test('drafts of different chats are joined by chat', () {
    const key = 'chat.drafts.reader';
    String drafts(Map<String, String> texts) => jsonEncode({
      for (final MapEntry(:key, :value) in texts.entries) key: {'text': value},
    });
    final first = KeptEntry.written(key, null, drafts({'one': 'a'}), 1);
    final held = KeptEntry.written(
      key,
      first,
      drafts({'one': 'a', 'two': 'b'}),
      2,
    );
    final next = KeptEntry.carried(
      key,
      held,
      drafts({'one': 'a', 'three': 'c'}),
      reached: 1,
      now: 3,
    );
    expect((jsonDecode(next.value!) as Map).keys, ['one', 'two', 'three']);
  });

  test('a book dropped at sign-out does not return from the copy', () {
    const key = 'saved.books';
    final books = jsonEncode([
      {'id': 'one'},
    ]);
    final held = KeptEntry.written(
      key,
      KeptEntry.written(key, null, books, 1),
      null,
      2,
    );
    expect(
      KeptEntry.carried(key, held, books, reached: 1, now: 3).value,
      isNull,
    );
  });

  test('damaged entries are never joined over the kept ones', () {
    final held = kept([
      [a],
      [a, b],
    ]);
    expect(back(held, '[torn', reached: 1), same(held));
  });

  test('two rows that look alike both stay', () {
    final held = kept([
      [a, a],
    ]);
    expect(_bodies(held), ['first', 'first']);
    expect(held.rows.length, 2);
  });
}
