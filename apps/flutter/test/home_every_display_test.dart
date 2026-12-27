import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/domain/home_rows.dart';
import 'package:wordperch_playground/domain/wire_values.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/front/couch/home.dart';
import 'package:wordperch_playground/reader/front/home_page.dart';
import 'package:wordperch_playground/reader/front/home_sections.dart';
import 'package:wordperch_playground/studio/library.dart';

import 'support/phone_tour.dart';

const _sizes = [
  ('phone', Size(402, 874)),
  ('phone on its side', Size(874, 402)),
  ('tablet', Size(834, 1194)),
  ('tablet on its side', Size(1194, 834)),
  ('web', Size(1440, 900)),
  ('TV', Size(1920, 1080)),
];
const _curated = {
  'season': 'Cozy reads for winter',
  'authors': 'Unread from authors you finish',
  'because': 'Because you read Orchard',
  'shelf': 'Back on your shelf',
};

Map<String, Object?> _full() {
  final books = StudioLibrary('catalogue').books;
  List<Json> from(int at, int count) => [
    for (var i = 0; i < count; i++) books[(at + i) % books.length],
  ];
  Map<String, Object?> row(String id, String title, List<Json> books) => {
    'id': id,
    'title': title,
    'why': 'Why $title',
    'lead': id == 'season',
    'accent': 'pine',
    'books': books,
  };
  return {
    'readerName': 'Lee',
    'canRead': true,
    'notes': <Json>[],
    'featured': {...books.first, 'progressPercent': 41, 'status': 'reading'},
    'reading': [
      {...books.first, 'progressPercent': 41, 'status': 'reading'},
    ],
    'upNext': from(1, 6),
    'books': books,
    'shelves': [
      row('series', 'Next in your series', from(4, 2)),
      row('short', 'Short reads for tonight', from(7, 6)),
      row('season', _curated['season']!, from(13, 6)),
      row('authors', _curated['authors']!, from(19, 6)),
      row('because', _curated['because']!, from(3, 6)),
      row('shelf', _curated['shelf']!, from(9, 6)),
    ],
  };
}

Future<List<String>> _walk(PhoneTour tour, String name) async {
  final tester = tour.tester;
  final page = tester.state<ScrollableState>(
    find
        .descendant(
          of: find.byWidgetPredicate((w) => w is FrontHome || w is CouchHome),
          matching: find.byWidgetPredicate(
            (w) => w is Scrollable && w.axis == Axis.vertical,
          ),
        )
        .first,
  );
  final folder = Platform.environment['HOME_PICTURES'];
  final screen = tester.view.physicalSize.height;
  final seen = <String>[];
  for (var (i, at) = (0, 0.0); ; i++, at += screen * .7) {
    page.position.jumpTo(at.clamp(0, page.position.maxScrollExtent));
    await tour.settle(8);
    final tops = {
      for (final title in _curated.values)
        for (final row in find.text(title).evaluate())
          title: tester.getTopLeft(find.byWidget(row.widget).first).dy,
    };
    final down = tops.keys.toList()
      ..sort((a, b) => tops[a]!.compareTo(tops[b]!));
    seen.addAll(down.where((title) => !seen.contains(title)));
    if (folder != null) {
      await tour.loadPictures();
      await tour.photograph('$folder/${name.replaceAll(' ', '-')}-$i.png');
    }
    if (at >= page.position.maxScrollExtent) return seen;
  }
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (name, screen) in _sizes) {
    Future<void> home(
      WidgetTester tester,
      Future<void> Function(PhoneTour tour) body, {
      HomeRows? rows,
    }) => PhoneTour.run(
      tester,
      body,
      screen: screen,
      tv: name == 'TV',
      edges: name == 'TV' ? FakeViewPadding.zero : null,
      settings: {if (rows != null) 'home.rows': rows.stored},
      replies: {'home': _full(), 'display/home': _full()},
    );

    testWidgets('$name: the book being read is first, then the chosen rows', (
      tester,
    ) async {
      await home(tester, (tour) async {
        final reading = _full()['featured']! as Json;
        expect(find.text('${reading['title']}').hitTestable(), findsWidgets);
        final seen = await _walk(tour, name);
        expect(seen, unorderedEquals(_curated.values));
        if (name == 'phone' || name == 'TV') {
          expect(seen, [
            for (final id in ['authors', 'because', 'season', 'shelf'])
              _curated[id],
          ]);
        }
      });
    });

    if (name == 'phone on its side' || name == 'tablet') {
      testWidgets('$name: no series card slides under its neighbour', (
        tester,
      ) async {
        await home(tester, (tour) async {
          final next = find.byType(NextInSeries, skipOffstage: false);
          final series = tester.getRect(next);
          final cards = find.descendant(
            of: next,
            matching: find.byType(CoverPress),
          );
          expect(cards, findsNWidgets(2));
          expect(
            screen.width - tester.getRect(cards.last).right,
            closeTo(tester.getRect(cards.first).left, 1),
          );
          for (final other
              in find.byType(SeasonFeature, skipOffstage: false).evaluate()) {
            final card = tester.getRect(find.byWidget(other.widget));
            expect(card.top, greaterThanOrEqualTo(series.bottom));
          }
        });
      });
    }

    testWidgets('$name: a row someone turned off stays off', (tester) async {
      await home(tester, rows: HomeRows.read(null).show('because', false), (
        tour,
      ) async {
        final seen = await _walk(tour, '$name off');
        expect(seen, isNot(contains(_curated['because'])));
        expect(seen, contains(_curated['season']));
      });
    });
  }
}
