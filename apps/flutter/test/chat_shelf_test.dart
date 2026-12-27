import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/unread_chats.dart';
import 'package:wordperch_playground/domain/chat_memory.dart';
import 'package:wordperch_playground/domain/chat_shelf.dart';
import 'package:wordperch_playground/domain/plain_line.dart';

final now = DateTime(2026, 12, 22, 20);

SavedChat chat(
  String id, {
  String? title,
  int days = 0,
  bool pinned = false,
  bool later = false,
  String? preview,
  String? match,
  List<String> books = const ['a'],
}) => SavedChat({
  'id': id,
  'title': ?title,
  'mode': 'ask',
  'updatedAt': now.subtract(Duration(days: days)).millisecondsSinceEpoch,
  'pinned': pinned,
  'later': later,
  'preview': ?preview,
  'match': ?match,
  'books': [
    for (final book in books) {'id': book, 'title': 'Book $book'},
  ],
});

void main() {
  test('a conversation marks the day only when it changes', () {
    int at(int day, int hour) =>
        DateTime(2026, 12, day, hour).millisecondsSinceEpoch;
    expect(startsNewDay(null, at(22, 9)), isFalse);
    expect(startsNewDay(at(22, 1), at(22, 23)), isFalse);
    expect(startsNewDay(at(21, 23), at(22, 0)), isTrue);
  });

  test('the last thing said loses its mode label and formatting', () {
    expect(
      chat('1', preview: 'Ask · **Mostly** [Jory](x), `yes`').said,
      'Mostly Jory, yes',
    );
    expect(chat('1', preview: 'Ask').said, isNull);
    expect(chat('1', preview: 'Ask · Mara left.[1] [2]').said, 'Mara left.');
  });

  test('a line out of an answer reads as plain words', () {
    final cases = File(
      '../../tests/fixtures/intelligence/plain-lines.json',
    ).readAsStringSync();
    for (final one in jsonDecode(cases) as List<Object?>) {
      final words = (one! as Map<String, Object?>).cast<String, String>();
      final marked = words['marked']!, plain = words['plain']!;
      expect(plainLine(marked) ?? '', plain, reason: marked);
      expect(chat('1', match: marked).found ?? '', plain);
      expect(chat('1', preview: 'Ask · $marked').said ?? '', plain);
    }
  });

  test('a chat from further on has no name and no last line', () {
    final hidden = chat('1', later: true, preview: 'Ask · The butler did it');
    expect(hidden.title, isEmpty);
    expect(hidden.said, isNull);
    expect(hidden.matches('butler'), isFalse);
  });

  test('the latest book leads, then pinned books, then the rest', () {
    final groups = chatGroupsByBook([
      chat('old', days: 40, books: ['c'], pinned: true),
      chat('mid', days: 3, books: ['b']),
      chat('new', books: ['a']),
      chat('older', days: 9, books: ['a'], pinned: true),
    ]);
    expect([for (final g in groups) g.book], ['a', 'c', 'b']);
    expect([for (final c in groups.first.chats) c.id], ['older', 'new']);
  });

  test('a book shows its newest chat, with drafts and new answers first', () {
    GroupFace face(List<Map<String, Object>> rows) => chatGroupsByBook([
      for (final (i, row) in rows.indexed)
        SavedChat({
          'id': '$i',
          'title': '$i',
          'updatedAt': 100 - i,
          'book': 'a',
          'bookTitle': 'A',
          ...row,
        }),
    ]).single.face;
    final plain = face([{}, {}, {}]);
    expect(plain.lead.id, '0');
    expect((plain.rest, plain.drafts, plain.unread), (2, 0, 0));
    final kept = face([
      {},
      {'pinned': true},
      {},
    ]);
    expect(kept.lead.id, '0');
    expect([for (final chat in kept.pinned) chat.id], ['1']);
    expect(kept.rest, 1);
    final waiting = face([
      {},
      {'unread': true},
      {'draft': 'Why'},
      {'unread': true},
      {'draft': 'Who'},
    ]);
    expect(waiting.lead.id, '2');
    expect((waiting.rest, waiting.drafts, waiting.unread), (4, 1, 2));
    expect(
      face([
        {'later': true},
        {},
      ]).lead.id,
      '1',
    );
  });

  test('a book with many chats can show a few and count the rest', () {
    final group = chatGroupsByBook([
      for (var i = 0; i < 47; i++)
        SavedChat({
          'id': '$i',
          'title': 'Recap',
          'updatedAt': 100 - i,
          'book': 'a',
          'bookTitle': 'A',
          if (i == 40) 'unread': true,
          if (i == 41) 'draft': 'Why',
          if (i == 42) 'unread': true,
          if (i == 43) 'pinned': true,
        }),
    ]).single;
    final face = group.showing(2);
    expect(face.lead.id, '41');
    expect([for (final chat in face.next) chat.id], ['40', '42']);
    expect([for (final chat in face.pinned) chat.id], ['43']);
    expect((face.rest, face.unread, face.drafts), (43, 0, 0));
    expect(group.face.next, isEmpty);
    expect(group.showing(60).rest, 0);
  });

  test('a preview the server cut short says so', () {
    const start =
        'Not yet, as far as you have read. She answers him in his own tone, '
        'which is why she is his favourite. Watch how she speaks when he '
        'teases Kitty about her';
    String? said(String line) => chat('1', preview: 'Ask · $line').said;
    expect(said('$start cough:'), '$start cough…');
    expect(said('$start coug and h'), '$start coug and…');
    expect(said('$start cough.'), '$start cough.');
    expect(said(start), start);
  });

  test('a preview ends with a whole sentence when one fits', () {
    const two = 'Both families give up the land. In Orchard it is a relief.';
    expect(gist(two), two);
    expect(
      gist('$two In the other book nobody says out loud what it was.'),
      two,
    );
    final long = 'Mr. Linden ${'walks on and on ' * 9}until dawn.';
    expect(gist(long), long);
  });

  test('books named in another order share one group', () {
    final groups = chatGroupsByBook([
      chat('1', books: ['a', 'b']),
      chat('2', books: ['b', 'a']),
    ]);
    expect(groups.single.chats, hasLength(2));
    expect(groups.single.book, isNull);
  });

  test('months begin after a week by the reader’s own calendar', () {
    final spans = groupSpans(
      chatGroupsByBook([
        chat('1', books: ['a']),
        chat('2', days: 6, books: ['b']),
        chat('3', days: 7, books: ['c']),
        chat('4', days: 40, books: ['d']),
      ]),
      now,
    );
    expect(
      [for (final span in spans) span.month],
      [null, DateTime(2026, 12), DateTime(2026, 11)],
    );
    expect(
      daysSince(DateTime(2026, 12, 21, 23, 59), DateTime(2026, 12, 22)),
      1,
    );
  });

  test('a found line starts close to the words', () {
    const line =
        'Long before anyone thought to look there was a bridge over the water';
    final shown = windowed(line, 'Bridge');
    expect(shown, startsWith('…'));
    final (from, to) = foundIn(shown, 'bridge').single;
    expect(shown.substring(from, to), 'bridge');
    expect(windowed('A bridge', 'bridge'), 'A bridge');
    expect(foundIn(line, '  '), isEmpty);
  });

  test('a book’s space reads the server’s shape and tolerates gaps', () {
    final space = BookSpace({
      'book': 'a',
      'ai': false,
      'known': [
        {
          'id': 'k',
          'text': 'You trust Mara.',
          'sources': [
            {'thread': 't', 'message': 'm', 'title': 'The key'},
          ],
        },
      ],
      'notes': {
        'count': 4,
        'newest': [
          {'id': 'n', 'quote': 'Q', 'text': 'T', 'updatedAt': 1},
        ],
      },
      'highlights': {
        'count': 9,
        'newest': [
          {'id': 'h', 'quote': 'H', 'updatedAt': 2, 'chapter': 3},
        ],
      },
    });
    expect(space.ai, isFalse);
    expect(space.known.single.sources.single.title, 'The key');
    expect([for (final mark in space.kept) mark.id], ['h', 'n']);
    expect(space.cardsDue, 0);
    final fixed = space.known.single.corrected('You trust Jory.');
    expect((fixed.id, fixed.byReader), ('k', true));
  });

  test('unread chats survive a damaged record', () {
    expect(UnreadChats.decode('["a",1,"b"]'), {'a', 'b'});
    expect(UnreadChats.decode('{'), isEmpty);
    expect(UnreadChats.decode(null), isEmpty);
  });
}
