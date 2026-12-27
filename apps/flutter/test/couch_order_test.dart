import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/front/couch/hero.dart';
import 'package:wordperch_playground/reader/front/couch/ways.dart';
import 'package:wordperch_playground/reader/watch/couch_cards.dart';

import 'support/couch.dart';

Map<String, Object> _book(int id, String title) => {
  'id': '$id',
  'title': title,
  'author': 'Arden Vale',
  'library': 'Stories',
  'progressPercent': 20 + id,
  'percent': 20 + id,
  'status': 'reading',
  'coverPath': '',
};

final _salt = _book(1, 'Salt Roads');
final _lamp = _book(2, 'The Lamp');
final _marsh = _book(3, 'Over the Marsh');
final _pier = _book(4, 'The Long Pier');

Map<String, Object> _home(List<Map<String, Object>> reading) => {
  'readerName': 'Reader',
  'notes': <Object>[],
  'canRead': true,
  'reading': [...reading],
  'books': [...reading],
  'featured': reading.first,
};

Future<void> _toMarsh(Couch couch) async {
  await couch.press(Remote.arrowDown);
  await couch.settle();
  await couch.along(Remote.arrowRight, 'Over the Marsh, Arden Vale');
}

void main() {
  testWidgets(
    'a book that moves to the front of Continue Reading stays chosen',
    (tester) async {
      final home = _home([_salt, _lamp, _marsh, _pier]);
      await Couch.app(tester, (couch) async {
        await _toMarsh(couch);
        final before = couch.place;
        final session = tester
            .widget<CouchWays>(find.byType(CouchWays))
            .session;

        final page = Navigator.of(tester.element(find.byType(CouchWays)));
        page.push(
          PageRouteBuilder<void>(
            pageBuilder: (_, _, _) =>
                const Focus(autofocus: true, child: SizedBox.expand()),
          ),
        );
        await couch.settle();
        home.addAll(_home([_marsh, _salt, _lamp, _pier]));
        session.refresh();
        await couch.settle(30);
        page.pop();
        await couch.settle(30);

        expect(couch.focused, 'Over the Marsh, Arden Vale');
        expect(couch.place.left, lessThan(before.left));
        await couch.press(Remote.arrowRight);
        expect(couch.focused, 'Salt Roads, Arden Vale');
      }, replies: {'display/home': home});
    },
  );

  for (final (where, onTop) in [('on the row', false), ('on top', true)]) {
    testWidgets('with the light $where the large book '
        '${onTop ? 'stays' : 'is the one read last'}', (tester) async {
      final home = _home([_salt, _lamp, _marsh, _pier]);
      await Couch.app(tester, (couch) async {
        final session = tester
            .widget<CouchWays>(find.byType(CouchWays))
            .session;
        String large() =>
            tester.widget<CouchHeroPage>(find.byType(CouchHeroPage)).book.title;
        if (!onTop) await _toMarsh(couch);
        home.addAll(_home([_marsh, _salt, _lamp, _pier]));
        session.refresh();
        await couch.settle(30);
        expect(large(), onTop ? 'Salt Roads' : 'Over the Marsh');
      }, replies: {'display/home': home});
    });
  }

  testWidgets('a book that is gone leaves its place chosen', (tester) async {
    final home = _home([_salt, _lamp, _marsh, _pier]);
    await Couch.app(tester, (couch) async {
      await _toMarsh(couch);
      home.addAll(_home([_salt, _lamp, _pier]));
      tester.widget<CouchWays>(find.byType(CouchWays)).session.refresh();
      await couch.settle(30);
      expect(couch.focused, 'The Long Pier, Arden Vale');
    }, replies: {'display/home': home});
  });

  testWidgets('a film that moves to the front of its row stays chosen', (
    tester,
  ) async {
    final order = ValueNotifier(['Quay', 'Tide', 'Reef', 'Mole']);
    addTearDown(order.dispose);
    final couch = await Couch.page(
      tester,
      ValueListenableBuilder(
        valueListenable: order,
        builder: (context, films, _) => FilmLane(
          'Continue Watching',
          count: films.length,
          size: const Size(300, 170),
          id: (i) => films[i],
          name: (i) => films[i],
          open: (_) {},
          cell: (_, i) => Text(films[i]),
        ),
      ),
    );
    await couch.along(Remote.arrowRight, 'Reef');
    order.value = ['Reef', 'Quay', 'Tide', 'Mole'];
    await couch.settle();
    expect(couch.focused, 'Reef');
    await couch.press(Remote.arrowRight);
    expect(couch.focused, 'Quay');
  });
}
