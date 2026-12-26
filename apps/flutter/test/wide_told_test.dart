import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/front/book_words.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';
import 'package:wordperch_playground/reader/front/series_rows.dart';
import 'package:wordperch_playground/reader/wide/beside.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _window = Size(1440, 900), _phone = Size(402, 874);
const _second = 'The harbour master finds a boat with nobody in it.';
const _third = 'The boat comes back, and so does its owner.';

Map<String, Object?> _about(String words) => {
  'about': {'summary': words},
};

FrontServer _server() => FrontServer(
  [
    for (var id = 1; id < 4; id++)
      {
        ...FrontServer.book(id, status: id == 1 ? 'finished' : 'unread'),
        'number': id,
      },
  ],
  facts: {'2': _about(_second), '3': _about(_third)},
);

Future<void> _open(
  WidgetTester tester,
  Size window,
  Future<void> Function(PhoneTour tour) body, {
  FrontServer? server,
  GroupType type = GroupType.series,
  String id = 'The Harbour',
}) => PhoneTour.run(
  tester,
  screen: window,
  replies: {'*': (server ?? _server()).call},
  (tour) async {
    await tour.visit(['library']);
    await tour.settle(20);
    final shelf = tester.widget<FrontLibrary>(find.byType(FrontLibrary));
    showGroup(
      tester.element(find.byType(FrontLibrary)),
      shelf.session,
      shelf.open,
      type,
      id,
    ).ignore();
    await tour.settle(40);
    await body(tour);
  },
);

Map<String, Object?> _series(String name, int read) => {
  'id': name,
  'name': name,
  'books': 3,
  'read': read,
  'author': 'Mae Linden',
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a reading order says what each book is about', (tester) async {
    await _open(tester, _window, (tour) async {
      expect(find.text(_second), findsOneWidget);
      expect(find.text(_third), findsNothing);
      await tour.tap('Show description');
      await tour.settle(20);
      expect(find.text(_third), findsNothing);
      await tester.tap(find.text('Show description').hitTestable());
      await tour.settle(20);
      expect(find.text(_third), findsOneWidget);
    });
  });

  testWidgets('a phone keeps its reading order as it was', (tester) async {
    await _open(tester, _phone, (tour) async {
      expect(find.byType(BookWords), findsNothing);
    });
  });

  testWidgets('an author with one book has it described', (tester) async {
    await _open(
      tester,
      _window,
      type: GroupType.author,
      id: 'Mae Linden',
      server: FrontServer([FrontServer.book(2)], facts: {'2': _about(_second)}),
      (tour) async => expect(find.text(_second), findsOneWidget),
    );
  });

  for (final (others, said) in [(1, true), (0, false)]) {
    testWidgets('$others series listed besides the ones begun', (tester) async {
      await PhoneTour.run(
        tester,
        screen: _window,
        replies: {
          'series': {
            'series': [
              _series('The Harbour', 1),
              for (var i = 0; i < others; i++) _series('The Quiet Coast', 0),
            ],
          },
        },
        (tour) async {
          await tour.visit(['series']);
          await tour.settle(30);
          expect(find.byType(OpenSeries), said ? findsNothing : findsOneWidget);
          expect(
            find.byWidgetPredicate(
              (one) => one is ListLine && one.name == 'The Quiet Coast',
            ),
            said ? findsOneWidget : findsNothing,
          );
        },
      );
    });
  }
}
