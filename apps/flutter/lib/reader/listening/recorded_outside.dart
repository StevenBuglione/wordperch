import 'dart:async';
import 'dart:typed_data';

import '../../speech/music_output.dart';
import '../now_playing.dart';
import 'heard_book.dart';

typedef OutsideWords = ({
  String? Function() chapter,
  String play,
  String pause,
  String back,
  String ahead,
  String heading,
});

MusicShown shownOutside(
  HeardBook book,
  OutsideWords words, {
  required bool playing,
  required Uint8List? cover,
}) {
  double seconds(Duration time) => time.inMilliseconds / 1000 / book.rate;
  final time = book.timeAt(), chapter = words.chapter();
  return (
    title: chapter ?? book.title,
    artist: chapter == null ? book.author : book.title,
    cover: cover,
    playing: playing,
    more: false,
    seconds: time == null ? 0 : seconds(time.gone),
    length: time == null ? null : seconds(time.whole),
    next: '',
    play: words.play,
    pause: words.pause,
    heading: words.heading,
    back: words.back,
    ahead: words.ahead,
  );
}

class RecordedOutside {
  RecordedOutside(this._book, this._output);
  final HeardBook _book;
  final MusicOutput _output;
  NowPlaying? _surface;
  OutsideWords? _words;
  Uint8List? _cover;
  bool _started = false, _closed = false;
  static const coverSize = 600;

  bool get shows => _started && (_words != null || _surface != null);

  void open(NowPlaying Function() surface, OutsideWords words) {
    if (NowPlaying.supported) {
      _surface ??= surface();
      return;
    }
    final first = _words == null;
    _words = words;
    if (first) unawaited(_find());
  }

  Future<void> _find() async {
    _cover = await _book.cover(coverSize);
    update();
  }

  void update() {
    final words = _words;
    _started |= _book.playing;
    if (words == null || !_started || _closed) return;
    _output.show(
      shownOutside(_book, words, playing: _book.playing, cover: _cover),
    );
  }

  void dispose() {
    _closed = true;
    _surface?.dispose();
  }
}
