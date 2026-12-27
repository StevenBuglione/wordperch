import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/original_file.dart';
import 'package:wordperch_playground/reader/screen/row.dart';
import 'package:wordperch_playground/ui/space_above.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('an empty part takes no space', (tester) async {
    Future<double> tall(double middle) async {
      await tester.pumpWidget(
        Directionality(
          textDirection: TextDirection.ltr,
          child: Center(
            child: IntrinsicHeight(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  const SpaceAbove(0, SizedBox(height: 40)),
                  SpaceAbove(28, SizedBox(height: middle)),
                  const SpaceAbove(28, SizedBox(height: 40)),
                ],
              ),
            ),
          ),
        ),
      );
      return tester.getSize(find.byType(Column)).height;
    }

    expect(await tall(0), 40 + 28 + 40);
    expect(await tall(10), 40 + 28 + 10 + 28 + 40);
  });

  for (final window in const [
    Size(402, 874),
    Size(834, 1194),
    Size(1440, 900),
  ]) {
    testWidgets('a book without a film leaves no gap for it at $window', (
      tester,
    ) async {
      await PhoneTour.run(tester, screen: window, (tour) async {
        final book = tour.library.books.firstWhere(
          (one) => one['progressPercent'] == 0,
        );
        await tour.visit(['book', book['id'] as String]);
        await tour.settle(30);
        if (window.width < 600) await tour.tap('Details');
        await tour.settle(20);
        final film = find.byType(BookFilmRow, skipOffstage: false);
        expect(tester.getSize(film).height, 0);
        final parts =
            find
                    .ancestor(of: film, matching: find.byType(Column))
                    .evaluate()
                    .first
                    .widget
                as Column;
        final seen = [
          for (final part in parts.children)
            tester.getRect(
              find.byWidget((part as SpaceAbove).child!, skipOffstage: false),
            ),
        ].where((one) => one.height > 0).toList();
        expect(find.byType(OriginalFile, skipOffstage: false), findsOneWidget);
        expect(seen.length, greaterThan(1));
        for (var i = 1; i < seen.length; i++) {
          expect(seen[i].top - seen[i - 1].bottom, moreOrLessEquals(28));
        }
        expect(
          tester.getRect(find.byWidget(parts, skipOffstage: false)).bottom,
          moreOrLessEquals(seen.last.bottom),
        );
      });
    });
  }
}
