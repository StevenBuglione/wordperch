import 'dart:async';
import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/computer_links.dart';
import 'package:wordperch_playground/data/reading_models.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/intelligence/model_controls.dart';
import 'package:wordperch_playground/reader/intelligence/computers_controller.dart';
import 'reader_ui_test.dart' show fixture;
import 'reader_models_test.dart' show ok;

void main() {
  test('display cannot issue pairing, review or trial commands', () async {
    final requests = <http.Request>[];
    final api = fixture(
      tv: true,
      intercept: (r) async {
        requests.add(r);
        return ok({});
      },
    );
    addTearDown(api.close);
    final links = ComputerLinks(api, 'r');
    for (final future in [
      links.devices,
      () => links.pairing(start: true),
      () => links.review((operation: 'op', target: 'TV', code: '123456'), null),
      () => links.disconnect('dev'),
      () => links.request(LinkedComputer({'id': 'dev'})),
    ]) {
      await expectLater(future(), throwsA(isA<ApiFailure>()));
    }
    expect(requests, isEmpty);
  });
  for (final tv in [true, false]) {
    testWidgets('settings honor display and server switches $tv', (t) async {
      Future<void> render(bool pairing) async {
        final api = fixture(
          tv: tv,
          intercept: (r) async =>
              ok({'pairingAvailable': pairing, 'planTrialAvailable': true}),
        );
        addTearDown(api.close);
        await t.pumpWidget(
          DisplayScope(
            tv,
            child: MaterialApp(
              home: Scaffold(
                body: ListView(
                  children: [
                    ModelControls(ReadingModels(api, 'r'), key: UniqueKey()),
                  ],
                ),
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
      }

      await render(false);
      expect(find.text('Personal connections'), findsNothing);
      expect(find.text('Request sample'), findsNothing);
      await render(true);
      expect(
        find.text('Personal connections'),
        tv ? findsNothing : findsOneWidget,
      );
    });
  }
  testWidgets('old list cannot restore a disconnected computer', (t) async {
    final stale = Completer<http.Response>();
    final removed = <String>[];
    final list = ok([
      {'id': 'device', 'online': true},
    ]);
    var queries = 0;
    final api = fixture(
      intercept: (r) async {
        if (r.method == 'GET') return ++queries == 1 ? list : stale.future;
        removed.add(r.url.path);
        return http.Response('', 204);
      },
    );
    final c = ComputersController(ComputerLinks(api, 'r'), false);
    unawaited(c.refresh());
    await t.pump();
    final item = c.devices.single;
    await t.pump(const Duration(seconds: 10));
    unawaited(c.disconnect(item));
    await t.pump();
    stale.complete(list);
    await t.pump();
    expect(removed.single, '/api/v2/me/intelligence/devices/device');
    expect(c.devices, isEmpty);
    c.dispose();
    api.close();
  });
  for (final demo in [false, true]) {
    testWidgets(
      '${demo ? "demo" : "practice"} uses one sample then stops the same operation',
      (t) async {
        final calls = <http.Request>[];
        final device = {
          'id': 'dev',
          'online': true,
          if (!demo) ...{
            'kind': 'chatgpt-fixture',
            'choices': [
              {'id': 'a', 'label': 'Sample A'},
            ],
          },
        };
        String id = '';
        final api = fixture(
          intercept: (r) async {
            if (r.url.path.endsWith('/devices')) return ok([device]);
            calls.add(r);
            if (calls.length == 1) {
              id = jsonDecode(r.body)['operation'] as String;
            }
            return ok({
              'operation': id,
              'status': calls.length == 1 ? 'pending' : 'cancelled',
            });
          },
        );
        final c = ComputersController(ComputerLinks(api, 'r'), !demo);
        unawaited(c.refresh());
        await t.pump();
        final d = c.devices.single;
        for (var i = 0; i < 2; i++) {
          unawaited(c.request(d, model: d.choices.firstOrNull));
        }
        await t.pump();
        expect(jsonDecode(calls.single.body), {
          'device': 'dev',
          'operation': id,
          if (!demo) ...{'model': 'a', 'kind': 'chatgpt-fixture'},
        });
        unawaited(c.stopSample(demo ? null : c.devices.single));
        await t.pump();
        expect(
          calls.last.url.path,
          '/api/v2/intelligence/operations/$id/cancel',
        );
        expect((demo ? c.sample : c.devices.single.trial)!.status, 'cancelled');
        c.dispose();
        api.close();
      },
    );
  }
}
