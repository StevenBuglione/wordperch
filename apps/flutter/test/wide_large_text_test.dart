import 'dart:math' as math;

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/settings/phone_rows.dart';

import 'support/broken_words.dart';
import 'support/page_measure.dart';
import 'support/phone_pages.dart';
import 'support/phone_tour.dart';
import 'support/steady_binding.dart';

const _anyLength = 99, _picture = 'settings_theme.dart';
const _namedOtherwise = {'Connect Kavita', 'Plugin updates'};
const _onTheWeb = {
  'Settings',
  'Inbox in Settings',
  'Reading activity in Settings',
  'Account',
  'Theme and text',
  'AI and voice',
  'Devices',
  'Notifications',
  'Library and downloads',
  'Help',
  'Your helpers',
  'Your server',
  'People',
  'Libraries',
  'Plugins',
  'Backups',
  'Updates, up to date',
};

void main() {
  SteadyTestBinding.ensureInitialized();
  setUpAll(PhoneTour.loadFonts);

  void check(PhonePage page, String where, Size window, double scale) =>
      testWidgets('${page.name} keeps its words whole on $where', (
        tester,
      ) async {
        await PhoneTour.run(
          tester,
          (tour) async {
            await page.open(tour);
            final broken = brokenWords(tester, upTo: _anyLength);
            final position = PageMeasure(tester).position;
            while (position != null &&
                position.maxScrollExtent.isFinite &&
                position.pixels < position.maxScrollExtent) {
              position.jumpTo(
                math.min(
                  position.pixels + window.height * .7,
                  position.maxScrollExtent,
                ),
              );
              await tour.settle(3);
              broken.addAll(brokenWords(tester, upTo: _anyLength));
            }
            broken.removeWhere(
              (words) =>
                  words.contains(_picture) && words.contains('is cut off'),
            );
            expect(broken, isEmpty, reason: broken.join('\n'));
            for (final count in tester.widgetList(find.byType(CountBadge))) {
              final size = tester.getSize(find.byWidget(count));
              expect(size.width, lessThan(size.height * 2 + 1));
            }
          },
          screen: window,
          textScale: scale,
          state: page.state,
          signedOut: page.signedOut,
          welcomed: page.welcomed,
          path: page.path,
          layout: page.layout,
          replies: page.replies,
          music: page.sampleMusic,
        );
      });

  final names = [for (final page in phonePages) page.name];
  final settings = phonePages.sublist(
    names.indexOf('Settings'),
    names.indexOf('Trusted devices') + 1,
  );
  for (final page in settings) {
    if (_namedOtherwise.contains(page.name)) continue;
    check(page, 'a tablet at the largest size', const Size(834, 1194), 3.12);
  }
  for (final page in settings) {
    if (!_onTheWeb.contains(page.name)) continue;
    check(page, 'the web at twice the size', const Size(1440, 900), 2);
  }
}
