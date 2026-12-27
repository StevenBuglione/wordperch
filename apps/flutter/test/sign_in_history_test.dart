import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/intelligence/accounts.dart';

import 'support/phone_tour.dart';

http.Response _accounts(http.BaseRequest request) {
  final display = request.url.path.contains('/display/');
  Map<String, Object?> account(String id, String label, String method) => {
    'provider': id,
    'label': label,
    'method': method,
    'state': 'signed_out',
    'domain': '$id.example.com',
    'history': [
      {'what': 'signed_out', 'at': 1798000300},
      {'what': 'refused', 'at': 1798000200},
      {'what': 'signed_in', 'at': 1798000100},
    ],
  };
  return http.Response.bytes(
    utf8.encode(
      jsonEncode({
        'signInHere': !display,
        'connections': [
          account('p0123', 'Lantern', 'paste_code'),
          account('openrouter', 'OpenRouter', 'api_key'),
        ],
        'unresolved': <Object>[],
      }),
    ),
    200,
    headers: {'content-type': 'application/json'},
  );
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<String> page(
    WidgetTester tester,
    Size screen,
    String account, {
    bool tv = false,
  }) async {
    late String shown;
    await PhoneTour.run(
      tester,
      screen: screen,
      tv: tv,
      replies: {'me/ai': _accounts},
      (tour) async {
        await tour.prefer(IntelligenceAccounts(tour.session));
        await tour.tap(account);
        final seen = <String>{...tour.labels};
        final list = find.byType(Scrollable).last;
        for (var i = 0; i < 6; i++) {
          await tester.drag(list, const Offset(0, -300), warnIfMissed: false);
          await tester.pumpAndSettle();
          seen.addAll(tour.labels);
        }
        shown = seen.join('\n');
      },
    );
    return shown;
  }

  for (final MapEntry(key: name, value: screen) in {
    'a phone': const Size(402, 874),
    'a big screen': const Size(1440, 900),
  }.entries) {
    testWidgets('an account shows its latest sign-ins on $name', (
      tester,
    ) async {
      final shown = await page(tester, screen, 'Lantern');
      expect(shown, contains('Recent sign-ins'));
      expect(shown, contains('Signed in'));
      expect(shown, contains('Signed out'));
      expect(shown, contains('Lantern asked for a new sign-in'));
      expect(shown, matches(r'Dec \d+, '));
    });

    testWidgets('a key says it was added, removed or refused on $name', (
      tester,
    ) async {
      final shown = await page(tester, screen, 'OpenRouter');
      expect(shown, contains('Key added'));
      expect(shown, contains('Key removed'));
      expect(shown, contains('OpenRouter refused the key'));
    });
  }

  testWidgets('a TV never shows them', (tester) async {
    final shown = await page(
      tester,
      const Size(1920, 1080),
      'Lantern',
      tv: true,
    );
    expect(shown, contains('Lantern'));
    expect(shown, isNot(contains('Recent sign-ins')));
  });
}
