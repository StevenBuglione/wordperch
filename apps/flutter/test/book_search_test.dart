import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/book_search.dart';
import 'package:wordperch_playground/reader/find_sheet.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/ui/glass_surface.dart';
import 'package:wordperch_playground/ui/tones.dart';

import 'support/phone_tour.dart';

double _contrast(Color words, Color behind) {
  final a = words.computeLuminance() + .05, b = behind.computeLuminance() + .05;
  return a > b ? a / b : b / a;
}

List<Color> _colors(InlineSpan passage) {
  final found = <Color>[];
  void read(InlineSpan span, Color? outer) {
    if (span is! TextSpan) return;
    final color = span.style?.color ?? outer;
    if (span.text?.trim().isNotEmpty ?? false) found.add(color!);
    span.children?.forEach((child) => read(child, color));
  }

  read(passage, null);
  return found;
}

Future<void> _open(PhoneTour tour, String words) async {
  final tester = tour.tester;
  await tour.visit(['book', 'test']);
  await tour.settle(20);
  await tour.tapStarting('Resume');
  await tour.settle(40);
  await tester.tap(find.bySemanticsLabel('More'));
  await tour.settle(40);
  await tester.tap(find.text('Find in book'));
  await tour.settle(40);
  await tester.enterText(find.byType(TextField), words);
  await tour.settle(60);
}

Finder _inside(Finder matching) =>
    find.descendant(of: find.byType(FindSheet), matching: matching);

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (appearance, tones) in [
    ('PAPER', Tones.paper),
    ('DARK', Tones.phoneDark),
  ]) {
    testWidgets('what Find shows of the book can be read in $appearance', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: const Size(402, 874),
        appearance: appearance,
        (tour) async {
          await _open(tour, 'the');
          expect(_inside(find.byType(GlassSurface)), findsOneWidget);
          expect(find.text('80 matches'), findsOneWidget);
          final shown = tester
              .renderObjectList<RenderParagraph>(_inside(find.byType(RichText)))
              .where((words) => words.text.toPlainText().contains('tide'));
          final colors = [for (final words in shown) ..._colors(words.text)];
          expect(colors, isNotEmpty);
          for (final color in colors) {
            final seen = Color.alphaBlend(color, tones.raised);
            expect(_contrast(seen, tones.raised), greaterThan(4.5));
          }
        },
      );
    });
  }

  testWidgets('Find names the chapter, clears its words and says what is '
      'missing', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await _open(tour, 'the');
      expect(_inside(find.text('Chapter 1, The crossing')), findsWidgets);
      await tester.tap(find.bySemanticsLabel('Clear search'));
      await tour.settle(10);
      expect(find.text('Search what you’ve read so far'), findsOneWidget);
      await tester.enterText(find.byType(TextField), 'zebra');
      await tour.settle(60);
      expect(find.text('No matches'), findsOneWidget);
      expect(find.text('“zebra” isn’t in what you’ve read.'), findsOneWidget);
    });
  });

  testWidgets('the keyboard covers no match and moves nothing', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      await _open(tour, 'the');
      final sheet = _inside(find.byType(GlassSurface));
      final before = tester.getRect(sheet);
      tester.view.viewInsets = const FakeViewPadding(bottom: 336);
      await tour.settle(20);
      expect(tester.getRect(sheet), before);
      final list = tester.state<ScrollableState>(
        _inside(find.byType(Scrollable)).last,
      );
      for (var i = 0; i < 4; i++) {
        list.position.jumpTo(list.position.maxScrollExtent);
        await tour.settle(6);
      }
      final last = _inside(find.textContaining('Chapter 1')).last;
      expect(tester.getRect(last).bottom, lessThan(874 - 336));
    });
  });

  testWidgets('Find speaks the reader’s language', (tester) async {
    await PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
      const spanish = ReaderStrings('es');
      await _open(tour, 'the');
      final search = tester.widget<FindSheet>(find.byType(FindSheet)).search;
      expect(search.said(spanish), '80 resultados');
      search.field.text = 'zebra';
      expect(search.said(spanish), 'Buscando…');
      await tour.settle(60);
      expect(search.said(spanish), '«zebra» no aparece en lo que has leído.');
    });
  });

  test('a passage ends on a whole word', () {
    final source = 'A lamp ${'moved along the quay ' * 12}';
    final found = findInBlock(source, 'lamp', source.length).first;
    final kept = found.after.substring(0, found.after.length - 1);
    expect(found.after, endsWith('…'));
    expect(source, contains('lamp$kept '));
  });
}
