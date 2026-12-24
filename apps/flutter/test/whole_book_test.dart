import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/journal.dart';
import 'package:wordperch_playground/domain/notebook/note_page.dart';
import 'package:wordperch_playground/domain/notebook/whole_book.dart';
import 'package:wordperch_playground/domain/notebook_visuals/book_map.dart';
import 'package:wordperch_playground/domain/notebook_visuals/note_source.dart';

typedef Json = Map<String, dynamic>;

Json note(String id, {int? chapter, bool marked = true}) => {
  'kind': 'note',
  'id': id,
  'book': 'tide',
  if (marked) ...{'href': 'one', 'start': 1, 'end': 9},
  'chapter': ?chapter,
};

Json block(
  String id,
  String? part,
  String text, {
  Json fields = const {},
  List<Json>? sources,
  String author = 'agent',
  String kind = 'paragraph',
}) => {
  'id': id,
  'kind': kind,
  'text': text,
  'author': author,
  'fields': {'part': ?part, 'kept': 12, ...fields},
  'sources': sources ?? [note('n-$id', chapter: 2)],
};

NotePage page(List<Json> blocks, {String kind = 'book'}) => NotePage.fromJson({
  'page': {
    'id': 'whole',
    'title': 'The tide book',
    'kind': kind,
    'book': 'tide',
  },
  'blocks': blocks,
});

Json moment(String id, String name, String text, int chapter, {bool? ends}) =>
    block(
      id,
      'thing',
      text,
      fields: {
        'name': name,
        'thing': 'person',
        'chapter': chapter,
        'ends': ?ends,
      },
    );

void main() {
  test('a page of parts becomes the finished book', () {
    final whole = WholeBook(
      page([
        block('a', 'made', 'She can’t stop waiting.', fields: {'own': true}),
        moment('b', 'Mara', 'Keeps the lamp.', 1),
        moment('c', 'Mara', 'Leaves.', 4, ends: true),
        moment('d', 'The lamp', 'Is lit.', 2),
        block(
          'e',
          'tie',
          'keeps it lit',
          fields: {'one': 'Mara', 'other': 'The lamp', 'chapter': 2},
        ),
        block(
          'f',
          'wondered',
          'Why did he go?',
          kind: 'prompt',
          fields: {
            'answer': 'For work.',
            'answered': {
              'sources': [note('n9', chapter: 3)],
              'pages': <String>[],
              'chapter': 3,
            },
          },
        ),
        for (final side in ['before', 'after'])
          block(
            side,
            'changed',
            'I thought $side.',
            fields: {'pair': 'p', 'side': side, 'about': 'Waiting'},
          ),
      ]),
    ).book;
    expect(whole.notes, 12);
    expect(whole.made.single.mine, isTrue);
    expect(whole.made.single.sources.single.origin, NoteOrigin.wrote);
    final mara = whole.map.things.first;
    expect((mara.name, mara.kind), ('Mara', ThingKind.person));
    expect(mara.at(3)!.gone, isFalse);
    expect(mara.at(4)!.gone, isTrue);
    expect(whole.map.tiesOf('mara', 2).single.words, 'keeps it lit');
    expect(whole.map.sourcesOf('mara', 2).map((s) => s.id), [
      'note:n-b',
      'note:n-e',
    ]);
    expect(whole.wondered.single.answer!.sources.single.chapter, 3);
    expect(whole.changed.single.after.words, 'I thought after.');
  });

  test('a line without a source shows only when the reader wrote it', () {
    final whole = WholeBook(
      page([
        block('a', 'made', 'Nobody said this.', sources: []),
        block('b', 'made', 'I did.', sources: [], author: 'reader'),
        block('c', null, 'Typed on the page.', sources: [], author: 'reader'),
      ]),
    ).book;
    expect(whole.made.map((one) => one.words), [
      'I did.',
      'Typed on the page.',
    ]);
  });

  test('a note page that gave a line can be opened from it', () {
    final whole = WholeBook(
      page([
        block(
          'a',
          'made',
          'Loyalty costs.',
          sources: [],
          fields: {
            'pages': ['idea-1'],
            'chapter': 5,
          },
        ),
      ]),
    );
    final source = whole.book.made.single.sources.single;
    expect(source.chapter, 5);
    expect(whole.origin(source), {'kind': 'page', 'id': 'idea-1'});
  });

  test('an old or odd page is never lost', () {
    final odd = WholeBook(
      page([
        block('a', 'songs', 'A part from a newer server.'),
        block('b', 'thing', 'No chapter.', fields: {'name': 'Mara'}),
        block('c', 'tie', 'to nobody', fields: {'chapter': 1}),
        block('d', 'changed', 'Half a pair.', fields: {'pair': 'q'}),
      ]),
    ).book;
    expect(odd.made.map((one) => one.words), [
      'A part from a newer server.',
      'No chapter.',
    ]);
    expect(odd.map.isEmpty, isTrue);
    expect(odd.changed, isEmpty);
    expect(WholeBook.fits(page([block('a', null, 'Plain.')])), isFalse);
    expect(
      WholeBook.fits(page([block('a', 'made', 'x')], kind: 'idea')),
      isFalse,
    );
  });

  test('a line says who or what it is about while it is edited', () {
    final blocks = page([
      block('a', 'made', 'It is about waiting.'),
      block(
        'b',
        'tie',
        'keeps it lit',
        fields: {'one': 'Mara', 'other': 'The lantern', 'chapter': 2},
      ),
    ]).blocks;
    expect(WholeBook.about(blocks.first), isNull);
    final about = WholeBook.about(blocks.last)!;
    expect((about.names.join(', '), about.chapter), ('Mara, The lantern', 2));
  });

  test('where it meets another book names that book and opens either', () {
    final whole = WholeBook(
      page([
        block(
          'a',
          'meets',
          'Both call loyalty a debt.',
          fields: {'book': 'gate', 'title': 'The gate'},
          sources: [
            note('here', chapter: 1),
            {...note('there', chapter: 7), 'book': 'gate'},
          ],
        ),
      ]),
    );
    final met = whole.book.meets.single;
    expect((met.book, met.title), ('gate', 'The gate'));
    expect(met.how.sources.map((one) => whole.origin(one)!['book']), [
      'tide',
      'gate',
    ]);
  });

  test('the journal keeps the finished page apart from the notes', () {
    final journal = Journal.fromJson({
      'book': 'tide',
      'canMakeOnePage': true,
      'pages': [
        {'id': 'i', 'kind': 'idea', 'title': 'Loyalty', 'chapter': 2},
        {'id': 'w', 'kind': 'book', 'title': 'The tide book', 'chapter': 4},
      ],
    });
    expect((journal.onePage?.id, journal.canMakeOnePage), ('w', true));
    final shown = threadOf(journal).read.expand((stretch) => stretch.pages);
    expect(shown.map((page) => page.id), ['i']);
  });
}
