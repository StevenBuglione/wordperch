import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../data/catalog.dart';
import 'listen_controller.dart';

class NowPlaying {
  NowPlaying(this.player, this.book, this.chapter, this.cover) {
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
  static const _wordsASecond = 170 / 60;
  static const _saveEvery = Duration(seconds: 30);

  final ListenController player;
  final CatalogBook book;
  final String Function(int section) chapter;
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
        final words = player.track.words.length;
        if (words == 0) return;
        final seconds = (call.arguments as num).toDouble();
        player.seek(
          (player.position + seconds * _wordsASecond * player.rate / words)
              .clamp(0, 1),
        );
      case 'seek':
        player.seek((call.arguments as num).toDouble().clamp(0, 1));
    }
  }

  void _resume() {
    _interrupted = false;
    player.r.music?.carryOn();
    if (!player.canPause) player.toggle();
  }

  void _pause() {
    _interrupted = false;
    player.r.music?.rest();
    player.pause();
    unawaited(_save());
  }

  Future<void> _save() async {
    _saved.reset();
    try {
      await player.r.save();
    } on Object catch (_) {}
  }

  void _update() {
    final r = player.r;
    final track = player.track;
    final playing = player.canPause;
    if (!playing && !_visible) return;
    final next = (
      r.section,
      track.sentence(r.offset),
      playing,
      player.rate,
      _artwork,
    );
    if (next == _shown) return;
    final sendCover = _shown == null;
    _shown = next;
    _visible = true;
    shown.value = true;
    if (playing && _saved.elapsed > _saveEvery) unawaited(_save());
    _send('show', {
      'title': chapter(r.section),
      'book': book.title,
      'author': book.author,
      'playing': player.playing,
      'elapsed': track.word(r.offset) / _wordsASecond,
      'duration': track.words.length / _wordsASecond,
      'rate': player.rate,
      if (sendCover) 'artwork': ?_artwork,
    });
  }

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
    shown.value = false;
    if (_visible) _send('clear');
  }
}
