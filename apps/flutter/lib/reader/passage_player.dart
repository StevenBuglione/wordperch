import 'dart:async';

import '../data/server_speech.dart';
import '../domain/server_voice.dart';
import '../domain/timed_reading.dart';
import '../speech/audio.dart';
import '../speech/speaker.dart';

class PassagePlayer {
  PassagePlayer(this.speech, this.output);
  final ServerSpeech speech;
  final AudioOutput output;
  final _loading =
      <Passage, ({Completer<void> cancel, Future<SpokenAudio> audio})>{};
  int _turn = 0;
  Timer? _coming;
  bool _exact = false;
  bool get exact => _exact;

  Future<SpokenAudio> _load(Passage passage) =>
      _loading.putIfAbsent(passage, () {
        final cancel = Completer<void>();
        final audio = speech.read(passage, cancel)..ignore();
        return (cancel: cancel, audio: audio);
      }).audio;

  void _keep(Set<Passage> wanted) => _loading.removeWhere((passage, load) {
    if (wanted.contains(passage)) return false;
    if (!load.cancel.isCompleted) load.cancel.complete();
    return true;
  });

  Future<bool> speak(
    Passage passage,
    String text,
    Boundary onWord, {
    List<Passage> ahead = const [],
  }) async {
    final turn = ++_turn;
    _coming?.cancel();
    output.stop();
    _keep({passage, ...ahead});
    final spoken = await _load(passage);
    if (turn != _turn) return false;
    ahead.forEach(_load);
    final words = withoutGaps(spoken.words, text, passage.start);
    _exact = words.isNotEmpty;
    return output.play(spoken.audio, spoken.type, (fraction, at) {
      if (turn != _turn) return;
      if (words.isNotEmpty) return _follow(words, at, passage.start, onWord);
      final word = wordAt(text, fraction);
      if (word != null) onWord(word.start, word.end);
    });
  }

  void _follow(List<SpokenWord> words, int at, int base, Boundary onWord) {
    _coming?.cancel();
    final now = wordSpokenAt(words, at);
    if (now != null) onWord(now.start - base, now.end - base);
    final next = wordSpokenAfter(words, at);
    if (next == null) return;
    _coming = Timer(
      Duration(milliseconds: next.from - at),
      () => _follow(words, next.from, base, onWord),
    );
  }

  void stop() {
    _turn++;
    _coming?.cancel();
    _keep(const {});
    output.stop();
  }

  void dispose() {
    stop();
    output.dispose();
  }
}
