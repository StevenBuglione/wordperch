import 'dart:async';
import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/data/companion_practice.dart';
import 'package:wordperch_playground/data/reading_models.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/intelligence/model_controls.dart';
import 'reader_ui_test.dart' show fixture;
import 'reader_models_test.dart' show ok;

void main() {
  for (final d in Display.values) {
    testWidgets('${d.name} explicitly requests one fixed practice sample', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final calls = <http.Request>[];
      final base = '/api/v2/${d.couch ? "display/" : ""}intelligence/companion';
      final target = d.couch ? 'TV' : 'Reader';
      String? id;
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          if (!r.url.path.startsWith(base)) {
            return ok({'companionPractice': true});
          }
          calls.add(r);
          if (r.method == 'POST') {
            id = jsonDecode(r.body)['operation'] as String;
          }
          return ok({
            'target': target,
            'operation': id,
            'code': '012345',
            'status': switch (calls.length) {
              1 => 'waiting',
              2 => 'claimed',
              _ => 'completed',
            },
            'answer': 'Sample complete.',
          });
        },
      );
      addTearDown(api.close);
      await t.pumpWidget(
        DisplayScope(
          d.couch,
          child: MaterialApp(
            home: Scaffold(
              body: ListView(
                children: [ModelControls(ReadingModels(api, 'r'))],
              ),
            ),
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(calls, isEmpty);
      expect(find.textContaining('Mara left'), findsOneWidget);
      await t.ensureVisible(find.text('Request sample'));
      await t.tap(find.text('Request sample'));
      await t.pumpAndSettle();
      expect(calls.single.url.path, base);
      expect(jsonDecode(calls.single.body), {'operation': id});
      expect(id, isNotEmpty);
      expect(find.text('$target 012345'), findsOneWidget);
      expect(find.text('Sample complete.'), findsNothing);
      await t.pump(const Duration(milliseconds: 1800));
      await t.pumpAndSettle();
      expect(find.text('Preparing your sample…'), findsOneWidget);
      expect(find.text('$target 012345'), findsNothing);
      await t.pump(const Duration(milliseconds: 1800));
      await t.pumpAndSettle();
      expect(find.text('Sample complete.'), findsOneWidget);
      await t.tap(find.text('Done'));
      await t.pumpAndSettle();
      expect(find.text('Practice with your computer'), findsNothing);
      expect(calls.map((r) => r.method), ['POST', 'GET', 'GET']);
      expect(calls.last.url.path, '$base/$id');
      if (d.couch) {
        expect(
          calls.every((r) => !r.headers.containsKey('X-WordPerch-Reader')),
          isTrue,
        );
      }
    });
  }
  for (final issue in [
    'target',
    'operation',
    'code',
    'timeout',
    'close',
    'lost',
  ]) {
    testWidgets('Practice rejects $issue and cancels exactly once', (t) async {
      final calls = <http.Request>[];
      final pending = Completer<http.Response>();
      final api = fixture(
        intercept: (r) async {
          calls.add(r);
          if (r.url.path.endsWith('/cancel')) return ok({});
          if (issue == 'lost') return http.Response('', 503);
          if (issue == 'close') return pending.future;
          final id = jsonDecode(calls.first.body)['operation'];
          return ok({
            'operation': issue == 'operation' ? 'other' : id,
            'target': issue == 'target' ? 'TV' : 'Reader',
            'code': issue == 'code' && calls.length > 1 ? '093412' : '123456',
            'answer': 'Must never appear',
          });
        },
      );
      addTearDown(api.close);
      final work = CompanionPractice(api, 'r');
      work.start();
      work.start();
      await t.pump();
      if (issue == 'close') {
        work.dispose();
        pending.complete(ok({}));
      } else {
        await t.pump(const Duration(seconds: 2));
        if (issue == 'timeout') await t.pump(const Duration(seconds: 94));
        expect(work.status, 'failed');
        expect(work.answer, isNull);
        expect(work.code, isNull);
        work.dispose();
      }
      await t.pumpAndSettle();
      expect(calls.where((r) => r.method == 'POST').length, 2);
      final id = jsonDecode(calls.first.body)['operation'];
      expect(calls.last.url.path, endsWith('/$id/cancel'));
    });
  }
}
