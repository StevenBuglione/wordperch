import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/address_lines.dart';
import 'package:wordperch_playground/ui/typography.dart';
import 'package:wordperch_playground/ui/whole_label.dart';
import 'package:wordperch_playground/ui/whole_words.dart';

import 'support/phone_tour.dart';

const _long = 'Featherstonehaughs';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<RenderParagraph> drawn(
    WidgetTester tester,
    Widget words,
    double factor,
    double room,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(factor)),
          child: Center(
            child: SizedBox(width: room, child: words),
          ),
        ),
      ),
    );
    return tester.renderObject(find.byType(RichText).last);
  }

  double size(RenderParagraph words) =>
      words.textScaler.scale(words.text.style!.fontSize!);
  List<String> lines(RenderParagraph words) {
    final said = words.text.toPlainText(includeSemanticsLabels: false);
    final found = <int, String>{};
    for (var at = 0; at < said.length; at++) {
      final boxes = words.getBoxesForSelection(
        TextSelection(baseOffset: at, extentOffset: at + 1),
      );
      if (boxes.isEmpty) continue;
      final top = boxes.first.top.round();
      found[top] = (found[top] ?? '') + said[at];
    }
    return [
      for (final line in found.values) line.replaceAll('\u200b', '').trim(),
    ];
  }

  testWidgets('words that fit keep the size the reader chose', (tester) async {
    final words = await drawn(tester, text('Low Tide', 17), 3, 300);
    expect(size(words), 51);
  });

  testWidgets('a long word makes its line smaller and stays whole', (
    tester,
  ) async {
    final words = await drawn(tester, text('The $_long', 17), 3, 300);
    expect(size(words), inInclusiveRange(20, 50));
    expect(lines(words), ['The', _long]);
  });

  testWidgets('a word too long for the usual size gets a hyphen', (
    tester,
  ) async {
    final words = await drawn(tester, text('$_long, too', 17), 3, 90);
    expect(size(words), 17);
    final said = lines(words);
    expect(said.first, endsWith('-'));
    expect(said.join().replaceAll('-', ''), '$_long, too');
    expect(
      said.takeWhile((line) => !line.contains(',')),
      everyElement(endsWith('-')),
    );
    expect(find.bySemanticsLabel('$_long, too'), findsOne);
  });

  testWidgets('more room makes the word whole again', (tester) async {
    final said = text(_long, 17);
    expect(lines(await drawn(tester, said, 3, 90)).first, endsWith('-'));
    final words = await drawn(tester, said, 3, 360);
    expect(lines(words), [_long]);
    expect(size(words), greaterThan(17));
  });

  testWidgets('an address or a code never gets a hyphen', (tester) async {
    for (final said in ['reader.example.internal', 'AB12CD34EF56GH78JK90']) {
      final words = await drawn(tester, text(said, 17), 3, 60);
      expect(lines(words).join(), said);
    }
  });

  testWidgets('an address that can break keeps the size the reader chose', (
    tester,
  ) async {
    const place = 'shelf-4k2m9x.sample.example.test';
    final words = await drawn(tester, text(breakable(place), 17), 2, 274);
    expect(size(words), 34);
    final said = lines(words);
    expect(said.length, greaterThan(1));
    expect(said.join(), place);
    expect(
      said.take(said.length - 1),
      everyElement(anyOf(endsWith('.'), endsWith('-'))),
    );
  });

  testWidgets('a hint too long for its field sits where typing starts', (
    tester,
  ) async {
    double bottom(RenderParagraph words) => words
        .localToGlobal(
          Offset(
            0,
            words.getDryBaseline(words.constraints, TextBaseline.alphabetic)!,
          ),
        )
        .dy;
    final style = type(17);
    Widget field(String hint) => Material(
      child: Builder(
        builder: (context) => TextField(
          style: style,
          decoration: InputDecoration(hint: WholeLabel(hint, style: style)),
        ),
      ),
    );
    final whole = await drawn(tester, field('Ask'), 3, 200);
    final usual = bottom(whole);
    final words = await drawn(tester, field('Write the next question'), 3, 200);
    expect(size(words), inInclusiveRange(11, 30));
    expect(words.didExceedMaxLines, isFalse);
    expect(bottom(words), moreOrLessEquals(usual, epsilon: 1.5));
  });

  testWidgets('no words are made smaller than 11 points', (tester) async {
    for (final usual in [9.0, 11.0, 13.0, 17.0]) {
      for (final said in [
        text(_long, usual),
        WholeWords(_long, usual, room: 50),
      ]) {
        final words = await drawn(tester, said, 3, 50);
        expect(size(words), greaterThanOrEqualTo(11));
        expect(lines(words).first, endsWith('-'));
      }
    }
  });

  testWidgets('at the usual text size a row is left alone', (tester) async {
    final words = await drawn(tester, text(_long, 17), 1, 90);
    expect(size(words), 17);
  });
}
