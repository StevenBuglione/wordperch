import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:video_player/video_player.dart';

import '../../data/tv_film_player.dart';
import '../../data/watching.dart';

class InlineFilmPlayer extends ChangeNotifier implements FilmPlayer {
  VideoPlayerController? _film;
  bool _failed = false, _closed = false;
  List<FilmTrack> _sounds = const [];
  String? _sound;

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
  List<FilmTrack> get subtitles => const [];
  @override
  String? get subtitle => null;
  @override
  String? get line => null;

  @override
  Future<void> open(Uri address, {required Duration start}) async {
    await close();
    if (_closed) return;
    final film = VideoPlayerController.networkUrl(address);
    _film = film..addListener(notifyListeners);
    notifyListeners();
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
  Future<void> chooseSubtitles(String? id) async {}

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

FilmPlayer makeFilmPlayer({required bool couch}) =>
    couch && !kIsWeb && defaultTargetPlatform == TargetPlatform.android
    ? TvFilmPlayer()
    : InlineFilmPlayer();
