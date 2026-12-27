import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart' show Json;
import 'package:wordperch_playground/reader/intelligence/accounts.dart';

import 'support/phone_tour.dart';

const _screens = {
  'a phone': Size(402, 874),
  'a phone on its side': Size(874, 402),
  'a big screen': Size(1440, 900),
};

http.Response _said(Json body) => http.Response.bytes(
  utf8.encode(jsonEncode(body)),
  200,
  headers: {'content-type': 'application/json'},
);

class _ChatGpt {
  _ChatGpt(this.access, {this.display = false});
  final String? access;
  final bool display;
  bool connected = true;
  bool? unresolved;
  bool offered = true;
  final asked = <String>[];

  http.Response? _reply(http.BaseRequest request) {
    final path = request.url.path.split('/api/v2/').last;
    if (request.method != 'GET') asked.add('${request.method} $path');
    switch ('${request.method} $path') {
      case 'GET me/ai':
        return _said({
          'signInHere': !display,
          'connections': [
            if (offered)
              {
                'provider': 'codex',
                'label': 'ChatGPT',
                'method': 'device_code',
                'state': connected ? 'connected' : 'signed_out',
                'domain': 'auth.openai.com',
                'manage': 'https://chatgpt.com/#settings/Security',
              },
          ],
          'unresolved': [
            if (unresolved case final held?)
              {
                'provider': 'codex',
                'label': 'ChatGPT',
                'page': 'https://chatgpt.com/#settings/Security',
                'held': held,
                'since': 1798000000,
              },
          ],
        });
      case 'DELETE me/ai/codex':
        final removed = access != 'held';
        connected = !removed;
        if (access == 'unresolved' || access == 'held') unresolved = !removed;
        return _said({
          'provider': 'codex',
          'removed': removed,
          'access': access == 'held' ? 'unresolved' : access,
        });
      case 'DELETE me/ai/codex/unresolved':
        unresolved = null;
        return http.Response('', 204);
    }
    return null;
  }

  Map<String, Object> get replies => {
    for (final path in ['me/ai', 'me/ai/codex', 'me/ai/codex/unresolved'])
      path: _reply,
  };
}

const _check = 'Check your ChatGPT access';

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> leaving(
    WidgetTester tester,
    Size screen,
    _ChatGpt chatGpt,
    Future<void> Function(PhoneTour tour) then,
  ) => PhoneTour.run(tester, screen: screen, replies: chatGpt.replies, (
    tour,
  ) async {
    await tour.prefer(IntelligenceAccounts(tour.session));
    await tour.tap('ChatGPT');
    await tour.tap('Disconnect');
    await tour.tap('Disconnect');
    expect(chatGpt.asked, ['DELETE me/ai/codex']);
    await then(tour);
  });

  for (final MapEntry(key: name, value: screen) in _screens.entries) {
    testWidgets('an access that ended leaves nothing to do on $name', (
      tester,
    ) async {
      await leaving(tester, screen, _ChatGpt('revoked'), (tour) async {
        expect(
          tour.labels.join('\n'),
          contains('ChatGPT confirmed that this sign-in has ended.'),
        );
        expect(tour.labels.join('\n'), isNot(contains(_check)));
      });
    });

    testWidgets('an access only the reader can end names the page on $name', (
      tester,
    ) async {
      await leaving(tester, screen, _ChatGpt('open'), (tour) async {
        expect(
          tour.labels.join('\n'),
          contains('You can do that at chatgpt.com.'),
        );
        expect(tour.labels.join('\n'), isNot(contains(_check)));
      });
    });

    testWidgets('an access nobody confirmed stays until checked on $name', (
      tester,
    ) async {
      final chatGpt = _ChatGpt('unresolved');
      await leaving(tester, screen, chatGpt, (tour) async {
        final shown = tour.labels.join('\n');
        expect(shown, contains(_check));
        expect(shown, contains('didn’t confirm that it ended'));
        expect(shown, contains('Manage at chatgpt.com'));
      });
      chatGpt.offered = false;
      await PhoneTour.run(tester, screen: screen, replies: chatGpt.replies, (
        tour,
      ) async {
        await tour.prefer(IntelligenceAccounts(tour.session));
        expect(tour.labels.join('\n'), contains(_check));
        await tour.tap('I’ve checked');
        expect(chatGpt.asked.last, 'DELETE me/ai/codex/unresolved');
        expect(tour.labels.join('\n'), isNot(contains(_check)));
      });
    });
  }

  testWidgets('a sign-out that failed says it may still be signed in', (
    tester,
  ) async {
    await leaving(tester, const Size(402, 874), _ChatGpt('held'), (tour) async {
      final shown = tour.labels.join('\n');
      expect(shown, contains('may still be signed in on your server'));
      expect(tour.labels, contains('Disconnect'));
    });
  });

  testWidgets('a TV shows nothing it cannot settle', (tester) async {
    final chatGpt = _ChatGpt(null, display: true)..unresolved = false;
    await PhoneTour.run(
      tester,
      screen: const Size(1920, 1080),
      tv: true,
      replies: chatGpt.replies,
      (tour) async {
        await tour.prefer(IntelligenceAccounts(tour.session));
        expect(tour.labels.join('\n'), contains('ChatGPT'));
        expect(tour.labels.join('\n'), isNot(contains(_check)));
      },
    );
  });
}
