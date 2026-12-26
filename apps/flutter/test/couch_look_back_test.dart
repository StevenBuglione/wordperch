import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/debrief.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';
import 'package:wordperch_playground/reader/test_me/buttons.dart';
import 'package:wordperch_playground/reader/test_me/couch/page.dart';
import 'package:wordperch_playground/reader/tv/said.dart';
import 'package:wordperch_playground/ui/cut_words.dart';

import 'support/couch.dart' show Remote;
import 'support/phone_tour.dart';
import 'support/test_rounds.dart';

const _first =
    'Mr. Wickham did not play at whist, and with ready delight was he received '
    'at the other table between Elizabeth and Lydia.';
const _second = 'Jane listened with astonishment and concern.';
const _long =
    '“An unhappy alternative is before you, Elizabeth. From this day you must '
    'be a stranger to one of your parents. Your mother will never see you '
    'again if you do not marry Mr. Collins, and I will never see you again if '
    'you do.”';
const _shortened =
    'Mrs. Bennet and her daughters apologized most civilly for Lydia’s '
    'interruption, and promised that it should not occur again, if he would '
    'resume his book; but Mr. Collins, after assuring them that he…';
const _three = [
  ('Mr. Wickham, Elizabeth and Lydia', _first, 0),
  ('Jane', _second, 400),
  ('Elizabeth and Mr. Collins', _long, 900),
];

Json _moment(String title, String quote, int start) => {
  'title': title,
  'kind': 'together',
  'quote': quote,
  'href': 'chapter-1',
  'start': start,
  'end': start + quote.length,
  'names': title.split(RegExp(', | and ')),
};

Future<void> _open(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour, List<(String, int)> read) body, {
  double textScale = 1,
  String language = 'en',
  List<(String, String, int)> moments = _three,
  List<String> met = const [],
}) => PhoneTour.run(
  tester,
  screen: const Size(1920, 1080),
  tv: true,
  textScale: textScale,
  replies: {
    'display/books/test/test-me': novelRound,
    'display/books/test/debrief': {
      'met': met,
      'moments': [
        for (final (title, quote, at) in moments) _moment(title, quote, at),
      ],
    },
  },
  (tour) async {
    tester.view
      ..padding = FakeViewPadding.zero
      ..viewPadding = FakeViewPadding.zero;
    final read = <(String, int)>[];
    await tour.show(
      Builder(
        builder: (context) => Localizations.override(
          context: context,
          locale: Locale(language),
          child: Debrief(
            tour.session,
            tour.book,
            const PastChapter(16, number: 16),
            (href, at) => read.add((href, at)),
          ),
        ),
      ),
    );
    await tour.settle(20);
    await body(tour, read);
  },
);

Future<void> _press(PhoneTour tour, Remote key, [int times = 1]) async {
  for (var i = 0; i < times; i++) {
    await tour.tester.sendKeyEvent(key, platform: 'android');
    await tour.settle(8);
  }
}

const _pictures = String.fromEnvironment('PICTURES');

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'The remote goes through the passages and reads the one shown',
    (tester) => _open(tester, (tour, read) async {
      await tour.loadPictures();
      await tour.settle(10);
      if (_pictures.isNotEmpty) await tour.photograph('$_pictures/one.png');
      expect(find.text('Mr. Wickham, Elizabeth and Lydia'), findsOneWidget);
      await _press(tour, Remote.arrowDown);
      if (_pictures.isNotEmpty) await tour.photograph('$_pictures/two.png');
      expect(find.text('Jane'), findsOneWidget);
      await _press(tour, Remote.arrowRight);
      await _press(tour, Remote.select);
      expect(read, [('chapter-1', 400)]);
    }),
  );

  testWidgets(
    'The light is on Keep reading, and OK leaves',
    (tester) => _open(tester, (tour, read) async {
      await _press(tour, Remote.select);
      await tour.settle(10);
      expect(find.byType(Debrief), findsNothing);
      expect(read, isEmpty);
    }),
  );

  testWidgets(
    'Large letters still fit',
    (tester) => _open(tester, textScale: 1.6, (tour, read) async {
      await tour.loadPictures();
      await tour.settle(10);
      if (_pictures.isNotEmpty) await tour.photograph('$_pictures/large.png');
      expect(tester.takeException(), isNull);
      final quote = tester.getRect(find.textContaining(_first));
      final area = tester.getRect(find.byType(TvSaid));
      expect(quote.top, greaterThan(area.top));
      expect(quote.height, lessThan(area.height * .72));
    }),
  );

  testWidgets(
    'A shortened passage doesn’t end on a line with one word',
    (tester) => _open(
      tester,
      moments: [('Mrs. Bennet and Mr. Collins', _shortened, 0)],
      (tour, read) async {
        await tour.loadPictures();
        await tour.settle(10);
        if (_pictures.isNotEmpty) {
          await tour.photograph('$_pictures/tv-cut.png');
        }
        expect(
          find.textContaining('after assuring them that…'),
          findsOneWidget,
        );
        expect(find.textContaining('he…'), findsNothing);
      },
    ),
  );

  testWidgets(
    'A long passage is whole and the lines beside it end on a word',
    (tester) => _open(tester, (tour, read) async {
      await tour.loadPictures();
      await _press(tour, Remote.arrowDown, 2);
      if (_pictures.isNotEmpty) await tour.photograph('$_pictures/long.png');
      final quote = tester.getRect(find.textContaining(_long));
      final area = tester.getRect(find.byType(TvSaid));
      expect(quote.top, greaterThanOrEqualTo(area.top));
      expect(quote.bottom, lessThanOrEqualTo(area.bottom));
      await _press(tour, Remote.arrowUp);
      final near = [
        for (final words in tester.widgetList<Text>(
          find.descendant(
            of: find.byType(CutWords),
            matching: find.byType(Text),
          ),
        ))
          words.data!,
      ];
      expect(near, hasLength(2));
      for (final (said, whole) in [(near.first, _first), (near.last, _long)]) {
        expect(said, endsWith('…'));
        final kept = said.substring(0, said.length - 1);
        expect(whole, startsWith(kept));
        expect(whole.substring(kept.length), matches(r'^[\s,;:.–—-]'));
      }
    }),
  );

  testWidgets(
    'Test me comes last where the chapter has one',
    (tester) => _open(tester, (tour, read) async {
      final test = tester.getRect(find.text('Test me'));
      expect(test.left, greaterThan(tester.getRect(find.text('Recap')).right));
      await _press(tour, Remote.arrowRight, 5);
      await _press(tour, Remote.select);
      await tour.settle(20);
      expect(find.byType(CouchTestPage), findsOneWidget);
    }),
  );

  testWidgets(
    'A lone passage has no dots',
    (tester) => _open(tester, moments: [_three[1]], (tour, read) async {
      if (_pictures.isNotEmpty) await tour.photograph('$_pictures/lone.png');
      expect(find.textContaining(_second), findsOneWidget);
      expect(find.byType(TestSteps), findsNothing);
    }),
  );

  testWidgets(
    'It speaks Spanish and fits',
    (tester) => _open(tester, language: 'es', (tour, read) async {
      await tour.loadPictures();
      await tour.settle(10);
      if (_pictures.isNotEmpty) await tour.photograph('$_pictures/es.png');
      expect(find.text('Seguir leyendo'), findsOneWidget);
      expect(tester.takeException(), isNull);
      for (final words in find.byType(Text).evaluate()) {
        final box = tester.getRect(find.byWidget(words.widget));
        expect(box.right, lessThanOrEqualTo(1920));
      }
    }),
  );

  testWidgets('Who was met is said only where the heading doesn’t say it', (
    tester,
  ) async {
    await _open(tester, met: ['Elizabeth'], (tour, _) async {
      expect(find.textContaining('Met in'), findsNothing);
      expect(find.text('Chapter 16'), findsOneWidget);
    });
    await _open(tester, met: ['Elizabeth', 'Mary'], (tour, _) async {
      expect(
        find.text('Chapter 16  ·  Met in this chapter: Elizabeth, Mary.'),
        findsOneWidget,
      );
    });
  });
}
