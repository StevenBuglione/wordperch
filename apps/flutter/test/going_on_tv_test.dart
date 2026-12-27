import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/front/couch/reading_lane.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/shelves.dart';

import 'support/phone_tour.dart';
import 'support/tv_sofa.dart';

const _ok = LogicalKeyboardKey.select, _back = LogicalKeyboardKey.escape;

CatalogBook _started(TvSofa sofa) => CatalogBook.fromJson({
  ...sofa.tour.library.books.first,
  'editionId': 'sample-0',
  'progressPercent': 40,
  'status': 'reading',
});

Json _chapters(List<(String, int)> done) => {
  'chapters': [
    for (final (i, (mode, at)) in done.indexed)
      {'href': 'c$i.xhtml', 'at': at, 'mode': mode},
  ],
};

Future<void> _leave(TvSofa sofa) async {
  for (var i = 0; i < 3; i++) {
    if (find.byType(ReadingPage).evaluate().isEmpty) break;
    await sofa.press(_back);
    await sofa.tour.settle();
  }
  expect(find.byType(ReadingPage), findsNothing);
}

void _opened(TvSofa sofa, ReadingWay way) {
  expect(find.byType(ReadingPage), findsOneWidget);
  expect(sofa.controls.way, way);
  expect(sofa.controls.playing, way == ReadingWay.listen);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, chosen, done, way) in [
    ('nothing known', null, const <(String, int)>[], ReadingWay.focus),
    ('Page chosen', 'read', const <(String, int)>[], ReadingWay.page),
    ('Listen chosen', 'listen', const <(String, int)>[], ReadingWay.listen),
    (
      'a last chapter heard on a phone',
      null,
      const [('listen', 20), ('page', 10)],
      ReadingWay.listen,
    ),
    (
      'a last chapter read by eye on a phone and Listen chosen',
      'listen',
      const [('listen', 10), ('page', 20), ('coverage', 30)],
      ReadingWay.page,
    ),
  ]) {
    testWidgets('a book new to the TV with $name opens in ${way.name}', (
      tester,
    ) async {
      await TvSofa.run(
        tester,
        settings: {'reader.way': ?chosen},
        replies: {'display/editions/sample-0/chapters': _chapters(done)},
        (sofa) async {
          tester
              .widget<ReadingLane>(find.byType(ReadingLane))
              .start(_started(sofa));
          await sofa.tour.settle(30);
          _opened(sofa, way);
          if (way == ReadingWay.listen) await sofa.press(_ok);
        },
      );
    });
  }

  testWidgets('a book begun with Listen goes on aloud', (tester) async {
    await TvSofa.run(tester, (sofa) async {
      tester
          .widget<DiscoveryView>(find.byType(DiscoveryView))
          .listen(sofa.tour.book);
      await sofa.tour.settle();
      _opened(sofa, ReadingWay.listen);
      await sofa.press(_ok);
      await _leave(sofa);
      tester
          .widget<ReadingLane>(find.byType(ReadingLane))
          .start(sofa.tour.book);
      await sofa.tour.settle(30);
      _opened(sofa, ReadingWay.listen);
      await sofa.press(_ok);
    });
  });

  for (final way in ReadingWay.values) {
    testWidgets('the next book opens in ${way.name} like the one before', (
      tester,
    ) async {
      await TvSofa.run(tester, (sofa) async {
        await sofa.open();
        sofa.controls.setMode(way);
        await sofa.tour.settle();
        if (sofa.controls.playing) await sofa.press(_ok);
        await _leave(sofa);
        unawaited(
          finishBook(
            tester.element(find.byType(ReadingLane)),
            sofa.session,
            sofa.tour.book,
          ),
        );
        await sofa.tour.settle(30);
        final lane = tester.widget<ReadingLane>(find.byType(ReadingLane));
        lane.start(lane.books.first);
        await sofa.tour.settle(30);
        _opened(sofa, way);
        expect(
          tester.widget<ReadingPage>(find.byType(ReadingPage)).book.id,
          isNot(sofa.tour.book.id),
        );
        if (way == ReadingWay.listen) await sofa.press(_ok);
      });
    });
  }
}
