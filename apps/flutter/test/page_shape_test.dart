import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/hyphen_rules.dart';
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

  for (final justify in const [false, true]) {
    test('a hyphen only stands where its line ends, justified: $justify', () {
      const talk =
          '“That is a failing, indeed!” cried Elizabeth. “Implacable resentment is a shade in a character. But you have chosen your fault well.” “Extraordinary (considering everything)”, she answered, “‘Unfortunately’ was the only possible explanation.”';
      final italic = talk.indexOf('resentment');
      for (var width = 240.0; width <= 480; width++) {
        final shape = PageShape(
          source: talk,
          style: const TextStyle(
            fontFamily: 'Newsreader',
            fontSize: 21,
            height: 1.38,
          ),
          scaler: TextScaler.noScaling,
          width: width,
          language: HyphenLanguage.english,
          spacing: (
            gap: 0.0,
            indent: 1.42,
            dropCaps: false,
            hyphens: true,
            justify: justify,
          ),
          markup: ChapterStyle(talk, [
            {'kind': 'strong', 'start': italic, 'end': italic + 10},
          ]),
        );
        final run = ParagraphRun.shaped(
          shape,
          0,
          talk.length,
          hyphens: shape.hyphens(0, talk.length),
        );
        final painter = TextPainter(
          text: run.span,
          textDirection: TextDirection.ltr,
        )..layout(maxWidth: width);
        final shown = painter.plainText;
        for (final mark in '\u2010'.allMatches(shown)) {
          final line = painter.getLineBoundary(
            TextPosition(offset: mark.start),
          );
          expect(
            line.end,
            mark.end,
            reason: '$width: ${shown.substring(line.start, line.end)}',
          );
        }
        painter.dispose();
      }
    });
  }

  for (final justify in const [false, true]) {
    test('no line is wider than the column, justified: $justify', () {
      const column = 322.0;
      for (var step = 10; step <= 60; step++) {
        final scaler = TextScaler.linear(step / 20);
        final shape = PageShape(
          source: _source,
          style: const TextStyle(
            fontFamily: 'Newsreader',
            fontSize: 21,
            height: 1.38,
            leadingDistribution: TextLeadingDistribution.even,
          ),
          scaler: scaler,
          width: column,
          spacing: (
            gap: 0,
            indent: 1.42,
            dropCaps: false,
            hyphens: true,
            justify: justify,
          ),
          language: HyphenLanguage.of(_source),
          markup: ChapterStyle(_source, const [
            {'kind': 'heading', 'level': 1, 'start': 0, 'end': 12},
          ]),
        );
        final run = ParagraphRun.shaped(
          shape,
          0,
          _source.length,
          hyphens: shape.hyphens(0, _source.length),
        );
        final painter = TextPainter(
          text: run.span,
          textAlign: justify ? TextAlign.justify : TextAlign.start,
          textDirection: TextDirection.ltr,
          textScaler: scaler,
        )..layout(maxWidth: column);
        final shown = painter.plainText;
        for (var i = 0; i < shown.length; i++) {
          if (shown[i].trim().isEmpty) continue;
          for (final box in painter.getBoxesForSelection(
            TextSelection(baseOffset: i, extentOffset: i + 1),
          )) {
            expect(
              box.right,
              lessThanOrEqualTo(column + .5),
              reason: 'size ${step / 20}, "${shown.substring(i)}"',
            );
            expect(box.left, greaterThanOrEqualTo(-.5));
          }
        }
        final whole = shown.contains('The Crossing');
        final titles = step > 50
            ? const <String>[]
            : whole
            ? const ['The Crossing']
            : const ['The', 'Crossing'];
        for (final part in titles) {
          final at = shown.indexOf(part);
          final boxes = painter.getBoxesForSelection(
            TextSelection(baseOffset: at, extentOffset: at + part.length),
          );
          expect(
            (boxes.first.left + boxes.last.right) / 2,
            closeTo(column / 2, 1.5),
            reason: '$part at ${step / 20}',
          );
        }
        painter.dispose();
      }
    });
  }

  for (final hyphens in [true, false]) {
    test('no word is cut at the largest text, hyphens $hyphens', () {
      const text =
          'The Crossing\n\nMara was extraordinarily quiet, incomprehensibly '
          'so, and Jory muttered Rindfleischetikettierung under the boards.'
          '\n\nAcross the river the lighthousekeeper waited.';
      const spacing = (
        gap: 0.0,
        indent: 1.42,
        dropCaps: false,
        hyphens: true,
        justify: false,
      );
      const scaler = TextScaler.linear(3.12);
      final shape = PageShape(
        source: text,
        style: const TextStyle(
          fontFamily: 'Newsreader',
          fontSize: 21,
          height: 1.38,
        ),
        scaler: scaler,
        width: 322,
        spacing: hyphens ? spacing : _plain(spacing),
        language: HyphenLanguage.english,
        markup: ChapterStyle(text, const [
          {'kind': 'heading', 'level': 1, 'start': 0, 'end': 12},
        ]),
      );
      final breaks = shape.hyphens(0, text.length);
      final run = ParagraphRun.shaped(shape, 0, text.length, hyphens: breaks);
      final painter = TextPainter(
        text: run.span,
        textDirection: TextDirection.ltr,
        textScaler: scaler,
      )..layout(maxWidth: 322);
      addTearDown(painter.dispose);
      final letter = RegExp(r'\p{L}', unicode: true);
      var at = 0;
      for (final line in painter.computeLineMetrics()) {
        expect(line.width, lessThanOrEqualTo(322));
        final end = painter.getLineBoundary(TextPosition(offset: at)).end;
        final place = run.sourceIndex(end);
        if (place > 0 &&
            place < text.length &&
            letter.hasMatch(text[place - 1]) &&
            letter.hasMatch(text[place])) {
          expect(breaks, contains(place), reason: text.substring(0, place));
        }
        at = end;
        final shown = painter.plainText;
        while (at < shown.length && ' \n'.contains(shown[at])) {
          at++;
        }
      }
      expect(breaks.where((at) => at < 13), isEmpty);
    });
  }
}

PageSpacing _plain(PageSpacing of) => (
  gap: of.gap,
  indent: of.indent,
  dropCaps: of.dropCaps,
  hyphens: false,
  justify: of.justify,
);
