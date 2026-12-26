import 'dart:typed_data';

import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/note_comparison.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/phone_tour.dart';

const _bar = 59.0;
const _screen = Size(402, 874);

Future<Color Function(Offset at)> _drawn(WidgetTester tester) async {
  final layer = tester.binding.renderViews.single.debugLayer! as OffsetLayer;
  final data = await tester.runAsync<ByteData>(() async {
    final image = await layer.toImage(Offset.zero & _screen);
    final bytes = await image.toByteData();
    image.dispose();
    return bytes!;
  });
  return (Offset at) {
    final i = (at.dy.round() * _screen.width.round() + at.dx.round()) * 4;
    int part(int n) => data!.getUint8(i + n);
    return Color.fromARGB(part(3), part(0), part(1), part(2));
  };
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> compare(
    WidgetTester tester,
    Future<void> Function(PhoneTour tour) body, {
    String appearance = 'DARK',
    String mine = 'A map can be precise and still be out of date.',
  }) => PhoneTour.run(tester, screen: _screen, appearance: appearance, (
    tour,
  ) async {
    await tour.show(
      NoteComparison(tour.session.notes, {
        'id': 'n',
        'bookId': 'test',
        'body': mine,
      }),
    );
    await body(tour);
  });

  for (final appearance in const ['DARK', 'CONTRAST', 'PAPER']) {
    testWidgets('one colour runs up behind the clock when $appearance', (
      tester,
    ) async {
      await compare(tester, appearance: appearance, (tour) async {
        final page = tester.element(find.byType(NoteComparison));
        final canvas = Tones.of(page).canvas;
        final colour = await _drawn(tester);
        for (final x in const [3.0, 201.0, 398.0]) {
          for (final y in const [2.0, _bar - 2, _bar + 2]) {
            expect(colour(Offset(x, y)), canvas, reason: 'at $x, $y');
          }
        }
        expect(colour(const Offset(3, 500)), canvas);
        expect(
          canvas.computeLuminance() > .5,
          appearance == 'PAPER',
          reason: 'the page is not in $appearance',
        );
      });
    });
  }

  testWidgets('nothing starts under the clock', (tester) async {
    await compare(tester, (tour) async {
      final page = find.byType(NoteComparison);
      final words = find.descendant(of: page, matching: find.byType(RichText));
      expect(words, findsWidgets);
      for (final one in words.evaluate()) {
        final box = one.renderObject! as RenderBox;
        final top = box.localToGlobal(Offset.zero).dy;
        expect(top, greaterThanOrEqualTo(_bar), reason: '${one.widget}');
      }
      expect(find.text('My version'), findsOneWidget);
      expect(find.text('Synced version'), findsOneWidget);
    });
  });

  testWidgets('both versions are named in the reader’s language', (
    tester,
  ) async {
    await compare(tester, (tour) async {
      StyleScope.of(tour.context)!.change((style) => style.setLanguage('es'));
      await tour.settle();
      expect(find.text('Mi versión'), findsOneWidget);
      expect(find.text('Versión sincronizada'), findsOneWidget);
    });
  });

  testWidgets('a long note is read to its end and decided there', (
    tester,
  ) async {
    await compare(tester, mine: 'The river moved again. ' * 120, (tour) async {
      final keep = find.text('Decide later');
      await tester.scrollUntilVisible(
        keep,
        300,
        scrollable: find
            .descendant(
              of: find.byType(NoteComparison),
              matching: find.byType(Scrollable),
            )
            .first,
      );
      await tour.settle();
      final button = tester.getRect(keep);
      expect(button.bottom, lessThanOrEqualTo(_screen.height - 34));
      expect(button.top, greaterThan(_bar));
      await tester.tap(keep);
      await tour.settle();
      expect(find.byType(NoteComparison), findsNothing);
    });
  });
}
