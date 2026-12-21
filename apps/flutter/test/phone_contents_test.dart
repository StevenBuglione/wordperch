import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/page_body.dart';
import 'package:wordperch_playground/reader/reading_index.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

Future<ReadingSession> openIndex(
  WidgetTester t,
  Display d, {
  bool bookmarks = false,
}) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  t.view.padding = FakeViewPadding(
    top: d.top,
    bottom: d.bottom,
    left: d.side,
    right: d.side,
  );
  addTearDown(t.view.reset);
  final content = 'The ferryman waited on the jetty. ' * 15;
  final blocks = [
    for (var i = 0; i < 122; i++)
      {
        'href': i == 0 ? 'a' : 'c$i',
        'id': 'block$i',
        'spineIndex': i,
        'start': 0,
        'end': content.length,
        'sha256': sha256.convert(utf8.encode(content)).toString(),
      },
  ];
  http.Response send(Object payload) => http.Response(
    jsonEncode(payload),
    200,
    headers: {'content-type': 'application/json'},
  );
  final api = fixture(
    intercept: (request) async {
      final path = request.url.path;
      if (path.endsWith('/manifest')) {
        return send({
          'editionId': 'e',
          'sourceSha256': 'hash',
          'textVersion': '1',
          'blocks': blocks,
        });
      }
      if (path.contains('/blocks/')) {
        return send({
          'descriptor': blocks[int.parse(path.split('block').last)],
          'text': content,
        });
      }
      if (path.endsWith('/bookmarks') && bookmarks) {
        return send({
          'bookmarks': [
            for (final entry in [
              ('c85', 32, 'Second excerpt'),
              ('old', 0, 'From an earlier copy'),
              ('c85', 15, 'First excerpt'),
            ])
              {
                'id': entry.$3,
                'bookId': 'test',
                'href': entry.$1,
                'offset': entry.$2,
                'excerpt': entry.$3,
                'createdAt': 1,
              },
          ],
        });
      }
      return null;
    },
  );
  await t.pumpWidget(ReaderApplication(api));
  await t.pumpAndSettle();
  await click(t, 'Continue reading');
  final reader = t.widget<PageBody>(find.byType(PageBody)).reader;
  await reader.load(82, 0);
  reader.sections = [
    {
      'href': 'c82',
      'index': 82,
      'chapter': 83,
      'title': 'The crossing',
      'minutes': 42,
    },
    {
      'href': 'c83',
      'index': 83,
      'chapter': 84,
      'title': 'A title that is much too long to fit here',
      'minutes': 210,
    },
  ];
  reader.completed.add('c83');
  await t.pumpAndSettle();
  if (button('Contents').evaluate().isEmpty) await click(t, 'Reading mode');
  await click(t, 'Contents');
  return reader;
}

void main() {
  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets(
      '${d.name} opens near the current chapter and restores the list',
      (t) async {
        final r = await openIndex(t, d);
        final current = find.text('The crossing');
        expect(current.hitTestable(), findsOneWidget);
        expect(find.text('Chapter 1'), findsNothing);
        final top = t.getTopLeft(current).dy;
        await t.dragFrom(t.getCenter(current), const Offset(0, -44));
        await t.pumpAndSettle();
        final moved = t.getTopLeft(current).dy;
        expect(moved, lessThan(top));
        await click(t, 'Bookmarks');
        expect(find.textContaining('Mark a place'), findsOneWidget);
        expect(r.section, 82);
        await click(t, 'Chapters');
        expect(t.getTopLeft(current).dy, closeTo(moved, 1));
        await t.tap(find.textContaining('A title that'));
        await t.pumpAndSettle();
        expect(find.byType(ReadingIndex), findsNothing);
        expect(r.href, 'c83');
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
  testWidgets('earlier editions stay disabled and marks retain their offset', (
    t,
  ) async {
    final r = await openIndex(t, Display.phone, bookmarks: true);
    await click(t, 'Bookmarks');
    await t.tap(find.text('From an earlier copy'));
    await t.pumpAndSettle();
    expect(r.section, 82);
    final first = find.text('First excerpt');
    expect(
      t.getTopLeft(first).dy,
      lessThan(t.getTopLeft(find.text('Second excerpt')).dy),
    );
    await t.tap(first);
    await t.pumpAndSettle();
    expect((r.href, r.offset), ('c85', 15));
    await t.pumpWidget(const SizedBox.shrink());
  });
  testWidgets(
    'a short index expands and collapses from the list without a jump',
    (t) async {
      final d = Display.phone;
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture()));
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      if (button('Contents').evaluate().isEmpty) await click(t, 'Reading mode');
      await click(t, 'Contents');
      final tabs = button('Chapters');
      final start = t.getTopLeft(tabs).dy;
      final list = find.descendant(
        of: find.byType(ReadingIndex),
        matching: find.byType(CustomScrollView),
      );
      await t.fling(list, const Offset(0, -285), 1000);
      await t.pumpAndSettle();
      expect(t.getTopLeft(tabs).dy, lessThan(start - 120));
      await t.drag(list, const Offset(0, 310));
      await t.pumpAndSettle();
      expect(t.getTopLeft(tabs).dy, closeTo(start, 1));
      await t.fling(list, const Offset(0, 420), 1350);
      await t.pumpAndSettle();
      expect(find.byType(ReadingIndex), findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
  for (final d in [Display.small, Display.landscape]) {
    testWidgets('${d.name} contents stay reachable at large type', (t) async {
      t.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
      final r = await openIndex(t, d);
      await click(t, 'Bookmarks');
      await click(t, 'Chapters');
      await t.flingFrom(
        t.getTopLeft(find.byType(ReadingIndex)) + Offset(d.w / 2, 15),
        const Offset(0, 470),
        1600,
      );
      await t.pumpAndSettle();
      expect(find.byType(ReadingIndex), findsNothing);
      expect(r.section, 82);
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
}
