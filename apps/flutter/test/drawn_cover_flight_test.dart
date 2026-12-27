import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/artwork.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/seated_cover.dart';

import 'support/phone_tour.dart';

Future<http.Response?> _coverless(http.BaseRequest request) async =>
    request.url.path.contains('/cover') ? http.Response('', 404) : null;

bool _flies(Element it) =>
    it.findAncestorWidgetOfExactType<Scaffold>() == null &&
    it.findAncestorWidgetOfExactType<BookDetails>() == null;

final _covers = find.byElementPredicate(
  (it) => (it.widget is BookCover || it.widget is SeatedCover) && _flies(it),
);

Future<int> _flight(WidgetTester tester) async {
  var seen = 0;
  for (var i = 0; i < 40; i++) {
    await tester.pump(const Duration(milliseconds: 25));
    if (_covers.evaluate().isEmpty) continue;
    seen++;
    final words = tester.widgetList<RichText>(
      find.descendant(of: _covers, matching: find.byType(RichText)),
    );
    expect(words, isNotEmpty, reason: 'picture $seen has no words');
    for (final said in words) {
      expect(said.text.style?.decoration, TextDecoration.none);
    }
  }
  return seen;
}

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets('a cover without a picture keeps its plain words in flight', (
    tester,
  ) async {
    await PhoneTour.run(
      tester,
      (tour) async {
        await tour.visit(['library']);
        await tour.settle(20);
        await tester.drag(find.byType(Scrollable).first, const Offset(0, -900));
        await tour.settle(20);
        final cover = find
            .byWidgetPredicate((it) => it is Hero && it.child is SeatedCover)
            .hitTestable()
            .at(4);
        await tester.tap(cover);
        expect(await _flight(tester), greaterThan(4));
        expect(find.byType(BookDetails), findsOneWidget);
        await tour.settle();
        await tester.binding.handlePopRoute();
        expect(await _flight(tester), greaterThan(4));
      },
      screen: const Size(402, 874),
      replies: {'*': _coverless},
    );
  });
}
