import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/reader_automations.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/connections/activity.dart';
import 'package:wordperch_playground/reader/connections/automations.dart';

import 'reader_ui_test.dart' show fixture;

void main() {
  test('relative times use seconds, and tolerate clock skew', () {
    expect(
      [
        for (final t in [-10, 59, 60, 3599, 3600, 86400, 172800])
          ago(210000 - t, now: 210000),
      ],
      [
        'just now',
        'just now',
        '1 min ago',
        '59 min ago',
        '1 h ago',
        'yesterday',
        '2 days ago',
      ],
    );
  });
  test('a display cannot list, create or test automations', () async {
    final store = ReaderAutomations(
      fixture(tv: true, intercept: (r) async => fail('must not send')),
    );
    await expectLater(store.load(), throwsUnsupportedError);
    await expectLater(
      store.create({'target': 'hook'}, 'test', ['note.created'], ''),
      throwsUnsupportedError,
    );
    await expectLater(store.test('test'), throwsUnsupportedError);
  });
  for (final d in Display.values.where((d) => !d.couch)) {
    testWidgets(
      '${d.name} target-specific events, secret handling, retries and receipts',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final posts = <Json>[];
        var retries = 0;
        final store = ReaderAutomations(
          fixture(
            intercept: (r) async {
              http.Response reply(Json data) =>
                  http.Response(jsonEncode(data), 200);
              if (r.url.path.endsWith('/deliveries')) {
                return reply({
                  'deliveries': [
                    for (var i = 0; i < 12; i++)
                      {
                        'kind': 'note.created',
                        'state': 'delivered',
                        'happenedAt': 1,
                        'detail': 'Receipt $i',
                      },
                  ],
                });
              }
              if (r.url.path.endsWith('/retry')) {
                retries++;
                return reply({});
              }
              if (r.method == 'POST') {
                final body = jsonDecode(r.body) as Json;
                posts.add(body);
                return reply({
                  if (body['target'] == 'webhook') 'secret': 'Only once',
                });
              }
              return reply({
                'targets': [
                  {
                    'target': 'markdown',
                    'label': 'Markdown folder',
                    'available': false,
                    'events': ['note.created'],
                    'reason': 'No server folder',
                  },
                  {
                    'target': 'readwise',
                    'label': 'Readwise',
                    'events': ['highlight.created', 'note.created'],
                  },
                  {
                    'target': 'webhook',
                    'label': 'Signed webhook',
                    'events': ['note.created', 'book.finished'],
                  },
                  {
                    'target': 'hook',
                    'label': 'Journal',
                    'events': ['book.added'],
                    'plugin': 'index',
                    'hook': 'added',
                  },
                ],
                'automations': [
                  {
                    'id': 'id1',
                    'target': 'markdown',
                    'label': 'Research',
                    'events': ['note.created'],
                    'last': {
                      'at': 12,
                      'state': 'failed',
                      'detail': 'Folder unavailable',
                    },
                  },
                ],
              });
            },
          ),
        );
        await t.pumpWidget(MaterialApp(home: Automations(store)));
        await t.pumpAndSettle();
        Future<void> tap(String text) async {
          await t.pumpAndSettle();
          final target = find.text(text).first;
          await t.ensureVisible(target);
          await t.pumpAndSettle();
          await t.tap(target);
          await t.pumpAndSettle();
        }

        expect(find.text('No server folder'), findsOneWidget);
        await tap('Readwise');
        expect(
          t.widget<TextField>(find.byType(TextField).last).obscureText,
          isTrue,
        );
        await t.enterText(find.byType(TextField).last, 'synthetic');
        await tap('Signed webhook');
        expect(
          t.widget<TextField>(find.byType(TextField).last).controller!.text,
          isEmpty,
        );
        await t.enterText(
          find.byType(TextField).last,
          'https://example.invalid/notes',
        );
        await tap('Notes');
        await tap('Add automation');
        expect(posts.single, {
          'target': 'webhook',
          'label': 'Signed webhook',
          'url': 'https://example.invalid/notes',
          'events': ['note.created'],
        });
        expect(find.text('Only once'), findsOneWidget);
        await tap('Done');
        expect(find.text('Only once'), findsNothing);
        await tap('Journal');
        expect(find.byType(TextField), findsOneWidget);
        await tap('Add automation');
        expect(posts.last, {
          'target': 'hook',
          'label': 'Journal',
          'events': ['book.added'],
          'plugin': 'index',
          'hook': 'added',
        });
        await tap('Try failed sends again');
        expect(retries, 1);
        await tap('Recent sends');
        expect(find.textContaining('Receipt 9'), findsOneWidget);
        expect(find.textContaining('Receipt 10'), findsNothing);
        await tap('Recent sends');
        expect(find.textContaining('Receipt 0'), findsNothing);
        expect(t.takeException(), isNull);
      },
    );
  }
}
