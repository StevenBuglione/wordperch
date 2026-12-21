import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/highlights.dart';
import 'package:wordperch_playground/domain/reader_citation.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/highlights/index.dart';
import 'package:wordperch_playground/reader/highlights/passage.dart';

import 'display_window.dart';
import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;
import 'support/tooltip.dart';

Json entry(String id) => {
  'id': id,
  'bookId': 'test',
  'bookTitle': 'The Lantern',
  'createdAt': 100000,
  'updatedAt': 100000,
  'chapter': 1,
  'href': 'a#2',
  'quote': 'book lies open',
  'note': 'Watch the water #quay',
  'tags': ['quay'],
};
http.Response reply(List<String> ids, {String? next}) => http.Response(
  jsonEncode({
    'total': 2,
    'highlights': ids.map(entry).toList(),
    'next': ?next,
    'tags': ['quay'],
    'books': [
      {'id': 'test', 'title': 'The Lantern', 'count': 2},
      {'id': 'other', 'title': 'The Lake', 'count': 1},
    ],
  }),
  200,
);

void main() {
  test('citation is scoped to an exact book, resource and UTF-16 boundary', () {
    const c = ReaderCitation('b', 'a#2', '🌙', end: 4);
    expect(c.match('b', 'a', 2, 'a 🌙 night'), (start: 2, end: 4));
    expect(c.match('b', 'a', 2, ' 🌙🌙 night'), isNull);
    expect(c.match('b', 'a', 2, 'a dark 🌙 night'), isNull);
    expect(c.match('b', 'a', 3, 'ab 🌙'), isNull);
    expect(c.match('c', 'a', 2, 'a 🌙 night'), isNull);
    expect(c.match('b', 'c', 2, 'a 🌙 night'), isNull);
    expect(
      const ReaderCitation('b', 'a#2', '🌙', end: 3).match('b', 'a', 2, 'a 🌙'),
      isNull,
    );
    expect(
      const ReaderCitation('b', 'a#0', '\udc00').match('b', 'a', 0, '\udc00'),
      isNull,
    );
  });
  test('tags become links once, leaving embedded hashes in place', () {
    expect(
      withoutTags('Here #tide  #dawn\n\n\n#海     water &#123 a#b'),
      'Here\n\nwater &#123 a#b',
    );
  });
  testWidgets('a stale pagination result cannot replace a filtered response', (
    t,
  ) async {
    final stale = Completer<http.Response>();
    final requests = <Map<String, String>>[];
    final api = fixture(
      intercept: (r) async {
        requests.add(r.url.queryParameters);
        if (r.url.queryParameters.containsKey('cursor')) return stale.future;
        if (r.url.queryParameters.containsKey('q')) return reply(['latest']);
        return reply(['a'], next: 'start');
      },
    );
    final index = HighlightIndex(Highlights(api), epoch: 1000000);
    addTearDown(index.dispose);
    index.reset();
    await t.pump();
    final old = index.more();
    await t.pump();
    index.period = HighlightWhen.week;
    index.book = 'test';
    index.tag = 'quay';
    index.search('boat');
    index.search(' boatman ');
    await t.pump(const Duration(milliseconds: 249));
    expect(requests.length, 2);
    await t.pump(const Duration(milliseconds: 1));
    expect(requests.last, {
      'q': 'boatman',
      'book': 'test',
      'tag': 'quay',
      'from': '395200',
    });
    stale.complete(reply(['a', 'b']));
    await old;
    expect(index.rows.single['id'], 'latest');
    expect(index.next, isNull);
  });
  testWidgets('preserve distinct passages through overlapping pages', (
    t,
  ) async {
    final api = fixture(
      intercept: (r) async => r.url.queryParameters['cursor'] == null
          ? reply(['a'], next: 'x')
          : reply(['a', 'b']),
    );
    final index = HighlightIndex(Highlights(api));
    addTearDown(index.dispose);
    index.reset();
    await t.pump();
    await index.more();
    expect(index.rows.map((r) => r['id']), ['a', 'b']);
  });
  testWidgets('TV remote moves from Notebook into the first highlight', (
    t,
  ) async {
    t.view.devicePixelRatio = 2;
    t.view.physicalSize = const Size(1920, 1080);
    addTearDown(t.view.reset);
    final api = fixture(
      tv: true,
      intercept: (r) async =>
          r.url.path.endsWith('/highlights') ? reply(['a']) : null,
    );
    await t.pumpWidget(ReaderApplication(api));
    await t.pumpAndSettle();
    Future<void> press(LogicalKeyboardKey key) async {
      await t.sendKeyEvent(key);
      await t.pumpAndSettle();
    }

    for (var i = 0; i < 3; i++) {
      await press(LogicalKeyboardKey.arrowRight);
    }
    await press(LogicalKeyboardKey.select);
    expect(button('Highlights'), findsOneWidget);
    await press(LogicalKeyboardKey.arrowDown);
    await press(LogicalKeyboardKey.select);
    expect(find.text('book lies open'), findsOneWidget);
    await press(LogicalKeyboardKey.select);
    expect(find.text('Select for controls'), findsOneWidget);
    await t.pumpWidget(const SizedBox.shrink());
    await t.pumpAndSettle();
  });
  for (final d in Display.values) {
    testWidgets('Notebook to Highlights and back on ${d.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final requests = <Uri>[];
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          if (r.url.path.endsWith('/progress') && r.method == 'PUT') {
            final target = jsonDecode(r.body) as Json;
            final saved = {
              'href': target['href'],
              'offset': target['offset'],
              'revision': 1,
            };
            expectSync(saved['href'], 'a');
            expectSync(saved['offset'], 2);
            return http.Response(
              jsonEncode(
                d.couch ? {'saved': true, 'checkpoint': saved} : saved,
              ),
              200,
            );
          }
          if (r.url.path.endsWith('/highlights')) {
            requests.add(r.url);
            return reply(['a', 'b']);
          }
          return null;
        },
      );
      await t.pumpWidget(presetWindow(d, ReaderApplication(api)));
      await t.pumpAndSettle();
      await click(t, 'Notebook');
      if (d.readerChrome) {
        await click(t, 'Highlights');
      } else {
        await t.tap(find.text('Highlights'));
      }
      await t.pumpAndSettle();
      expect(
        requests.single.path,
        d.couch ? '/api/v2/display/highlights' : '/api/v2/highlights',
      );
      expect(
        materialTooltip('Export highlights'),
        d.couch ? findsNothing : findsOneWidget,
      );
      await t.ensureVisible(find.text('Any time'));
      await t.pumpAndSettle();
      await t.tap(find.text('Any time'));
      await t.pumpAndSettle();
      await t.ensureVisible(find.text('Past week'));
      await t.pumpAndSettle();
      await t.tap(find.text('Past week'));
      await t.pumpAndSettle();
      expect(requests.last.queryParameters.containsKey('from'), true);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(requests.last.queryParameters, isEmpty);
      final row = find.text('book lies open').first;
      await t.ensureVisible(row);
      await t.pumpAndSettle();
      await t.tap(row);
      await t.pumpAndSettle();
      expect(
        d.couch ? find.text('Select for controls') : button('Close book'),
        findsOneWidget,
      );
      if (d.couch) {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      } else {
        await click(t, 'Close book');
      }
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(materialTooltip('Notebook tools'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
    });
  }
}
