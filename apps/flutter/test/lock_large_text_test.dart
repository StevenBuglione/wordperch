import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/device_style.dart';
import 'package:wordperch_playground/reader/lock/lock_screen.dart';
import 'package:wordperch_playground/reader/lock/password_entry.dart';
import 'package:wordperch_playground/reader/lock/password_pages.dart';

import 'support/lock.dart';
import 'support/phone_tour.dart';

final _phones = {
  const Size(402, 874): const FakeViewPadding(top: 59, bottom: 34),
  const Size(375, 667): const FakeViewPadding(top: 20),
};

void main() {
  setUpAll(PhoneTour.loadFonts);
  final pages = <String, Future<Widget> Function()>{
    'Locked': () async => LockScreen(await LockFixture().locked(), () async {}),
    'Choose': () async => ChoosePasswordPage((_) async {}),
  };
  for (final MapEntry(key: name, value: page) in pages.entries) {
    for (final MapEntry(key: screen, value: edges) in _phones.entries) {
      for (final language in ['en', 'es']) {
        testWidgets('$name shows its last line on $screen in $language', (
          tester,
        ) async {
          await PhoneTour.run(
            tester,
            (tour) async {
              final shown = await page();
              await (name == 'Locked' ? tour.show(shown) : tour.prefer(shown));
              StyleScope.of(
                tester.element(find.byType(LockLink)),
              )!.change((settings) => settings.setLanguage(language));
              await tour.settle();
              final end = screen.height - edges.bottom;
              final words = find.descendant(
                of: find.byType(LockLink),
                matching: find.byType(Text),
              );
              final scroll = tester.state<ScrollableState>(
                find
                    .ancestor(
                      of: find.byType(LockLink),
                      matching: find.byType(Scrollable),
                    )
                    .first,
              );
              final hidden = scroll.position.maxScrollExtent;
              printOnFailure('$hidden hidden, ${tester.getRect(words)}');
              expect(hidden, 0);
              expect(tester.getRect(words).bottom, lessThanOrEqualTo(end));
              expect(tester.takeException(), isNull);
            },
            screen: screen,
            edges: edges,
            textScale: 3.1176,
          );
        });
      }
    }
  }
}
