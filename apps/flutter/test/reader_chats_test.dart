import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/domain/chat_history.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';

import 'display_window.dart';
import 'library_test.dart' show click;
import 'reader_models_test.dart' show ok, models;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

const saved = {
  'id': 'ferry',
  'mode': 'ask',
  'title': 'The crossing',
  'book': 'test',
  'bookTitle': 'The Lantern',
  'createdAt': 1234,
  'updatedAt': 1234,
};
void main() {
  testWidgets(
    'Ask stages a recap without sending, keeps the question on detach and lines up the composer tools',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(390, 844);
      addTearDown(t.view.reset);
      final writes = <String>[];
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            intercept: (request) async {
              if (request.url.path.contains('/ai/') &&
                  request.method != 'GET') {
                writes.add(request.url.path);
              }
              return null;
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Ask');
      expect(find.text('What’s on your mind?'), findsOneWidget);
      final field = find.byType(TextField).last;
      expect(button('Send'), findsNothing);
      expect(
        t.getCenter(find.text('Choose a model')).dy,
        greaterThan(t.getBottomLeft(field).dy),
      );
      expect(
        find.byTooltip('Don’t include The Lantern · up to Chapter 1'),
        findsNothing,
      );
      expect(button('Catch me up'), findsNothing);
      await click(t, 'Choose a book');
      await click(t, 'Catch me up');
      expect(t.getSize(field).height, greaterThan(44));
      expect(
        t.getTopLeft(button('Send')).dy,
        greaterThanOrEqualTo(t.getBottomLeft(field).dy),
      );
      expect(
        t.getCenter(button('Choose a book')).dy,
        t.getCenter(button('Send')).dy,
      );
      final draft = t.widget<TextField>(field).controller!.text;
      expect(draft, contains('recap'));
      await t.tap(
        find.byTooltip('Don’t include The Lantern · up to Chapter 1'),
      );
      await t.pumpAndSettle();
      expect(t.widget<TextField>(field).controller!.text, draft);
      expect(writes, isEmpty);
      await t.pumpWidget(const SizedBox.shrink());
      await t.pump();
    },
  );
  test('Chats keep their ordering, date boundaries and task status', () {
    const day = 86400000;
    final groups = chatGroups([
      {...saved, 'archived': true},
      for (final i in [7, 0, 6, 1, 2]) {...saved, 'updatedAt': (8 - i) * day},
      {...saved, 'pinned': true},
    ], 8 * day + 100);
    expect(groups.keys, [
      'Pinned',
      'Today',
      'Yesterday',
      'This week',
      'Earlier',
    ]);
    expect(groups['This week']!.map((r) => r.updated), [6 * day, 2 * day]);
    expect(groups['Earlier'], hasLength(1));
    final row = groups['Pinned']!.single;
    expect(row.line({'status': 'queued'}, 0), 'Ask · waiting');
    expect(
      row.line({'status': 'running', 'startedAt': 100}, 65400),
      'Ask · writing 1:05',
    );
  });
  for (final d in Display.values) {
    testWidgets(
      'Ask keeps a private draft across book and history changes on ${d.name}',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final writes = <String>[];
        final api = fixture(
          tv: d.couch,
          intercept: (r) async {
            if (r.url.path.contains('/ai/') && r.method != 'GET') {
              writes.add(r.url.path);
            }
            return null;
          },
        );
        await t.pumpWidget(presetWindow(d, ReaderApplication(api)));
        await t.pumpAndSettle();
        await click(t, 'Ask');
        if (!d.couch) {
          await t.enterText(find.byType(TextField).last, 'Which river?');
          await t.pumpAndSettle();
        }
        await click(t, 'Choose a book');
        await click(t, 'The Lantern');
        final label = 'The Lantern · up to ${d.couch ? 'Ch.' : 'Chapter'} 1';
        final scope = find.text(
          d.mobile && !d.short ? 'Up to Chapter 1' : label,
        );
        expect(scope, findsOneWidget);
        await click(t, 'Chats');
        await click(t, 'Close');
        await click(t, 'Library');
        await click(t, 'Ask');
        expect(scope, findsOneWidget);
        await t.tap(find.byTooltip('Don’t include $label'));
        await t.pumpAndSettle();
        expect(scope, findsNothing);
        if (!d.couch) expect(find.text('Which river?'), findsOneWidget);
        expect(writes, isEmpty);
      },
    );

    testWidgets('reopen, review scope and return to Chats on ${d.name}', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final requests = <String>[];
      final writes = <Json>[];
      final catalog = models();
      ((catalog['accounts'] as List)
                      .cast<Map<String, dynamic>>()
                      .first['models']
                  as List)
              .cast<Map<String, dynamic>>()
              .last['free'] =
          false;
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          final p = r.url.path;
          if (!p.contains('/ai/')) return null;
          requests.add(p);
          if (p.endsWith('/tasks')) return http.Response('', 404);
          if (r.method != 'GET') writes.add(jsonDecode(r.body) as Json);
          if (p.endsWith('/threads')) {
            return ok({
              'threads': [saved],
            });
          }
          if (p.endsWith('/models')) return ok(catalog);
          if (p.endsWith('/threads/ferry')) {
            return ok({
              'thread': saved,
              'messages': [
                {
                  'id': 'm',
                  'role': 'reader',
                  'context': [
                    {
                      'kind': 'book',
                      'book': 'test',
                      'upToChapter': 4,
                      'label': 'Chapter 4',
                    },
                  ],
                  'parts': [
                    {'type': 'text', 'text': 'Where is the boat?'},
                  ],
                },
                {
                  'id': 'n',
                  'role': 'assistant',
                  'parts': [
                    {'type': 'text', 'text': 'On the river.'},
                  ],
                },
              ],
            });
          }
          if (p.endsWith('/ferry/messages')) return ok({'thread': saved});
          throw StateError('Unexpected request $p');
        },
      );
      await t.pumpWidget(presetWindow(d, ReaderApplication(api)));
      await t.pumpAndSettle();
      await click(t, 'Ask');
      expect(
        button('Send'),
        d.couch || d.readerChrome ? findsNothing : findsOneWidget,
      );
      await click(t, 'Chats');
      expect(
        button('More for The crossing'),
        d.couch ? findsNothing : findsOneWidget,
      );
      if (d == Display.phone) {
        await click(t, 'More for The crossing');
        await click(t, 'Delete chat');
        await t.tap(find.text('Cancel'));
        await t.pumpAndSettle();
        expect(writes, isEmpty);
      }
      await click(t, 'The crossing, Ask, The Lantern');
      expect(find.text('On the river.'), findsOneWidget);
      final label = 'The Lantern · up to ${d.couch ? 'Ch.' : 'Chapter'} 4';
      final scope = find.text(d.mobile && !d.short ? 'Up to Chapter 4' : label);
      expect(scope, findsOneWidget);
      expect(writes, isEmpty);
      if (d.couch) {
        await click(t, 'Ask a follow-up');
      } else {
        await t.tap(find.byTooltip('Don’t include $label'));
        await t.pumpAndSettle();
        expect(scope, findsNothing);
        await t.enterText(find.byType(TextField).last, '@');
        await t.pumpAndSettle();
        expect(find.text('Model for this chat'), findsOneWidget);
        await t.tap(find.byTooltip('Close').last);
        await t.pumpAndSettle();
        if (d.short) {
          t.view.viewInsets = const FakeViewPadding(bottom: 278);
          await t.pumpAndSettle();
        }
      }
      expect(writes, isEmpty);
      await t.enterText(find.byType(TextField).last, 'Which river?');
      await t.pumpAndSettle();
      await t.testTextInput.receiveAction(TextInputAction.send);
      await t.pumpAndSettle();
      final message = writes.single;
      expect(message['text'], 'Which river?');
      if (d.couch) {
        expect(
          (message['context'] as List)
              .cast<Map<String, dynamic>>()
              .single['upToChapter'],
          4,
        );
        expect(requests.every((p) => p.startsWith('/api/v2/display/')), isTrue);
      } else {
        expect(message['context'], isEmpty);
      }
      t.view.resetViewInsets();
      await t.pumpAndSettle();
      if (d.couch) {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      } else {
        await click(t, 'Back');
      }
      expect(find.text('The crossing'), findsOneWidget);
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
    });
  }
}
