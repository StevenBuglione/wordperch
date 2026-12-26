import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/tv/said.dart';
import 'package:wordperch_playground/speech/native_speaker.dart';

import 'support/music.dart';
import 'support/phone_tour.dart';
import 'support/reads_aloud.dart';
import 'support/tv_sofa.dart';

const ok = LogicalKeyboardKey.select;
const ready = 'Getting the voice ready…';

void main() {
  setUpAll(PhoneTour.loadFonts);

  void sofa(
    String name,
    Future<void> Function(TvSofa sofa, Voice voice, FakeOutput music) body,
  ) => testWidgets(name, (tester) async {
    final voice = Voice(tester)..queues = true;
    final outputs = <FakeOutput>[];
    await TvSofa.run(tester, (sofa) async {
      sofa.session.music.makeOutput = () {
        final output = FakeOutput();
        outputs.add(output);
        return output;
      };
      await sofa.open();
      await sofa.tour.settle(40);
      await body(sofa, voice, outputs.last);
    }, music: RecordedMusic());
  });

  TvSaid shown(TvSofa sofa) =>
      sofa.tester.widget<TvSaid>(find.byType(TvSaid).last);

  for (final wait in [
    const Duration(seconds: 3),
    const Duration(seconds: 18),
  ]) {
    sofa('a voice that takes ${wait.inSeconds} s keeps nobody guessing', (
      sofa,
      voice,
      music,
    ) async {
      final full = music.level;
      sofa.controls.startListening();
      await sofa.tour.settle(6);
      expect(voice.calls, contains('warm'));
      expect(voice.said, hasLength(1));
      expect(shown(sofa).now, isNotEmpty);
      expect(shown(sofa).spoken, isNull);

      await sofa.tester.pump(const Duration(seconds: 1));
      expect(find.text(ready), findsOneWidget);
      await sofa.tester.pump(wait - const Duration(seconds: 2));
      expect(find.text(ready), findsOneWidget);
      expect(music.level, full);
      expect(shown(sofa).spoken, isNull);
      expect(sofa.controls.voice!.error, isNull);

      await voice.word(0, 3);
      await sofa.tour.settle(20);
      expect(find.text(ready), findsNothing);
      expect(music.level, lessThan(full / 2));
      expect(shown(sofa).spoken, 3);
    });
  }

  sofa('OK stops a voice that is still waking', (sofa, voice, _) async {
    sofa.controls.startListening();
    await sofa.tour.settle(20);
    expect(find.text(ready), findsOneWidget);
    await sofa.press(ok);
    expect(find.text(ready), findsNothing);
    expect(find.text('Paused'), findsOneWidget);
    expect(sofa.controls.playing, isFalse);
    expect(
      voice.calls.lastIndexOf('stop'),
      greaterThan(voice.calls.lastIndexOf('speak')),
    );
    expect(voice.prepared.last, voice.said.last);
  });

  sofa('a voice that never comes says so', (sofa, _, music) async {
    final full = music.level;
    sofa.controls.startListening();
    await sofa.tour.settle(20);
    await sofa.tester.pump(const Duration(seconds: 46));
    await sofa.tour.settle(4);
    expect(find.text(ready), findsNothing);
    expect(sofa.controls.voice!.error, isNotNull);
    expect(music.level, full);
  });

  sofa('a voice without words still lowers the music', (
    sofa,
    voice,
    music,
  ) async {
    final full = music.level;
    sofa.controls.startListening();
    await sofa.tour.settle(6);
    await voice.begin();
    await sofa.tester.pump(const Duration(milliseconds: 500));
    expect(music.level, full);
    await sofa.tour.settle(40);
    expect(music.level, lessThan(full / 2));
  });

  sofa('the next sentence is waiting before this one ends', (
    sofa,
    voice,
    music,
  ) async {
    sofa.controls.startListening();
    await sofa.tour.settle(6);
    await voice.word(0, 3);
    final next = voice.next!;
    expect(next['text'], isNot(voice.said.first));
    await sofa.tour.settle(20);
    final low = music.level;
    await voice.done();
    await voice.word(0, 2, turn: next['turn']! as int);
    await sofa.tour.settle(6);
    expect(voice.calls.where((call) => call == 'speak'), hasLength(1));
    expect(voice.calls.last, 'follow');
    expect(voice.said.last, next['text']);
    expect(shown(sofa).now, next['text']);
    expect(music.level, low);
  });

  testWidgets('words that come early are kept for their sentence', (
    tester,
  ) async {
    final voice = Voice(tester)..queues = true;
    final speaker = NativeSpeaker();
    addTearDown(speaker.dispose);
    final first = speaker.speakOn('One.', 1, null, (_, _) {}, ahead: 'Two.');
    await tester.pump();
    final turn = voice.next!['turn']! as int;
    await voice.word(0, 3, turn: turn);
    await voice.done();
    expect(await first, isTrue);
    final heard = <int>[];
    final second = speaker.speakOn('Two.', 1, null, (_, end) => heard.add(end));
    await tester.pump();
    expect(heard, [3]);
    await voice.done();
    expect(await second, isTrue);
    expect(voice.calls.where((call) => call == 'speak'), hasLength(1));
  });

  testWidgets('a machine that keeps no queue is asked for each sentence', (
    tester,
  ) async {
    final voice = Voice(tester);
    final speaker = NativeSpeaker();
    addTearDown(speaker.dispose);
    final first = speaker.speakOn('One.', 1, null, (_, _) {}, ahead: 'Two.');
    await tester.pump();
    await voice.done();
    expect(await first, isTrue);
    final second = speaker.speakOn('Two.', 1, null, (_, _) {});
    await tester.pump();
    expect(voice.calls.where((call) => call == 'speak'), hasLength(2));
    await voice.done();
    expect(await second, isTrue);
  });
}
