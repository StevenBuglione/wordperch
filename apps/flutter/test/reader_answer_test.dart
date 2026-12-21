import 'dart:async';
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/model_usage.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/study/answer_receipt.dart';

import 'reader_models_test.dart' show ok;
import 'reader_ui_test.dart' show fixture;
import 'reader_usage_test.dart' show plan;

Widget launch(ModelUsage usage) => MaterialApp(
  home: Builder(
    builder: (context) => Scaffold(
      body: TextButton(
        onPressed: () {
          unawaited(
            showDialog<void>(
              context: context,
              builder: (_) => AnswerReceipt(usage, 'abc-123'),
            ),
          );
        },
        child: const Text('Details'),
      ),
    ),
  ),
);

void main() {
  test('only same-operation, same-reader receipts are returned', () async {
    final api = fixture(intercept: (r) async => ok(plan));
    final store = ModelUsage(api, 'r');
    for (final operation in ['different', '../me', '']) {
      await expectLater(store.answer(operation), throwsA(isA<ApiFailure>()));
    }
    await expectLater(
      ModelUsage(fixture(tv: true), 'r').answer('abc-123'),
      throwsA(isA<ApiFailure>()),
    );
  });

  testWidgets(
    'missing receipt is distinct from failure and retry is read only',
    (t) async {
      int count = 0;
      final store = ModelUsage(
        fixture(
          intercept: (r) async {
            expect(r.method, 'GET');
            return ++count == 1
                ? http.Response('', 503)
                : http.Response(
                    '{"code":"intelligence_receipt_not_found"}',
                    404,
                  );
          },
        ),
        'r',
      );
      await t.pumpWidget(launch(store));
      await t.tap(find.text('Details'));
      await t.pumpAndSettle();
      await t.tap(find.text('Try again'));
      await t.pumpAndSettle();
      expect(find.textContaining('no record for this answer'), findsOneWidget);
      expect(count, 2);
    },
  );

  for (final d in Display.values.where((d) => !d.couch)) {
    testWidgets(
      '${d.name} detail, refresh, mark and undo preserve the answer',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final waiting = Completer<void>();
        final calls = <String>[];
        final store = ModelUsage(
          fixture(
            intercept: (r) async {
              expect(r.url.path, '/api/v2/me/intelligence/usage/abc-123');
              expect(r.headers['X-WordPerch-Reader'], 'r');
              calls.add(r.method);
              if (calls.length == 2) await waiting.future;
              return ok({
                ...plan,
                'requestedModel': 'A',
                'inputTokens': 2183,
                if (r.method == 'PUT' &&
                    (jsonDecode(r.body) as Map)['notCharged'] == true)
                  'resolution': 'not_charged',
              });
            },
          ),
          'r',
        );
        Future<void> press(String label) async {
          await t.ensureVisible(find.text(label));
          await t.pumpAndSettle();
          await t.tap(find.text(label));
          await t.pumpAndSettle();
        }

        await t.pumpWidget(launch(store));
        expect(calls, isEmpty);
        await press('Details');
        expect(find.textContaining('You chose A.'), findsOneWidget);
        expect(find.text('2,183 in'), findsOneWidget);
        await press('Check again');
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(find.text('Checking…'), findsOneWidget);
        waiting.complete();
        await t.pumpAndSettle();
        expect(find.textContaining('Still unconfirmed'), findsOneWidget);
        await press('Mark as not charged');
        await press('Undo “not charged”');
        await press('Done');
        expect(find.text('Details'), findsOneWidget);
        expect(calls, ['GET', 'GET', 'PUT', 'PUT']);
      },
    );
  }
}
