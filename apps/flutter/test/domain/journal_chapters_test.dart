import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/domain/notebook/journal.dart';

void main() {
  test(
    'a stretch has the name of its own chapter, and one without a number has its own',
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
          ],
        }),
      );
      expect(
        [for (final stretch in thread.read) (stretch.chapter, stretch.title)],
        [(null, 'Interlude'), (2, 'The Oiled Gate'), (3, null)],
      );
    },
  );
}
