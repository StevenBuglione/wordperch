import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/answer_chart.dart';
import 'package:wordperch_playground/reader/chat/answer_chart.dart';
import 'package:wordperch_playground/reader/chat/answer_text.dart';

const _answer = '''
## Who leads

**Paul Atreides** has the *most* mentions. [1] [12]

1. Paul
2. Jessica
   - Bene Gesserit

> Fear is the mind-killer.

| Person | Mentions |
| --- | --- |
| Paul | 352 |

```
kept as written
```

Unfinished **bold
''';

void main() {
  testWidgets('an answer is drawn, not shown as Markdown', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: SingleChildScrollView(child: AnswerText(_answer, 17)),
        ),
      ),
    );
    final lines = [
      for (final line in tester.widgetList<Text>(find.byType(Text)))
        line.data ?? line.textSpan!.toPlainText(includeSemanticsLabels: false),
    ];
    expect(lines, contains('Who leads'));
    expect(
      lines,
      contains('Paul Atreides has the most mentions.\u202F1,\u202F12'),
    );
    expect(lines, containsAllInOrder(['1.', 'Paul', '2.', 'Jessica', '•']));
    expect(lines, contains('Fear is the mind-killer.'));
    expect(lines, contains('352'));
    expect(lines, contains('kept as written'));
    expect(lines, contains('Unfinished **bold'));
    expect(find.byType(Table), findsOneWidget);
    expect(lines.where((line) => line.contains('| ---')), isEmpty);
  });

  test('only lines that are all bars or named a chart become one', () {
    expect(chartRows('Paul  \u2588\u2588\u2588 1,352\nDuke Leto \u2588 89'), [
      (label: 'Paul', value: '1,352', amount: 1352.0),
      (label: 'Duke Leto', value: '89', amount: 89.0),
    ]);
    expect(chartRows('Paul: 40%\nLeto: 12%', named: true)?.first.value, '40%');
    expect(chartRows('Paul: 40\nLeto: 12'), isNull);
    expect(chartRows('Paul \u2588 40\nand others'), isNull);
    expect(chartRows('Paul: many\nLeto: 12', named: true), isNull);
  });

  testWidgets('a chart is drawn as bars', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: AnswerText('```chart\nPaul: 352\nJessica: 176\n```', 17),
        ),
      ),
    );
    expect(find.byType(AnswerChart), findsOneWidget);
    final bars = tester
        .widgetList<FractionallySizedBox>(find.byType(FractionallySizedBox))
        .map((bar) => bar.widthFactor);
    expect(bars, [1.0, .5]);
    expect(find.text('176'), findsOneWidget);
  });
}
