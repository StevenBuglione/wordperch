import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/couch/rows.dart';

import 'support/couch.dart';

const _tall = 1080 / 2, _room = 108 / 2;

void main() {
  testWidgets('a row just under the fold is brought clear of the edge', (
    tester,
  ) async {
    final couch = await Couch.page(
      tester,
      ListView(
        children: [
          for (var i = 0; i < 18; i++) CouchRow('Row $i', () {}, first: i == 0),
        ],
      ),
    );
    for (var i = 1; i < 17; i++) {
      await couch.press(Remote.arrowDown);
      await couch.settle(24);
      expect(couch.focused, 'Row $i');
      final edge = tester.getRect(find.byType(ListView)).bottom;
      expect(edge, _tall);
      final last =
          Scrollable.of(
            tester.element(find.text('Row $i')),
          ).position.extentAfter <
          1;
      if (!last) {
        expect(edge - couch.place.bottom, greaterThanOrEqualTo(_room - 1));
      }
    }
    await couch.press(Remote.arrowUp, 16);
    await couch.settle(24);
    expect(couch.focused, 'Row 0');
    expect(couch.place.top, greaterThanOrEqualTo(0));
  });

  testWidgets(
    'a list that grows while it moves still ends in the right place',
    (tester) async {
      final couch = await Couch.page(
        tester,
        ListView.builder(
          itemCount: 40,
          scrollCacheExtent: const ScrollCacheExtent.pixels(20),
          itemBuilder: (_, i) => Padding(
            padding: EdgeInsets.only(bottom: i.isEven ? 4 : 60.0 + i * 3),
            child: CouchRow('Row $i', () {}, first: i == 0),
          ),
        ),
      );
      for (var i = 1; i < 24; i++) {
        await couch.press(Remote.arrowDown);
        await couch.settle(24);
        expect(couch.focused, 'Row $i');
        expect(_tall - couch.place.bottom, greaterThanOrEqualTo(_room - 1));
      }
    },
  );
}
