import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/market/parts.dart';

void main() {
  testWidgets('a capsule inside a row is a button that says its name', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: Semantics(
            container: true,
            button: true,
            label: 'A question',
            child: MarketCapsule('Review', () {}, about: 'A question'),
          ),
        ),
      ),
    );
    expect(
      tester.getSemantics(find.byType(TextButton)),
      isSemantics(label: 'Review, A question', isButton: true),
    );
  });
}
