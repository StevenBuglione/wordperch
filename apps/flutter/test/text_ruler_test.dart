import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/text_ruler.dart';
import 'package:wordperch_playground/ui/typography.dart';

import 'support/phone_tour.dart';

const _names = [
  'Mae Linden',
  'Harriet Elizabeth Beecher Stowe',
  'Émile Zola',
  'WWWW MMMM WWWW',
  'iiii llll iiii llll iiii',
  '村上 春樹',
  'Åsa Öberg-Świątek',
];

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final scale in [1.0, 1.6, 53 / 17]) {
    testWidgets('the quick answer is the measured one at $scale', (
      tester,
    ) async {
      late BuildContext context;
      await tester.pumpWidget(
        MediaQuery(
          data: MediaQueryData(textScaler: TextScaler.linear(scale)),
          child: Directionality(
            textDirection: TextDirection.ltr,
            child: Builder(
              builder: (inner) {
                context = inner;
                return const SizedBox();
              },
            ),
          ),
        ),
      );
      final ruler = TextRuler(context);
      for (final lines in [1, 2]) {
        for (final name in _names) {
          for (var room = 40.0; room < 700; room += 7) {
            final painter = TextPainter(
              text: TextSpan(
                text: name,
                style: type(
                  20,
                  book: true,
                  optical: true,
                  height: 1.1,
                  tracking: -.28,
                ),
              ),
              textDirection: TextDirection.ltr,
              textScaler: TextScaler.linear(scale),
              maxLines: lines,
              ellipsis: '\u2026',
            )..layout(maxWidth: room);
            expect(
              ruler.height(
                name,
                20,
                room: room,
                book: true,
                height: 1.1,
                tracking: -.28,
                lines: lines,
              ),
              painter.height,
              reason: '$name in $room with $lines',
            );
            painter.dispose();
          }
        }
      }
      ruler.dispose();
    });
  }
}
