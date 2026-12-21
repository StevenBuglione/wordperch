import 'dart:ui' as ui;

import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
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

  test(
    'Phone ink, raised surfaces and high contrast respect the selected style',
    () {
      final phone = Tones.dark.forPhone(increasedContrast: false);
      expect(phone.canvas, Colors.black);
      for (final tone in [phone, Tones.contrast]) {
        expect(tone.navigationCanvas, isNot(Colors.black));
        expect(
          (tone.ink.computeLuminance() + .05) /
              (tone.navigationCanvas.computeLuminance() + .05),
          greaterThan(7),
        );
      }
      expect(Tones.paper.navigationCanvas, Tones.paper.canvas);
      expect(phone.resolve(white), Colors.white);
      expect(phone.resolve(muted), const Color(0xffa3a3ab));
      expect(phone.raised, const Color(0xff1c1c1f));
      expect(phone.resolve(gold), phoneTint);
      expect(phone.notice, isNot(phone.accent));
      expect(
        (phone.secondary.computeLuminance() + .05) /
            (phone.raised.computeLuminance() + .05),
        greaterThan(4.5),
      );
      expect(Tones.dark.forPhone(increasedContrast: true), Tones.contrast);
      expect(Tones.paper.forPhone(increasedContrast: false), Tones.paper);
      expect(Tones.contrast.forPhone(increasedContrast: false), Tones.contrast);
    },
  );

  test('Variable fonts clamp optical sizing to each bundled face', () {
    for (final (size, book, target) in [
      (10.0, false, 14.0),
      (38.0, false, 32.0),
      (18.0, true, 18.0),
      (90.0, true, 72.0),
    ]) {
      expect(
        type(size, book: book, optical: true).fontVariations!.last,
        ui.FontVariation.opticalSize(target),
      );
    }
  });

  test(
    'Native Apple interface switches text and display faces at 20 points',
    () {
      final previous = debugDefaultTargetPlatformOverride;
      addTearDown(() => debugDefaultTargetPlatformOverride = previous);
      debugDefaultTargetPlatformOverride = TargetPlatform.iOS;
      expect(type(19).fontFamily, 'CupertinoSystemText');
      expect(type(20).fontFamily, 'CupertinoSystemDisplay');
      expect(type(38, optical: true).fontVariations, isNull);
      expect(type(18, book: true).fontFamily, 'Newsreader');
    },
    skip: kIsWeb,
  );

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
