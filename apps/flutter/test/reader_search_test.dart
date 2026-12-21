import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/api.dart';
import 'package:wordperch_playground/data/offline/storage.dart';
import 'package:wordperch_playground/data/recent_searches.dart';
import 'package:wordperch_playground/kit.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/reading_page.dart';

import 'library_test.dart' show click;
import 'queue_fixture.dart';
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

const best = {
  'id': 'test',
  'title': 'The Lantern',
  'library': 'Novels',
  'author': 'Arden Vale',
  'progressPercent': 27,
};
const next = {
  'id': 'second',
  'title': 'The Voyage',
  'library': 'Novels',
  'number': 2.0,
  'series': 'River',
};
const note = {
  'bookId': 'test',
  'id': 'n',
  'kind': 'note',
  'title': 'Study',
  'bookTitle': 'The Lantern',
  'quote': 'A book lies open',
  'body': 'Lantern signal',
  'chapter': 'Chapter 1',
  'href': 'a#31',
  'start': 31,
  'end': 47,
  'revision': 1,
};
const person = {
  'name': 'Mara',
  'kind': 'person',
  'bookTitle': 'The Lantern',
  'bookId': 'test',
  'firstChapter': 1,
  'mentions': 2,
};
http.Response ok(Json data) => http.Response(jsonEncode(data), 200);
http.Response found(Json data) => ok({'query': 'q', ...data});
Future<void> search(WidgetTester t, Display d, Api api) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = Size(d.w, d.h);
  addTearDown(t.view.reset);
  await t.pumpWidget(ReaderApplication(api));
  await t.pumpAndSettle();
  await click(t, 'Library');
  await click(t, 'Search');
}

Future<void> enter(WidgetTester t, String q) async {
  await t.enterText(find.byType(TextField), q);
  await t.pump(const Duration(milliseconds: 380));
  await t.pumpAndSettle();
}

Future<void> scope(WidgetTester t, String label) async {
  final control = button(label);
  final item = control.evaluate().isEmpty ? find.text(label) : control;
  await t.ensureVisible(item);
  await t.pumpAndSettle();
  await t.tap(item);
  await t.pumpAndSettle();
}

void main() {
  test(
    'search history uses the active owner, folds prefixes and never crosses accounts',
    () async {
      final store = MemoryStore()
        ..data['notes.lastReader'] = 'reader A'
        ..data['search.recent'] = 'lan\nPast';
      final recent = RecentSearches(store, 'reader A');
      await recent.load();
      expect(recent.items, ['lan', 'Past']);
      await recent.add('LANTERN');
      await recent.add('a');
      await recent.add('ignore\nme');
      expect(store.data['search.recent'], 'LANTERN\nPast');
      for (var index = 0; index < 10; index++) {
        await recent.add('test $index');
      }
      expect(recent.items, hasLength(8));
      expect(recent.items.first, 'test 9');
      await rememberOwner(store, 'reader B');
      expect(store.data['search.recent'], isNull);
      await recent.add('stale');
      expect(store.data['search.recent'], isNull);
      final fresh = RecentSearches(store, 'reader B');
      await fresh.add('today');
      await recent.clear();
      expect(store.data['search.recent'], 'today');
      await fresh.clear();
      expect(store.data['search.recent'], isNull);
    },
  );
  for (final d in Display.values) {
    testWidgets('${d.name} ranked results, scopes, passage and return', (
      t,
    ) async {
      await search(
        t,
        d,
        fixture(
          tv: d.couch,
          entries: [note],
          intercept: (r) async {
            if (r.url.path.endsWith('/progress') && r.method == 'PUT') {
              final place = {...jsonDecode(r.body) as Json, 'revision': 1};
              return ok(d.couch ? {'saved': true, 'checkpoint': place} : place);
            }
            if (r.url.path.endsWith('/books/test/notes')) {
              return ok({'notes': <Json>[]});
            }
            if (!r.url.path.endsWith('/search')) return null;
            expect(r.url.path.contains('/display/'), d.couch);
            return found({
              'top': best,
              'books': [next, best],
              'people': [person],
              'authors': [
                {'name': 'Arden Vale', 'id': 1, 'books': 20, 'series': 3},
              ],
              'series': [
                {'name': 'Water', 'id': 2, 'books': 4, 'author': 'Arden Vale'},
              ],
            });
          },
        ),
      );
      await enter(t, 'lantern');
      expect(button('The Lantern'), findsOneWidget);
      if (d.mobile && !d.short) {
        expect(find.text('Top result'), findsNothing);
        expect(button('Top results').hitTestable(), findsOneWidget);
        expect(
          t.getSize(button('Top results')).height,
          greaterThanOrEqualTo(44),
        );
      } else if (!d.couch) {
        expect(find.text('Top result'), findsOneWidget);
      }
      await scope(t, d.couch ? 'Books' : 'Books  2');
      expect(button('The Voyage'), findsOneWidget);
      await scope(t, d.couch ? 'Notes' : 'Notes  1');
      expect(find.text('Lantern signal'), findsOneWidget);
      await t.tap(find.text('Lantern signal'));
      await t.pumpAndSettle();
      expect(t.widget<ReadingPage>(find.byType(ReadingPage)).href, 'a#31');
      if (d.couch) {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      } else {
        await click(t, 'Close book');
      }
      expect(find.text('Lantern signal'), findsOneWidget);
      expect(
        t.widget<TextField>(find.byType(TextField)).controller!.text,
        'lantern',
      );
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
  for (final d in [Display.small, Display.web, Display.tv]) {
    testWidgets(
      '${d.name} suppressed Intelligence hides characters, Ask and history of misses',
      (t) async {
        await search(
          t,
          d,
          fixture(
            tv: d.couch,
            ask: false,
            intercept: (r) async {
              if (!r.url.path.endsWith('/search')) return null;
              return found({
                'people': [person],
                'suggestion': 'Lantern',
              });
            },
          ),
        );
        await enter(t, 'latern');
        expect(button('Mara'), findsNothing);
        expect(find.textContaining('People'), findsNothing);
        expect(button('Ask about “latern”'), findsNothing);
        expect(find.textContaining('Lantern'), findsWidgets);
        await enter(t, '');
        expect(find.text('Recent searches'), findsNothing);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
    testWidgets(
      '${d.name} person opens the named X-Ray entry, never sends a question',
      (t) async {
        var opened = false;
        await search(
          t,
          d,
          fixture(
            tv: d.couch,
            intercept: (r) async {
              if (r.url.path.endsWith('/search')) {
                return found({
                  'people': [person],
                });
              }
              if (!r.url.path.endsWith('/person')) return null;
              expect(r.url.queryParameters['name'], 'Mara');
              expect(r.url.path.contains('/display/'), d.couch);
              opened = true;
              return ok({...person, 'total': 2});
            },
          ),
        );
        await enter(t, 'mara');
        await click(t, 'Mara');
        expect(find.textContaining('2 mentions'), findsOneWidget);
        expect(opened, isTrue);
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
  testWidgets(
    'slow notebook and previous catalogue result cannot block or replace the current search',
    (t) async {
      final old = Completer<http.Response>(),
          notes = Completer<http.Response>();
      await search(
        t,
        Display.web,
        fixture(
          intercept: (r) async {
            if (r.url.path.endsWith('/notebook')) return notes.future;
            if (!r.url.path.endsWith('/search')) return null;
            if (r.url.queryParameters['query'] == 'first') return old.future;
            return found({
              'books': [best],
            });
          },
        ),
      );
      await t.enterText(find.byType(TextField), 'first');
      await t.pump(const Duration(milliseconds: 270));
      await enter(t, 'lantern');
      expect(button('The Lantern'), findsOneWidget);
      old.complete(
        found({
          'books': [next],
        }),
      );
      notes.complete(
        ok({
          'notes': [note],
        }),
      );
      await t.pumpAndSettle();
      expect(button('The Voyage'), findsNothing);
      expect(find.text('In your notes'), findsOneWidget);
      await enter(t, '');
      expect(find.text('lantern'), findsOneWidget);
      await click(t, 'Clear');
      expect(find.text('Recent searches'), findsNothing);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );
  testWidgets('TV remote moves across and activates the letter grid', (
    t,
  ) async {
    await search(t, Display.tv, fixture(tv: true));
    await t.sendKeyEvent(LogicalKeyboardKey.arrowRight);
    await t.pumpAndSettle();
    await t.sendKeyEvent(LogicalKeyboardKey.select);
    await t.pumpAndSettle();
    expect(t.widget<TextField>(find.byType(TextField)).controller!.text, 'b');
    await t.pumpWidget(const SizedBox.shrink());
  });
  for (final density in [1.0, 2.0]) {
    testWidgets(
      'remote-only TV search to a book and back at density $density',
      (t) async {
        t.view.devicePixelRatio = density;
        t.view.physicalSize = const Size(1920, 1080);
        addTearDown(t.view.reset);
        await t.pumpWidget(
          ReaderApplication(
            fixture(
              tv: true,
              intercept: (r) async {
                if (!r.url.path.endsWith('/search')) return null;
                expect(r.url.queryParameters['query'], 'l');
                return found({
                  'top': best,
                  'books': [best],
                });
              },
            ),
          ),
        );
        await t.pumpAndSettle();
        Future<void> press(LogicalKeyboardKey k) async {
          await t.sendKeyEvent(k);
          await t.pump(const Duration(milliseconds: 400));
          await t.pumpAndSettle();
        }

        const right = LogicalKeyboardKey.arrowRight,
            select = LogicalKeyboardKey.select,
            down = LogicalKeyboardKey.arrowDown;
        await press(right);
        await press(select);
        expect(button('Library'), findsOneWidget);
        for (var i = 0; i < 8; i++) {
          final node = FocusManager.instance.primaryFocus?.context
              ?.findAncestorWidgetOfExactType<Press>();
          if (node?.name == 'Search') break;
          await press(right);
        }
        await press(select);
        expect(find.text('a'), findsOneWidget);
        for (var i = 0; i < 5; i++) {
          await press(right);
        }
        await press(down);
        await press(select);
        expect(button('The Lantern'), findsOneWidget);
        await press(right);
        await press(select);
        expect(button('Book actions'), findsOneWidget);
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
        expect(
          t.widget<TextField>(find.byType(TextField)).controller!.text,
          'l',
        );
        await t.pumpWidget(const SizedBox.shrink());
      },
    );
  }
}
