import 'dart:math' as math;

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/riding_title.dart';
import 'package:wordperch_playground/ui/small_title.dart';
import 'package:wordperch_playground/ui/title_search.dart';
import 'package:wordperch_playground/ui/tokens.dart';
import 'package:wordperch_playground/ui/top_row.dart';

import 'support/page_measure.dart';
import 'support/phone_tour.dart';

typedef _Open = Future<void> Function(PhoneTour tour);

final _pages = <String, (String, _Open)>{
  'Home': ('Home', (_) async {}),
  'Library': ('Library', (t) => t.tap('Library')),
  'Notebook': ('Notebook', (t) => t.tap('Notebook')),
  'Chats': (
    'Chats',
    (t) async {
      await t.tap('Chats');
      await t.tap('All chats');
    },
  ),
  'A book': ('The River Gate', (t) => t.visit(['book', 'test'])),
};

bool _holds(Element element, Type type) {
  var found = false;
  void look(Element child) {
    if (found) return;
    found = child.widget.runtimeType == type;
    if (!found) child.visitChildren(look);
  }

  look(element);
  return found;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('A title is centred when that clears the buttons', () {
    expect(titleStart(362, 0, 54, 80), 141);
    expect(titleStart(362, 0, 156, 92), 0);
    expect(titleStart(362, 54, 120, 160), 68);
    expect(titleStart(362, 56, 124, 182), 56);
    expect(titleStart(362, 54, 101, 160), 101);
  });

  testWidgets('Search keeps its field where the title was', (tester) async {
    await PhoneTour.run(
      tester,
      screen: const Size(402, 700),
      state: 'standard',
      (tour) async {
        await tour.visit(['search', 'river']);
        final position = PageMeasure(tester).position!;
        expect(position.maxScrollExtent, greaterThan(100));
        position.jumpTo(100);
        await tour.settle();
        final field = find.byType(TextField).hitTestable();
        expect(tester.getRect(field).top, lessThan(80));
      },
    );
  });

  testWidgets('Highlights has a small title in the middle beside Back', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await tour.tap('Notebook');
      await tour.tap('All highlights and notes');
      await tour.tap('Highlights');
      final title = find.text('Highlights').hitTestable();
      expect(title, findsOneWidget);
      expect(tester.widget<Text>(title).style?.fontSize, PhoneText.body.size);
      expect(tester.getCenter(title).dx, closeTo(201, 1));
    });
  });

  for (final width in [402.0, 375.0, 320.0]) {
    for (final scale in [1.0, 2.0]) {
      for (final MapEntry(key: name, value: (title, open)) in _pages.entries) {
        testWidgets('$name keeps its title at $width and ${scale}x', (
          tester,
        ) async {
          await PhoneTour.run(
            tester,
            screen: Size(width, 700),
            textScale: scale,
            state: 'standard',
            (tour) async {
              await open(tour);
              final position = PageMeasure(tester).position!;
              for (final stop in [60.0, 200.0, 420.0]) {
                position.jumpTo(
                  stop.clamp(0, position.maxScrollExtent).toDouble(),
                );
                await tour.settle();
              }
              final shown = find
                  .byType(SmallTitle)
                  .evaluate()
                  .where((e) => ModalRoute.of(e)?.isCurrent ?? true)
                  .where(
                    (e) => !e
                        .findAncestorWidgetOfExactType<ExcludeSemantics>()!
                        .excluding,
                  )
                  .toList();
              expect(shown, hasLength(1), reason: 'one small title shows');
              final small = shown.single;
              expect((small.widget as SmallTitle).title, title);
              final place = placeOf(small)!;
              final words = tester.renderObject<RenderParagraph>(
                find.descendant(
                  of: find.byElementPredicate((e) => e == small),
                  matching: find.byType(RichText),
                ),
              );
              if (title != 'The River Gate') {
                expect(words.didExceedMaxLines, isFalse, reason: 'cut short');
              }

              final search = small.findAncestorWidgetOfExactType<TitleSearch>();
              final whole = tester.getRect(
                find
                    .ancestor(
                      of: find.byElementPredicate((e) => e == small),
                      matching: find.byType(
                        search == null ? BarRow : PlacedTitle,
                      ),
                    )
                    .first,
              );
              final pieces = search == null
                  ? find.descendant(
                      of: find.byType(BarRow),
                      matching: find.byType(LayoutId),
                    )
                  : find.descendant(
                      of: find.byType(TitleSearch),
                      matching: find.byType(GlassSurface),
                    );
              final buttons = [
                for (final piece in pieces.evaluate())
                  if (ModalRoute.of(piece)?.isCurrent ?? true)
                    if (!_holds(piece, SmallTitle) &&
                        !_holds(piece, RidingTitle) &&
                        piece.findAncestorWidgetOfExactType<SmallTitle>() ==
                            null)
                      placeOf(piece)!,
              ].where((r) => whole.inflate(1).overlaps(r)).toList();
              expect(buttons, isNotEmpty);
              for (final button in buttons) {
                expect(
                  place.inflate(7).overlaps(button),
                  isFalse,
                  reason: '$place is on a button at $button',
                );
              }
              expect(place.left, greaterThanOrEqualTo(whole.left - .5));
              expect(place.right, lessThanOrEqualTo(whole.right + .5));

              final centred = Rect.fromCenter(
                center: whole.center,
                width: place.width,
                height: place.height,
              );
              final fits = buttons.every(
                (b) => !centred.inflate(13).overlaps(b),
              );
              final before = buttons
                  .where((b) => b.right <= place.left)
                  .fold<double?>(null, (_, b) => b.right);
              final after = buttons
                  .where((b) => b.left >= place.right)
                  .fold(whole.right, (at, b) => math.min(at, b.left));
              final between = before == null
                  ? whole.left
                  : (before + after - place.width) / 2;
              if (fits) {
                expect(place.center.dx, closeTo(whole.center.dx, 1));
              } else {
                expect(
                  place.left,
                  anyOf(closeTo(between, 1), closeTo(centred.left, 1)),
                );
              }
            },
          );
        });
      }
    }
  }
}
