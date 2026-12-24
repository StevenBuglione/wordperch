import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/corners/corners.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/display_options.dart';
import 'package:wordperch_playground/reader/picked_tools.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/themes/sheet.dart';

import 'support/phone_tour.dart';

Future<void> _page(
  WidgetTester tester,
  Future<void> Function(PhoneTour tour) body, {
  Size screen = const Size(402, 874),
  String appearance = 'DARK',
}) =>
    PhoneTour.run(tester, screen: screen, appearance: appearance, (tour) async {
      final book = await tour.session.catalog.book('test');
      await tour.show(ReadingPage(tour.session, book, null));
      await tour.settle(40);
      await body(tour);
    });

bool _shown(WidgetTester tester) =>
    tester.widget<ReadingCorners>(find.byType(ReadingCorners)).shown;

double _contrast(Color words, Color behind) {
  final a = words.computeLuminance() + .05, b = behind.computeLuminance() + .05;
  return a > b ? a / b : b / a;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final row in ['Themes & Settings', 'Find in book']) {
    testWidgets('$row hides the corners and gives them back', (tester) async {
      await _page(tester, (tour) async {
        expect(_shown(tester), isTrue);
        await tester.tap(find.bySemanticsLabel('More'));
        await tour.settle(40);
        await tester.tap(find.text(row));
        await tour.settle(40);
        expect(_shown(tester), isFalse);
        await tester.binding.handlePopRoute();
        await tour.settle(40);
        expect(find.byType(ThemesSheet), findsNothing);
        expect(find.byType(TextField), findsNothing);
        expect(_shown(tester), isTrue);
      });
    });
  }

  testWidgets('a held word offers its tools once', (tester) async {
    await _page(tester, (tour) async {
      await tester.longPressAt(const Offset(180, 420));
      await tour.settle(20);
      expect(find.text('Add note'), findsOneWidget);
      expect(find.byType(PickedTools), findsNothing);
    });
  });

  for (final appearance in ['PAPER', 'DARK']) {
    testWidgets('its tools can be read sideways in $appearance', (
      tester,
    ) async {
      await _page(
        tester,
        screen: const Size(874, 402),
        appearance: appearance,
        (tour) async {
          await tester.longPressAt(const Offset(437, 200));
          await tour.settle(20);
          final words = tester.renderObject<RenderParagraph>(
            find.descendant(
              of: find.byType(PickedTools),
              matching: find.text('Add note'),
            ),
          );
          final body = find.byType(PageBody);
          final paper = PageTone.of(
            tester.element(body),
            tester.widget<PageBody>(body).reader,
          ).palette(tester.element(body)).background;
          expect(_contrast(words.text.style!.color!, paper), greaterThan(4.5));
        },
      );
    });
  }
}
