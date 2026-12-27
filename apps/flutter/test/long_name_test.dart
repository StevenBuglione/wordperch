import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/data/browse.dart';
import 'package:wordperch_playground/reader/collection_page.dart';
import 'package:wordperch_playground/reader/front/library_page.dart';

import 'support/couch.dart';
import 'support/front_library.dart';
import 'support/phone_tour.dart';

const _people = 'the Morrowmmens', _author = 'Wilma Morrowmmens';
final _word = RegExp(r'[\p{L}]+', unicode: true);

FrontServer _server() => FrontServer(
  [
    for (var id = 1; id < 9; id++)
      {
        ...FrontServer.book(
          id,
          title: 'Fall of $_people $id',
          author: _author,
          status: id == 1 ? 'reading' : 'unread',
          percent: id == 1 ? 30 : 0,
        ),
        'number': id,
      },
  ],
  authors: [_author],
  series: ['Wars of $_people', 'Sons of $_people'],
);

Set<String> _broken(WidgetTester tester) => {
  for (final drawn in tester.renderObjectList<RenderParagraph>(
    find.byType(RichText),
  ))
    if (drawn.hasSize && !drawn.size.isEmpty)
      for (final word in _word.allMatches(drawn.text.toPlainText()))
        if (drawn
                .getBoxesForSelection(
                  TextSelection(baseOffset: word.start, extentOffset: word.end),
                )
                .map((box) => box.top.round())
                .toSet()
                .length >
            1)
          '${word[0]} in ${drawn.text.toPlainText()}, ${drawn.size.width}',
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final (size, scale) in [
    (const Size(393, 852), 1.0),
    (const Size(393, 852), 1.35),
    (const Size(320, 640), 1.0),
  ]) {
    testWidgets('a long name stays whole on ${size.width} points at $scale', (
      tester,
    ) async {
      final broken = <String>{};
      await PhoneTour.run(
        tester,
        screen: size,
        textScale: scale,
        replies: {'*': _server().call},
        (tour) async {
          for (final page in ['series', 'authors', 'search', 'library']) {
            await tour.visit([page]);
            await tour.settle(25);
            broken.addAll(_broken(tester));
          }
          final library = find.byType(FrontLibrary, skipOffstage: false);
          final shelf = tester.widget<FrontLibrary>(library);
          for (final (type, id) in [
            (GroupType.series, 'Wars of $_people'),
            (GroupType.author, _author),
          ]) {
            showGroup(
              tester.element(library),
              shelf.session,
              shelf.open,
              type,
              id,
            ).ignore();
            await tour.settle(40);
            broken.addAll(_broken(tester));
            await tester.binding.handlePopRoute();
            await tour.settle(25);
          }
        },
      );
      expect(broken, isEmpty);
    });
  }

  testWidgets('a long name stays whole on a TV', (tester) async {
    final broken = <String>{};
    await Couch.app(tester, replies: {'*': _server().call}, (couch) async {
      for (final place in [1, 3]) {
        await couch.back();
        await couch.press(Remote.arrowUp, 9);
        await couch.press(Remote.arrowDown, place);
        await couch.press(Remote.select);
        await couch.settle(20);
        broken.addAll(_broken(tester));
        for (var i = 0; i < 6; i++) {
          await couch.press(Remote.arrowRight);
          broken.addAll(_broken(tester));
        }
      }
    });
    expect(broken, isEmpty);
  });
}
