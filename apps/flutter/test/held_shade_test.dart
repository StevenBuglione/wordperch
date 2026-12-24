import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/contents/rows.dart';
import 'package:wordperch_playground/reader/note_list.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/studio/sample_novel.dart';
import 'package:wordperch_playground/ui/held_shade.dart';
import 'package:wordperch_playground/ui/page_blur.dart';
import 'package:wordperch_playground/ui/press.dart';

import 'support/phone_tour.dart';

const _screen = Size(402, 874);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> hold(PhoneTour tour, Finder row, double shade, String as) async {
    final tester = tour.tester;
    final finger = await tester.startGesture(tester.getCenter(row));
    await tester.pump(const Duration(milliseconds: 520));
    await tester.pump(const Duration(milliseconds: 100));
    final page = tester.state<HeldShadeState>(find.byType(HeldShade));
    expect(page.dim, inExclusiveRange(0, 1));
    await tour.settle(30);
    expect(page.shade, closeTo(shade, .001));
    expect(find.byType(PageBlur), findsNothing);
    await finger.up();
    final folder = Platform.environment['BOOK_PICTURES'];
    if (folder != null) {
      await tour.loadPictures();
      await tour.photograph('$folder/$as.png');
    }
    await tester.tapAt(const Offset(200, 90));
    await tour.settle(40);
    expect(find.byType(HeldShade), findsNothing);
  }

  for (final (mode, shade) in [('PAPER', .2), ('DARK', .48)]) {
    testWidgets('rows dim the page as covers do: contents, $mode', (
      tester,
    ) async {
      await PhoneTour.run(
        tester,
        screen: _screen,
        appearance: mode,
        novel: SampleNovel(),
        settings: const {'reader.turn': 'slide', 'reader.layout': 'pages'},
        (tour) async {
          await tour.show(ReadingPage(tour.session, tour.book, null));
          await tour.settle(60);
          await tester.tapAt(const Offset(350, 822));
          await tour.settle(12);
          await tour.tap('Contents');
          await tour.settle(20);
          await hold(
            tour,
            find.byType(ChapterRow).hitTestable().at(1),
            shade,
            'contents-$mode',
          );
        },
      );
    });

    testWidgets('rows dim the page as covers do: notes, $mode', (tester) async {
      await PhoneTour.run(tester, screen: _screen, appearance: mode, (
        tour,
      ) async {
        await tour.tap('Notebook');
        await tour.tap('All highlights and notes');
        await tour.settle(20);
        await hold(
          tour,
          find
              .descendant(
                of: find.byType(NoteList),
                matching: find.byWidgetPredicate(
                  (widget) => widget is Press && widget.onLongPress != null,
                ),
              )
              .hitTestable()
              .first,
          shade,
          'notes-$mode',
        );
      });
    });

    testWidgets('rows dim the page as covers do: chats, $mode', (tester) async {
      await PhoneTour.run(tester, screen: _screen, appearance: mode, (
        tour,
      ) async {
        await tour.tap('Chats');
        await tour.tap('All chats');
        await tour.tap('The Last Light');
        await tour.settle(20);
        await hold(
          tour,
          find.textContaining('Is the keeper').hitTestable().first,
          shade,
          'chats-$mode',
        );
      });
    });
  }
}
