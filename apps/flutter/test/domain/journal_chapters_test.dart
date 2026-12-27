import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/journal.dart';

void main() {
  test(
    'chapters stand in the order of the book, those without a number too',
    () {
      final thread = threadOf(
        Journal.fromJson({
          'book': 'test',
          'pages': [
            {'id': 'a', 'kind': 'idea', 'chapter': 2},
          ],
          'questions': [
            {'page': 'a', 'block': 'q', 'chapterTitle': 'Interlude'},
          ],
          'scraps': [
            {'id': 's', 'chapter': 2, 'chapterTitle': 'The Oiled Gate'},
            {'id': 't', 'chapter': 3},
            {'id': 'u', 'chapterTitle': 'Part One'},
            {'id': 'v', 'chapterTitle': 'Afterword'},
            {'id': 'w', 'chapterTitle': 'Part Two'},
          ],
          'unnumbered': [
            {'title': 'Part One'},
            {'title': 'Interlude', 'after': 2},
            {'title': 'Part Two', 'after': 2},
            {'title': 'Afterword', 'after': 3},
          ],
        }),
        here: 2,
      );
      expect(
        [for (final stretch in thread.read) (stretch.chapter, stretch.title)],
        [
          (null, 'Part One'),
          (2, 'The Oiled Gate'),
          (null, 'Interlude'),
          (null, 'Part Two'),
        ],
      );
      expect(
        [for (final stretch in thread.later) (stretch.chapter, stretch.title)],
        [(3, null), (null, 'Afterword')],
      );
    },
  );
}
