import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/whole_words.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<double> drawn(
    WidgetTester tester,
    String words,
    double factor, {
    double room = 200,
  }) async {
    await tester.pumpWidget(
      MaterialApp(
        home: MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(factor)),
          child: Center(
            child: SizedBox(
              width: room,
              child: WholeWords(words, 20, room: room),
            ),
          ),
        ),
      ),
    );
    final text = tester.widget<Text>(find.text(words));
    return MediaQuery.textScalerOf(
      tester.element(find.text(words)),
    ).scale(text.style!.fontSize!);
  }

  testWidgets('leaves words that fit at the size the reader chose', (t) async {
    expect(await drawn(t, 'Low Tide', 1), 20);
    expect(await drawn(t, 'Low Tide', 2), 40);
  });

  testWidgets('makes a long word smaller instead of breaking it', (t) async {
    final size = await drawn(t, 'Leatherstocking', 3);
    expect(size, inInclusiveRange(20, 59));
  });

  testWidgets('a long word is made smaller at the usual text size too', (
    t,
  ) async {
    expect(await drawn(t, 'Leatherstocking', 1, room: 130), lessThan(20));
    expect(await drawn(t, 'Leatherstocking', 1), 20);
  });

  testWidgets('never goes below seven tenths of the usual size', (t) async {
    expect(await drawn(t, 'Leatherstocking', 3, room: 40), closeTo(14, .01));
    expect(await drawn(t, 'Leatherstocking', 1, room: 40), closeTo(14, .01));
  });

  testWidgets('a word shrunk to fit stays on one line at any spacing', (
    tester,
  ) async {
    const quote = 'miracles, illuminations, struck unexpectedly in';
    for (final (book, tracking) in [(true, -.45), (false, -.8), (true, 0.0)]) {
      await tester.pumpWidget(
        MediaQuery(
          data: const MediaQueryData(textScaler: TextScaler.linear(53 / 17)),
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: Align(
              alignment: Alignment.topLeft,
              child: SizedBox(
                width: 338,
                child: WholeWords(
                  quote,
                  28,
                  room: 338,
                  book: book,
                  tracking: tracking,
                ),
              ),
            ),
          ),
        ),
      );
      final drawn = tester.renderObject<RenderParagraph>(find.byType(RichText));
      for (final word in quote.split(' ')) {
        final at = quote.indexOf(word);
        final lines = drawn.getBoxesForSelection(
          TextSelection(baseOffset: at, extentOffset: at + word.length),
        );
        expect(lines, hasLength(1), reason: '$word $book $tracking');
      }
    }
  });
}
