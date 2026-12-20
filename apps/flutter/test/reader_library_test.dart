import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/cover_grid.dart';
import 'package:wordperch_playground/reader/phone_bar.dart';
import 'package:wordperch_playground/reader/workspace_frame.dart';

import 'library_test.dart' show click;
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  for (final d in [Display.phone, Display.small, Display.landscape]) {
    testWidgets('${d.name} shelves continue behind the protected tab bar', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      t.view.padding = FakeViewPadding(top: d.top, bottom: d.bottom);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture()));
      await t.pumpAndSettle();
      void checkShelf() {
        final page = t.widget<WorkspaceFrame>(find.byType(WorkspaceFrame));
        expect(t.getBottomLeft(find.byWidget(page.body)).dy, d.h);
        expect(
          t.getBottomLeft(find.byType(PhoneBar)).dy,
          lessThanOrEqualTo(d.h - d.bottom),
        );
      }

      checkShelf();
      await click(t, 'Library');
      checkShelf();
      await t.pumpWidget(const SizedBox.shrink());
    });
  }

  testWidgets(
    'scroll reuses visible tiles while resize recomputes their size',
    (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(1440, 900);
      addTearDown(t.view.reset);
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            intercept: (request) async {
              if (!request.url.path.endsWith('/books')) return null;
              return http.Response(
                jsonEncode({
                  'libraries': ['Stories'],
                  'books': [
                    for (int i = 0; i < 60; i++)
                      {
                        'id': 'book$i',
                        'title': 'Volume $i',
                        'library': 'Stories',
                        'status': 'unread',
                      },
                  ],
                  'counts': {
                    'all': 60,
                    'reading': 0,
                    'unread': 60,
                    'finished': 0,
                  },
                }),
                200,
              );
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Library');
      final tile = find.descendant(
        of: find.byType(CoverGrid),
        matching: find.byWidgetPredicate(
          (w) => w is BookCover && w.book.id == 'book1',
        ),
      );
      final initial = t.widget<BookCover>(tile);
      int columns() {
        final grid = t.widget<SliverGrid>(
          find.descendant(
            of: find.byType(CoverGrid),
            matching: find.byType(SliverGrid),
          ),
        );
        return (grid.gridDelegate as SliverGridDelegateWithFixedCrossAxisCount)
            .crossAxisCount;
      }

      expect(columns(), 7);
      final y = t.getTopLeft(tile).dy;
      await t.drag(tile, const Offset(0, -86));
      await t.pumpAndSettle();
      expect(t.getTopLeft(tile).dy, lessThan(y));
      expect(t.widget<BookCover>(tile), same(initial));
      t.view.physicalSize = const Size(1000, 820);
      await t.pumpAndSettle();
      expect(t.widget<BookCover>(tile).height, isNot(initial.height));
      expect(columns(), 6);
      for (final width in [1024.0, 1194.0, 1280.0, 1366.0, 1440.0]) {
        t.view.physicalSize = Size(width, 834);
        await t.pumpAndSettle();
        expect(columns(), width == 1440 ? 7 : 6);
      }
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  for (final d in Display.values) {
    testWidgets('Home search returns to the same hero on ${d.name}', (t) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      await t.pumpWidget(ReaderApplication(fixture(tv: d.couch)));
      await t.pumpAndSettle();
      await click(t, 'Search');
      expect(button('Continue reading'), findsNothing);
      if (d.couch) {
        await t.binding.handlePopRoute();
        await t.pumpAndSettle();
      } else {
        await click(t, 'Back');
      }
      expect(button('Continue reading'), findsOneWidget);
    });
    testWidgets('${d.name} catalogue status, sorting and search return', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = Size(d.w, d.h);
      addTearDown(t.view.reset);
      final pages = <Uri>[];
      const book = {
        'id': 'test',
        'title': 'A winter lantern',
        'author': 'Arden Vale',
        'library': 'Stories',
        'progressPercent': 23,
        'status': 'reading',
      };
      await t.pumpWidget(
        ReaderApplication(
          fixture(
            tv: d.couch,
            intercept: (r) async {
              if (r.url.path.endsWith('/me/lists')) {
                return http.Response('', 503);
              }
              if (r.url.path.endsWith('/search')) {
                pages.add(r.url);
                return http.Response(
                  jsonEncode({
                    'query': r.url.queryParameters['query'],
                    'books': [book],
                  }),
                  200,
                );
              }
              if (!r.url.path.endsWith('/books')) return null;
              pages.add(r.url);
              return http.Response(
                jsonEncode({
                  'libraries': ['Stories'],
                  'books': [book, book],
                  'counts': {
                    'all': 123,
                    'reading': 9,
                    'unread': 83,
                    'finished': 31,
                  },
                  'syncing': {'done': 8, 'total': 17},
                }),
                200,
              );
            },
          ),
        ),
      );
      await t.pumpAndSettle();
      await click(t, 'Library');
      expect(pages.last.path.contains('/display/'), d.couch);
      expect(find.byType(TextField), findsNothing);
      expect(button('Lists'), findsNothing);
      expect(find.text('123'), findsNothing);
      expect(find.textContaining('8 of 17 series'), findsOneWidget);
      expect(button('A winter lantern'), findsOneWidget);
      expect(
        find.descendant(
          of: find.byType(CoverGrid),
          matching: find.text('Arden Vale'),
        ),
        findsOneWidget,
      );
      await t.tap(find.byTooltip('More filters'));
      await t.pumpAndSettle();
      expect(find.text('123'), findsOneWidget);
      await t.tap(find.text('Reading'));
      await t.pumpAndSettle();
      expect(pages.last.queryParameters['status'], 'reading');
      await t.tap(find.byTooltip('Sort by Recently added'));
      await t.pumpAndSettle();
      await t.tap(
        find.widgetWithText(CheckedPopupMenuItem<String>, 'Title').last,
      );
      await t.pumpAndSettle();
      expect(pages.last.queryParameters, containsPair('sort', 'title'));
      expect(pages.last.queryParameters, containsPair('status', 'reading'));
      await t.tap(find.byTooltip('More filters'));
      await t.pumpAndSettle();
      await t.tap(find.text('Not started'));
      await t.pumpAndSettle();
      expect(pages.last.queryParameters, containsPair('status', 'unread'));
      await click(t, 'Search');
      await t.enterText(find.byType(TextField), 'winter');
      await t.pump(const Duration(milliseconds: 370));
      await t.pumpAndSettle();
      expect(pages.last.queryParameters, containsPair('query', 'winter'));
      await click(t, 'Library');
      expect(find.byType(TextField), findsNothing);
      expect(button('A winter lantern'), findsOneWidget);
      expect(find.byTooltip('Sort by Title'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    });
  }
}
