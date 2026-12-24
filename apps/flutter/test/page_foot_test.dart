import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/corners/corners.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_turner.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/phone_tour.dart';

const _screen = Size(402, 874);

(double, double) _lines(WidgetTester tester) {
  final body = find.byType(PageBody).first;
  final drawn = find
      .descendant(
        of: body,
        matching: find.byElementPredicate(
          (e) => e.renderObject is RenderEditable,
        ),
      )
      .evaluate()
      .map((e) => e.renderObject! as RenderEditable)
      .first;
  final top = drawn.localToGlobal(Offset.zero).dy;
  return (top, top + drawn.getMaxIntrinsicHeight(drawn.size.width));
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final scale in ['1.0', '2.0']) {
    testWidgets('A new reader gets Slide, clear of the buttons, at $scale', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: _screen,
        settings: {'reader.textScale': scale},
        (tour) async {
          await tour.show(ReadingPage(tour.session, tour.book, null));
          await tour.settle(40);
          final turner = tester.widget<PageTurner>(find.byType(PageTurner));
          expect(turner.style, PageTurn.slide);
          bool shown() =>
              tester.widget<ReadingCorners>(find.byType(ReadingCorners)).shown;
          final room = CornerRoom.of(tester.element(find.byType(PageBody)));
          final before = _lines(tester);
          expect(before.$2, lessThanOrEqualTo(room.view.top));
          final was = shown();
          await tester.tapAt(const Offset(200, 430));
          await tour.settle(40);
          expect(shown(), !was);
          expect(_lines(tester), before);
          await tester.tapAt(const Offset(200, 430));
          await tour.settle(40);
          expect(shown(), was);
          expect(_lines(tester), before);
        },
      );
    });
  }
}
