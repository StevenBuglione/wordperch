import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/ai_accounts.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/reader/intelligence/sign_in.dart';

import 'support/phone_tour.dart';

const _page = 'https://lantern.example.com/authorize?state=sealed';
const _code = 'one-time-code-4821';

http.Response _json(Object body) => http.Response.bytes(
  utf8.encode(jsonEncode(body)),
  200,
  headers: {'content-type': 'application/json'},
);

class _Provider {
  _Provider({this.page = _page});
  final String page;
  final given = <String>[];
  bool connected = false;

  Map<String, Object?> get row => {
    'provider': 'lantern',
    'label': 'Lantern',
    'method': 'paste_code',
    'domain': 'lantern.example.com',
    'state': connected ? 'connected' : 'signed_out',
  };

  Map<String, Object> get replies => {
    'me/ai': (http.BaseRequest _) => _json({
      'signInHere': true,
      'connections': [row],
      'unresolved': <Object>[],
    }),
    'POST me/ai/lantern/sign-in': (http.BaseRequest _) => _json({
      'flow': 'flow-0001',
      'authorizeUrl': page,
      'domain': 'lantern.example.com',
      'expiresAt': DateTime.now().millisecondsSinceEpoch ~/ 1000 + 600,
    }),
    'POST me/ai/lantern/sign-in/flow-0001': (http.BaseRequest request) {
      given.add((request as http.Request).body);
      connected = true;
      return _json({'provider': 'lantern', 'state': 'connected'});
    },
    'DELETE me/ai/lantern/sign-in/flow-0001': (http.BaseRequest _) =>
        http.Response('', 204),
  };
}

Future<({List<Map<Object?, Object?>> opened, Set<String> left, bool? linked})>
_signIn(WidgetTester tester, Size screen, _Provider provider) async {
  final opened = <Map<Object?, Object?>>[];
  var left = const <String>{};
  bool? linked;
  await PhoneTour.run(tester, screen: screen, replies: provider.replies, (
    tour,
  ) async {
    final messenger = tester.binding.defaultBinaryMessenger
      ..setMockMethodCallHandler(
        const MethodChannel('plugins.flutter.io/url_launcher'),
        (call) async {
          if (call.method == 'launch') opened.add(call.arguments as Map);
          return true;
        },
      )
      ..setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async =>
            call.method == 'Clipboard.getData' ? {'text': _code} : null,
      );
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    final session = tour.session;
    tour.start(
      connectAccount(
        tour.context,
        AiAccounts(session.api, session.reader.id),
        AiAccount(wire.AiConnection.fromJson(provider.row)),
        session.reader.name,
      ).then((value) => linked = value),
    );
    await tour.settle();
    if (tour.labels.contains('Sign in to lantern.example.com')) {
      await tour.tap('Sign in to lantern.example.com');
      await tour.settle();
      await tour.tap('Paste code');
      await tour.settle();
    }
    left = tour.labels;
  });
  return (opened: opened, left: left, linked: linked);
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final MapEntry(key: name, value: screen) in {
    'a phone': const Size(402, 874),
    'a tablet': const Size(1024, 1366),
  }.entries) {
    testWidgets(
      'signing in on $name opens the provider inside the app and sends the pasted code to the server',
      (tester) async {
        final provider = _Provider();
        final (:opened, left: _, :linked) = await _signIn(
          tester,
          screen,
          provider,
        );
        expect(opened.map((page) => page['url']), [_page]);
        expect(
          opened.single['useSafariVC'],
          isTrue,
          reason: 'the app’s own browser sheet, not another app',
        );
        expect(provider.given, [
          jsonEncode({'code': _code}),
        ]);
        expect(linked, isTrue);
      },
    );
  }

  testWidgets('a page that isn’t the provider’s own is never opened', (
    tester,
  ) async {
    final provider = _Provider(page: 'http://lantern.example.com/authorize');
    final (:opened, :left, :linked) = await _signIn(
      tester,
      const Size(402, 874),
      provider,
    );
    expect(opened, isEmpty);
    expect(left, contains('Try again'));
    expect(linked, isNot(isTrue));
    expect(provider.given, isEmpty);
  });
}
