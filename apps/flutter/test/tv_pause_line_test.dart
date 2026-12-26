import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/tv/pause/line.dart';
import 'package:wordperch_playground/ui/wp_glyph.dart';

void main() {
  for (final scale in [1.0, 1.3]) {
    for (final place in [0.0, .5, .93, .97, 1.0]) {
      testWidgets('the times never touch at $place with text $scale', (
        tester,
      ) async {
        await tester.pumpWidget(
          MaterialApp(
            home: MediaQuery(
              data: MediaQueryData(textScaler: TextScaler.linear(scale)),
              child: Center(
                child: SizedBox(
                  width: 700,
                  child: PauseLine(
                    place: place,
                    at: place,
                    gone: '1:11:47',
                    left: '−0:54',
                    lit: false,
                  ),
                ),
              ),
            ),
          ),
        );
        await tester.pumpAndSettle();
        final line = tester.getRect(find.byType(PauseLine));
        final gone = tester.getRect(find.text('1:11:47'));
        final sign = tester.getRect(find.byType(WpGlyph));
        final left = tester.getRect(find.text('−0:54'));
        expect(gone.left, greaterThanOrEqualTo(line.left));
        expect(sign.left, greaterThan(gone.right));
        expect(left.left, greaterThan(sign.right + 10));
        expect(left.right, moreOrLessEquals(line.right, epsilon: .5));
      });
    }
  }
}
