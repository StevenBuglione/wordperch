import 'dart:async';
import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/focus/speed.dart';
import 'package:wordperch_playground/reader/focus/word.dart';
import 'package:wordperch_playground/reader/page_body.dart';

import 'library_test.dart' show click;
import 'review_test.dart' show button;

Api fixture({
  Future<http.Response?> Function(http.Request)? intercept,
  String? layout,
  String? chapterText,
  bool ask = true,
  bool tv = false,
  List<Json> entries = const [],
}) {
  final preferences = {'notify.quiet': '22-7', 'ask.keepDays': '90'};
  var seen = false;
  final book = {
    'title': 'The Lantern',
    'id': 'test',
    'sectionHref': 'a',
    'library': 'Stories',
    'chapter': 1,
    'chapters': 1,
    'progressPercent': 25,
    'coverPath': 'books/test/cover',
  };
  const group = {'id': 12, 'name': 'The Lantern Cycle', 'books': 3};
  const writer = {'id': '003', 'name': 'Arden Vale', 'books': 65};
  final marks = <String, dynamic>{};
  final copy = {
    'layout': ?layout,
    'title': 'The Lantern',
    'editionId': 'e',
    'sourceSha256': 'hash',
    'textVersion': '1',
  };
  final text = chapterText ?? 'A book lies open by the river. ' * 75;
  final block = {
    'id': 'b',
    'href': 'a',
    'spineIndex': 0,
    'start': 0,
    'end': text.length,
    'sha256': sha256.convert(utf8.encode(text)).toString(),
  };
  final pages = [
    for (var i = 0; i < 4; i++)
      {
        'href': layout == 'pdf' ? 'a' : 'abcd'[i],
        'offset': layout == 'pdf' ? i * 100 : 0,
        'width': 480,
        'height': 720,
      },
  ];
  final extra = layout == null || layout == 'pdf'
      ? <Json>[]
      : [
          for (var i = 1; i < 4; i++)
            {...block, 'id': 'b$i', 'href': 'abcd'[i], 'spineIndex': i},
        ];
  return Api(
    Uri.parse('https://example.test'),
    isDisplay: tv,
    client: MockClient((r) async {
      final reply = await intercept?.call(r);
      if (reply != null) return reply;
      final path = r.url.path
          .substring('/api/v2/'.length)
          .replaceFirst(RegExp('^display/'), '');
      if (path == 'me/ai/tasks') return http.Response('', 404);
      if (path.endsWith('cover') || path.startsWith('covers/')) {
        return http.Response('', 404);
      }
      if (path.endsWith('progress')) return http.Response('', 204);
      if (path == 'me/preferences' && r.method == 'PUT') {
        final values = ((jsonDecode(r.body) as Map)['values'] as Json)
            .cast<String, String>();
        expect(values.length, 1);
        preferences.addAll(values);
      }
      if (path == 'me/inbox/seen') seen = true;
      if (path == 'me/books/test/marks' && r.method == 'PUT') {
        marks.addAll(jsonDecode(r.body) as Json);
      }
      if (path.startsWith('editions/e/pages/')) {
        if (path.endsWith('/words')) {
          return http.Response(
            jsonEncode({'href': 'a', 'words': <Json>[]}),
            200,
          );
        }
        return http.Response.bytes(
          base64Decode(
            'iVBORw0KGgoAAAANSUhEUgAAAAIAAAADCAIAAAA2iEnWAAAAFUlEQVQI12P8//8/AwMDEwMDA4ICADkbAwPRhX8nAAAAAElFTkSuQmCC',
          ),
          200,
        );
      }
      final data = switch (path) {
        'editions/e/pages' => {
          'pages': pages,
          'widths': [480, 720, 1080],
          'comic': layout == 'comic',
          'text': layout == 'pdf',
          'series': 'Sky Harbor',
        },
        'me/lists' => {'lists': <Json>[]},
        'me/shelves' => {'mine': <Json>[], 'shared': <Json>[]},
        'books/test/next-issue' => {'book': null, 'skipped': <int>[]},
        'me/books/test/marks' => marks,
        'search' => {
          'query': r.url.queryParameters['query'],
          'authors': [writer],
          'series': [group],
          'people': [
            {
              'bookId': 'test',
              'name': 'Mara',
              'kind': 'person',
              'mentions': 1,
              'firstChapter': 1,
              'bookTitle': 'The Lantern',
            },
          ],
        },
        'authors' => {
          'authors': [writer],
        },
        'series' => {
          'series': [group],
        },
        'authors/003' => {
          ...writer,
          'books': [
            for (var i = 1; i <= 65; i++)
              {
                ...book,
                'id': 'a$i',
                'title': 'Volume $i',
                'seriesId': 12,
                'series': 'The Lantern Cycle',
              },
          ],
        },
        'series/12' => {
          ...group,
          'missing': [2],
          'read': 1,
          'next': 'test',
          'author': 'Arden Vale',
          'authorId': '003',
          'books': [
            {
              ...book,
              'title': 'Origins',
              'id': 'first',
              'number': 1,
              'status': 'finished',
            },
            {...book, 'number': 3, 'status': 'reading'},
          ],
        },
        'me/stats' => {
          'today': 20220,
          'zone': 'UTC',
          'minutesToday': 18,
          'week': {'minutes': 60},
          'streak': {'days': 5},
          'books': [
            {'bookId': 'test', 'title': 'The Lantern', 'minutes': 18},
          ],
        },
        'me/inbox' => {
          'unread': seen ? 0 : 1,
          'items': [
            {
              'id': 'x',
              'kind': 'admin',
              'at': 1,
              'title': 'Your reply',
              'body': 'A future spoiler',
              'waitsFor': 5,
              'unread': !seen,
            },
          ],
        },
        'me/inbox/seen' => <String, dynamic>{},
        'me/preferences' => {'values': preferences},
        'me/data' => {'notes': 2, 'highlights': 3, 'books': 1, 'asks': 0},
        'me/ai/threads' => {'threads': <Json>[]},
        'me/voice' => {'available': false, 'account': 'ChatGPT'},
        'me/ai/models' => {'accounts': <Json>[]},
        'me/ai-log' => {'entries': <Json>[]},
        'me/libraries' => {
          'libraries': [
            {
              'id': 'test',
              'name': 'Stories',
              'credential': 'library/test',
              'state': 'not_linked',
            },
          ],
        },
        'me' || 'display' => {
          'id': 'u',
          'name': 'Reader',
          'role': 'reader',
          'permissions': {'intelligence': ask},
        },
        'devices' => <Json>[],
        'now' => {'commands': <Json>[]},
        'home' => {
          'readerName': 'Reader',
          'notes': <Json>[],
          'canRead': true,
          'reading': <Json>[],
          'books': [book],
          'featured': book,
        },
        'books' => {
          'books': [book],
          'libraries': ['Stories'],
        },
        'books/test/detail' => {
          'book': book,
          'about': {
            'writers': ['Arden Vale'],
          },
          'series': {
            ...group,
            'books': [book],
          },
          'canRead': true,
          'sections': [
            {'href': 'a', 'chapter': 1, 'index': 0},
          ],
        },
        'books/test/prepare' => copy,
        'books/test/open' => {
          ...copy,
          'title': 'The Lantern',
          'href': 'a',
          'sections': [
            {'href': 'a', 'length': text.length},
            ...extra,
          ],
          'text': text,
          'sha256': block['sha256'],
        },
        'editions/e/markup' => {
          'href': r.url.queryParameters['href'],
          'marks': <Json>[],
        },
        'editions/e/manifest' => {
          ...copy,
          'blocks': [block, ...extra],
        },
        'editions/e/blocks/b' => {'text': text, 'descriptor': block},
        'editions/e/blocks/b1' => {'text': text, 'descriptor': extra.first},
        'editions/e/read-ranges/writer' => {
          'epoch': 'sample',
          'offset': (jsonDecode(r.body) as Map)['offset'],
          'expiresAt': 1,
        },
        'editions/e/read-ranges/writer/sample' => <Json>[],
        'editions/e/read-ranges' => {
          ...jsonDecode(r.body) as Json,
          'expiresAt': 1,
        },
        'editions/e/chapters/complete' => {
          'chapters': [
            {...jsonDecode(r.body) as Json, 'at': 1},
          ],
        },

        'release' => {'version': '0.1.0', 'build': 202},
        'notebook' => {'notes': entries},
        'books/test/bookmarks' => {'bookmarks': <Json>[]},
        'books/test/study' => {'mode': 'progress'},
        'books/test/xray' => {'scope': 'book', 'entries': <Json>[]},
        'books/test/notes' => {'notes': entries},
        'notes/n/revisions' => {
          'revisions': [...entries],
        },
        'notes/suggestions' => {'suggestions': <Json>[]},
        'note-drafts' => {'drafts': <Json>[]},
        _ => throw StateError('Unexpected $path'),
      };
      return http.Response.bytes(utf8.encode(jsonEncode(data)), 200);
    }),
  );
}

void main() {
  testWidgets('late annotations leave a selected word actionable', (t) async {
    final loaded = Completer<void>();
    final api = fixture(
      intercept: (request) async {
        if (request.url.path.endsWith('/markup')) await loaded.future;
        return null;
      },
    );
    await t.pumpWidget(ReaderApplication(api));
    await t.pumpAndSettle();
    await click(t, 'Continue reading');
    final page = t.widget<SelectableText>(find.byType(SelectableText).first);
    page.onSelectionChanged!(
      const TextSelection(baseOffset: 2, extentOffset: 6),
      SelectionChangedCause.doubleTap,
    );
    await t.pump();
    expect(button('Look up'), findsOneWidget);
    loaded.complete();
    await t.pumpAndSettle();
    expect(button('Look up'), findsOneWidget);
    await t.sendKeyEvent(LogicalKeyboardKey.pageDown);
    await t.pumpAndSettle();
    expect(button('Look up'), findsNothing);
    await t.pumpWidget(const SizedBox.shrink());
    await t.pump();
  });
  for (final density in [1.0, 2.0]) {
    testWidgets('TV remote reads at density $density', (t) async {
      t.view.devicePixelRatio = density;
      t.view.physicalSize = const Size(1920, 1080);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: true)));
      await t.pumpAndSettle();
      Future<void> press(LogicalKeyboardKey key) async {
        await t.sendKeyEvent(key);
        await t.pumpAndSettle();
      }

      expect(button('Continue reading'), findsOneWidget);
      await press(LogicalKeyboardKey.arrowDown);
      await press(LogicalKeyboardKey.select);
      expect(find.text('Select for controls'), findsOneWidget);
      final reader = t.widget<PageBody>(find.byType(PageBody)).reader;
      expect(reader.offset, 0);
      await press(LogicalKeyboardKey.arrowRight);
      expect(reader.offset, greaterThan(0));
      await press(LogicalKeyboardKey.arrowLeft);
      expect(reader.offset, 0);
      await t.pumpWidget(const SizedBox.shrink());
    });
  }

  for (final display in Display.values) {
    testWidgets('connected reader ${display.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(display.w, display.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture()));
      await t.pumpAndSettle();
      await click(t, 'Library');
      await click(t, 'The Lantern');
      await click(t, display.w < 900 ? 'Resume' : 'Continue reading');
      expect(button('Reading mode'), findsOneWidget);
      expect(button('Play'), findsNothing);
      await click(t, 'Display');
      await t.tap(find.byTooltip('Sepia'));
      await t.pumpAndSettle();
      await click(t, 'Close');
      expect(
        t
            .widget<SelectableText>(find.byType(SelectableText).first)
            .style!
            .color,
        const Color(0xff4b3a2a),
      );
      if (button('Contents').evaluate().isEmpty) await click(t, 'Reading mode');
      await click(t, 'Contents');
      await t.tap(find.text('Bookmarks'));
      await t.pumpAndSettle();
      expect(find.textContaining('Mark a place'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      await click(t, 'Reading mode');
      await t.tap(find.text('Focus'));
      await t.pumpAndSettle();
      expect(t.getCenter(button('Play')).dx, closeTo(display.w / 2, 1));
      final stage = find.byType(FocusWord);
      final anchor = t.getCenter(stage);
      expect(button('Back a sentence'), findsOneWidget);
      expect(button('Ahead a sentence'), findsOneWidget);
      expect(find.text('350 wpm'), findsOneWidget);
      await t.tap(find.byType(FocusSpeed));
      await t.pumpAndSettle();
      expect(find.text('400 wpm'), findsOneWidget);
      await t.tap(button('Play'));
      await t.pump();
      expect(t.getCenter(stage), anchor);
      expect(button('Close book').hitTestable(), findsNothing);
      await t.tapAt(anchor);
      await t.pumpAndSettle();
      expect(t.getCenter(stage), anchor);
      expect(button('Play').hitTestable(), findsOneWidget);
      await click(t, 'Close book');
      await click(t, 'Back');
      await click(t, 'Ask');
      expect(button('Send'), findsOneWidget);
      await click(t, 'Chats');
      expect(find.text('No chats yet'), findsOneWidget);
      await click(t, 'New chat');
      expect(button('Send'), findsOneWidget);
      await click(t, 'Back');
      await click(t, 'Close');
      await click(t, 'Notebook');
      expect(find.text('Keep a passage'), findsOneWidget);
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }
  testWidgets('restricted reader has no Chats destination', (t) async {
    await t.pumpWidget(ReaderApplication(fixture(ask: false)));
    await t.pumpAndSettle();
    expect(button('Home'), findsOneWidget);
    expect(button('Chats'), findsNothing);
  });
}
