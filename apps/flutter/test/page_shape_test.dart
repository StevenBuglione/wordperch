import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/chapter_style.dart';
import 'package:wordperch_playground/reader/page_shape.dart';
import 'package:wordperch_playground/reader/paragraph_run.dart';

import 'support/phone_tour.dart';

const _source =
    'The Crossing\n\nThe lamp had been moved in the night and nobody on the bank would say by whom, or why it mattered so much.\n\nFor Mara the difficulty was no longer the crossing. She was relying on ordinary memory, and it was wearing thin.\n\n* * *\n\nBy morning the water had gone down.';

const _spacing = (
  gap: 0.0,
  indent: 1.42,
  dropCaps: false,
  hyphens: true,
  justify: false,
);

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  for (final leading in TextLeadingDistribution.values) {
    for (final scale in const [1.0, 1.12, 2.0]) {
      test('indent and centring are exact at $scale with $leading leading', () {
        final style = TextStyle(
          fontFamily: 'Newsreader',
          fontSize: 21,
          height: 1.38,
          leadingDistribution: leading,
        );
        final scaler = TextScaler.linear(scale);
        final shape = PageShape(
          source: _source,
          style: style,
          scaler: scaler,
          width: 322,
          spacing: _spacing,
          markup: ChapterStyle(_source, const [
            {'kind': 'heading', 'level': 1, 'start': 0, 'end': 12},
          ]),
        );
        final run = ParagraphRun.shaped(shape, 0, _source.length);
        final painter = TextPainter(
          text: run.span,
          textDirection: TextDirection.ltr,
          textScaler: scaler,
        )..layout(maxWidth: 322);
        addTearDown(painter.dispose);
        final lines = painter.computeLineMetrics();
        Rect glyph(String words) {
          final at = run.visualIndex(_source.indexOf(words)) + 0;
          final from = painter.plainText.indexOf(words[0], at);
          return painter
              .getBoxesForSelection(
                TextSelection(baseOffset: from, extentOffset: from + 1),
              )
              .first
              .toRect();
        }

        expect(glyph('For Mara').left, closeTo(21 * scale * 1.42, .6));
        expect(glyph('The lamp').left, closeTo(0, .1));
        expect(glyph('By morning').left, closeTo(0, .1));
        final stars = painter.plainText.indexOf('*');
        final first = painter.getBoxesForSelection(
          TextSelection(baseOffset: stars, extentOffset: stars + 1),
        );
        final last = painter.getBoxesForSelection(
          TextSelection(baseOffset: stars + 4, extentOffset: stars + 5),
        );
        expect((first.first.left + last.first.right) / 2, closeTo(161, 1.5));
        final heights = {
          for (final line in lines)
            if (line.height > 21 * scale) line.height.round(),
        };
        expect(heights, hasLength(lessThanOrEqualTo(2)), reason: '$heights');
        for (final line in lines) {
          expect(line.left + line.width, lessThanOrEqualTo(322.5));
        }
      });
    }
  }
}
