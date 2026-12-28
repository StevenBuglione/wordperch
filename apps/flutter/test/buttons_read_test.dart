import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/ui/system_ink.dart';

import 'support/button_ink.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/strip_clear.dart';

const _pages = {
  'Home',
  'Library',
  'Search',
  'Book details',
  'Book actions',
  'Notes in a book',
  'A series',
  'Notebook',
  'A page',
  'A chat',
  'The page',
  'Page contents',
  'Themes & Settings',
  'Focus',
  'Listening',
  'Settings',
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('the system paints nothing behind its own buttons', () {
    for (final clock in Brightness.values) {
      for (final buttons in Brightness.values) {
        final style = SystemInk.of(clock, buttons);
        expect(style.systemNavigationBarColor!.a, 0);
        expect(style.systemNavigationBarContrastEnforced, isFalse);
        expect(style.systemNavigationBarIconBrightness, buttons);
        expect(style.statusBarIconBrightness, clock);
      }
    }
  });

  test('the buttons are looked for where Android puts them', () {
    const upright = Size(400, 900), sideways = Size(900, 400);
    for (final spot in SystemInk.buttonSpots(
      upright,
      const EdgeInsets.only(top: 24, bottom: 48),
    )) {
      expect(spot.dy, inExclusiveRange(852, 900));
    }
    for (final spot in SystemInk.buttonSpots(
      sideways,
      const EdgeInsets.only(top: 24, right: 48),
    )) {
      expect(spot.dx, inExclusiveRange(852, 900));
    }
  });

  test('every page of the list exists', () {
    expect({for (final page in phonePages) page.name}, containsAll(_pages));
  });

  for (final screen in const [StripClear.upright, StripClear.sideways]) {
    for (final appearance in const ['DARK', 'PAPER', 'CONTRAST']) {
      for (final page in phonePages.where((one) => _pages.contains(one.name))) {
        testWidgets(
          'Android’s buttons read on ${page.name} in $appearance at $screen',
          (tester) async {
            await PhoneTour.run(
              tester,
              screen: screen,
              edges: StripClear.edges(screen),
              appearance: appearance,
              state: page.state,
              path: page.path,
              layout: page.layout,
              replies: page.replies,
              (tour) async {
                await page.open(tour);
                expect(await ButtonInk(tour).wrong(), isNull);
              },
            );
          },
        );
      }
    }
  }
}
