import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/data/reading_settings.dart';
import 'package:wordperch_playground/reader/couch/music.dart';
import 'package:wordperch_playground/reader/couch/talk_page.dart';
import 'package:wordperch_playground/reader/library_session.dart';
import 'package:wordperch_playground/reader/listening/heard_page.dart';
import 'package:wordperch_playground/reader/music/reading_music.dart';
import 'package:wordperch_playground/reader/tv/panel.dart';
import 'package:wordperch_playground/reader/workspace.dart';

import 'support/audiobook.dart';
import 'support/couch.dart';
import 'support/music.dart';
import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/tv_sofa.dart';

const ok = LogicalKeyboardKey.select;
const down = LogicalKeyboardKey.arrowDown;
const right = LogicalKeyboardKey.arrowRight;
const menu = LogicalKeyboardKey.contextMenu;

void main() {
  setUpAll(PhoneTour.loadFonts);

  late Voice voice;

  void sofa(
    String name,
    Future<void> Function(TvSofa sofa, FakeOutput output) body, {
    String? step,
    double textScale = 1,
  }) => testWidgets(name, (tester) async {
    voice = Voice(tester);
    final outputs = <FakeOutput>[];
    await TvSofa.run(
      tester,
      (sofa) async {
        sofa.session.music.makeOutput = () {
          final output = FakeOutput();
          outputs.add(output);
          return output;
        };
        await sofa.open();
        await sofa.tour.settle(40);
        await body(sofa, outputs.isEmpty ? FakeOutput() : outputs.last);
      },
      music: RecordedMusic(step: step),
      textScale: textScale,
    );
  });

  Future<void> panel(TvSofa sofa) async {
    sofa.tour.start(openCouchMusic(sofa.tour.context, sofa.controls.r.music!));
    await sofa.tour.settle(20);
  }

  sofa('the panel stops, turns up and turns off the music', (
    sofa,
    output,
  ) async {
    final music = sofa.controls.r.music!;
    expect(music.playing, isTrue);
    await panel(sofa);
    List<String> lit() => Couch(sofa.tester).lit;
    expect(lit(), ['Pause music']);
    await sofa.press(ok);
    expect(music.playing, isFalse);
    expect(lit(), ['Play music']);
    await sofa.press(ok);
    await sofa.press(down, 2);
    expect(lit().single, startsWith('Music volume'));
    final before = output.level;
    await sofa.press(right, 2);
    await sofa.tour.settle(10);
    expect(output.level, greaterThan(before));
    expect(sofa.controls.r.look.musicVolume, closeTo(.7, .001));
    await sofa.press(down);
    await sofa.press(ok);
    await sofa.tour.settle(10);
    expect(music.on, isFalse);
  });

  testWidgets(
    'More has the music that plays under a recording',
    (tester) => TvSofa.run(tester, (sofa) async {
      final session =
          (tester.state(find.byType(Workspace)) as dynamic).session
              as LibrarySession;
      session.music.makeOutput = FakeOutput.new;
      final (book, _) = await openRecording(AudiobookServer());
      final music = ReadingMusic(
        session,
        book,
        book.id,
        words: (next: 'Next', play: 'Play', pause: 'Pause', heading: 'Music'),
      );
      session.playRecording!(book);
      await sofa.tour.settle(40);
      expect(find.byType(HeardPage), findsOneWidget);
      expect(music.playing, isTrue);
      if (book.playing) await sofa.press(ok);
      await sofa.press(down);
      await sofa.press(right, 2);
      await sofa.press(down);
      List<String> lit() => Couch(tester).lit;
      for (var i = 0; i < 4 && lit().single != 'Music'; i++) {
        await sofa.press(right);
      }
      expect(lit(), ['Music']);
      await sofa.press(ok);
      await sofa.tour.settle(20);
      expect(find.byType(CouchMusic), findsOneWidget);
      expect(lit(), ['Pause music']);
      await sofa.press(ok);
      expect(music.playing, isFalse);
      tester.widget<HeardPage>(find.byType(HeardPage)).close();
      await sofa.tour.settle(20);
    }, music: RecordedMusic(step: 'on')),
  );

  sofa('music is chosen for a book that has none', step: 'choose', (
    sofa,
    _,
  ) async {
    final music = sofa.controls.r.music!;
    expect(music.on, isFalse);
    await panel(sofa);
    expect(Couch(sofa.tester).lit, hasLength(1));
    await sofa.press(ok);
    await sofa.tour.settle(20);
    expect(music.playing, isTrue);
  });

  sofa('it is lower under the voice and silent during a question', (
    sofa,
    output,
  ) async {
    final tv = sofa.controls, full = output.level;
    expect(output.playing, isTrue);
    tv.startListening();
    await sofa.tour.settle(4);
    await voice.word(0, 3);
    await sofa.tour.settle(30);
    expect(tv.way, ReadingWay.listen);
    expect(output.level, lessThan(full / 2));
    await sofa.press(menu);
    await sofa.press(right, 5);
    expect(Couch(sofa.tester).lit, isNotEmpty);
    await sofa.press(ok);
    await sofa.tour.settle(30);
    expect(find.byType(CouchTalkPage), findsOneWidget);
    expect(output.playing, isFalse);
    await sofa.tester.binding.handlePopRoute();
    await sofa.tour.settle(30);
    expect(find.byType(CouchTalkPage), findsNothing);
    expect(output.playing, isTrue);
  });

  sofa('it stays low between two lines of a recap', (sofa, output) async {
    final tv = sofa.controls, full = output.level;
    tv.setMode(ReadingWay.listen);
    await sofa.tour.settle(20);
    final player = tv.voice!;
    final first = player.recite(tv.r.href, 0, 'One line.');
    await sofa.tour.settle(4);
    await voice.word(0, 3);
    await sofa.tour.settle(20);
    expect(output.level, lessThan(full / 2));
    await voice.done();
    expect(await first, isTrue);
    await sofa.tester.pump(const Duration(milliseconds: 900));
    expect(output.level, lessThan(full / 2));
    await sofa.tour.settle(60);
    expect(output.level, closeTo(full, .001));
  });

  sofa('the largest text fits the panel', textScale: 2, (sofa, _) async {
    await panel(sofa);
    expect(find.byType(TvLine), findsWidgets);
    expect(sofa.tester.takeException(), isNull);
  });
}
