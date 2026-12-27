import 'dart:math' as math;
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/wide/find_field.dart';
import 'package:wordperch_playground/reader/wide/tabs.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

typedef Picture = ({int width, int height, Uint8List bytes});

const _rows = 40, _apart = 2;

List<int> _edges(Picture picture) {
  int at(int x, int y, int part) =>
      picture.bytes[(y * picture.width + x) * 4 + part];
  bool differs(int x, int y) {
    var most = 0;
    for (var part = 0; part < 3; part++) {
      most = math.max(most, (at(x, y, part) - at(x - 1, y, part)).abs());
    }
    return most >= _apart;
  }

  return [
    for (var x = 1; x < picture.width; x++)
      if (Iterable<int>.generate(_rows).every((y) => differs(x, y))) x,
  ];
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  test('a box behind a bar is found', () {
    final bytes = Uint8List(200 * 60 * 4);
    for (var i = 0; i < bytes.length; i++) {
      final x = i ~/ 4 % 200;
      bytes[i] = x < 20 || x >= 90 ? 60 + x ~/ 8 : 22;
    }
    expect(_edges((width: 200, height: 60, bytes: bytes)), [20, 90]);
  });

  final server = FrontServer(
    [
      FrontServer.book(1, status: 'reading', percent: 37),
      for (var id = 2; id < 40; id++)
        FrontServer.book(id, author: 'Writer $id'),
    ],
    authors: [for (var id = 1; id < 40; id++) 'Writer $id'],
    series: [for (var id = 1; id < 40; id++) 'Series $id'],
  );
  for (final window in const [Size(834, 1194), Size(1440, 900)]) {
    for (final look in const ['DARK', 'PAPER']) {
      for (final (path, made) in const [
        (['notebook'], false),
        (['chats'], false),
        (['authors'], true),
        (['series'], true),
        (['library'], true),
        (['settings'], false),
        (['book', 'test'], false),
        (['shelf', 'shelf', 'winter', 'Winter reading'], true),
      ]) {
        testWidgets(
          'only glass is behind the bars of ${path.first} at $window in $look',
          (tester) => PhoneTour.run(
            tester,
            screen: window,
            appearance: look,
            replies: {
              if (made) '*': server.call,
              'me/shelves/winter': {
                'id': 'winter',
                'name': 'Winter reading',
                'kind': 'collection',
                'mine': true,
                'books': 39,
              },
            },
            (tour) async {
              await tour.visit(path);
              await tour.settle(40);
              await tour.loadPictures();
              var most = 0.0;
              for (final one
                  in find.byType(Scrollable).hitTestable().evaluate()) {
                final scroll = (one as StatefulElement).state;
                final room = (scroll as ScrollableState).position;
                if (room.axis != Axis.vertical) continue;
                room.jumpTo(math.min(room.pixels + 130, room.maxScrollExtent));
                most = math.max(most, room.pixels);
              }
              if (path.first != 'settings') expect(most, greaterThan(90));
              await tour.settle(20);
              expect(_edges(await tour.pixels()), isEmpty);
              final tabs = find.byType(WideTabs).hitTestable();
              if (tabs.evaluate().isEmpty) return;
              for (final field
                  in find.byType(FindField).hitTestable().evaluate()) {
                final box = field.renderObject! as RenderBox;
                final place = box.localToGlobal(Offset.zero) & box.size;
                expect(place.overlaps(tester.getRect(tabs)), isFalse);
              }
            },
          ),
        );
      }
    }
  }
}
