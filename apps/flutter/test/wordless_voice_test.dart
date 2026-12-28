import 'package:flutter_test/flutter_test.dart';
import 'package:wordperch_playground/reader/listen_controller.dart';
import 'package:wordperch_playground/reader/reading_session.dart';
import 'package:wordperch_playground/speech/speaker.dart';
import 'package:wordperch_playground/studio/fixture.dart';

class _Wordless implements Speaker {
  @override
  Future<List<SpeechVoice>> voices() async => [];
  @override
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  }) => Future.delayed(const Duration(seconds: 1), () => true);

  @override
  void stop() {}
  @override
  void dispose() {}
}

void main() {
  testWidgets('the place moves on with a voice that reports no words', (
    t,
  ) async {
    final r = await ReadingSession.open(fixture(), 'u', 'test', null);
    final player = ListenController(r, engine: _Wordless());
    final shown = <int>[];
    player.addListener(() {
      if (shown.isEmpty || shown.last != r.offset) shown.add(r.offset);
    });
    final ends = [for (final s in player.track.sentences.take(3)) s.end];
    player.toggle();
    await t.pump();
    for (var i = 0; i < 3; i++) {
      await t.pump(const Duration(seconds: 1));
    }
    expect(player.playing, isTrue);
    expect(shown, [0, ...ends]);
    player.pause();
    await t.pump(const Duration(seconds: 1));
    player.dispose();
    r.dispose();
  });
}
