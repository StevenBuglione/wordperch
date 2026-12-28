import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../speech/music_output.dart';
import '../speech/native_music.dart';
import 'listening/heard_book.dart';

OutsideControls? filmOutside() => NowPlaying.supported
    ? FilmNowPlaying()
    : !kIsWeb && defaultTargetPlatform == TargetPlatform.android
    ? NativeMusic.film()
    : null;

OutsideControls? voiceOutside() =>
    !kIsWeb && defaultTargetPlatform == TargetPlatform.android
    ? NativeMusic.aloud()
    : null;

class NowPlaying {
  NowPlaying(this.player, this.chapter, this.cover) {
    _owner = this;
    if (_film == null) channel.setMethodCallHandler(_command);
    player.addListener(_update);
    unawaited(_loadCover());
    _update();
  }

  static const channel = MethodChannel('wordperch/playback');
  static final shown = ValueNotifier(false);
  static NowPlaying? _owner;
  static FilmNowPlaying? _film;
  static bool get supported =>
      !kIsWeb && defaultTargetPlatform == TargetPlatform.iOS;
  static const _saveEvery = Duration(seconds: 30);

  final HeardBook player;
  final String Function() chapter;
  final Future<Uint8List?> Function() cover;
  final _saved = Stopwatch()..start();
  Uint8List? _artwork;
  Object? _shown;
  bool _interrupted = false, _visible = false, _closed = false;
  bool _followsFilm = false;

  Future<void> _loadCover() async {
    _artwork = await cover();
    if (_closed) return;
    _shown = null;
    _update();
  }

  Future<void> _command(MethodCall call) async {
    if (_closed) return;
    switch (call.method) {
      case 'play':
        _resume();
      case 'pause':
        _pause();
      case 'toggle':
        player.canPause ? _pause() : _resume();
      case 'interrupted':
        _interrupted = player.canPause;
        if (_interrupted) player.pause();
      case 'resume':
        if (_interrupted) _resume();
      case 'skip':
        player.jump((call.arguments as num).toDouble());
      case 'seek':
        player.seek((call.arguments as num).toDouble().clamp(0, 1));
    }
  }

  void _resume() {
    _interrupted = false;
    player.music?.carryOn();
    if (!player.canPause) player.toggle();
  }

  void _pause() {
    _interrupted = false;
    player.music?.rest();
    player.pause();
    unawaited(_save());
  }

  Future<void> _save() async {
    _saved.reset();
    try {
      await player.save();
    } on Object catch (_) {}
  }

  void _update() {
    if (_film != null) return;
    final playing = player.canPause;
    if (!playing && !_visible) return;
    final next = (player.moment, playing, player.rate, _artwork);
    if (next == _shown) return;
    final sendCover = _shown == null;
    _shown = next;
    _visible = true;
    shown.value = true;
    if (playing && _saved.elapsed > _saveEvery) unawaited(_save());
    final time = player.timeAt();
    _send('show', {
      'title': chapter(),
      'book': player.title,
      'author': player.author,
      'playing': player.playing,
      if (time != null) ...{
        'elapsed': _seconds(time.gone),
        'duration': _seconds(time.whole),
      },
      'rate': player.rate,
      'back': player.backBy,
      'ahead': player.aheadBy,
      if (sendCover)
        'artwork': ?_artwork ?? (_followsFilm ? Uint8List(0) : null),
    });
  }

  static double _seconds(Duration time) =>
      time.inMicroseconds / Duration.microsecondsPerSecond;

  static void _send(String method, [Object? arguments]) => unawaited(
    channel.invokeMethod<void>(method, arguments).catchError((Object _) {}),
  );

  void dispose() {
    if (_closed) return;
    _closed = true;
    player.removeListener(_update);
    if (_owner != this) return;
    _owner = null;
    if (_film != null) return;
    _clear(sent: _visible);
  }

  static void _clear({required bool sent}) {
    channel.setMethodCallHandler(null);
    if (sent) _send('clear');
    shown.value = false;
  }

  static void _take(FilmNowPlaying film) {
    _film = film;
    NativeMusic.yieldToFilm();
    channel.setMethodCallHandler(film._command);
    shown.value = true;
  }

  static void _giveBack(FilmNowPlaying film) {
    if (_film != film) return;
    _film = null;
    final book = _owner;
    if (book == null || !book._visible) {
      _clear(sent: true);
      if (book != null) channel.setMethodCallHandler(book._command);
      NativeMusic.filmClosed();
      return;
    }
    channel.setMethodCallHandler(book._command);
    book
      .._shown = null
      .._followsFilm = true
      .._update();
    NativeMusic.filmClosed();
  }
}

class FilmNowPlaying implements OutsideControls {
  FilmNowPlaying() {
    NowPlaying._take(this);
  }
  @override
  void Function(MusicSignal signal)? onSignal;
  @override
  void Function(double seconds)? onSeek;
  final _last = LastShown();
  double? _length;

  Future<void> _command(MethodCall call) async {
    final value = call.arguments;
    switch ((call.method, value)) {
      case ('skip', final num seconds):
        onSignal?.call(seconds < 0 ? MusicSignal.back : MusicSignal.ahead);
      case ('seek', final num share):
        if (_length case final length?) onSeek?.call(share * length);
      case ('play', _):
        onSignal?.call(MusicSignal.play);
      case ('pause', _):
        onSignal?.call(MusicSignal.pause);
      case ('toggle', _):
        onSignal?.call(MusicSignal.toggle);
      case ('interrupted', _):
        onSignal?.call(MusicSignal.interrupted);
    }
  }

  @override
  void show(MusicShown? next) {
    if (next == null || _last.same(next)) return;
    final newCover = _last.newCover(next) || !_last.any;
    _last.keep(next);
    _length = next.length;
    NowPlaying._send('show', {
      'title': next.title,
      'book': next.artist,
      'playing': next.playing,
      'elapsed': next.seconds,
      'duration': next.length,
      'rate': 1.0,
      'back': 10,
      'ahead': 10,
      'film': true,
      if (newCover) 'artwork': next.cover ?? Uint8List(0),
    });
  }

  @override
  void dispose() {
    onSignal = null;
    onSeek = null;
    NowPlaying._giveBack(this);
  }
}
