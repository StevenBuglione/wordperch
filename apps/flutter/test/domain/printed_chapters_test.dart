import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/book_outline.dart';
import 'package:wordperch_playground/domain/printed_chapters.dart';

import '../support/printed_books.dart';

void main() {
  test('a book whose files are its chapters is told by its numbers', () {
    final printed = filedBook.printed!;
    for (final (i, one) in printed.all.indexed) {
      expect((one.from.section, one.number), (i, i + 1));
    }
  });

  test('a chapter runs from its heading to the next, across files', () {
    final printed = sharedBook.printed!;
    expect(
      [for (final one in printed.all) (one.number, one.from, one.to)],
      [
        (1, (section: 0, offset: 200), (section: 0, offset: 600)),
        (2, (section: 0, offset: 600), (section: 1, offset: 300)),
        (3, (section: 1, offset: 300), (section: 2, offset: 500)),
      ],
    );
    expect(printed.at(0, 599)?.number, 1);
    expect(printed.at(0, 600)?.number, 2);
    expect(printed.at(1, 299)?.number, 2);
    expect(printed.at(1, 300)?.number, 3);
  });

  test('pages before the first chapter and after the last are no chapter', () {
    final printed = sharedBook.printed!;
    expect(printed.at(0, 10)?.number, isNull);
    expect(printed.at(0, 10)?.to, (section: 0, offset: 200));
    expect(printed.at(2, 700)?.number, isNull);
    expect(printed.at(2, 700)?.to, (section: 3, offset: 0));
  });

  test('the words of a chapter come from each file it touches', () {
    final printed = sharedBook.printed!;
    final second = printed.all[1];
    expect(printed.between(second.from, second.to), (
      words: 400 + 600,
      minutes: 2 + 3,
      letters: 700,
    ));
    expect(printed.between((section: 1, offset: 150), second.to).words, 300);
  });

  test('a chapter is finished when every file it touches is finished', () {
    final printed = sharedBook.printed!;
    expect(
      [for (final one in printed.all) printed.finished(one)],
      [true, false, false],
    );
  });

  test('an epilogue stands with the numbered chapters', () {
    final book = PrintedBook(sharedBook.sections, [
      ...sharedBook.contents,
      {'title': 'Epilogue', 'href': 'c', 'offset': 900, 'depth': 0},
    ]);
    expect(book.printed!.all.last.title, 'Epilogue');
    expect(book.printed!.all, hasLength(4));
  });

  test('chapters without numbers are listed by their names', () {
    final book = PrintedBook(sharedBook.sections, [
      {'title': 'The Tern', 'href': 'a', 'offset': 0, 'depth': 0},
      {'title': 'Low Water', 'href': 'a', 'offset': 500, 'depth': 0},
    ]);
    expect(
      [for (final one in book.printed!.all) one.title],
      ['The Tern', 'Low Water'],
    );
  });

  test('two headings in one spot are one chapter', () {
    final book = PrintedBook(sharedBook.sections, [
      {'title': 'The Ferry', 'href': 'a', 'offset': 0, 'depth': 0},
      {'title': 'Chapter 1', 'href': 'a', 'offset': 0, 'depth': 0},
      {'title': 'Chapter 2', 'href': 'a', 'offset': 500, 'depth': 0},
    ]);
    expect([for (final one in book.printed!.all) one.number], [1, 2]);
  });

  PrintedBook book(
    List<String> files,
    List<(String, String, int, int)> contents, {
    Set<String> empty = const {},
  }) => PrintedBook(
    [
      for (final (i, href) in files.indexed)
        {
          'href': href,
          'index': i,
          'length': empty.contains(href) ? 0 : 1000,
          'chapter': i + 1,
          'words': empty.contains(href) ? 0 : 200,
          'minutes': 1,
          'notes': 0,
          'completed': i == 0,
        },
    ],
    [
      for (final (title, href, offset, depth) in contents)
        {'title': title, 'href': href, 'offset': offset, 'depth': depth},
    ],
  );

  List<(int?, BookPoint, BookPoint)> spans(PrintedBook book) => [
    for (final one in book.printed!.all) (one.number, one.from, one.to),
  ];

  test('one chapter in three files is one chapter', () {
    final long = book(
      ['a', 'b', 'c', 'd'],
      [('Chapter 1', 'a', 0, 0), ('Chapter 2', 'd', 0, 0)],
    );
    expect(spans(long), [
      (1, (section: 0, offset: 0), (section: 3, offset: 0)),
      (2, (section: 3, offset: 0), (section: 4, offset: 0)),
    ]);
    final printed = long.printed!;
    expect(
      [for (var i = 0; i < 4; i++) printed.at(i, 5)?.number],
      [1, 1, 1, 2],
    );
    expect(
      [for (var i = 0; i < 4; i++) printed.runsInto(i)],
      [false, true, true, false],
    );
    final first = printed.all.first;
    expect(printed.between(first.from, first.to).words, 600);
    expect(printed.finished(first), isFalse);
  });

  test('headings inside a chapter do not end it in the next file', () {
    final scenes = book(
      ['a', 'b', 'c'],
      [
        ('Chapter 1', 'a', 0, 0),
        ('Evening', 'b', 0, 1),
        ('Chapter 2', 'c', 0, 0),
      ],
    );
    expect(spans(scenes).first.$3, (section: 2, offset: 0));
  });

  test('a part heading in its own file opens the chapter after it', () {
    final parts = book(
      ['a', 'b', 'c', 'd', 'e', 'f'],
      [
        ('Part One', 'a', 0, 0),
        ('Chapter 1', 'b', 0, 1),
        ('Part Two', 'd', 0, 0),
        ('Chapter 2', 'e', 0, 1),
        ('Chapter 3', 'f', 0, 1),
      ],
    );
    expect(spans(parts), [
      (1, (section: 0, offset: 0), (section: 3, offset: 0)),
      (2, (section: 3, offset: 0), (section: 5, offset: 0)),
      (3, (section: 5, offset: 0), (section: 6, offset: 0)),
    ]);
    final printed = parts.printed!;
    expect(
      [for (final one in printed.all) printed.placeOf(one)],
      ['b', 'e', 'f'],
    );
    expect(
      [
        for (final one in printed.ordered(
          outlineOf(parts.contents, parts.files),
        ))
          (one.title, one.section),
      ],
      [
        ('Part One', 0),
        ('Chapter 1', 0),
        ('Part Two', 1),
        ('Chapter 2', 1),
        ('Chapter 3', 2),
      ],
    );
  });

  test(
    'a book of parts whose files are its chapters opens them with the parts',
    () {
      final parts = book(
        ['a', 'b', 'c', 'd'],
        [
          ('Part One', 'a', 0, 0),
          ('Chapter 1', 'b', 0, 1),
          ('Part Two', 'c', 0, 0),
          ('Chapter 2', 'd', 0, 1),
        ],
      );
      expect(
        [for (final one in parts.printed!.all) (one.number, one.from.section)],
        [(1, 0), (2, 2)],
      );
    },
  );

  test('books that leave their numbers open are told by their files', () {
    final files = ['a', 'b', 'c', 'd'];
    for (final (reason, contents) in [
      ('no contents', <(String, String, int, int)>[]),
      ('names only', [('The Tern', 'a', 0, 0), ('Low Water', 'd', 0, 0)]),
      ('a gap', [('Chapter 1', 'a', 0, 0), ('Chapter 4', 'd', 0, 0)]),
      ('pages after the last', [('Chapter 1', 'a', 0, 0)]),
    ]) {
      expect(book(files, contents).printed, isNull, reason: reason);
    }
    final plate = book(
      ['a', 'b', 'c'],
      [('Chapter 1', 'a', 0, 0), ('Chapter 2', 'c', 0, 0)],
      empty: {'b'},
    );
    expect(
      [for (final one in plate.printed!.all) (one.number, one.from.section)],
      [(1, 0), (2, 2)],
    );
  });
}
