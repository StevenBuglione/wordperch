import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/application.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/home_hero.dart';

import 'display_window.dart';
import 'reader_ui_test.dart' show fixture;
import 'review_test.dart' show button;

void main() {
  for (final d in Display.values) {
    testWidgets(
      'Home features the server recommendation before the first page on ${d.name}',
      (t) async {
        t.view.devicePixelRatio = 1;
        t.view.physicalSize = Size(d.w, d.h);
        addTearDown(t.view.reset);
        const book = {
          'title': 'The Lantern',
          'id': 'test',
          'library': 'Stories',
          'chapter': null,
          'progressPercent': 0,
          'sectionHref': null,
          'coverPath': 'books/test/cover',
        };
        final api = fixture(
          tv: d.couch,
          intercept: (request) async {
            if (request.url.path.endsWith('/home')) {
              return http.Response(
                jsonEncode({
                  'featured': book,
                  'books': [book],
                  'canRead': true,
                  'readerName': 'Reader',
                  'notes': <Object>[],
                  'reading': <Object>[],
                }),
                200,
              );
            }
            return null;
          },
        );
        await t.pumpWidget(presetWindow(d, ReaderApplication(api)));
        await t.pumpAndSettle();
        final hero = find.byType(HomeHero);
        expect(hero, findsOneWidget);
        final art = find.descendant(of: hero, matching: find.byType(BookCover));
        final cover = t.getRect(art);
        final start = t.getRect(button('Start reading'));
        expect(start.bottom, lessThan(d.h));
        expect(find.text('Recently added'), findsNothing);
        expect(
          button(d.readerChrome ? 'Details' : 'About the book'),
          findsOneWidget,
        );
        expect(cover.center.dx, closeTo(d.w / 2, 1));
        if (d.landscapeTablet) {
          final tabs = t.getRect(button('Navigation'));
          expect(cover.top - tabs.bottom, greaterThanOrEqualTo(20));
        }
        if (d.wide || d.short) {
          expect(start.right, lessThanOrEqualTo(cover.left));
          expect(start.bottom, lessThanOrEqualTo(cover.bottom));
        } else {
          expect(cover.bottom, lessThan(start.top));
        }
        await t.tap(button('Start reading'));
        await t.pumpAndSettle();
        expect(
          d.couch ? find.text('Select for controls') : button('Reading mode'),
          findsOneWidget,
        );
        expect(button('Play'), findsNothing);
        await t.pumpWidget(const SizedBox.shrink());
        await t.pump();
      },
    );
  }
}
