import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/api/models.g.dart' as wire;
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/presets.dart';
import 'package:wordperch_playground/reader/phone_collection.dart';
import 'package:wordperch_playground/reader/search/result_tiles.dart';
import 'package:wordperch_playground/reader/search/results_model.dart';
import 'package:wordperch_playground/studio/fixture.dart';

import 'library_test.dart' show click;
import 'phone_playback_path_test.dart' show openPhone;
import 'reader_search_test.dart' show enter, scope, search;
import 'review_test.dart' show button;

void main() {
  testWidgets(
    'A 65-book author can be filtered and cleared without leaving the catalogue',
    (t) async {
      final api = fixture();
      addTearDown(api.close);
      await search(t, Display.phone, api);
      await enter(t, 'Arden Vale');
      await click(t, 'Arden Vale');
      expect(find.byType(AuthorShelves), findsOneWidget);
      await enter(t, 'Volume 65');
      expect(button('Volume 65'), findsOneWidget);
      expect(button('Volume 1'), findsNothing);
      await enter(t, '');
      expect(button('The Lantern Cycle, See all'), findsOneWidget);
      await click(t, 'Back');
      expect(
        t.widget<TextField>(find.byType(TextField)).controller!.text,
        'Arden Vale',
      );
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Two unfinished volumes keep the same active book on Author and Series',
    (t) async {
      await openPhone(t);
      await click(t, 'Details');
      await click(t, 'By Mae Linden');
      const current = 'The River Gate, Reading now · 24% read';
      expect(button(current).hitTestable(), findsOneWidget);
      expect(find.byType(AuthorShelves), findsOneWidget);
      await click(t, 'The Harbour novels, See all');
      expect(button(current).hitTestable(), findsOneWidget);
      expect(
        button('Details for The River Gate').hitTestable(),
        findsOneWidget,
      );
      final drag = await t.startGesture(const Offset(2, 350));
      await drag.moveBy(const Offset(32, 0));
      await t.pump();
      await drag.moveBy(const Offset(80, 0));
      await t.pump();
      expect(
        t.getTopLeft(find.byType(PhoneCollectionHeading).last).dx,
        greaterThan(40),
      );
      await drag.moveBy(const Offset(-64, 0));
      await t.pump();
      await drag.up();
      await t.pumpAndSettle();
      expect(
        button('Details for The River Gate').hitTestable(),
        findsOneWidget,
      );
      await t.flingFrom(const Offset(1, 380), const Offset(360, 0), 1000);
      await t.pumpAndSettle();
      expect(find.byType(AuthorShelves), findsOneWidget);
      await click(t, current);
      expect(button('Chapter 1'), findsOneWidget);
      await click(t, 'Back');
      expect(button(current).hitTestable(), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  testWidgets(
    'Author search leads to one featured match with the two books still available',
    (t) async {
      await openPhone(t);
      await click(t, 'Search');
      await enter(t, 'Mae');
      expect(t.widget<GroupMatch>(find.byType(GroupMatch)).featured, isTrue);
      final author = button('Mae Linden');
      final book = button('The River Gate');
      expect(t.getTopLeft(author).dy, lessThan(t.getTopLeft(book).dy));
      await click(t, 'Mae Linden');
      expect(find.byType(AuthorShelves), findsOneWidget);
      await click(t, 'Back');
      expect(
        t.widget<TextField>(find.byType(TextField)).controller!.text,
        'Mae',
      );
      await scope(t, 'Books  2');
      expect(find.byType(GroupMatch), findsNothing);
      expect(book, findsOneWidget);
      expect(button('The Last Light'), findsOneWidget);
      await t.pumpWidget(const SizedBox.shrink());
    },
  );

  test(
    'Search keeps exact book names and ambiguous names out of collection promotion',
    () {
      final data = wire.SearchResults.fromJson({
        'query': 'river',
        'books': [
          {'id': 'river', 'title': 'River', 'library': 'Stories'},
        ],
        'authors': [
          {'id': '1', 'name': 'River'},
          {'id': '2', 'name': 'Mae Linden'},
          {'id': '3', 'name': 'Mara Pons'},
        ],
        'series': [
          {'id': '12', 'name': 'Harbour views'},
        ],
      });
      final hits = SearchResults(Matches(data), const [], false);
      expect(hits.collectionFor('River'), isNull);
      expect(hits.collectionFor('Ma'), isNull);
      expect(hits.collectionFor('M'), isNull);
      expect(hits.collectionFor('  LIN ')?.id, '2');
      expect(hits.collectionFor('harbour')?.id, '12');
      expect(hits.collectionFor('Mara Pons')?.id, '3');
    },
  );
}
