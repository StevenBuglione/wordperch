import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/page_text.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';

import 'support/phone_tour.dart';

RenderEditable _page(WidgetTester tester) => tester
    .state<EditableTextState>(
      find
          .descendant(
            of: find.byType(PageText),
            matching: find.byType(EditableText),
          )
          .hitTestable()
          .first,
    )
    .renderEditable;

Rect _drawn(RenderEditable page, TextRange word) {
  final painter = TextPainter(
    text: page.text,
    textDirection: page.textDirection,
    textAlign: page.textAlign,
    textScaler: page.textScaler,
    strutStyle: page.strutStyle,
  )..layout(minWidth: page.size.width - 1, maxWidth: page.size.width - 1);
  final boxes = painter.getBoxesForSelection(
    TextSelection(baseOffset: word.start, extentOffset: word.end),
  );
  painter.dispose();
  return boxes.first.toRect();
}

({TextRange? indented, TextRange plain}) _words(RenderEditable page) {
  final shown = page.plainText;
  double top(int at) => _drawn(page, TextRange(start: at, end: at + 1)).top;
  final openings = {
    for (final m in RegExp('\u00a0').allMatches(shown)) top(m.end),
  };
  final clear = [
    for (final m in RegExp(r'\p{L}{3,}', unicode: true).allMatches(shown))
      if (page.localToGlobal(Offset(0, top(m.start))).dy case > 200 && < 700)
        TextRange(start: m.start, end: m.end),
  ];
  bool opens(TextRange word) => openings.contains(top(word.start));
  return (
    indented: clear.where(opens).firstOrNull,
    plain: clear.lastWhere((word) => !opens(word)),
  );
}

Future<bool> _hold(WidgetTester tester, PhoneTour tour, String page) async {
  final (:indented, :plain) = _words(_page(tester));
  for (final word in [?indented, plain]) {
    final line = word == plain ? 'a plain line' : 'an indented line';
    final text = _page(tester), drawn = _drawn(text, word);
    final reason = '$page, $line, ${word.textInside(text.plainText)}';
    await tester.longPressAt(text.localToGlobal(drawn.center));
    await tour.settle(20);
    final chosen = _page(tester).selection!;
    expect(chosen.textInside(text.plainText), word.textInside(text.plainText));
    expect(chosen.start, word.start, reason: reason);
    final box = _page(tester).getBoxesForSelection(chosen).single.toRect();
    expect(box.top, lessThanOrEqualTo(drawn.top + 1), reason: reason);
    expect(box.bottom, greaterThanOrEqualTo(drawn.bottom - 1), reason: reason);
    expect(box.height, lessThan(drawn.height * 2), reason: reason);
    await tester.binding.handlePopRoute();
    await tour.settle(20);
  }
  return indented != null;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (appearance, scale) in [
    ('PAPER', 1.0),
    ('DARK', 1.0),
    ('PAPER', 2.0),
    ('DARK', 2.0),
  ]) {
    testWidgets(
      'a held word is marked where it stands, $appearance at $scale',
      (tester) async {
        await PhoneTour.run(
          tester,
          screen: const Size(402, 874),
          appearance: appearance,
          textScale: scale,
          novel: SampleNovel(),
          (tour) async {
            await tour.show(ReadingPage(tour.session, tour.book, null));
            await tour.settle(40);
            final r = tester.widget<PageBody>(find.byType(PageBody)).reader;
            r.seek(0);
            await tour.settle(40);
            final first = await _hold(tester, tour, 'page 1');
            r.seek(r.pages.current!.startOf(1));
            await tour.settle(40);
            final second = await _hold(tester, tour, 'page 2');
            expect(
              first || second,
              isTrue,
              reason: 'no indented line was held',
            );
          },
        );
      },
    );
  }
}
