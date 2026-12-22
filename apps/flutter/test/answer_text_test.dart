import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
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
}
