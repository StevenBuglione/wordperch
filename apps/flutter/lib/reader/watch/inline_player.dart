import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:video_player/video_player.dart';

import '../../data/films.dart';
import '../../data/tv_film_player.dart';
import '../../data/watching.dart';

typedef FilmWords = Future<List<VideoSubtitleTrack>> Function(Uri film);

class InlineFilmPlayer extends ChangeNotifier implements FilmPlayer {
  InlineFilmPlayer(this._words);
  final FilmWords _words;
  VideoPlayerController? _film;
  bool _failed = false, _closed = false;
  List<FilmTrack> _sounds = const [];
  String? _sound;
  List<VideoSubtitleTrack> _spoken = const [];
  String? _subtitle;

  VideoPlayerController? get film => _film;
  VideoPlayerValue? get _now => _film?.value;

  @override
  FilmState get state => switch (_now) {
    _ when _failed => FilmState.failed,
    final now? when now.hasError => FilmState.failed,
    final now? when now.isInitialized =>
      now.isCompleted
          ? FilmState.ended
          : now.isPlaying
          ? now.isBuffering
                ? FilmState.waiting
                : FilmState.playing
          : FilmState.paused,
    _ => FilmState.opening,
  };

  @override
  Duration get at => _now?.position ?? Duration.zero;
  @override
  Duration? get length => switch (_now?.duration) {
    final length? when length > Duration.zero => length,
    _ => null,
  };
  @override
  List<FilmTrack> get sounds => _sounds;
  @override
  String? get sound => _sound;
  @override
  List<FilmTrack> get subtitles => [
    for (final one in _spoken)
      (id: one.id, name: one.name_, language: one.language),
  ];
  @override
  String? get subtitle => _subtitle;
  @override
  String? get line {
    final now = at.inMilliseconds;
    final chosen = _spoken.where((one) => one.id == _subtitle).firstOrNull;
    final said = [
      for (final line in chosen?.lines ?? const <VideoLine>[])
        if (line.startMs <= now && now < line.endMs) line.text,
    ];
    return said.isEmpty ? null : said.join('\n');
  }

  @override
  Future<void> open(Uri address, {required Duration start}) async {
    await close();
    if (_closed) return;
    final film = VideoPlayerController.networkUrl(address);
    _film = film..addListener(notifyListeners);
    notifyListeners();
    unawaited(_readWords(address, film));
    try {
      await film.initialize();
      if (_film != film) return;
      if (start > Duration.zero) await film.seekTo(start);
      if (_film != film) return;
      await film.play();
      await _hearSounds(film);
    } on PlatformException {
      if (_film != film) return;
      _failed = true;
      notifyListeners();
    }
  }

  Future<void> _readWords(Uri address, VideoPlayerController film) async {
    final found = await _words(address);
    if (_film != film || found.isEmpty) return;
    _spoken = found;
    notifyListeners();
  }

  Future<void> _hearSounds(VideoPlayerController film) async {
    if (!film.isAudioTrackSupportAvailable()) return;
    try {
      final found = await film.getAudioTracks();
      if (_film != film) return;
      _sounds = [
        for (final one in found)
          (id: one.id, name: one.label, language: one.language),
      ];
      _sound = found.where((one) => one.isSelected).firstOrNull?.id;
      notifyListeners();
    } on PlatformException {
      _sounds = const [];
    }
  }

  @override
  Future<void> play() async => _film?.play();
  @override
  Future<void> pause() async => _film?.pause();
  @override
  Future<void> seek(Duration at) async => _film?.seekTo(at);
  @override
  Future<void> chooseSubtitles(String? id) async {
    _subtitle = id;
    notifyListeners();
  }

  @override
  Future<void> chooseSound(String id) async {
    final film = _film;
    if (film == null) return;
    await film.selectAudioTrack(id);
    if (_film == film) await _hearSounds(film);
  }

  @override
  Future<void> close() async {
    final film = _film;
    _film = null;
    _failed = false;
    _sounds = const [];
    _sound = null;
    _spoken = const [];
    _subtitle = null;
    if (film == null) return;
    film.removeListener(notifyListeners);
    notifyListeners();
    await film.dispose();
  }

  @override
  void notifyListeners() {
    if (!_closed) super.notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}

FilmPlayer makeFilmPlayer(FilmWords words, {required bool couch}) =>
    couch && !kIsWeb && defaultTargetPlatform == TargetPlatform.android
    ? TvFilmPlayer()
    : InlineFilmPlayer(words);
