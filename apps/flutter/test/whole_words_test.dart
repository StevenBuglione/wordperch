import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/whole_words.dart';

void main() {
  Future<double> drawn(
    WidgetTester tester,
    String words,
    double factor, {
    double room = 200,
  }) async {
    await tester.pumpWidget(
      MaterialApp(
        home: MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(factor)),
          child: Center(
            child: SizedBox(
              width: room,
              child: WholeWords(words, 20, room: room),
            ),
          ),
        ),
      ),
    );
    final text = tester.widget<Text>(find.text(words));
    return MediaQuery.textScalerOf(
      tester.element(find.text(words)),
    ).scale(text.style!.fontSize!);
  }

  testWidgets('leaves words that fit at the size the reader chose', (t) async {
    expect(await drawn(t, 'Low Tide', 1), 20);
    expect(await drawn(t, 'Low Tide', 2), 40);
  });

  testWidgets('makes a long word smaller instead of breaking it', (t) async {
    final size = await drawn(t, 'Leatherstocking', 3);
    expect(size, inInclusiveRange(20, 59));
  });

  testWidgets('never goes below the usual size', (t) async {
    expect(await drawn(t, 'Leatherstocking', 3, room: 40), 20);
  });
}
