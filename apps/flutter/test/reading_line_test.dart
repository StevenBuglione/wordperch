import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/cover_press.dart';
import 'package:wordperch_playground/reader/front/parts.dart';

import 'support/front_library.dart';
import 'support/phone_tour.dart';

Map<String, Object?> _detail() => {
  'canRead': true,
  'book': {
    ...FrontServer.book(1),
    'progressPercent': 50,
    'chapter': 2,
    'chapterTitle': 'Chapter 2',
  },
  'about': {'summary': 'A boat comes home.'},
  'sections': [
    for (var i = 1; i <= 3; i++)
      {
        'href': 'c$i',
        'index': i,
        'chapter': i,
        'title': 'Chapter $i',
        'length': 1000,
        'words': 2500,
      },
  ],
  'contents': [
    for (var i = 1; i <= 3; i++)
      {'title': 'Chapter $i', 'depth': 0, 'href': 'c$i', 'offset': 0},
  ],
  'notes': <Object>[],
};

void main() {
  setUpAll(PhoneTour.loadFonts);

  for (final window in const [
    Size(402, 874),
    Size(834, 1194),
    Size(1440, 900),
  ]) {
    testWidgets(
      'the line under the chapter being read is gold at ${window.width}',
      (tester) => PhoneTour.run(
        tester,
        screen: window,
        replies: {
          '*': FrontServer([FrontServer.book(1)]).call,
          'books/1/detail': _detail(),
        },
        (tour) async {
          await tour.visit(['library']);
          await tour.settle(20);
          final cover = find.byWidgetPredicate(
            (widget) => widget is CoverPress && widget.book.id == '1',
          );
          await tester.tap(cover.hitTestable().first);
          await tour.settle(40);
          final line = find.byWidgetPredicate(
            (widget) =>
                widget is LinearProgressIndicator && widget.minHeight == 2,
          );
          expect(line, findsOneWidget);
          final drawn = tester.widget<LinearProgressIndicator>(line);
          expect(drawn.value, closeTo(.5, .02));
          expect(drawn.color, readingGold(tester.element(line)));
        },
      ),
    );
  }
}
