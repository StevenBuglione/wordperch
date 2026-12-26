import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/heard_book.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/tv/playing.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/phone_tour.dart';
import 'support/recording.dart';
import 'support/tv_sofa.dart';

void main() {
  setUpAll(PhoneTour.loadFonts);

  testWidgets(
    'a recording plays on over Home and the play key holds it',
    (tester) => TvSofa.run(tester, (sofa) async {
      final session =
          (tester.state(find.byType(Workspace)) as dynamic).session
              as LibrarySession;
      final book = Recording(names: const ['Harbour', 'Open sea'])
        ..chapterHere = 0
        ..playing = true;
      session.playRecording!(book);
      await sofa.tour.settle(20);
      expect(find.byType(HeardPage), findsOneWidget);
      await sofa.press(LogicalKeyboardKey.mediaPlay);
      expect(book.playing, isTrue);
      await sofa.press(LogicalKeyboardKey.mediaPause);
      expect(book.playing, isFalse);
      await sofa.press(LogicalKeyboardKey.mediaPlay);
      await sofa.press(LogicalKeyboardKey.mediaFastForward);
      await sofa.press(LogicalKeyboardKey.mediaRewind);
      expect(book.asked, [1, -1]);
      book.asked.clear();
      await sofa.press(LogicalKeyboardKey.escape);
      await sofa.tour.settle(20);
      expect(find.byType(HeardPage), findsNothing);
      expect(find.byType(TvPlaying), findsOneWidget);
      expect(book.playing, isTrue);

      await sofa.press(LogicalKeyboardKey.mediaPlayPause);
      await sofa.tour.settle(6);
      expect(book.playing, isFalse);
      await sofa.press(LogicalKeyboardKey.mediaPlay);
      expect(book.playing, isTrue);
      await sofa.press(LogicalKeyboardKey.mediaFastForward);
      expect(book.asked, [1]);

      session.playRecording!(book);
      await sofa.tour.settle(20);
      expect(find.byType(TvPlaying), findsNothing);
      expect(find.byType(HeardPage), findsOneWidget);
      tester.widget<HeardPage>(find.byType(HeardPage)).close();
      await sofa.tour.settle(20);
      expect(book.gone, isTrue);
      expect(find.byType(TvPlaying), findsNothing);
    }),
  );

  testWidgets(
    'a recording that can’t be played leaves nothing behind',
    (tester) => TvSofa.run(tester, (sofa) async {
      final session =
          (tester.state(find.byType(Workspace)) as dynamic).session
              as LibrarySession;
      final book = Recording(names: const ['Harbour', 'Open sea'])
        ..refusal = HeardRefusal.protected;
      session.playRecording!(book);
      await sofa.tour.settle(20);
      expect(find.byType(HeardPage), findsOneWidget);
      await sofa.press(LogicalKeyboardKey.escape);
      await sofa.tour.settle(20);
      expect(find.byType(HeardPage), findsNothing);
      expect(find.byType(TvPlaying), findsNothing);
      expect(book.gone, isTrue);
    }),
  );
}
