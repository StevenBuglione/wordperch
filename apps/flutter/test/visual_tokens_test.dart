import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/ui/wp_glyph.dart';
import 'package:wordperch_playground/ui/wp_symbol.dart';

void main() {
  test('Use the original interface and book faces with neutral tracking', () {
    final label = type(16);
    expect(label.fontFamily, 'Inter');
    expect(label.letterSpacing, 0);
    expect(label.fontVariations, [const ui.FontVariation('wght', 400)]);
    final title = type(34, book: true, tracking: -.6);
    expect(title.fontFamily, 'Newsreader');
    expect(title.letterSpacing, -.6);
    expect(title.fontVariations, [const ui.FontVariation('wght', 400)]);
    expect(type(18, bold: true).fontVariations, [
      const ui.FontVariation('wght', 600),
    ]);
  });

  test('All WordPerch symbols draw synchronously inside a square', () async {
    for (final symbol in WpSymbol.values) {
      final recorder = ui.PictureRecorder();
      symbol.paint(Canvas(recorder), const Size.square(48), Colors.white);
      final picture = recorder.endRecording();
      final raster = await picture.toImage(48, 48);
      final bytes = await raster.toByteData();
      expect(
        bytes!.buffer.asUint8List().any((v) => v != 0),
        isTrue,
        reason: symbol.name,
      );
      raster.dispose();
      picture.dispose();
    }
  });

  test('Notebook uses the same artwork as the insert and export sheets', () {
    expect(WpGlyph.symbols[Icons.checklist], WpSymbol.circleCheck);
    expect(WpGlyph.symbols[Icons.table_chart_outlined], WpSymbol.layoutGrid);
    expect(WpGlyph.symbols[Icons.ios_share], WpSymbol.share);
    expect(WpGlyph.symbols[Icons.highlight_outlined], WpSymbol.highlighter);
  });

  testWidgets('Tab glyphs retain a square drawing area and accessible names', (
    tester,
  ) async {
    final tabs = {
      Icons.home_outlined: WpSymbol.house,
      Icons.auto_stories_outlined: WpSymbol.library,
      Icons.chat_bubble_outline_rounded: WpSymbol.messageCircle,
      Icons.edit_note_rounded: WpSymbol.notebookPen,
    };
    for (final entry in tabs.entries) {
      expect(WpGlyph.symbols[entry.key], entry.value);
      await tester.pumpWidget(
        MaterialApp(
          home: Center(
            child: SizedBox(
              width: 68,
              height: 42,
              child: WpGlyph(
                entry.key,
                size: 22,
                semanticLabel: entry.value.name,
              ),
            ),
          ),
        ),
      );
      expect(find.bySemanticsLabel(entry.value.name), findsOneWidget);
      final paint = find.descendant(
        of: find.byType(WpGlyph),
        matching: find.byType(CustomPaint),
      );
      expect(tester.getSize(paint), const Size.square(22));
    }
  });
}
