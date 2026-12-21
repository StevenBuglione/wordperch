import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/new_note.dart';
import 'package:wordperch_playground/data/notes.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';

import 'library_test.dart' show click;
import 'notebook_connected_test.dart' show entry;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  test('Trim the selected paragraph and stop before a split surrogate', () {
    const sample = '  one 🎵\n  \n  two\n\n  ';
    expect(paragraphAt(sample, 1), (start: 2, quote: 'one 🎵'));
    expect(paragraphAt(sample, 20), (
      start: sample.indexOf('two'),
      quote: 'two',
    ));
    expect(paragraphAt(' \n\n', 0), isNull);
    final long = 'a' * 3999;
    expect(paragraphAt('$long🎵more', 0)?.quote, long);
  });

  test(
    'New entry uses just the current verified block and saves absolute UTF-16 offsets',
    () async {
      const prior = 'Earlier 🎵.\n\n',
          block = '  First paragraph.\n\n  Now 🎵.  ';
      Json descriptor(String id, int start, String value) => {
        'href': 'a',
        'id': id,
        'start': start,
        'end': start + value.length,
        'sha256': sha256.convert(utf8.encode(value)).toString(),
        'spineIndex': 0,
      };
      final current = descriptor('c', prior.length, block);
      final at = prior.length + block.indexOf('Now');
      int writes = 0;
      http.Response json(Json v) =>
          http.Response.bytes(utf8.encode(jsonEncode(v)), 200);
      final api = fixture(
        intercept: (r) async {
          final path = r.url.path;
          if (path.endsWith('/manifest')) {
            return json({
              'editionId': 'e',
              'sourceSha256': 'hash',
              'textVersion': '1',
              'blocks': [descriptor('b', 0, prior), current],
            });
          }
          if (path.endsWith('/progress')) {
            expect(r.method, 'GET');
            return json({'href': 'a', 'offset': at + 1, 'revision': 2});
          }
          if (path.contains('/blocks/')) {
            expect(path.endsWith('/c'), isTrue);
            return json({'text': block, 'descriptor': current});
          }
          if (path.endsWith('/notes') && r.method == 'POST') {
            writes++;
            return json({
              ...jsonDecode(r.body) as Json,
              'id': 'new',
              'bookId': 'test',
            });
          }
          return null;
        },
      );
      final point = (await noteStart(api, 'reader', 'test'))!;
      expect(point, (href: 'a', offset: at, quote: 'Now 🎵.', chapter: 1));
      expect(writes, 0);
      final created = await Annotations(api, 'reader').create(
        'test',
        href: point.href,
        text: point.quote,
        start: 0,
        end: point.quote.length,
        sectionBase: point.offset,
        chapter: point.chapter,
        body: 'Listen',
      );
      expect(writes, 1);
      expect(created.start, at);
      expect(created.end, at + 'Now 🎵.'.length);
      expect(created.quote, 'Now 🎵.');
    },
  );
  test(
    'Display sessions never fetch a reader checkpoint for New note',
    () async {
      await expectLater(
        noteStart(fixture(tv: true), 'reader', 'test'),
        throwsA(isA<ApiFailure>()),
      );
    },
  );

  for (final d in Display.values) {
    testWidgets(
      'New note opens through a book, returns without writing on ${d.name}',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        final writes = <String>[];
        await t.pumpWidget(
          ReaderApplication(
            fixture(
              tv: d.couch,
              intercept: (r) async {
                if (r.method != 'GET' &&
                    (r.url.path.endsWith('/notes') ||
                        r.url.path.endsWith('/progress'))) {
                  writes.add(r.url.path);
                }
                return null;
              },
            ),
          ),
        );
        await t.pumpAndSettle();
        await click(t, 'Notebook');
        expect(find.text('Keep a passage'), findsOneWidget);
        if (d.couch) {
          expect(button('New note'), findsNothing);
          await click(t, 'Browse library');
          expect(button('Search'), findsWidgets);
        } else {
          await click(t, 'New note');
          await click(t, 'The Lantern');
          expect(find.widgetWithText(Tab, 'Note'), findsOneWidget);
          expect(find.widgetWithText(Tab, 'Reflection'), findsOneWidget);
          expect(find.widgetWithText(Tab, 'Flashcard'), findsOneWidget);
          expect(find.byTooltip('Note options'), findsNothing);
          await t.tap(find.text('The Lantern · Change book'));
          await t.pumpAndSettle();
          expect(button('The Lantern'), findsWidgets);
        }
        expect(writes, isEmpty);
        await t.pumpWidget(const SizedBox());
      },
    );
  }
  testWidgets('Search, pin and revisit a tag, then practice without grading', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(1440, 900);
    addTearDown(t.view.reset);
    final writes = <String>[];
    await t.pumpWidget(
      ReaderApplication(
        fixture(
          entries: [
            {...entry, 'body': 'A good thought #river'},
            {...entry, 'id': 'm', 'title': 'Second', 'body': 'Something else'},
          ],
          intercept: (r) async {
            if (r.method != 'GET' &&
                (r.url.path.contains('/review') ||
                    r.url.path.endsWith('/notes'))) {
              writes.add(r.url.path);
            }
            return null;
          },
        ),
      ),
    );
    await t.pumpAndSettle();
    await click(t, 'Notebook');
    await click(t, 'Chapter 1 The Lantern');
    await click(t, 'Pin note');
    expect(button('Unpin note'), findsOneWidget);
    await click(t, '#river');
    expect(button('Second The Lantern'), findsNothing);
    await t.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    await t.sendKeyEvent(LogicalKeyboardKey.keyF);
    await t.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    await t.pumpAndSettle();
    expect(
      t.widget<TextField>(find.byType(TextField).first).focusNode?.hasFocus,
      isTrue,
    );
    await click(t, 'Notebook tools');
    await t.tap(find.text('Practice all'));
    await t.pumpAndSettle();
    for (final action in ['Again', 'Got it']) {
      await click(t, 'Reveal passage');
      await click(t, action);
    }
    expect(find.text('Review complete'), findsOneWidget);
    await click(t, 'Done');
    expect(button('Unpin note'), findsOneWidget);
    expect(writes, isEmpty);
  });
  testWidgets(
    'Keep an active preview on rotation and restore the list before leaving',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(834, 1194);
      addTearDown(t.view.reset);
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            entries: [
              entry,
              {
                ...entry,
                'id': 'two',
                'title': 'Second',
                'body': 'Another idea',
              },
            ],
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Notebook');
      await click(t, 'Second The Lantern');
      expect(button('Back to notes'), findsOneWidget);
      expect(button('Home'), findsNothing);
      await click(t, 'Practice');
      await click(t, 'Reveal answer');
      t.view.physicalSize = const Size(1194, 834);
      await t.pumpAndSettle();
      expect(button('Home'), findsOneWidget);
      expect(button('Try again'), findsOneWidget);
      t.view.physicalSize = const Size(834, 1194);
      await t.pumpAndSettle();
      expect(button('Try again'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(button('Second The Lantern'), findsOneWidget);
      expect(button('Home'), findsOneWidget);
      await click(t, 'Home');
      await t.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
      await t.sendKeyEvent(LogicalKeyboardKey.keyF);
      await t.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
      await t.pumpAndSettle();
      expect(
        FocusManager.instance.primaryFocus?.debugLabel,
        isNot('Find notes'),
      );
    },
  );
}
