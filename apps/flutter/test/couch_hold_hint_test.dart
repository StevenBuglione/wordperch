import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/front/couch/ways.dart';

import 'support/couch.dart';
import 'support/phone_tour.dart' show PhoneTour;

final _hint = find.text('Hold OK for more');

void _coversNothing(WidgetTester tester) {
  final hint = tester.getRect(
    find.ancestor(of: _hint, matching: find.byType(Padding)).first,
  );
  const screen = Rect.fromLTWH(0, 0, 960, 540);
  expect(screen.intersect(hint), hint);
  final shown = find.descendant(
    of: find.byType(FinishedBook),
    matching: find.byWidgetPredicate(
      (one) => one is RichText || one is RawImage,
    ),
  );
  var seen = 0;
  for (final one in shown.evaluate()) {
    final box = one.renderObject! as RenderBox;
    if (!box.hasSize || box.size.isEmpty) continue;
    final here = Rect.fromPoints(
      box.localToGlobal(Offset.zero),
      box.localToGlobal(box.size.bottomRight(Offset.zero)),
    );
    if (here.width * here.height > 960 * 540 / 2) continue;
    seen++;
    expect(here.overlaps(hint), isFalse, reason: '${one.widget} at $here');
  }
  expect(seen, greaterThan(4));
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> finished(
    WidgetTester tester,
    Future<void> Function(Couch couch) body, {
    double textScale = 1,
  }) => Couch.app(tester, textScale: textScale, (couch) async {
    final ways = find.byType(CouchWays);
    final session = tester.widget<CouchWays>(ways).session;
    unawaited(
      finishBook(
        tester.element(ways),
        session,
        CatalogBook.fromJson(const {
          'id': 'test',
          'title': 'Salt Roads',
          'library': 'sample',
        }),
      ),
    );
    await couch.settle();
    await body(couch);
  });

  for (final scale in [1.0, 1.3]) {
    testWidgets('the hint covers nothing after a book, text at $scale', (
      tester,
    ) async {
      await finished(tester, textScale: scale, (couch) async {
        expect(couch.lit, ['The Last Light, Mae Linden']);
        await tester.pump(const Duration(seconds: 2));
        await couch.settle();
        expect(_hint, findsOneWidget);
        _coversNothing(tester);
      });
    });
  }

  testWidgets('a button without a menu shows no hint', (tester) async {
    await finished(tester, (couch) async {
      await couch.press(Remote.arrowUp);
      expect(couch.lit, ['Loved it']);
      await tester.pump(const Duration(seconds: 2));
      await couch.settle();
      expect(_hint, findsNothing);
    });
  });
}
