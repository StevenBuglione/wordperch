import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/experiments/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/book_overview.dart';
import 'package:wordperch_playground/reader/book_sections.dart';
import 'package:wordperch_playground/reader/listen_view.dart';
import 'package:wordperch_playground/reader/page_body.dart';

import 'display_window.dart';
import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

const book = {
  'id': 'test',
  'title': 'The Lantern',
  'library': 'Stories',
  'chapter': 1,
  'chapters': 1,
  'minutes': 8,
};
const detail = {
  'canRead': true,
  'book': book,
  'sections': [
    {
      'href': 'a',
      'index': 0,
      'chapter': 1,
      'length': 100,
      'minutes': 8,
      'notes': 3,
      'completed': true,
    },
  ],
  'notes': [
    {
      'chapter': 'Chapter 1',
      'body': 'Remember the lamp',
      'bookId': 'test',
      'href': 'a#2',
      'quote': 'book lies',
    },
  ],
  'about': {
    'year': 1952,
    'genres': ['fiction'],
    'writers': ['Arden Vale'],
    'language': 'en',
    'pages': 87,
    'summary': 'The night before the journey.',
  },
  'enrichments': [
    {
      'category': 'Place',
      'title': 'The bridge',
      'valueText': 'A crossing',
      'quote': 'near the river',
    },
  ],
};

void main() {
  test('chapter window excludes unnumbered text but keeps it in progress', () {
    final v = Details.fromJson({
      'book': {...book, 'chapter': 4, 'chapters': 5, 'progressPercent': 75},
      'sections': [
        {'length': 100},
        for (int i = 1; i <= 5; i++) {'chapter': i, 'length': 100, 'notes': i},
      ],
    });
    final window = ChapterWindow(v);
    expect(window.visible.map((s) => s['chapter']), [1, 2, 3, 4, 5]);
    expect(window.initial, 3);
    expect(window.fraction, .5);
    expect(v.annotations, 15);
    expect(v.starting, isFalse);
  });

  testWidgets(
    'the current chapter opens centered and the first remains reachable',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(390, 844);
      addTearDown(t.view.reset);
      final data = Details.fromJson({
        ...detail,
        'book': {...book, 'chapter': 10, 'chapters': 15, 'progressPercent': 67},
        'sections': [
          for (int i = 1; i <= 15; i++)
            {
              'chapter': i,
              'href': 'part$i',
              'title': 'Scene $i',
              'length': 100,
            },
        ],
      });
      String? opened;
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: BookChapters(data, 20, (value) => opened = value),
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(t.getCenter(button('Chapter 10')).dx, closeTo(195, 12));
      await t.drag(find.byType(ListView), const Offset(0, 2800));
      await t.pumpAndSettle();
      await click(t, 'Chapter 1');
      expect(opened, 'part1');
    },
  );
  testWidgets('large chapter labels reflow on a narrow phone', (t) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(320, 680);
    addTearDown(t.view.reset);
    final v = Details.fromJson({
      ...detail,
      'sections': [
        {
          'href': 'a',
          'index': 0,
          'chapter': 1,
          'minutes': 120,
          'notes': 600,
          'completed': true,
        },
      ],
    });
    await t.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: MediaQuery(
            data: const MediaQueryData(
              size: Size(320, 680),
              textScaler: TextScaler.linear(2),
            ),
            child: BookChapters(v, 20, (_) {}),
          ),
        ),
      ),
    );
    expect(find.text('600'), findsOneWidget);
    expect(
      t.getTopLeft(find.text('600')).dy,
      greaterThan(t.getBottomLeft(find.text('Chapter 1')).dy),
    );
  });

  for (final d in Display.values) {
    testWidgets('${d.name} book layout, paused Listen, notes and chapters', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      int? saved;
      final api = fixture(
        tv: d.couch,
        intercept: (r) async {
          if (r.url.path.endsWith('/books/test/detail')) {
            return http.Response(jsonEncode(detail), 200);
          }
          if (r.url.path.endsWith('/progress') && r.method == 'PUT') {
            final body = jsonDecode(r.body) as Map<String, dynamic>;
            saved = body['offset'] as int;
            final place = {
              'href': body['href'],
              'offset': saved,
              'revision': 1,
            };
            return http.Response(
              jsonEncode(
                d.couch ? {'saved': true, 'checkpoint': place} : place,
              ),
              200,
            );
          }
          return null;
        },
      );
      await t.pumpWidget(presetWindow(d, ReaderApplication(api)));
      await t.pumpAndSettle();
      await click(t, d.couch ? 'About the book' : 'The Lantern');
      final cover = t.getRect(find.byType(BookCover).first);
      final start = d.w < 900 ? 'Start' : 'Start reading';
      final primary = t.getRect(button(start));
      if (d.mobile && !d.short) {
        expect(cover.center.dx, closeTo(d.w / 2, 1));
        expect(primary.top, greaterThan(cover.bottom));
        expect(find.text('X-Ray stays spoiler-safe'), findsNothing);
        await click(t, 'Details');
        expect(find.text('X-Ray stays spoiler-safe'), findsOneWidget);
        await click(t, 'Chapters');
      } else if (d.short) {
        expect(cover.center.dx, closeTo(d.w / 2, 1));
        expect(primary.right, lessThan(cover.left));
      } else {
        expect(cover.center.dx, closeTo(d.w / 2, 1));
        if (d.wide) {
          expect(primary.right, lessThan(cover.left));
        } else {
          expect(cover.bottom, lessThan(primary.top));
        }
        expect(find.text('X-Ray'), findsOneWidget);
      }
      expect(
        find.descendant(of: find.byType(BookTabs), matching: find.text('3')),
        findsOneWidget,
      );
      await click(t, 'Listen');
      final player = t.widget<ListenView>(find.byType(ListenView)).reader;
      expect(player.narrating?.call(), isFalse);
      expect(player.look.way.name, 'page');
      if (d.couch) {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      } else {
        await click(t, 'More');
        await click(t, 'Close book');
      }
      expect(button(start), findsOneWidget);
      await click(t, d.readerChrome ? 'Notes' : 'Notebook');
      expect(find.text('Remember the lamp'), findsOneWidget);
      await click(t, 'Chapter 1, book lies, Remember the lamp');
      expect(
        d.couch ? find.text('Select for controls') : button('Reading mode'),
        findsOneWidget,
      );
      expect(t.widget<PageBody>(find.byType(PageBody)).reader.offset, 2);
      if (d.couch) {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      } else {
        await click(t, 'Close book');
      }
      expect(
        saved,
        isNull,
        reason: 'Previewing a note must not move the bookmark',
      );
      if (d.couch) {
        await click(t, 'Book guide');
        expect(find.text('A crossing'), findsOneWidget);
        expect(button('Details'), findsNothing);
      } else {
        await click(t, 'Details');
        expect(find.text('English'), findsOneWidget);
        expect(find.text('1952'), findsOneWidget);
        expect(find.text('Download original'), findsOneWidget);
      }
      await click(t, 'Chapters');
      await click(t, 'Chapter 1');
      expect(
        d.couch ? find.text('Select for controls') : button('Reading mode'),
        findsOneWidget,
      );
      if (d.mobile && d.w >= 360) {
        await t.tapAt(Offset(d.w / 2, d.h / 2));
        await t.pump(const Duration(milliseconds: 310));
        await t.pumpAndSettle();
        final mode = button('Reading mode');
        final display = button('Display');
        expect(display, findsOneWidget);
        expect(t.getCenter(display).dy, closeTo(t.getCenter(mode).dy, 1));
        final target = t.getBottomRight(display) - t.getTopLeft(display);
        expect(target.dy, greaterThanOrEqualTo(43.99));
        expect(target.dx, greaterThanOrEqualTo(43.99));
        await t.tapAt(Offset(d.w / 2, d.h / 2));
        await t.pumpAndSettle();
      }
      final reading = t.widget<PageBody>(find.byType(PageBody)).reader;
      expect(reading.offset, 0);
      reading.seek(2);
      await t.pumpAndSettle();
      if (d.couch) {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      } else {
        await click(t, 'Close book');
      }
      expect(saved, 2);
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
}
