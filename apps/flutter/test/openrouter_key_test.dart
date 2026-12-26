import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/intelligence/accounts.dart';
import 'package:wordperch_playground/ui/scan_code.dart';

import 'support/phone_tour.dart';
import 'support/reader_key.dart';

const _screens = {
  'a phone': (Size(402, 874), false),
  'a phone on its side': (Size(874, 402), false),
  'a big screen': (Size(1440, 900), false),
  'the web on a computer': (Size(1440, 900), true),
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final MapEntry(key: name, value: (screen, web)) in _screens.entries) {
    testWidgets('a key is added, limited and removed on $name', (tester) async {
      final key = ReaderKey();
      await PhoneTour.run(
        tester,
        screen: screen,
        browser: web,
        replies: key.replies,
        (tour) async {
          Future<void> enter(String value) async {
            await tester.enterText(find.byType(TextField).last, value);
            await tour.settle(4);
            await tester.testTextInput.receiveAction(TextInputAction.done);
            await tour.settle();
          }

          await tour.prefer(IntelligenceAccounts(tour.session));
          await tour.tap('OpenRouter');
          await tour.tap('Connect');
          await enter('synthetic-openrouter-key-bad');
          expect(
            tour.labels.join('\n'),
            contains('OpenRouter didn’t accept this key'),
          );
          expect(key.connected, isFalse);

          await enter(goodKey);
          expect(key.connected, isTrue);
          await tour.settle(20);
          expect(tour.labels, contains('Use your OpenRouter key?'));
          await tour.tap('Allow OpenRouter');
          expect(key.consent, containsPair('daily', 200000));
          expect(
            tour.labels.join('\n'),
            contains(r'Up to $0.02 a request, $0.20 a day.'),
          );
          expect(tour.labels, contains('Replace key'));

          await tour.tap('Remove key');
          await tour.tap('Remove key');
          expect(key.asked, contains('DELETE me/ai/openrouter'));
          expect(key.connected, isFalse);
          expect(tour.labels, isNot(contains('Replace key')));
        },
      );
    });
  }

  testWidgets('a TV hands the key over to a phone and takes none itself', (
    tester,
  ) async {
    final key = ReaderKey();
    await PhoneTour.run(
      tester,
      screen: const Size(1920, 1080),
      tv: true,
      replies: key.replies,
      (tour) async {
        await tour.prefer(IntelligenceAccounts(tour.session));
        await tour.tap('OpenRouter');
        expect(tour.labels, isNot(contains('Add key')));
        await tour.tap('Scan to sign in');
        expect(find.byType(ScanCode), findsOneWidget);
        expect(find.byType(TextField), findsNothing);
        expect(key.asked.where((one) => one.contains('/sign-in')), isEmpty);
        key.connected = true;
        await tour.settle(30);
        expect(find.byType(ScanCode), findsNothing);
        expect(tour.labels, contains('Connected'));
      },
    );
  });
}
