import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/ui/actions.dart' as shared;

import 'support/phone_tour.dart';

const _windows = <(String, Size, double)>[
  ('a phone', Size(402, 874), 1),
  ('a phone with large text', Size(402, 874), 2),
  ('a phone on its side', Size(874, 402), 1),
  ('a phone on its side with large text', Size(874, 402), 2),
];

void main() {
  setUpAll(PhoneTour.loadFonts);

  final long = List.filled(160, 'The ferry was late again.').join(' ');

  for (final (window, screen, scale) in _windows) {
    void note(
      String says,
      Future<void> Function(PhoneTour tour, bool Function() closed) look,
    ) => testWidgets('a footnote on $window $says', (tester) async {
      await PhoneTour.run(tester, screen: screen, textScale: scale, (
        tour,
      ) async {
        var closed = false;
        shared
            .sheet(tour.context, 'Footnote', Text('$long END'))
            .then((_) => closed = true)
            .ignore();
        await tour.settle();
        expect(find.text('Footnote').hitTestable(), findsOneWidget);
        await look(tour, () => closed);
      });
    });

    note('closes when its long text is pulled down from the top', (
      tour,
      closed,
    ) async {
      final middle = tour.tester.getCenter(find.byType(BottomSheet));
      await tour.tester.flingFrom(middle, const Offset(0, 260), 900);
      await tour.settle();
      expect(closed(), isTrue);
    });

    note('keeps its place while its text scrolls', (tour, closed) async {
      final middle = tour.tester.getCenter(find.byType(BottomSheet));
      await tour.tester.flingFrom(middle, const Offset(0, -160), 600);
      await tour.settle();
      final read = tour.tester.getRect(find.textContaining('END')).top;
      await tour.tester.dragFrom(middle, const Offset(0, 60));
      await tour.settle();
      expect(closed(), isFalse);
      expect(
        tour.tester.getRect(find.textContaining('END')).top,
        greaterThan(read),
      );
    });

    note('shows its last line above the bottom edge', (tour, closed) async {
      final sheet = tour.tester.getRect(find.byType(BottomSheet));
      expect(sheet.bottom, screen.height);
      expect(sheet.top, greaterThanOrEqualTo(0));
      final middle = sheet.center;
      for (var i = 0; i < 60; i++) {
        await tour.tester.flingFrom(middle, const Offset(0, -150), 2000);
        await tour.settle(12);
      }
      expect(
        tour.tester.getRect(find.textContaining('END')).bottom,
        lessThanOrEqualTo(screen.height - tour.tester.view.padding.bottom),
      );
      expect(closed(), isFalse);
    });
  }
}
