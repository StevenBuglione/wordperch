import 'dart:convert';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/debrief.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';

import 'support/phone_tour.dart';

const _book = 'AS no objection was made, they set out at a suitable hour.';
const _shown = 'As no objection was made, they set out at a suitable hour.';

const _shortened =
    'Jane listened with astonishment and concern: she knew not how to believe '
    'that Mr. Darcy could be so unworthy of Mr. Bingley’s regard; and yet it '
    'was not in her nature to question the veracity of a…';
const _pictures = String.fromEnvironment('PICTURES');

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

  testWidgets('A shortened quote doesn’t end on a line with one word', (
    tester,
  ) async {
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
        if (_pictures.isNotEmpty) await tour.photograph('$_pictures/cut.png');
        final said = tester.widget<Text>(find.textContaining('Jane listened'));
        expect(said.data, endsWith('…'));
        final drawn = tester.renderObject<RenderParagraph>(
          find.descendant(
            of: find.textContaining('Jane listened'),
            matching: find.byType(RichText),
          ),
        );
        expect(drawn.didExceedMaxLines, isFalse);
        final words = said.data!;
        final last = drawn.getBoxesForSelection(
          TextSelection(
            baseOffset: words.lastIndexOf(' ') + 1,
            extentOffset: words.length,
          ),
        );
        expect(last.first.left, greaterThan(0));
      },
      screen: const Size(402, 874),
      replies: {
        'books/test/debrief': {
          'met': <String>[],
          'moments': [
            {
              'title': 'Jane and Mr. Darcy',
              'kind': 'together',
              'quote': _shortened,
              'href': 'chapter-1',
              'start': 0,
              'end': _shortened.length,
              'names': ['Jane', 'Mr. Darcy'],
            },
          ],
        },
      },
    );
  });
}
