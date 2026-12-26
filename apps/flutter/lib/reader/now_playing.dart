import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import 'listening/heard_book.dart';

class NowPlaying {
  NowPlaying(this.player, this.chapter, this.cover) {
    _owner = this;
    channel.setMethodCallHandler(_command);
    player.addListener(_update);
    unawaited(_loadCover());
    _update();
  }

  static const channel = MethodChannel('wordperch/playback');
  static final shown = ValueNotifier(false);
  static NowPlaying? _owner;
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
      if (sendCover) 'artwork': ?_artwork,
    });
  }

  static double _seconds(Duration time) =>
      time.inMicroseconds / Duration.microsecondsPerSecond;

  void _send(String method, [Object? arguments]) => unawaited(
    channel.invokeMethod<void>(method, arguments).catchError((Object _) {}),
  );

  void dispose() {
    if (_closed) return;
    _closed = true;
    player.removeListener(_update);
    if (_owner != this) return;
    _owner = null;
    channel.setMethodCallHandler(null);
    if (_visible) _send('clear');
    shown.value = false;
  }
}
