import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/reader/debrief.dart';
import 'package:wordperch_playground/reader/past_chapter.dart';
import 'package:wordperch_playground/reader/tv/said.dart';

import 'support/couch.dart' show Remote;
import 'support/phone_tour.dart';

const _first =
    'Mr. Wickham did not play at whist, and with ready delight was he received '
    'at the other table between Elizabeth and Lydia.';
const _second = 'Jane listened with astonishment and concern.';

Json _moment(String title, String quote, int start) => {
  'title': title,
  'kind': 'together',
  'quote': quote,
  'href': 'chapter-1',
  'start': start,
  'end': start + quote.length,
  'names': ['Elizabeth'],
};

Future<void> _open(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour, List<(String, int)> read) body, {
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: const Size(1920, 1080),
  tv: true,
  textScale: textScale,
  replies: {
    'display/books/test/debrief': {
      'met': <String>[],
      'moments': [
        _moment('Mr. Wickham, Elizabeth and Lydia', _first, 0),
        _moment('Jane', _second, 400),
      ],
    },
  },
  (tour) async {
    tester.view
      ..padding = FakeViewPadding.zero
      ..viewPadding = FakeViewPadding.zero;
    final read = <(String, int)>[];
    await tour.show(
      Debrief(
        tour.session,
        tour.book,
        const PastChapter(16, number: 16),
        (href, at) => read.add((href, at)),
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
}
