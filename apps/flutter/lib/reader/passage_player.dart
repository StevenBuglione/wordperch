import 'dart:async';

import '../data/server_speech.dart';
import '../domain/server_voice.dart';
import '../speech/audio.dart';
import '../speech/speaker.dart';

class PassagePlayer {
  PassagePlayer(this.speech, this.output);
  final ServerSpeech speech;
  final AudioOutput output;
  final _loading =
      <Passage, ({Completer<void> cancel, Future<SpokenAudio> audio})>{};
  int _turn = 0;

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
    output.stop();
    _keep({passage, ...ahead});
    final spoken = await _load(passage);
    if (turn != _turn) return false;
    ahead.forEach(_load);
    return output.play(spoken.audio, spoken.type, (fraction) {
      final word = wordAt(text, fraction);
      if (turn == _turn && word != null) onWord(word.start, word.end);
    });
  }

  void stop() {
    _turn++;
    _keep(const {});
    output.stop();
  }

  void dispose() {
    stop();
    output.dispose();
  }
}
