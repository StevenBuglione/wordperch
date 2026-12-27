import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/discovery.dart';
import 'package:wordperch_playground/reader/book_overview.dart';
import 'package:wordperch_playground/reader/book_year.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/front/couch/details.dart';
import 'package:wordperch_playground/reader/wide/book_facts.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

Map<String, Object?> _detail({int? first, int? edition}) => {
  'canRead': true,
  'book': {...FrontServer.book(1), 'firstPublished': ?first, 'year': ?edition},
  'about': {
    'summary': 'A boat comes home.',
    'genres': ['Classics'],
    'year': ?edition,
  },
  'sections': <Object>[],
  'notes': <Object>[],
  'contents': <Object>[],
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (first, edition, short, rows) in [
    (1868, 2019, '1868', {'First published': '1868', 'This edition': '2019'}),
    (1868, null, '1868', {'First published': '1868'}),
    (1868, 1868, '1868', {'First published': '1868'}),
    (null, 2019, null, {'This edition': '2019'}),
    (null, null, null, <String, String>{}),
    (-19, 2006, '19 BC', {'First published': '19 BC', 'This edition': '2006'}),
  ]) {
    testWidgets('first published $first in an edition of $edition', (
      tester,
    ) async {
      late BuildContext context;
      await tester.pumpWidget(
        MaterialApp(
          home: Builder(
            builder: (here) {
              context = here;
              return const SizedBox();
            },
          ),
        ),
      );
      final detail = Details.fromJson(_detail(first: first, edition: edition));
      expect(firstYear(context, detail.book), short);
      expect({
        for (final fact in yearFacts(context, detail)) fact.name: fact.value,
      }, rows);
      expect(
        detail.facts(context),
        short == null ? 'Classics.' : 'Classics, $short.',
      );
      final tv = {
        for (final line in factLines(context, detail)) line.name: line.value,
      };
      expect(tv['First published'], rows['First published']);
      expect(tv['This edition'], rows['This edition']);
      final beside = {
        for (final fact in bookFacts(context, detail)) fact.label: fact.value,
      };
      expect(beside['First published'], short);
      expect(beside, isNot(contains('This edition')));
    });
  }

  for (final (window, first) in const [
    (Size(402, 874), 1868),
    (Size(402, 874), null),
    (Size(834, 1194), 1868),
    (Size(1440, 900), 1868),
    (Size(1440, 900), null),
  ]) {
    testWidgets(
      'the page names each year once at ${window.width.toInt()}, '
      '${first == null ? 'without' : 'with'} the first one',
      (tester) => PhoneTour.run(
        tester,
        screen: window,
        replies: {
          '*': FrontServer([FrontServer.book(1)]).call,
          'books/1/detail': _detail(first: first, edition: 2019),
        },
        (tour) async {
          await tour.visit(['library']);
          await tour.settle(20);
          final cover = find.byWidgetPredicate(
            (widget) => widget is CoverPress && widget.book.id == '1',
          );
          await tester.tap(cover.hitTestable().first);
          await tour.settle(40);
          if (window.width < 600) {
            expect(
              find.text(first == null ? 'Classics.' : 'Classics, $first.'),
              findsOneWidget,
            );
            await tour.tap('Details');
            await tour.settle(40);
          }
          Finder said(String words) => find.text(words).hitTestable();
          expect(said('Published'), findsNothing);
          expect(said('This edition'), findsOneWidget);
          expect(said('2019'), findsOneWidget);
          expect(
            said('First published'),
            first == null ? findsNothing : findsOneWidget,
          );
        },
      ),
    );
  }
}
