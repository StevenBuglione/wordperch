import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoTextField;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/recorded_book.dart';
import 'package:wordperch_playground/reader/server/settings_list.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/audiobook.dart';
import 'support/chapter_desk.dart';
import 'support/phone_tour.dart';

Finder _line(String title) => find.byWidgetPredicate(
  (widget) => widget is SettingsLine && widget.title == title,
);

void main() {
  setUpAll(PhoneTour.loadFonts);

  Future<void> opened(
    WidgetTester tester,
    ChapterDesk desk,
    Future<void> Function(PhoneTour tour, Ear ear, RecordedBook book) body, {
    String state = 'owner',
  }) => PhoneTour.run(
    tester,
    screen: const Size(402, 874),
    state: state,
    replies: {'*': desk.answer},
    (tour) async {
      final session =
          (tester.state(find.byType(Workspace)) as dynamic).session
              as LibrarySession;
      final ear = Ear();
      final book = await RecordedBook.open(
        session.recordings,
        'night-ferry',
        await plainSettings(),
        output: ear,
      );
      session.playRecording!(book);
      await tour.settle(24);
      book.toggle();
      await tour.settle(4);
      ear.hear(12);
      await tour.settle(4);
      await tour.tap('More');
      await body(tour, ear, book);
      book.pause();
      await tour.settle(4);
    },
  );

  Future<void> choose(PhoneTour tour, String chapter, String action) async {
    await tour.tester.tap(_line(chapter));
    await tour.settle(20);
    await tour.tester.tap(find.text(action));
    await tour.settle(24);
  }

  testWidgets('an admin corrects chapters while the recording plays', (
    tester,
  ) async {
    final desk = ChapterDesk();
    await opened(tester, desk, (tour, ear, book) async {
      await tour.tap('Correct chapters…');
      await tour.settle(20);
      expect(
        tester.widget<SettingsLine>(_line('The Pier')).detail,
        'You’re here, at 0:12',
      );
      expect(find.bySemanticsLabel('Undo'), findsNothing);

      await tester.tap(_line('Part 2 of 3'));
      await tour.settle(20);
      await tester.tap(find.text('Rename…'));
      await tour.settle(20);
      expect(
        tester
            .widget<CupertinoTextField>(find.byType(CupertinoTextField))
            .controller
            ?.text,
        isEmpty,
      );
      await tester.enterText(find.byType(CupertinoTextField), ' Open  sea ');
      await tester.tap(find.text('Save'));
      await tour.settle(24);
      expect(desk.sent.last, {
        'version': 'v1',
        'revision': 0,
        'kind': 'title',
        'chapter': 1,
        'title': 'Open sea',
      });
      expect(book.chapters[1].name, 'Open sea');
      expect(book.playing, isTrue);

      ear.hear(14.5);
      await tour.settle(4);
      await choose(tour, 'Open sea', 'Start where I am');
      expect(desk.sent.last, {
        'version': 'v1',
        'revision': 1,
        'kind': 'start',
        'chapter': 1,
        'startMs': 14500,
      });
      expect(book.chapterHere, 1);
      expect(
        tester.widget<SettingsLine>(_line('Open sea')).detail,
        'You’re here, at 0:00',
      );

      await tester.tap(_line('The Crossing'));
      await tour.settle(20);
      expect(find.text('Start where I am'), findsNothing);
      expect(find.text('Remove'), findsNothing);
      await tester.tapAt(const Offset(20, 840));
      await tour.settle(20);

      await choose(tour, 'Open sea', 'Remove');
      expect(_line('Open sea'), findsNothing);
      expect(book.chapters.length, 2);
      await tester.tap(find.bySemanticsLabel('Undo'));
      await tour.settle(24);
      expect(desk.sent.last, {'version': 'v1', 'revision': 3, 'kind': 'undo'});
      expect(_line('Open sea'), findsOne);
      expect(ear.sounds.length, 1);
    });
  });

  testWidgets('chapters changed somewhere else are shown anew', (tester) async {
    final desk = ChapterDesk()..elsewhere = true;
    await opened(tester, desk, (tour, ear, book) async {
      await tour.tap('Correct chapters…');
      await tour.settle(20);
      await choose(tour, 'Part 2 of 3', 'Remove');
      expect(_line('Part 2 of 3'), findsOne);
      expect(_line('Quay'), findsOne);
      await tour.settle(200);
    });
  });

  testWidgets('a reader isn’t offered it', (tester) async {
    await opened(tester, ChapterDesk(), (tour, ear, book) async {
      expect(find.text('Correct chapters…'), findsNothing);
      expect(find.text('Close book'), findsOne);
      await tester.tapAt(const Offset(200, 200));
      await tour.settle(20);
    }, state: 'reader');
  });
}
