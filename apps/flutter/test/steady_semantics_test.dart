import 'package:flutter/semantics.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

final _moment = RegExp(
  r'(?:(?:Today|[A-Z][a-z]{2} \d{1,2}(?:, \d{4})?), )?\d{1,2}:\d{2}\s[AP]M',
);

List<String> _readOut(WidgetTester tester) {
  final found = <String>[];
  void look(SemanticsNode node) {
    final data = node.getSemanticsData();
    final timeless = data.label.replaceAll(_moment, 'a time');
    final place = timeless == data.label ? '${node.rect} ' : '';
    found.add('$place$timeless ${data.flagsCollection}');
    node.visitChildren((child) {
      look(child);
      return true;
    });
  }

  final owner = tester.binding.renderViews.first.owner!.semanticsOwner!;
  look(owner.rootSemanticsNode!);
  return found;
}

void main() {
  final binding = SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  for (final (name, over, words) in [
    ('Server name', false, ['Server name', 'Name', 'Save', 'Cancel']),
    (
      'Updates, up to date',
      true,
      ['Your server is up to date', 'Last checked', 'Update automatically'],
    ),
  ]) {
    testWidgets('$name opens in light mode with a screen reader on', (
      tester,
    ) async {
      final page = phonePages.firstWhere((page) => page.name == name);
      final read = <String, (List<String>, List<String>)>{};
      final again = <String, int>{};
      for (final appearance in ['DARK', 'PAPER']) {
        final before = binding.semanticsFinishedAgain;
        await PhoneTour.run(
          tester,
          (tour) async {
            if (over) {
              await tour.visit(['admin']);
              await tour.tap('Updates');
            } else {
              await page.open(tour);
            }
            for (final word in words) {
              expect(find.bySemanticsLabel(RegExp(word)), findsWidgets);
            }
            final sheet = _readOut(tester);
            Navigator.of(tour.context).pop();
            await tour.settle();
            expect(find.bySemanticsLabel('People'), findsOneWidget);
            read[appearance] = (sheet, _readOut(tester));
          },
          screen: const Size(402, 874),
          appearance: appearance,
          state: page.state,
          replies: page.replies,
        );
        again[appearance] = binding.semanticsFinishedAgain - before;
      }
      expect(read['PAPER']!.$1, read['DARK']!.$1);
      expect(read['PAPER']!.$2, read['DARK']!.$2);
      expect(
        again['PAPER'],
        greaterThan(0),
        reason:
            'Flutter finished the frame by itself. If it now has the fix from '
            'flutter/flutter#192724, delete SteadySemantics.',
      );
    });
  }
}
