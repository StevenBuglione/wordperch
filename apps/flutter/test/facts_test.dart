import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/facts.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  final room = ValueNotifier(380.0);

  testWidgets(
    'a time that does not fit after its title gets a line of its own',
    (tester) =>
        PhoneTour.run(tester, screen: const Size(402, 874), (tour) async {
          await tour.show(
            Center(
              child: ValueListenableBuilder(
                valueListenable: room,
                builder: (_, width, _) => SizedBox(
                  width: width,
                  child: const Facts(
                    ['Chapter 3, The Lighthouse', '17 min left'],
                    15,
                    color: Color(0xffffffff),
                    lines: 2,
                  ),
                ),
              ),
            ),
          );
          expect(
            find.text('Chapter 3, The Lighthouse · 17 min left'),
            findsOneWidget,
          );
          for (room.value = 110; room.value < 220; room.value += 10) {
            await tester.pump();
            final time = find.text('17 min left');
            expect(time, findsOneWidget, reason: '${room.value}');
            final line = tester.renderObject<RenderParagraph>(
              find.descendant(of: time, matching: find.byType(RichText)),
            );
            expect(line.size.height, lessThan(24), reason: '${room.value}');
          }
        }),
  );

  testWidgets(
    'a time inside a sentence never breaks',
    (tester) => PhoneTour.run(tester, screen: const Size(402, 874), (
      tour,
    ) async {
      late BuildContext context;
      await tour.show(
        Builder(
          builder: (inner) {
            context = inner;
            return const SizedBox();
          },
        ),
      );
      expect(keptTogether(context, '17 min left', 16), isNot(contains(' ')));
      final long = List.filled(30, 'min').join(' ');
      expect(keptTogether(context, long, 40), long);
    }),
  );
}
