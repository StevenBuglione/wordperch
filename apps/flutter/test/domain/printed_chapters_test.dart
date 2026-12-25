import 'package:flutter_test/flutter_test.dart';

import '../support/printed_books.dart';

void main() {
  test('a book whose files are its chapters keeps counting its files', () {
    expect(filedBook.printed, isNull);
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
}
