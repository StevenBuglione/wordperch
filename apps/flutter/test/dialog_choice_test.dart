import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/dialog_choice.dart';

void main() {
  for (final scale in [1.0, 1.5, 3.0]) {
    testWidgets('a question keeps its buttons at $scale text', (tester) async {
      final handle = tester.ensureSemantics();
      var kept = 0;
      await tester.pumpWidget(
        CupertinoApp(
          home: Builder(
            builder: (context) => MediaQuery(
              data: MediaQuery.of(
                context,
              ).copyWith(textScaler: TextScaler.linear(scale)),
              child: CupertinoAlertDialog(
                title: const Text('Discard your changes?'),
                actions: [
                  DialogChoice(
                    isDefaultAction: true,
                    onPressed: () => kept++,
                    child: const Text('Keep writing'),
                  ),
                  DialogChoice(
                    isDestructiveAction: true,
                    onPressed: () {},
                    child: const Text('Discard'),
                  ),
                ],
              ),
            ),
          ),
        ),
      );
      for (final words in ['Keep writing', 'Discard']) {
        expect(
          tester.getSemantics(find.text(words)),
          isSemantics(label: words, isButton: true, hasTapAction: true),
        );
      }
      tester.semantics.tap(find.semantics.byLabel('Keep writing'));
      expect(kept, 1);
      await tester.tap(find.text('Keep writing'));
      expect(kept, 2);
      handle.dispose();
    });
  }
}
