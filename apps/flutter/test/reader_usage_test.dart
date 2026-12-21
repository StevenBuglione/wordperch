import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/model_usage.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/intelligence/usage_section.dart';

import 'reader_models_test.dart' show ok;
import 'reader_ui_test.dart' show fixture;

const plan = <String, dynamic>{
  'id': 'abc-123',
  'task': 'explain',
  'destination': 'openai',
  'model': 'Synthetic model',
  'provider': 'chatgpt',
  'state': 'unknown',
  'time': 1000000000,
  'charge': 'allowance',
};
ModelReceipt receipt(Json v) => ModelReceipt(wire.ModelReceipt.fromJson(v));
UsageSummary usage(Json v) => UsageSummary(wire.UsageSummary.fromJson(v));

void main() {
  test('precision and carry match the receipt display', () {
    expect(receiptMoney(1, 'USD'), r'less than $0.0001');
    expect(receiptMoney(50, 'EUR'), '€0.0001');
    expect(receiptMoney(9000, 'GBP'), '£0.0090');
    expect(receiptMoney(15000, 'USD'), r'$0.02');
    expect(receiptMoney(999999999, 'JPY'), '1,000.00 jpy');
    expect(receiptMoney(0, 'USD'), r'$0.00');
  });
  test(
    'unknown cost, estimates, plan allowance, outcome and comparison remain independent',
    () {
      final original = receipt(plan);
      expect(original.planTime, '2001-09-09 01:46 UTC');
      expect(original.uncertain, isTrue);
      expect(original.review, isTrue);
      expect(original.payment, 'Plan allowance, not confirmed');
      final next = receipt({
        ...plan,
        'id': 'def',
        'model': 'B',
        'compares': original.id,
        'charge': 'confirmed',
        'state': 'completed',
      });
      expect(next.payment, 'Cost unknown');
      expect(next.outcome, 'Completed');
      expect(original.comparison([original, next]), contains('B'));
      expect(next.comparison([original, next]), contains('Synthetic model'));
      expect(
        receipt({
          ...plan,
          'charge': 'estimate',
          'currency': 'USD',
          'cost': 10000,
        }).payment,
        r'About $0.01 (estimate)',
      );
      expect(receipt({...plan, 'state': 'refused'}).payment, 'Not charged');
      final marked = receipt({...plan, 'resolution': 'not_charged'});
      expect(marked.review || marked.uncertain, isFalse);
      expect(marked.outcome, 'Outcome unknown');
    },
  );
  test('reading windows, warnings and provider reservations', () {
    expect(
      usage({
        'day': 7,
        'limits': {'daily': 10},
      }).limitNote,
      isNull,
    );
    expect(
      usage({
        'day': 8,
        'limits': {'daily': 10},
      }).limitNote,
      contains('8 of 10'),
    );
    expect(
      usage({
        'month': 10,
        'limits': {'monthly': 10},
      }).limitNote,
      contains('30 days'),
    );
    expect(
      usage({
        'spend': [
          {
            'provider': 'openrouter',
            'currency': 'USD',
            'perTask': 20000,
            'spent': 88000,
            'daily': 100000,
          },
        ],
      }).limitNote,
      contains('exceed'),
    );
  });
  test('reader guard, exact path, no retry or unconfirmed mutation', () async {
    final calls = <String>[];
    final api = fixture(
      intercept: (r) async {
        expect(r.headers['X-WordPerch-Reader'], 'r');
        expect(r.url.path, '/api/v2/me/intelligence/usage/abc-123');
        calls.add(r.method);
        if (r.method == 'PUT') expect(jsonDecode(r.body), {'notCharged': true});
        return ok(plan);
      },
    );
    final store = ModelUsage(api, 'r');
    await store.check(receipt(plan));
    await store.check(receipt(plan), notCharged: true);
    for (final row in [
      {...plan, 'state': 'completed'},
      {...plan, 'id': '../id'},
      {...plan, 'charge': 'none'},
    ]) {
      await expectLater(
        store.check(receipt(row), notCharged: true),
        throwsA(isA<ApiFailure>()),
      );
    }
    expect(calls, ['GET', 'PUT']);
  });
  for (final d in Display.values) {
    testWidgets('${d.name} personal totals, review and refresh lifecycle', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      int calls = 0;
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          calls++;
          expect(r.method, 'GET');
          return ok([
            plan,
            {
              ...plan,
              'destination': 'local',
              'id': 'running',
              'state': calls == 1 ? 'started' : 'completed',
              'charge': 'none',
            },
          ]);
        },
      );
      final store = ModelUsage(api, 'r');
      await t.pumpWidget(
        DisplayScope(
          d.couch,
          child: MaterialApp(
            home: Scaffold(
              body: ListView(
                children: [
                  UsageSection(
                    store,
                    usage({
                      'day': 3,
                      'month': 13,
                      'limits': {'daily': 20},
                      'unpriced': 1,
                      'costs': [
                        {'amount': 122, 'currency': 'USD'},
                      ],
                    }),
                    [receipt(plan)],
                    reload: () {},
                  ),
                ],
              ),
            ),
          ),
        ),
      );
      if (d.couch) {
        expect(find.text('Usage'), findsNothing);
        await expectLater(store.list(), throwsA(isA<ApiFailure>()));
        await expectLater(
          store.check(receipt(plan)),
          throwsA(isA<ApiFailure>()),
        );
        expect(calls, 0);
        return;
      }
      final open = find.text('Recent activity');
      await t.ensureVisible(open);
      await t.pumpAndSettle();
      await t.tap(open);
      await t.pumpAndSettle();
      expect(find.text('Check again'), findsOneWidget);
      expect(calls, 1);
      await t.pump(const Duration(seconds: 5));
      await t.pumpAndSettle();
      expect(calls, 2);
      await t.pump(const Duration(seconds: 10));
      expect(calls, 2);
      expect(t.takeException(), isNull);
    });
  }
}
