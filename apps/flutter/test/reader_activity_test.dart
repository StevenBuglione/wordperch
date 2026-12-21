import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/book_privacy.dart';
import 'package:wordperch_playground/data/conversations.dart';
import 'package:wordperch_playground/data/task_feed.dart';
import 'package:wordperch_playground/domain/activity.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/intelligence/activity_panel.dart';
import 'package:wordperch_playground/reader/intelligence/book_privacy.dart';

import 'reader_models_test.dart' show ok;
import 'reader_ui_test.dart' show fixture;

const active = <String, dynamic>{
  'id': 'a',
  'title': 'Where was the lantern?',
  'kind': 'explain',
  'startedAt': 9000,
  'status': 'running',
  'cancellable': true,
  'thread': 't',
};
final waiting = <String, dynamic>{
  ...active,
  'id': 'b',
  'status': 'queued',
  'provider': {'free': true},
  'queue': {'position': 3},
};
final earlier = <String, dynamic>{
  ...active,
  'id': 'c',
  'status': 'done',
  'finishedAt': 21000,
};
final refused = <String, dynamic>{
  ...earlier,
  'id': 'd',
  'status': 'refused',
  'problem': 'ai_book_private',
  'book': 'b',
  'finishedAt': 23000,
};
void main() {
  test(
    'preview is excluded from session tally, earlier section sorts by finish',
    () {
      final a = ActivityList([
        active,
        waiting,
        earlier,
        refused,
        {...active, 'origin': 'preview'},
      ], 23000);
      expect(a.spoken, '1 AI task running, 1 waiting');
      expect(a.badge, 2);
      expect(a.summary, contains('one request at a time'));
      expect(a.groups.keys, ['Running', 'Waiting', 'Earlier']);
      expect(a.finished, isFalse);
      expect(a.earlier.first.id, 'd');
      expect(ActivityList([earlier], 20000).visible, isTrue);
      expect(
        ActivityList([
          {...earlier, 'origin': 'preview'},
        ], 0).visible,
        isFalse,
      );
      expect(ActivityJob(waiting).detail(10000), contains('3 ahead'));
      expect(const ActivityJob(active).detail(80000), 'Explain · 1:11');
      expect(ActivityJob(earlier).detail(80000), 'Explain · 12 s');
    },
  );
  test('action depends on task, capability and destination', () {
    final locked = {...active, 'cancellable': false};
    expect(ActivityJob(locked).action(true), isNull);
    expect(const ActivityJob(active).action(true), JobAction.stop);
    expect(ActivityJob(waiting).action(true), JobAction.cancel);
    expect(ActivityJob(refused).action(false), JobAction.open);
    expect(ActivityJob(refused).action(true), JobAction.review);
    expect(ActivityJob(refused).refusal.fix, JobFix.book);
    expect(
      ActivityJob({
        ...refused,
        'problem': 'openrouter_spend_limits_required',
      }).refusal.fix,
      JobFix.consent,
    );
    expect(
      ActivityJob({
        ...refused,
        'problem': 'openrouter_free_consent_required',
      }).refusal.fix,
      JobFix.terms,
    );
    expect(
      ActivityJob({...refused, 'problem': 'unknown'}).action(true),
      JobAction.open,
    );
    expect(
      ActivityJob({
        ...refused,
        'problem': 'unknown',
        'thread': null,
      }).action(true),
      isNull,
    );
  });
  test('display cannot read or change book privacy', () async {
    final store = BookPrivacy(
      fixture(tv: true, intercept: (r) async => fail('shared display request')),
      'r',
      'book',
    );
    await expectLater(store.read(), throwsA(isA<ApiFailure>()));
    await expectLater(
      store.toggle((blocked: false, revision: 0)),
      throwsA(isA<ApiFailure>()),
    );
  });
  for (final result in ['conflict', 'lost', 'mismatch', 'reader']) {
    testWidgets('$result on privacy change never retries the write', (t) async {
      final calls = <String>[];
      final store = BookPrivacy(
        fixture(
          intercept: (r) async {
            calls.add(r.method);
            expect(r.headers['X-WordPerch-Reader'], 'r');
            if (r.method == 'GET') {
              expect(r.url.queryParameters['book'], 'book');
              return ok({'bookPrivate': calls.length > 1, 'bookRevision': 4});
            }
            expect(jsonDecode(r.body), {'revision': 4, 'private': true});
            return switch (result) {
              'reader' => http.Response(
                '{"error":"checkpoint_reader_changed","code":"checkpoint_reader_changed"}',
                409,
              ),
              'conflict' => http.Response(
                '{"error":"intelligence_conflict"}',
                409,
              ),
              'mismatch' => ok({'revision': 4, 'private': false}),
              _ => throw http.ClientException('lost'),
            };
          },
        ),
        'r',
        'book',
      );
      await t.pumpWidget(
        MaterialApp(home: Scaffold(body: BookPrivacySwitch(store))),
      );
      await t.pumpAndSettle();
      await t.tap(find.byType(SwitchListTile));
      await t.pumpAndSettle();
      if (result == 'reader') {
        expect(calls, ['GET', 'PUT']);
        expect(find.byType(SwitchListTile), findsNothing);
      } else {
        expect(calls, ['GET', 'PUT', 'GET']);
        expect(
          t.widget<SwitchListTile>(find.byType(SwitchListTile)).value,
          isTrue,
        );
      }
    });
  }
  for (final d in Display.values) {
    testWidgets('${d.name} activity groups, first focus and stop', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final calls = <String>[];
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          calls.add('${r.method} ${r.url.path}');
          return ok({...active, 'status': 'stopped', 'finishedAt': 20000});
        },
      );
      final feed = TaskFeed(Conversations(api, 'r'));
      addTearDown(feed.dispose);
      feed.state.refresh({
        'a': active,
        'b': waiting,
        'c': earlier,
        'd': refused,
      });
      await t.pumpWidget(
        DisplayScope(
          d.couch,
          child: MaterialApp(
            home: Scaffold(
              body: Builder(
                builder: (c) => TextButton(
                  onPressed: () => showActivity(c, feed),
                  child: const Text('Show'),
                ),
              ),
            ),
          ),
        ),
      );
      await t.tap(find.text('Show'));
      await t.pump();
      await t.pump(const Duration(milliseconds: 550));
      await t.pump();
      expect(find.text('Running'), findsOneWidget);
      expect(find.text('Review'), d.couch ? findsNothing : findsOneWidget);
      expect(
        find.text('Usage, limits and costs'),
        d.couch ? findsNothing : findsOneWidget,
      );
      expect(t.takeException(), isNull);
      final stop = find.text('Stop');
      if (d.couch) expect(Focus.of(t.element(stop)).hasFocus, isTrue);
      await t.ensureVisible(stop);
      await t.pump();
      await t.tap(stop);
      await t.pump();
      await t.pump(const Duration(milliseconds: 400));
      expect(calls, [
        'POST /api/v2/${d.couch ? 'display/' : ''}me/ai/tasks/a/cancel',
      ]);
      expect(find.text('Running'), findsNothing);
      expect(t.takeException(), isNull);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(feed.activity.finished, isFalse);
    });
  }
}
