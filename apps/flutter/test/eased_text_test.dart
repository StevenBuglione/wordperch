import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/eased_text.dart';

void main() {
  test('headings grow like the phone’s own at the largest size', () {
    const largest = EasedScaler(TextScaler.linear(53 / 17));
    for (final (usual, wanted) in [
      (13.0, 44.0),
      (15.0, 49.0),
      (17.0, 53.0),
      (20.0, 55.0),
      (22.0, 56.0),
      (28.0, 58.0),
      (34.0, 60.0),
    ]) {
      expect(largest.scale(usual), closeTo(wanted, 4), reason: '$usual');
    }
  });

  test('a larger heading always stays larger', () {
    for (final factor in [1.0, 1.35, 1.9, 3.12]) {
      final scaler = EasedScaler(TextScaler.linear(factor));
      var last = 0.0;
      for (var size = 11.0; size < 44; size++) {
        expect(scaler.scale(size), greaterThan(last));
        last = scaler.scale(size);
      }
    }
  });

  testWidgets('usual and small text stay as chosen', (tester) async {
    for (final factor in [.85, 1.0]) {
      late TextScaler seen;
      await tester.pumpWidget(
        MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(factor)),
          child: EasedText(
            Builder(
              builder: (context) {
                seen = MediaQuery.textScalerOf(context);
                return const SizedBox();
              },
            ),
          ),
        ),
      );
      expect(seen, TextScaler.linear(factor));
    }
  });
}
