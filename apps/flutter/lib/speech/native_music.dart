import 'dart:async';

import 'package:flutter/services.dart';

import 'music_output.dart';

MusicOutput makeMusicOutput() =>
    (Zone.current[MusicOutput] as MusicOutput Function()?)?.call() ??
    NativeMusic();

Future<bool?> soundKnown(String type) =>
    NativeMusic.channel.invokeMethod<bool>('known', {'type': type});

OpensSound? get soundOpens => null;

class NativeMusic implements MusicOutput {
  NativeMusic() : this._();
  NativeMusic.film() : this._(film: true);
  NativeMusic.aloud() : this._(aloud: true);
  NativeMusic._({bool film = false, bool aloud = false})
    : _film = film,
      _aloud = aloud {
    if (_film) _held = this;
    _open[_id] = this;
    channel.setMethodCallHandler(_incoming);
  }
  static const channel = MethodChannel('wordperch/music');
  static final _open = <int, NativeMusic>{};
  static int _players = 0, _sounds = 0;
  static NativeMusic? _held;
  static bool _yields = false;
  final bool _film, _aloud;

  final _id = ++_players;
  MusicSound? _sound;
  int _turn = 0;
  @override
  void Function(MusicSignal signal)? onSignal;
  @override
  void Function(double seconds, double? length)? onPlace;
  @override
  void Function(double seconds)? onSeek;

  static List<NativeMusic> get _pressed => switch (_held) {
    final film? => [film],
    null when _yields => const [],
    null => _open.values.toList(),
  };

  static void yieldToFilm() {
    _yields = true;
    for (final player in _open.values) {
      if (player._last.any) player._tell('hide');
      player._last.forget();
    }
  }

  static void filmClosed() {
    _yields = false;
    _return();
  }

  static List<NativeMusic> _hearing(MusicSignal signal) => switch (signal) {
    MusicSignal.interrupted ||
    MusicSignal.resumed ||
    MusicSignal.unplugged => _open.values.toList(),
    MusicSignal.lost => [
      for (final player in _open.values)
        if (!player._film) player,
    ],
    _ => _pressed,
  };

  static Future<Object?> _incoming(MethodCall call) async {
    final values = call.arguments as Map;
    if (values['player'] case final int id) {
      return _open[id]?._event(call.method, values);
    }
    if (values['seek'] case final num seconds) {
      for (final player in _pressed) {
        player.onSeek?.call(seconds.toDouble());
      }
      return null;
    }
    final signal = MusicSignal.values.asNameMap()[call.method];
    if (signal != null) {
      for (final player in _hearing(signal)) {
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

  final _last = LastShown();
  MusicShown? _wished;

  @override
  void show(MusicShown? shown) {
    _wished = shown;
    if (shown == null) {
      if (_last.any) _tell('hide');
      return _last.forget();
    }
    if ((_held != null || _yields) && !_film) return _last.forget();
    if (_last.same(shown)) return;
    final newCover = _last.newCover(shown) || !_last.any;
    _last.keep(shown);
    _tell('show', {
      'title': shown.title,
      'artist': shown.artist,
      if (newCover) 'cover': shown.cover ?? Uint8List(0),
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
      'film': _film,
      'aloud': _aloud,
    });
  }

  static void _return() {
    _held = null;
    for (final player in _open.values) {
      player
        .._last.forget()
        ..show(player._wished);
    }
  }

  @override
  void dispose() {
    _drop();
    onSignal = null;
    onPlace = null;
    onSeek = null;
    final _ = _open.remove(_id);
    if (_held == this) _return();
    _tell('dispose');
    if (_open.isEmpty) channel.setMethodCallHandler(null);
  }
}
