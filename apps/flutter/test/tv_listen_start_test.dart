import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/details.dart';
import 'package:wordperch_playground/reader/front/couch/reading_lane.dart';
import 'package:wordperch_playground/reader/listen_tv.dart';
import 'package:wordperch_playground/reader/reading_page.dart';
import 'package:wordperch_playground/reader/shelves.dart';
import 'package:wordperch_playground/reader/tv/playing.dart';
import 'package:wordperch_playground/speech/native_music.dart';

import 'support/phone_tour.dart';
import 'support/tv_line.dart';
import 'support/tv_sofa.dart';

const ok = LogicalKeyboardKey.select;
const back = LogicalKeyboardKey.escape;
const play = LogicalKeyboardKey.mediaPlayPause;

void main() {
  setUpAll(PhoneTour.loadFonts);

  void reads(TvSofa sofa) {
    expect(find.byType(TvListen), findsOneWidget);
    expect(sofa.controls.way, ReadingWay.listen);
    expect(sofa.controls.playing, isTrue);
  }

  Future<void> home(TvSofa sofa) async {
    await sofa.press(back);
    await sofa.tour.settle();
    expect(find.byType(ReadingPage), findsNothing);
  }

  testWidgets('Listen on Home reads aloud at once', (tester) async {
    await TvSofa.run(tester, (sofa) async {
      tester
          .widget<DiscoveryView>(find.byType(DiscoveryView))
          .listen(sofa.tour.book);
      await sofa.tour.settle();
      reads(sofa);
      await sofa.press(ok);
      expect(sofa.controls.playing, isFalse);
    });
  });

  testWidgets('Listen pauses when the TV app is left', (tester) async {
    final sent = <String>[];
    final messenger = tester.binding.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(NativeMusic.channel, (call) async {
      sent.add(call.method);
      return null;
    });
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setMode(ReadingWay.listen);
      await sofa.tour.settle();
      if (!sofa.controls.playing) await sofa.press(ok);
      reads(sofa);
      for (final state in [
        AppLifecycleState.inactive,
        AppLifecycleState.hidden,
        AppLifecycleState.paused,
      ]) {
        tester.binding.handleAppLifecycleStateChanged(state);
      }
      expect(sofa.controls.playing, isFalse);
      expect(sent, isNot(contains('show')));
      for (final state in [
        AppLifecycleState.hidden,
        AppLifecycleState.inactive,
        AppLifecycleState.resumed,
      ]) {
        tester.binding.handleAppLifecycleStateChanged(state);
      }
      await sofa.tour.settle();
      expect(sofa.controls.playing, isFalse);
    });
    messenger.setMockMethodCallHandler(NativeMusic.channel, null);
  }, variant: TargetPlatformVariant.only(TargetPlatform.android));

  testWidgets('Listen on the book page reads aloud at once', (tester) async {
    await TvSofa.run(tester, (sofa) async {
      await sofa.tour.visit(['book', 'test']);
      await sofa.tour.settle();
      final page = tester.widget<BookDetails>(find.byType(BookDetails));
      page.listen(page.book);
      await sofa.tour.settle();
      reads(sofa);
      await sofa.press(ok);
    });
  });

  testWidgets('Play on Home goes on reading after a pause in Listen', (
    tester,
  ) async {
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setMode(ReadingWay.listen);
      await sofa.tour.settle();
      if (!sofa.controls.playing) await sofa.press(ok);
      await sofa.press(ok);
      expect(sofa.controls.playing, isFalse);
      await home(sofa);
      await sofa.press(play);
      await sofa.tour.settle();
      reads(sofa);
      await sofa.press(ok);
    });
  });

  testWidgets('Play on Home opens a book in Focus without running ahead', (
    tester,
  ) async {
    await TvSofa.run(tester, (sofa) async {
      await sofa.open();
      sofa.controls.setMode(ReadingWay.focus);
      await sofa.tour.settle();
      await sofa.press(back);
      expect(find.byType(ReadingPage), findsOneWidget);
      await home(sofa);
      await sofa.press(play);
      await sofa.tour.settle();
      expect(sofa.controls.way, ReadingWay.focus);
      expect(sofa.controls.playing, isFalse);
    });
  });

  for (final way in ReadingWay.values) {
    final aloud = way == ReadingWay.listen;
    testWidgets('a card in Continue Reading goes on in ${way.name} '
        '${aloud ? 'aloud' : 'without a sound'}', (tester) async {
      await TvSofa.run(tester, (sofa) async {
        await sofa.open();
        sofa.controls.setMode(way);
        await sofa.tour.settle();
        if (sofa.controls.playing) await sofa.press(ok);
        expect(sofa.controls.playing, isFalse);
        for (var i = 0; i < 3; i++) {
          if (find.byType(ReadingPage).evaluate().isEmpty) break;
          await sofa.press(back);
          await sofa.tour.settle();
        }
        expect(find.byType(ReadingPage), findsNothing);
        final lane = tester.widget<ReadingLane>(find.byType(ReadingLane));
        lane.start(sofa.tour.book);
        await sofa.tour.settle();
        expect(find.byType(ReadingPage), findsOneWidget);
        expect(sofa.controls.way, way);
        expect(sofa.controls.playing, aloud);
        if (aloud) await sofa.press(ok);
      });
    });
  }

  testWidgets('Listen on a phone still waits for Play', (tester) async {
    await PhoneTour.run(tester, screen: const Size(393, 852), (tour) async {
      final home = tester.widget<DiscoveryView>(find.byType(DiscoveryView));
      home.listen(tour.book);
      await tour.settle();
      final page = tester.widget<ReadingPage>(find.byType(ReadingPage));
      expect(page.startListening, isTrue);
      expect(page.speaks, isFalse);
    });
  });

  void asked(
    String name,
    Future<void> Function(TvSofa sofa, Future<void> Function(String) say) body,
  ) => testWidgets(name, (tester) async {
    final line = TvLine();
    await TvSofa.run(tester, replies: line.replies(const {}), (sofa) async {
      await body(sofa, (action) async {
        line.say(action);
        await sofa.tour.settle(30);
      });
      if (sofa.session.onTv.value != null) sofa.controls.pause();
      await sofa.tour.settle();
    });
  });

  asked('a book that was playing on the phone goes on aloud', (
    sofa,
    say,
  ) async {
    await say('open:test:listen:on');
    reads(sofa);
    await say('pause');
    expect(sofa.controls.playing, isFalse);
    await say('play');
    reads(sofa);
  });

  asked('a book that rested on the phone waits in Listen for Play', (
    sofa,
    say,
  ) async {
    await say('open:test:listen');
    expect(find.byType(TvListen), findsOneWidget);
    expect(sofa.controls.way, ReadingWay.listen);
    expect(sofa.controls.playing, isFalse);
    await sofa.press(ok);
    reads(sofa);
  });

  for (final (way, spoken) in [
    ('listen:on', true),
    ('listen', false),
    ('focus', false),
  ]) {
    asked('$way from the phone brings back the book in the corner', (
      sofa,
      say,
    ) async {
      await sofa.open();
      sofa.controls.startListening();
      await sofa.tour.settle();
      await home(sofa);
      expect(find.byType(TvPlaying), findsOneWidget);
      await say('open:test:$way');
      expect(find.byType(ReadingPage), findsOneWidget);
      expect(find.byType(TvPlaying), findsNothing);
      expect(sofa.controls.way.name, way.split(':').first);
      expect(sofa.controls.playing, spoken);
    });
  }

  asked('a book that lies open goes on aloud only when the phone played', (
    sofa,
    say,
  ) async {
    await sofa.open();
    sofa.controls.setMode(ReadingWay.focus);
    await sofa.tour.settle();
    await say('open:test:listen');
    expect(sofa.controls.way, ReadingWay.listen);
    expect(sofa.controls.playing, isFalse);
    await say('open:test:listen:on');
    reads(sofa);
    await say('pause');
    expect(sofa.controls.playing, isFalse);
    await say('mode:focus');
    expect(sofa.controls.playing, isFalse);
    await say('mode:listen');
    reads(sofa);
  });

  asked('a book sent to be read by eye waits for the reader', (
    sofa,
    say,
  ) async {
    await say('open:test:focus');
    expect(sofa.controls.way, ReadingWay.focus);
    expect(sofa.controls.playing, isFalse);
  });
}
