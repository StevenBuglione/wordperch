import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';

const _titles = {
  'People': 'People',
  'Backups': 'Backups',
  'Plugins': 'Plugins',
  'One library': 'Family stories',
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> open(
    WidgetTester tester,
    String name,
    Future<void> Function(PhoneTour tour) body, {
    Size screen = const Size(402, 874),
  }) {
    final page = phonePages.firstWhere((page) => page.name == name);
    return PhoneTour.run(
      tester,
      (tour) async {
        await page.open(tour);
        await body(tour);
      },
      screen: screen,
      state: page.state,
      path: page.path,
      replies: page.replies,
    );
  }

  for (final MapEntry(key: page, value: title) in _titles.entries) {
    testWidgets('$page keeps its title while it scrolls', (tester) async {
      await open(tester, page, (tour) async {
        final name = find.text(title).hitTestable();
        final before = tester.getRect(name.first);
        final position = PageMeasure(tester).position!;
        expect(position.maxScrollExtent, greaterThan(60));
        position.jumpTo(position.maxScrollExtent);
        await tour.settle(20);
        expect(tester.getRect(name.first), before);
      }, screen: const Size(375, 600));
    });
  }

  testWidgets('Backups explains itself in at most three lines', (tester) async {
    await open(tester, 'Backups', (tour) async {
      final note = find.textContaining('Your server backs up every night');
      expect(note, findsOneWidget);
      final said = tester.widget<Text>(note).data!;
      expect(said, endsWith('Keep a copy elsewhere too.'));
      expect(tester.getSize(note).height, lessThan(3 * 20));
      expect(find.textContaining('server’s key'), findsNothing);
    });
  });

  testWidgets('a backup says beside Restore what it leaves out', (
    tester,
  ) async {
    await open(tester, 'A backup', (tour) async {
      expect(find.textContaining('server’s key isn’t in here'), findsOneWidget);
      expect(find.textContaining('stay until you delete them'), findsNothing);
    });
  });
}
