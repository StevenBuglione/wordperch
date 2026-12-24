import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/settings/heading.dart';
import 'package:wordperch_playground/reader/settings/route.dart';

import 'support/phone_tour.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('Settings starts where a native sheet does on iOS 27.2', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      screen: const Size(402, 874),
      edges: const FakeViewPadding(top: 62, bottom: 34),
      (tour) async {
        await tour.steps(['Account']);
        Rect close() => tester.getRect(find.bySemanticsLabel('Close').last);
        expect(tester.getTopLeft(find.byType(FullSheet).last).dy, 62);
        expect(close().center.dy, 100);
        expect(402 - close().right, 16);
        await tour.tap('AI & voice');
        final heading = find.byType(SettingsHeading).last;
        expect(tester.getCenter(heading).dy, 100);
      },
    );
  });
}
