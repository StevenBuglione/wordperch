import 'dart:async';
import 'dart:typed_data';

import '../../data/films.dart';
import '../../data/watching.dart';
import '../../speech/music_output.dart';
import '../i18n/language.dart';
import '../now_playing.dart';
import '../sounding.dart';
import 'film_on_tv.dart';
import 'picture.dart';
import 'words.dart';

class FilmOutside {
  FilmOutside(this._film, this._films, this._sounding)
    : _controls = filmOutside() {
    _controls
      ?..onSignal = _pressed
      ..onSeek = _seek;
    _watching.addListener(_show);
  }
  final FilmOnTv _film;
  final Films _films;
  final Sounding _sounding;
  final OutsideControls? _controls;
  ReaderStrings? _words;
  String? _pictured;
  Uint8List? _cover;
  bool _started = false, _closed = false;
  static const _coverSize = 600.0;

  Watching get _watching => _film.watching;

  void speak(ReaderStrings words) {
    _words = words;
    _show();
  }

  void _show() {
    final words = _words, card = _watching.card;
    _started |= _film.plays;
    if (_controls == null || _closed || words == null || card == null) return;
    if (!_started) return;
    if (_pictured != card.work) unawaited(_find(card));
    final name = filmName(words, card);
    _controls.show((
      title: card.title,
      artist: name == card.title ? null : name,
      cover: _cover,
      playing: _film.plays,
      more: false,
      seconds: _watching.at.inMilliseconds / 1000,
      length: switch (_watching.length) {
        final length? => length.inMilliseconds / 1000,
        null => null,
      },
      next: '',
      play: words.settingsPlay,
      pause: words.readerPlaybackPause,
      heading: words.musicTitle,
      back: words.watchBackTen,
      ahead: words.watchForwardTen,
    ));
  }

  Future<void> _find(VideoCard card) async {
    _pictured = card.work;
    _cover = null;
    final picture = FilmPicture.among(card.pictures, FilmPicture.stills);
    if (picture == null) return;
    final found = await _films.picture(
      card.work,
      picture,
      Films.widthFor(_coverSize),
    );
    if (_closed || found == null || _pictured != card.work) return;
    _cover = found.bytes;
    _show();
  }

  void _pressed(MusicSignal signal) {
    switch (signal) {
      case MusicSignal.play:
        _does('play');
      case MusicSignal.toggle:
        _does(_film.plays ? 'pause' : 'play');
      case MusicSignal.pause ||
          MusicSignal.interrupted ||
          MusicSignal.unplugged:
        if (_film.plays || _watching.nextIn != null) _does('pause');
      case MusicSignal.back:
        _does('back');
      case MusicSignal.ahead:
        _does('forward');
      case MusicSignal.ended ||
          MusicSignal.failed ||
          MusicSignal.waiting ||
          MusicSignal.sounding ||
          MusicSignal.resumed ||
          MusicSignal.lost ||
          MusicSignal.next:
        return;
    }
  }

  void _seek(double seconds) => _does('seek', '${seconds.round()}');

  void _does(String word, [String rest = '']) {
    if (_watching.trouble != null) return;
    if (word == 'play') _sounding.hush();
    unawaited(_film.does(word, rest));
  }

  void dispose() {
    _closed = true;
    _watching.removeListener(_show);
    _controls?.dispose();
  }
}
