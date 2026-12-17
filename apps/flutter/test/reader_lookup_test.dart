import 'dart:async';
import 'dart:convert';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/domain/book_search.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'reader_ui_test.dart' show fixture;
import 'library_test.dart' show click;
import 'review_test.dart' show button;

Future<void> xray(WidgetTester t) async {
  if (find.text('Select for controls').evaluate().isNotEmpty) {
    await t.sendKeyEvent(LogicalKeyboardKey.select);
    await t.pumpAndSettle();
  }
  if (button('X-Ray').evaluate().isNotEmpty) {
    await click(t, 'X-Ray');
  } else {
    await click(t, 'Reading mode');
    await click(t, 'More');
    await t.tap(find.text('X-Ray'));
    await t.pumpAndSettle();
  }
}

void main() {
  test('search excludes the unread suffix, including excerpt context', () {
    int length(int chapter, int start, SearchReach? reach) => searchableLength(
      chapter: chapter,
      start: start,
      end: start + 20,
      placeChapter: 2,
      placeOffset: 25,
      reach: reach,
      throughChapter: reach?.href == 'b' ? 1 : -1,
    );
    const reach = (href: 'b', offset: 24, done: false);
    expect(length(0, 0, reach), 20);
    expect(length(1, 20, reach), 4);
    expect(length(2, 0, reach), 0);
    expect(length(2, 0, null), 20);
    expect(length(2, 20, null), 0);
    expect(length(0, 0, (href: 'unrecognized', offset: 99, done: false)), 0);
    expect(length(3, 0, (href: null, offset: 0, done: true)), 20);
    const source = 'Other\nA Te.st 📖 secret\nAnother Te.st';
    final hit = findInBlock(source, 'te.st', source.indexOf('📖') + 1).single;
    expect(hit.before, 'A ');
    expect(hit.match, 'Te.st');
    expect(hit.after, ' ');
    expect(findInBlock(source, 'secret', source.indexOf('📖')), isEmpty);
    expect(findInBlock(source, 'TE.ST', source.length), hasLength(2));
  });
  for (final d in Display.values) {
    testWidgets('${d.name} spoiler-limited X-Ray and search', (t) async {
      final calls = <String>[];
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            tv: d.couch,
            intercept: (r) async {
              final path = r.url.path;
              if (!path.contains('/xray') && !path.endsWith('/reach')) {
                return null;
              }
              expect(path.contains('/display/'), d.couch);
              expect(r.method, 'GET');
              calls.add(path);
              if (path.endsWith('/xray')) {
                expect(r.url.queryParameters['href'], 'a');
                expect(int.parse(r.url.queryParameters['to']!), greaterThan(0));
                return http.Response(
                  jsonEncode({
                    'upTo': 1,
                    'entries': [
                      {
                        'name': 'River',
                        'kind': 'place',
                        'mentions': 1,
                        'total': 5,
                        'firstChapter': 1,
                      },
                    ],
                  }),
                  200,
                );
              }
              if (path.endsWith('/person')) {
                final name = r.url.queryParameters['name']!;
                return http.Response(
                  jsonEncode({
                    'name': name,
                    'kind': 'place',
                    'total': 5,
                    'firstChapter': 1,
                    'chapters': [5],
                    'connections': [
                      {'name': 'Harbor', 'together': 2},
                    ],
                    'moments': [
                      {
                        'href': 'a',
                        'chapter': 1,
                        'quote': 'A book lies open by the river.',
                        'start': 0,
                        'end': 30,
                      },
                    ],
                  }),
                  200,
                );
              }
              return http.Response(
                jsonEncode({'href': 'a', 'offset': 31, 'done': false}),
                200,
              );
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      await xray(t);
      expect(find.text('Places'), findsOneWidget);
      await t.tap(find.text('River'));
      await t.pumpAndSettle();
      expect(find.text('By chapter'), findsOneWidget);
      await click(t, 'Mentions');
      await t.pump(const Duration(milliseconds: 400));
      await t.pumpAndSettle();
      expect(find.text('1 match so far'), findsOneWidget);
      await click(t, 'Close search');
      await xray(t);
      await t.tap(find.text('River'));
      await t.pumpAndSettle();
      await click(t, 'Ask');
      expect(find.text('What is River?'), findsOneWidget);
      // No eligible account in this fixture. Dismissing the model picker
      // returns to the unsent question over the same chapter.
      expect(find.text('Model for this chat'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      if (d.couch) {
        await click(t, 'Back to reading');
      } else {
        await t.tap(find.byTooltip('Close'));
        await t.pumpAndSettle();
      }
      if (d.couch) {
        // Kotlin TV searches via X-Ray mentions. Returning from Ask must
        // restore the reading surface and its remote focus.
        expect(find.text('Select for controls'), findsOneWidget);
        await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
        await t.pumpAndSettle();
        expect(button('X-Ray'), findsOneWidget);
      } else if (button('Find in book').evaluate().isEmpty) {
        await click(t, 'Reading mode');
        await click(t, 'More');
        expect(find.text('Find in book'), findsOneWidget);
      } else {
        expect(button('Find in book'), findsOneWidget);
      }
      expect(calls.where((v) => v.endsWith('/reach')), hasLength(1));
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
      expect(t.takeException(), isNull);
    });
  }
  testWidgets(
    'description requires an offer and explicit action, stop rejects a late result',
    (t) async {
      var count = 0;
      final delayed = Completer<http.Response>();
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            intercept: (r) async {
              if (!r.url.path.contains('/xray')) return null;
              if (r.method == 'POST') {
                count++;
                expect(jsonDecode(r.body)['offer']['proof'], 'test');
                return delayed.future;
              }
              if (r.url.path.endsWith('/person')) {
                return http.Response(
                  jsonEncode({
                    'name': 'Mara',
                    'kind': 'person',
                    'total': 3,
                    'offer': {'proof': 'test', 'model': 'Synthetic'},
                  }),
                  200,
                );
              }
              return http.Response(
                jsonEncode({
                  'upTo': 1,
                  'entries': [
                    {
                      'kind': 'person',
                      'name': 'Mara',
                      'mentions': 3,
                      'total': 3,
                    },
                  ],
                }),
                200,
              );
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Continue reading');
      await xray(t);
      await t.tap(find.text('Mara'));
      await t.pumpAndSettle();
      expect(count, 0);
      await click(t, 'Describe');
      expect(count, 1);
      await click(t, 'Stop');
      delayed.complete(
        http.Response(
          jsonEncode({
            'name': 'Mara',
            'about': {'written': true, 'because': 'late response'},
          }),
          200,
        ),
      );
      await t.pumpAndSettle();
      expect(find.text('late response'), findsNothing);
      expect(find.text('Stopped.'), findsOneWidget);
      await t.pumpWidget(const SizedBox());
      await t.pumpAndSettle();
    },
  );
  testWidgets('no X-Ray for a reader without Intelligence', (t) async {
    await t.pumpWidget(ReaderApplication(fixture(ask: false)));
    await t.pumpAndSettle();
    await click(t, 'Continue reading');
    await click(t, 'Reading mode');
    await click(t, 'More');
    expect(find.text('X-Ray'), findsNothing);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(button('Find in book'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    await t.pumpAndSettle();
  });
}
