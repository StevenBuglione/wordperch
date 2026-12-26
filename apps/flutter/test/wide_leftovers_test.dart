import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/offline/saved_copy.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/reader/admin/phone_style.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/offline_home.dart';

import 'support/phone_tour.dart';

const _wide = [Size(834, 1194), Size(1194, 834), Size(1440, 900)];

final _saved = SavedEntry({
  'bookId': 'plain',
  'editionId': 'one',
  'title': 'A Room Without a Cover',
  'bytes': 2048,
  'savedAt': 0,
});

(Color?, Color?) _painted(WidgetTester tester, String label) {
  final button = find.widgetWithText(FilledButton, label);
  final material = find.descendant(of: button, matching: find.byType(Material));
  return (
    tester.widget<Material>(material).color,
    tester
        .widget<RichText>(
          find.descendant(of: button, matching: find.byType(RichText)),
        )
        .text
        .style
        ?.color,
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (look, tones) in [
    ('DARK', Tones.phoneDark),
    ('PAPER', Tones.paper),
  ]) {
    for (final window in [const Size(402, 874), ..._wide]) {
      testWidgets(
        'a server out of reach looks the same at $window, $look',
        (tester) => PhoneTour.run(tester, screen: window, appearance: look, (
          tour,
        ) async {
          await tour.show(
            Scaffold(
              body: OfflineHome(Uri.parse('https://library.example.com'), (
                reader: 'reader',
                books: [_saved],
              ), () {}),
            ),
          );
          await tour.settle(20);
          expect(_painted(tester, 'Try again'), (tones.ink, tones.canvas));
          final cover = find.byType(PlainCover);
          expect(cover, findsOneWidget);
          expect(
            find.descendant(of: cover, matching: find.text('R')),
            findsOneWidget,
          );
        }),
      );
    }

    for (final window in [const Size(402, 874), ..._wide]) {
      testWidgets(
        'a server page keeps the main button of the app at $window, $look',
        (tester) => PhoneTour.run(tester, screen: window, appearance: look, (
          tour,
        ) async {
          await tour.show(
            Scaffold(
              body: PhoneOwnerStyle(
                child: FilledButton(
                  onPressed: () {},
                  child: const Text('Make key'),
                ),
              ),
            ),
          );
          await tour.settle(20);
          expect(_painted(tester, 'Make key'), (tones.ink, tones.canvas));
        }),
      );
    }
  }
}
