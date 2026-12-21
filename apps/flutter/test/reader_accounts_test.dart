import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/ai_accounts.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart'
    show AiConnection, AiSignInStarted;
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/intelligence/sign_in.dart';
import 'package:wordperch_playground/reader/intelligence/sign_in_controller.dart';
import 'package:wordperch_playground/ui/scan_code.dart';

import 'reader_models_test.dart' show ok;
import 'reader_ui_test.dart' show fixture;

const reference = 'a2345678901234567890';
const token = 'short-lived-test-token';
const provider = {
  'provider': 'claude',
  'label': 'Claude',
  'state': 'signed_out',
  'method': 'paste_code',
  'domain': 'example.test',
};
Json offer({bool device = false, int ttl = 60}) => {
  'flow': token,
  'domain': 'example.test',
  'authorizeUrl': 'https://example.test/start',
  'expiresAt': DateTime.now().millisecondsSinceEpoch ~/ 1000 + ttl,
  if (device) 'userCode': 'TEST-ONLY',
};

AiAccount aiAccount(Json v) => AiAccount(AiConnection.fromJson(v));

void main() {
  test(
    'Only server-listed chat families, no account eligibility override',
    () async {
      final all = [
        for (final id in ['unrelated', 'openrouter', 'codex', 'claude'])
          aiAccount({...provider, 'provider': id}),
      ];
      expect(chatAccounts(all).map((v) => v.id), [
        'claude',
        'codex',
        'openrouter',
      ]);
      final blocked = aiAccount({
        ...provider,
        'state': 'not_for_you',
        'reason': 'Owner only',
      });
      final requests = <String>[];
      final remote = AiAccounts(
        fixture(
          intercept: (r) async {
            requests.add(r.url.path);
            return ok(<String, dynamic>{});
          },
        ),
        'r',
      );
      expect(blocked.status, 'Owner only');
      await expectLater(
        remote.begin(blocked, 'phone'),
        throwsA(isA<ApiFailure>()),
      );
      expect(requests, isEmpty);
      for (final url in [
        'http://example.test/',
        'javascript:foo',
        'https://example.test.evil.test',
        'https://example.test:444',
        'https://reader@example.test',
      ]) {
        expect(
          SignInOffer(
            AiSignInStarted.fromJson({...offer(), 'authorizeUrl': url}),
          ).validPage,
          isFalse,
        );
      }
      expect(
        SignInLink.read(
          Uri.parse('https://reader.test/?connect=a/b&handoff=$reference'),
        ),
        isNull,
      );
    },
  );
  testWidgets(
    'Late start after close is cancelled. Invalid or expired sign-in never opens a provider.',
    (t) async {
      final started = Completer<http.Response>();
      final calls = <String>[];
      final remote = AiAccounts(
        fixture(
          intercept: (r) async {
            calls.add(r.method);
            if (r.method == 'DELETE') return http.Response('', 204);
            if (calls.length == 1) return started.future;
            return ok(offer(ttl: -1));
          },
        ),
        'reader',
      );
      final c = SignInController(
        remote,
        aiAccount(provider),
        'phone',
        qrOnly: false,
      );
      await t.pump();
      c.dispose();
      started.complete(ok(offer()));
      await t.pump();
      expect(calls, ['POST', 'DELETE']);
      final second = SignInController(
        remote,
        aiAccount(provider),
        'phone',
        qrOnly: false,
      );
      await t.pump();
      expect(second.step, ConnectionStep.expired);
      expect(calls, ['POST', 'DELETE', 'POST', 'DELETE']);
      second.dispose();
    },
  );
  testWidgets(
    'Key entry uses the same checked single-use flow, never URL parameters',
    (t) async {
      final calls = <http.Request>[];
      final account = aiAccount({
        ...provider,
        'provider': 'openrouter',
        'method': 'api_key',
      });
      final remote = AiAccounts(
        fixture(
          intercept: (r) async {
            calls.add(r);
            if (r.url.path.endsWith('sign-in')) return ok(offer());
            return ok({'provider': account.id, 'state': 'connected'});
          },
        ),
        'reader',
      );
      final flow = SignInController(remote, account, 'phone', qrOnly: false);
      await t.pump();
      expect(calls, isEmpty);
      final first = flow.submit('sample-only');
      await flow.submit('duplicate');
      await first;
      expect(flow.step, ConnectionStep.connected);
      expect(calls, hasLength(2));
      expect(calls.last.url.path, '/api/v2/me/ai/openrouter/sign-in/$token');
      expect(calls.every((r) => !r.url.hasQuery), isTrue);
      expect(jsonDecode(calls.last.body), {'code': 'sample-only'});
      flow.dispose();
    },
  );
  for (final d in Display.values) {
    testWidgets('${d.name} connection sheet and status boundaries', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final requests = <http.Request>[];
      final account = aiAccount({
        ...provider,
        'provider': 'codex',
        'label': 'ChatGPT',
        'method': 'device_code',
      });
      final remote = AiAccounts(
        fixture(
          tv: d.couch,
          intercept: (r) async {
            requests.add(r);
            if (r.url.path.endsWith('handoff')) {
              return ok({
                'reference': reference,
                'expiresAt': offer()['expiresAt'],
              });
            }
            if (r.url.path.endsWith('sign-in')) return ok(offer(device: true));
            if (r.url.path.endsWith('/me/ai')) {
              return ok({
                'connections': [
                  {...provider, 'provider': 'codex', 'state': 'connected'},
                ],
                'signInHere': false,
              });
            }
            return ok({'provider': 'codex', 'state': 'connected'});
          },
        ),
        'r',
      );
      bool? result;
      await t.pumpWidget(
        DisplayScope(
          d.couch,
          child: MaterialApp(
            home: Scaffold(
              body: Builder(
                builder: (c) => TextButton(
                  onPressed: () async {
                    result = await connectAccount(c, remote, account, 'Reader');
                  },
                  child: const Text('Begin'),
                ),
              ),
            ),
          ),
        ),
      );
      await t.tap(find.text('Begin'));
      await t.pumpAndSettle();
      expect(requests, hasLength(1));
      if (d.couch) {
        expect(find.byType(ScanCode), findsOneWidget);
        expect(find.text('TEST-ONLY'), findsNothing);
        expect(requests.first.url.path, '/api/v2/me/ai/codex/handoff');
        await expectLater(
          remote.begin(account, 'tv'),
          throwsA(isA<ApiFailure>()),
        );
        await expectLater(
          remote.complete(account, 'fake', 'tv', 'fake'),
          throwsA(isA<ApiFailure>()),
        );
        await expectLater(
          remote.disconnect(account),
          throwsA(isA<ApiFailure>()),
        );
      } else {
        expect(find.text('TEST-ONLY'), findsOneWidget);
        expect(requests.first.headers['X-WordPerch-Reader'], 'r');
        expect(requests.first.url.path, '/api/v2/me/ai/codex/sign-in');
      }
      await t.pump(const Duration(seconds: 3));
      await t.pump();
      expect(find.text('Connected'), findsOneWidget);
      await t.pump(const Duration(seconds: 2));
      await t.pumpAndSettle();
      expect(result, isTrue);
      expect(requests.map((r) => r.method), ['POST', 'GET']);
      expect(
        requests.last.url.path,
        d.couch ? '/api/v2/me/ai' : '/api/v2/me/ai/codex/sign-in/$token',
      );
    });
  }
}
