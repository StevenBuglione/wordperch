import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/corners/middles.dart';
import 'package:wordperch_playground/reader/i18n/language.dart';
import 'package:wordperch_playground/reader/listen_menu.dart';
import 'package:wordperch_playground/reader/listening_controls.dart';
import 'package:wordperch_playground/reader/listening_timeline.dart';

import 'support/recording.dart';

Future<void> show(WidgetTester t, Widget child) => t.pumpWidget(
  MaterialApp(
    home: Material(
      child: MediaQuery(
        data: const MediaQueryData(size: Size(402, 874)),
        child: Center(child: SizedBox(width: 360, child: child)),
      ),
    ),
  ),
);

void main() {
  testWidgets('A recording without words uses the same controls', (t) async {
    final book = Recording();
    await show(
      t,
      ListeningControls(
        book,
        title: book.title,
        more: null,
        contents: null,
        short: false,
        gapY: 20,
      ),
    );
    expect(find.text('The Night Ferry'), findsOneWidget);
    expect(find.text('12:00'), findsOneWidget);
    expect(find.text('−18:00'), findsOneWidget);
    await t.tap(find.bySemanticsLabel('Back 15 seconds'));
    await t.tap(find.bySemanticsLabel('Forward 30 seconds'));
    expect(book.asked, [-1, 1]);
    book.chooseRate(2);
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
  });

  testWidgets('A chapter of unknown length shows no timeline', (t) async {
    final book = Recording(length: null);
    await show(t, ListeningTimeline(book, height: 44, portrait: true));
    expect(find.byType(Slider), findsNothing);
    expect(find.textContaining(':'), findsNothing);
  });

  testWidgets('Speeds and timers are the ones the source offers', (t) async {
    final book = Recording(stops: false);
    await show(t, ListenRate(book));
    await t.tap(find.text('1×'));
    await t.pumpAndSettle();
    expect(find.text('3.0×'), findsOneWidget);
    await t.tap(find.text('3.0×'));
    await t.pumpAndSettle();
    expect(book.rate, 3);

    late BuildContext anchor;
    await show(
      t,
      Builder(
        builder: (context) {
          anchor = context;
          return const SizedBox();
        },
      ),
    );
    final rows = listenRows(anchor, book, book.title).rows;
    expect(rows, hasLength(1), reason: 'a recording has no voice to choose');
    final timers = rows.single.submenu!.map((row) => row!.label);
    expect(timers, isNot(contains(anchor.words.readerListenEndOfChapter)));
    expect(timers, hasLength(4));
  });
}
