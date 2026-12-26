import 'dart:convert';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/debrief.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';

import 'support/phone_tour.dart';

const _book = 'AS no objection was made, they set out at a suitable hour.';
const _shown = 'As no objection was made, they set out at a suitable hour.';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('A quote is shown for reading and kept as the book has it', (
    tester,
  ) async {
    final kept = <Object?>[];
    await PhoneTour.run(
      tester,
      (tour) async {
        await tour.show(
          Debrief(
            tour.session,
            tour.book,
            const PastChapter(1, number: 1),
            (_, _) {},
          ),
        );
        await tour.settle();
        expect(find.text(_shown), findsOneWidget);
        expect(find.text(_book), findsNothing);
        await tester.tap(find.text('Save'));
        await tour.settle();
        expect(kept, [_book]);
      },
      screen: const Size(402, 874),
      replies: {
        'POST books/test/notes': (http.BaseRequest asked) {
          final sent = jsonDecode((asked as http.Request).body) as Json;
          kept.add(sent['quote']);
          return null;
        },
        'books/test/debrief': {
          'met': <String>[],
          'moments': [
            {
              'title': 'Mara, Jory and Ann',
              'kind': 'together',
              'quote': _book,
              'shown': _shown,
              'href': 'chapter-1',
              'start': 0,
              'end': _book.length,
              'names': ['Mara', 'Jory', 'Ann'],
            },
          ],
        },
      },
    );
  });
}
