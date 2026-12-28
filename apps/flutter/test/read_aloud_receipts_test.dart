import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';

import 'support/phone_tour.dart';

const _phone = Size(402, 874);
const _line =
    'The River Gate · 38,200 characters · 41 min · Sample Voices · voices.example.org · Paid by your server’s owner · Cost unknown';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a reader sees what was read aloud among the AI requests', (
    tester,
  ) async {
    await PhoneTour.run(tester, screen: _phone, state: 'activity', (
      tour,
    ) async {
      await tour.visit(['settings']);
      await tour.tapStarting('AI activity');
      await tour.tapStarting('Requests and costs');
      expect(find.textContaining('Reading aloud'), findsOneWidget);
      expect(find.textContaining(_line), findsOneWidget);
      expect(find.textContaining('Recap'), findsWidgets);
    });
  });

  testWidgets('a reader without AI finds it too', (tester) async {
    await PhoneTour.run(tester, screen: _phone, state: 'restricted', (
      tour,
    ) async {
      await tour.visit(['settings']);
      await tour.tap('AI & voice');
      await tour.tap('What a voice service read to you');
      expect(find.textContaining(_line), findsOneWidget);
    });
  });
}
