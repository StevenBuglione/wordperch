import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/front/couch/hero.dart';
import 'package:wordperch_playground/reader/front/couch/ways.dart';
import 'package:wordperch_playground/ui/couch/glow.dart';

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

Map<String, Object> _home(List<Map<String, Object>> reading) => {
  'readerName': 'Reader',
  'notes': <Object>[],
  'canRead': true,
  'reading': [...reading],
  'books': [...reading],
  'featured': reading.first,
};

String _shown(WidgetTester tester) =>
    tester.widget<CouchHeroPage>(find.byType(CouchHeroPage)).book.id;

String? _light(WidgetTester tester) =>
    CouchStage.glowOf(tester.element(find.byType(CouchHeroPage)))?.asked;

Future<void> _along(Couch couch) async {
  for (var i = 0; i < 6 && _shown(couch.tester) == '1'; i++) {
    await couch.press(Remote.arrowRight);
  }
  await couch.settle();
}

void main() {
  testWidgets('the light stays with the book when the order changes', (
    tester,
  ) async {
    final home = _home([_salt, _lamp, _marsh]);
    await Couch.app(tester, (couch) async {
      expect(_shown(tester), '1');
      expect(_light(tester), '1');

      home.addAll(_home([_lamp, _salt, _marsh]));
      tester.widget<CouchWays>(find.byType(CouchWays)).session.refresh();
      await couch.settle(30);
      expect(_shown(tester), '1');
      expect(_light(tester), '1');
    }, replies: {'display/home': home});
  });

  testWidgets('the light comes back with the book from another tab', (
    tester,
  ) async {
    await Couch.app(
      tester,
      (couch) async {
        await _along(couch);
        expect(_shown(tester), '2');
        expect(_light(tester), '2');

        await couch.back();
        await couch.press(Remote.arrowDown);
        await couch.press(Remote.select);
        await couch.settle();
        expect(find.byType(CouchHeroPage), findsNothing);

        await couch.back();
        await couch.press(Remote.arrowUp);
        await couch.press(Remote.select);
        await couch.settle();
        expect(_shown(tester), '2');
        expect(_light(tester), '2');
      },
      replies: {
        'display/home': _home([_salt, _lamp, _marsh]),
      },
    );
  });
}
