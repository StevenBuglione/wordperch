import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/answer_source.dart';
import 'package:wordperch_playground/reader/answers/marks.dart';
import 'package:wordperch_playground/reader/answers/passage.dart';
import 'package:wordperch_playground/reader/answers/prose.dart';

import 'support/phone_tour.dart';

const _chat = AnswerSource(
  kind: SourceKind.chat,
  label: 'Who keeps the lamp at Saltmere?',
  thread: 't1',
  n: 1,
);
const _page = AnswerSource(
  kind: SourceKind.book,
  label: 'Chapter 27',
  chapter: 27,
  quote: 'The lamp went out…',
  after: 'and Mara waited on the landing.',
  href: 'c27',
  start: 10,
  end: 27,
  n: 2,
);

Future<void> laid(
  WidgetTester tester,
  String words,
  double width,
  Future<void> Function() body, {
  double textScale = 1,
}) => PhoneTour.run(
  tester,
  screen: const Size(402, 874),
  textScale: textScale,
  (tour) async {
    await tour.show(
      Align(
        alignment: Alignment.topLeft,
        child: SizedBox(
          width: width,
          child: AnswerProse(
            words,
            sources: const [_chat, _page],
            place: (_) => null,
          ),
        ),
      ),
    );
    await tour.settle();
    await body();
  },
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a long reference moves to the next line by itself', (
    tester,
  ) async {
    const words = 'Mara was drawn into betraying Bell.';
    await laid(tester, '$words [1]', 290, () async {
      final mark = tester.getRect(find.byType(SourceMark));
      final line = tester.getRect(
        find
            .descendant(
              of: find.byType(AnswerProse),
              matching: find.byType(RichText),
            )
            .first,
      );
      expect(find.text('Who keeps the lamp at…'), findsOneWidget);
      expect(mark.left - line.left, lessThan(2));
      expect(mark.top, greaterThan(line.top + 20));
      expect(
        find.textContaining('betraying Bell.', findRichText: true),
        findsWidgets,
        reason: 'the last word stays with the words before it',
      );
    });
  });

  testWidgets('a short reference keeps the last word beside it', (
    tester,
  ) async {
    await laid(tester, 'The lamp went out at last. [2]', 220, () async {
      final mark = tester.getRect(find.byType(SourceMark));
      final pair = find.byWidgetPredicate(
        (widget) =>
            widget is RichText &&
            widget.text.toPlainText(includePlaceholders: false) == 'last.',
      );
      expect(
        find.descendant(of: pair, matching: find.byType(SourceMark)),
        findsOneWidget,
      );
      expect(tester.getRect(pair).height, lessThan(mark.height * 2));
    });
  });

  testWidgets('a long reference stays on the page at the largest text', (
    tester,
  ) async {
    await laid(tester, 'Mara was wrong. [1]', 362, textScale: 3.1, () async {
      expect(tester.takeException(), isNull);
      expect(tester.getRect(find.byType(SourceMark)).right, lessThan(363));
    });
  });

  testWidgets('a sentence that was cut opens whole', (tester) async {
    await laid(tester, 'The lamp went out. [2]', 370, () async {
      await tester.tap(find.byType(SourceMark));
      await tester.pumpAndSettle();
      expect(
        find.descendant(
          of: find.byType(PassageCard),
          matching: find.textContaining(
            'The lamp went out and Mara waited on the landing.',
            findRichText: true,
          ),
        ),
        findsOneWidget,
      );
    });
  });
}
