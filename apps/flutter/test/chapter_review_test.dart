import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/access.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/catalog.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/components.dart';
import 'package:wordperch_playground/reader/debrief.dart';
import 'package:wordperch_playground/reader/finished_book.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/reading_session.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

const book = {
  'id': 'test',
  'title': 'The Lantern',
  'library': 'Stories',
  'words': 251,
  'chapter': 1,
};
const moment = {
  'title': 'First light',
  'kind': 'first',
  'quote': 'A book…',
  'href': 'a',
  'start': 0,
  'end': 6,
};
http.Response response(Json data) => http.Response.bytes(
  utf8.encode(jsonEncode(data)),
  200,
  headers: {'content-type': 'application/json; charset=utf-8'},
);

void main() {
  for (final tv in [false, true]) {
    testWidgets('seeking does not establish chapter completion, display=$tv', (
      t,
    ) async {
      final attempts = <Json>[];
      final api = fixture(
        tv: tv,
        intercept: (r) async {
          if (r.url.path.endsWith('/chapters/complete')) {
            expect(r.url.path.contains('/display/'), tv);
            attempts.add(jsonDecode(r.body) as Json);
            if (attempts.length == 1) {
              return http.Response('{"code":"chapter_not_read"}', 409);
            }
            return response({
              'chapters': [
                {'href': 'a', 'at': 1, 'mode': tv ? 'tv' : 'page'},
              ],
            });
          }
          return null;
        },
      );
      final reading = await ReadingSession.open(
        api,
        'u',
        'test',
        'a#3',
        book: CatalogBook.fromJson(book),
      );
      await t.pump();
      expect(reading.offset, 3);
      reading.seek(reading.text.length);
      expect(attempts, isEmpty);
      await reading.complete('focus', automatic: true);
      expect(attempts.single, {'href': 'a', 'mode': tv ? 'tv' : 'focus'});
      expect(reading.completed, isEmpty);
      await reading.complete('page');
      expect(reading.completed, {'a'});
      await reading.complete('page');
      expect(attempts.length, 2);
      reading.dispose();
      await t.pump();
    });
  }
  testWidgets('the last page reaches Look back without completing the book', (
    t,
  ) async {
    final writes = <String>[];
    final api = fixture(
      intercept: (r) async {
        final path = r.url.path;
        if (path.endsWith('/debrief')) return response({'chapter': 1});
        if (path.endsWith('/marks') || path.endsWith('/complete')) {
          writes.add(path);
        }
        return null;
      },
    );
    await t.pumpWidget(ReaderApplication(api));
    await t.pumpAndSettle();
    await click(t, 'Continue reading');
    for (var i = 0; i < 50 && button('Look back').evaluate().isEmpty; i++) {
      await t.sendKeyEvent(LogicalKeyboardKey.pageDown);
      await t.pumpAndSettle();
    }
    await click(t, 'Look back');
    await click(t, 'Keep reading');
    expect(button('Complete chapter'), findsOneWidget);
    expect(writes, isEmpty);
    await t.pumpWidget(const SizedBox.shrink());
    await t.pumpAndSettle();
  });

  for (final d in Display.values) {
    testWidgets('chapter summary, passage and finished page on ${d.name}', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final writes = <Json>[];
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          final path = r.url.path;
          if (r.method != 'GET') writes.add(jsonDecode(r.body) as Json);
          if (path.endsWith('/debrief')) {
            expect(path.contains('/display/'), d.couch);
            expect(r.url.queryParameters['chapter'], '1');
            return response({
              'chapter': 1,
              'moments': [moment],
              'met': ['Mara'],
            });
          }
          if (path.endsWith('/notes') && r.method == 'POST') {
            expect(path.contains('/display/'), d.couch);
            return response({...writes.last, 'bookId': 'test'});
          }
          if (path.endsWith('/detail')) {
            return response({
              'book': book,
              'sections': [
                {'chapter': 1, 'notes': 2},
              ],
              'notes': [
                {
                  'kind': 'note',
                  'quote': 'Here',
                  'body': 'Look again',
                  'createdAt': 2,
                },
                {'kind': 'study', 'body': 'unrelated', 'createdAt': 4},
              ],
              'series': {
                'name': 'Morning',
                'books': [
                  book,
                  {...book, 'id': '2', 'status': 'finished'},
                  {...book, 'id': '3', 'title': 'Dawn'},
                ],
              },
            });
          }
          return null;
        },
      );
      final session = LibrarySession(
        Access(api, browser: false),
        (await Access(api, browser: false).restore())!,
      );
      addTearDown(session.dispose);
      (String, int)? target;
      Future<void> show(Widget screen) async {
        await t.pumpWidget(
          MaterialApp(
            key: UniqueKey(),
            home: DisplayScope(d.couch, child: screen),
          ),
        );
        await t.pumpAndSettle();
      }

      await show(
        Debrief(
          session,
          CatalogBook.fromJson(book),
          1,
          (h, o) => target = (h, o),
        ),
      );
      expect(button('Quiz'), findsOneWidget);
      expect(button('Recap'), findsOneWidget);
      if (!d.couch) {
        expect(button('Keep reading').hitTestable(), findsOneWidget);
      }
      expect(writes, isEmpty);
      await click(t, 'Save');
      expect(find.text('Saved'), findsOneWidget);
      expect(writes.single['quote'], 'A book');
      expect(writes.single['chapter'], 1);
      await click(t, 'Read it');
      expect(target, ('a', 0));
      writes.clear();
      await show(FinishedBook(session, 'test'));
      expect(writes, isEmpty);
      expect(find.text('unrelated'), findsNothing);
      if (!d.short) expect(find.text('Look again'), findsOneWidget);
      expect(
        button(d.short ? 'Start next book' : 'Start Dawn'),
        findsOneWidget,
      );
      final loved = find.text('Loved it');
      await t.ensureVisible(loved);
      await t.pumpAndSettle();
      await t.tap(loved);
      await t.pumpAndSettle();
      expect(writes.single, {'rating': 'loved'});
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }
  testWidgets(
    'restricted chapter review keeps the source without Ask, recap or quiz',
    (t) async {
      final api = fixture(
        ask: false,
        intercept: (r) async => r.url.path.endsWith('/debrief')
            ? response({
                'chapter': 1,
                'moments': [moment],
              })
            : null,
      );
      final session = LibrarySession(
        Access(api, browser: false),
        (await Access(api, browser: false).restore())!,
      );
      addTearDown(session.dispose);
      await t.pumpWidget(
        MaterialApp(
          home: Debrief(session, CatalogBook.fromJson(book), 1, (_, _) {}),
        ),
      );
      await t.pumpAndSettle();
      for (final label in ['Ask', 'Quiz', 'Recap']) {
        expect(button(label), findsNothing);
      }
      expect(button('Save'), findsOneWidget);
      expect(button('Read it'), findsOneWidget);
    },
  );
  testWidgets(
    'an explicit finish is one mark and returning Home leaves the book',
    (t) async {
      final writes = <Json>[];
      final api = fixture(
        intercept: (r) async {
          if (r.method == 'PUT' && r.url.path.endsWith('/marks')) {
            writes.add(jsonDecode(r.body) as Json);
          }
          return null;
        },
      );
      await t.pumpWidget(ReaderApplication(api));
      await t.pumpAndSettle();
      await click(t, 'The Lantern');
      await click(t, 'Book actions');
      final mark = find.text('Mark as finished');
      await t.ensureVisible(mark);
      await t.pumpAndSettle();
      await t.tap(mark);
      await t.pumpAndSettle();
      expect(writes.single, {'finished': true});
      await click(t, 'Back to Home');
      expect(button('Library'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
      await t.pumpAndSettle();
    },
  );
}
