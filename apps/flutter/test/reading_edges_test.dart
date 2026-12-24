import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/book_scroll.dart';
import 'package:wordperch_playground/reader/chapter_end.dart';
import 'package:wordperch_playground/reader/corners/room.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_controls.dart';
import 'package:wordperch_playground/reader/page_timeline.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'support/page_measure.dart';
import 'support/phone_tour.dart';

const _look = 'reader.layout', _tone = 'reader.theme';

Rect _place(Finder finder) => placeOf(finder.evaluate().single)!;

Iterable<Rect> _lines() => find
    .descendant(of: find.byType(PageBody), matching: find.byType(EditableText))
    .evaluate()
    .map((element) => placeOf(element)!);

List<String> _overThePage(WidgetTester tester) {
  final screen = tester.view.physicalSize, found = <String>[];
  void visit(Element element) {
    final widget = element.widget;
    if (widget is GlassSurface ||
        widget is PageBody ||
        widget is PageTimeline) {
      return;
    }
    if (widget is ShaderMask || paintsOver(widget)) {
      final place = placeOf(element);
      if (place != null && place.width > screen.width / 2) {
        found.add('${widget.runtimeType} at $place');
      }
    }
    element.visitChildren(visit);
  }

  tester.element(find.byType(PageControls)).visitChildren(visit);
  return found;
}

Future<void> _open(PhoneTour tour) async {
  final book = await tour.session.catalog.book('test');
  await tour.show(ReadingPage(tour.session, book, null));
  await tour.settle(40);
}

Finder get _corner => find
    .byWidgetPredicate(
      (widget) =>
          widget is Semantics && widget.properties.label == 'Close book',
    )
    .hitTestable();

double _cornersTop(WidgetTester tester) =>
    CornerRoom.of(tester.element(find.byType(PageBody))).view.top;

Future<void> _tapPage(PhoneTour tour, {required bool shows}) async {
  final screen = tour.tester.view.physicalSize;
  await tour.tester.tapAt(screen.center(Offset.zero));
  await tour.settle();
  expect(_corner, shows ? findsOneWidget : findsNothing);
}

void main() {
  setUpAll(PhoneTour.loadFonts);
  for (final (width, scale, appearance, tone) in [
    (402.0, 1.0, 'DARK', 'night'),
    (375.0, 1.0, 'PAPER', 'paper'),
    (375.0, 2.0, 'PAPER', 'sepia'),
    (402.0, 2.0, 'CONTRAST', 'night'),
  ]) {
    final screen = Size(width, 874);
    final name = '$width wide, $tone page, ${scale}x text';

    testWidgets('Text runs under the corner buttons at $name', (tester) async {
      await PhoneTour.run(
        tester,
        screen: screen,
        textScale: scale,
        appearance: appearance,
        settings: {_look: 'scroll', _tone: tone},
        (tour) async {
          await _open(tour);
          final page = _place(find.byType(BookScroll));
          expect((page.top, page.bottom), (0, screen.height));
          expect(_overThePage(tester), isEmpty);
          final corners = _cornersTop(tester);
          expect(_lines().any((line) => line.bottom > corners), isTrue);
          final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
          await r.load(r.edition.chapters.length - 1, 0);
          await tour.settle(40);
          for (var i = 0; i < 40; i++) {
            await tester.drag(
              find.byType(BookScroll),
              const Offset(0, -700),
              warnIfMissed: false,
            );
            await tester.pump(const Duration(milliseconds: 60));
          }
          await tour.settle();
          expect(_corner, findsNothing);
          expect(_overThePage(tester), isEmpty);
          final end = _place(find.byType(ChapterEnd).last);
          expect(end.bottom, lessThanOrEqualTo(corners));
          for (final line in _lines()) {
            expect(line.bottom, lessThanOrEqualTo(corners));
          }
        },
      );
    });

    testWidgets('No line of a page sits under the corner buttons at $name', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: screen,
        textScale: scale,
        appearance: appearance,
        settings: {_look: 'pages', _tone: tone},
        (tour) async {
          await _open(tour);
          expect(_overThePage(tester), isEmpty);
          final corners = _cornersTop(tester);
          for (var page = 0; page < 3; page++) {
            expect(_lines(), isNotEmpty);
            for (final line in _lines()) {
              expect(line.bottom, lessThan(corners));
            }
            final still = _lines().toList();
            await _tapPage(tour, shows: false);
            expect(_overThePage(tester), isEmpty);
            expect(_lines(), still);
            await tester.tapAt(Offset(width - 12, 400));
            await tour.settle();
            expect(_corner, findsNothing);
            await _tapPage(tour, shows: true);
          }
        },
      );
    });
  }
}
