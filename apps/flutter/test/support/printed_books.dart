import 'package:wordperch_playground/domain/printed_chapters.dart';

class PrintedBook {
  const PrintedBook(this.sections, this.contents);
  final List<Map<String, dynamic>> sections, contents;

  List<String> get files => [for (final one in sections) one['href'] as String];

  PrintedChapters? get printed =>
      PrintedChapters.of(contents: contents, sections: sections, files: files);
}

const sharedBook = PrintedBook(
  [
    {
      'href': 'a',
      'index': 0,
      'length': 1000,
      'chapter': 1,
      'words': 1000,
      'minutes': 5,
      'notes': 0,
      'completed': true,
    },
    {
      'href': 'b',
      'index': 1,
      'length': 1000,
      'chapter': 2,
      'words': 2000,
      'minutes': 10,
      'notes': 0,
      'completed': false,
    },
    {
      'href': 'c',
      'index': 2,
      'length': 1000,
      'chapter': 3,
      'words': 1000,
      'minutes': 5,
      'notes': 0,
      'completed': false,
    },
  ],
  [
    {'title': 'The Harbour', 'href': 'a', 'offset': 0, 'depth': 0},
    {'title': 'CHAPTER I.', 'href': 'a', 'offset': 200, 'depth': 0},
    {
      'title': 'She rowed at dusk. CHAPTER II.',
      'href': 'a',
      'offset': 600,
      'depth': 0,
    },
    {'title': 'Chapter III: The Tern', 'href': 'b', 'offset': 300, 'depth': 0},
    {'title': 'The licence', 'href': 'c', 'offset': 500, 'depth': 0},
  ],
);

const filedBook = PrintedBook(
  [
    {
      'href': 'a',
      'index': 0,
      'length': 1000,
      'chapter': 1,
      'words': 1000,
      'minutes': 5,
      'notes': 0,
      'completed': true,
    },
    {
      'href': 'b',
      'index': 1,
      'length': 1000,
      'chapter': 2,
      'words': 2000,
      'minutes': 10,
      'notes': 0,
      'completed': false,
    },
  ],
  [
    {'title': 'Chapter 1', 'href': 'a', 'offset': 0, 'depth': 0},
    {'title': 'Chapter 2', 'href': 'b', 'offset': 0, 'depth': 0},
  ],
);
