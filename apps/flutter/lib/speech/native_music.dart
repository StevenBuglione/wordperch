import 'dart:async';

import 'package:flutter/services.dart';

import 'music_output.dart';

MusicOutput makeMusicOutput() =>
    (Zone.current[MusicOutput] as MusicOutput Function()?)?.call() ??
    NativeMusic();

Future<bool> soundOpens(MusicSound sound) async {
  final player = NativeMusic();
  try {
    return await player
        .load(sound)
        .timeout(const Duration(seconds: 5), onTimeout: () => true);
  } finally {
    player.dispose();
  }
}

class NativeMusic implements MusicOutput {
  NativeMusic() {
    _open[_id] = this;
    channel.setMethodCallHandler(_incoming);
  }
  static const channel = MethodChannel('wordperch/music');
  static final _open = <int, NativeMusic>{};
  static int _players = 0, _sounds = 0;

  final _id = ++_players;
  MusicSound? _sound;
  int _turn = 0;
  @override
  void Function(MusicSignal signal)? onSignal;
  @override
  void Function(double seconds, double? length)? onPlace;
  @override
  void Function(double seconds)? onSeek;

  static Future<Object?> _incoming(MethodCall call) async {
    final values = call.arguments as Map;
    if (values['player'] case final int id) {
      return _open[id]?._event(call.method, values);
    }
    if (values['seek'] case final num seconds) {
      for (final player in _open.values.toList()) {
        player.onSeek?.call(seconds.toDouble());
      }
      return null;
    }
    final signal = MusicSignal.values.asNameMap()[call.method];
    if (signal != null) {
      for (final player in _open.values.toList()) {
        player.onSignal?.call(signal);
      }
    }
    return null;
  }

  Future<Object?> _event(String name, Map<Object?, Object?> values) async {
    if (values['turn'] != _turn) return null;
    switch (name) {
      case 'read':
        return _read(values['from']! as int, values['count']! as int);
      case 'place':
        onPlace?.call(
          (values['seconds']! as num).toDouble(),
          (values['length'] as num?)?.toDouble(),
        );
      default:
        final signal = MusicSignal.values.asNameMap()[name];
        if (signal != null) onSignal?.call(signal);
    }
    return null;
  }

  Future<Uint8List?> _read(int from, int count) async {
    try {
      return await _sound?.read(from, count);
    } on Object catch (_) {
      return null;
    }
  }

  @override
  bool get adjusts => true;

  @override
  Future<bool> othersPlaying() async {
    try {
      return await channel.invokeMethod<bool>('othersPlaying') ?? false;
    } on Exception {
      return false;
    }
  }

  @override
  Future<bool> load(MusicSound sound) async {
    _drop();
    final turn = _turn = ++_sounds;
    _sound = sound;
    final found = await sound.open();
    if (turn != _turn) return false;
    try {
      return await channel.invokeMethod<bool>('load', {
            'player': _id,
            'turn': turn,
            'length': found.length,
            'type': found.type,
          }) ??
          false;
    } on Exception {
      return false;
    }
  }

  void _drop() {
    _turn = 0;
    _sound?.close();
    _sound = null;
  }

  void _tell(String name, [Map<String, Object?> values = const {}]) =>
      unawaited(
        channel
            .invokeMethod<void>(name, {'player': _id, ...values})
            .catchError((Object _) {}),
      );

  @override
  void play() => _tell('play');
  @override
  void pause() => _tell('pause');
  @override
  void seek(double seconds) => _tell('seek', {'seconds': seconds});
  @override
  void volume(double level) => _tell('volume', {'level': level});
  @override
  void rate(double times) => _tell('rate', {'times': times});

  @override
  void clear() {
    _drop();
    _tell('clear');
  }

  static const _drift = 2.0;
  MusicShown? _shown;
  final _since = Stopwatch();

  bool _same(MusicShown a, MusicShown b) =>
      a.title == b.title &&
      a.artist == b.artist &&
      identical(a.cover, b.cover) &&
      a.playing == b.playing &&
      a.more == b.more &&
      a.length == b.length &&
      (a.seconds +
                  (a.playing ? _since.elapsedMilliseconds / 1000 : 0) -
                  b.seconds)
              .abs() <
          _drift;

  @override
  void show(MusicShown? shown) {
    final before = _shown;
    if (shown == null) {
      _shown = null;
      if (before != null) _tell('hide');
      return;
    }
    if (before != null && _same(before, shown)) return;
    _shown = shown;
    _since
      ..reset()
      ..start();
    _tell('show', {
      'title': shown.title,
      'artist': shown.artist,
      if (before == null || !identical(before.cover, shown.cover))
        'cover': shown.cover ?? Uint8List(0),
      'playing': shown.playing,
      'more': shown.more,
      'seconds': shown.seconds,
      'length': shown.length,
      'nextLabel': shown.next,
      'playLabel': shown.play,
      'pauseLabel': shown.pause,
      'heading': shown.heading,
      'backLabel': shown.back,
      'aheadLabel': shown.ahead,
    });
  }

  @override
  void dispose() {
    _drop();
    onSignal = null;
    onPlace = null;
    onSeek = null;
    _tell('dispose');
    final _ = _open.remove(_id);
    if (_open.isEmpty) channel.setMethodCallHandler(null);
  }
}
