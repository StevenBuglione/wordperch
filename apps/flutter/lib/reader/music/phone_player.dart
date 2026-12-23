import 'dart:async';
import 'dart:typed_data';

import '../../data/api.dart' show ApiFailure;
import '../../data/music_shelf.dart';
import '../../data/track_stream.dart';
import '../../domain/music.dart';
import '../../speech/music_output.dart';
import 'player.dart';

class PhonePlayer extends MusicPlayer {
  PhonePlayer(
    super.shelf,
    super.source,
    this.output, {
    double volume = usualVolume,
  }) : _volume = volume {
    output
      ..onSignal = _signal
      ..onPlace = _place;
  }
  final MusicOutput output;
  void Function(MusicSignal signal)? outside;

  static const _tick = Duration(milliseconds: 40);
  static const starting = Duration(milliseconds: 900);
  static const stopping = Duration(milliseconds: 400);
  static const changing = Duration(milliseconds: 1600);
  static const lowering = Duration(milliseconds: 700);
  static const _longWait = Duration(seconds: 2);
  static const _mostTracks = 500;

  List<MusicItem> _tracks = const [];
  String? _more;
  int _at = 0, _turn = 0, _broken = 0;
  bool _on = false, _loaded = false, _speaking = false;
  double _volume, _level = 0, _goal = 0, _step = 0;
  bool _changeSlowly = false;
  Timer? _ramp, _slow;
  Completer<void>? _reached;

  bool get wanted => _on;
  @override
  bool get sounding => _on && _loaded;
  @override
  bool get skips => _tracks.length > 1;
  @override
  bool get seeks => (length ?? 0) > 0;
  @override
  bool get lowers => output.adjusts;
  @override
  double? get volume => output.adjusts ? _volume : null;
  double get _target => loudness(_volume, speaking: _speaking);

  @override
  void setVolume(double level) {
    _volume = level.clamp(0, 1);
    if (_on && _loaded) unawaited(_fade(_target, _tick * 2));
    changed();
  }

  @override
  void speak({required bool on}) {
    if (_speaking == on) return;
    _speaking = on;
    if (_on && _loaded) unawaited(_fade(_target, lowering));
  }

  Future<void> _fade(double goal, Duration over) {
    _ramp?.cancel();
    _reached?.complete();
    final reached = _reached = Completer<void>();
    _goal = goal;
    final steps = (over.inMilliseconds / _tick.inMilliseconds).ceil();
    _step = (goal - _level) / steps;
    if (_step == 0) {
      _arrive();
      return reached.future;
    }
    _ramp = Timer.periodic(_tick, (_) {
      _level += _step;
      if (_step > 0 ? _level >= _goal : _level <= _goal) {
        _arrive();
      } else {
        output.volume(_level);
      }
    });
    return reached.future;
  }

  void _arrive() {
    _ramp?.cancel();
    _level = _goal;
    output.volume(_level);
    final reached = _reached;
    _reached = null;
    reached?.complete();
  }

  @override
  Future<void> play(MusicChoice choice) => playFrom(choice);

  Future<void> playFrom(MusicChoice choice, {int? start}) async {
    _on = true;
    if (start == null && sameMusic(opened, choice) && trouble == null) {
      if (_loaded) {
        output.play();
        unawaited(_fade(_target, starting));
      }
      changed();
      return;
    }
    final turn = ++_turn;
    final before = opened;
    final fading = _loaded && _level > 0;
    trouble = null;
    opened = choice;
    if (fading) {
      _changeSlowly = before != null && start == null;
      await _fade(0, _changeSlowly ? changing : stopping);
      if (turn != _turn || closed) return;
    }
    _clear();
    if (before == null || !sameMusic(before, choice)) _tracks = const [];
    changed();
    try {
      if (_tracks.isEmpty) await _find(choice, turn);
      if (turn != _turn || closed) return;
      _broken = 0;
      await _begin(start ?? 0, turn);
    } on ApiFailure catch (failure) {
      if (turn == _turn && !closed) _stop(_troubleOf(failure));
    }
  }

  void _clear() {
    _loaded = false;
    track = null;
    seconds = null;
    length = null;
    _wait(false);
    output.clear();
  }

  Future<void> _find(MusicChoice choice, int turn) async {
    if (choice.kind == MusicChoiceKind.track) {
      _more = null;
      _tracks = [
        await _patiently(turn, () => shelf.item(source.id, choice.item!)),
      ];
      return;
    }
    final page = await _patiently(
      turn,
      () => shelf.inside(source.id, choice.item!),
    );
    _tracks = page.items;
    _more = page.next;
    if (_tracks.isEmpty) throw const ApiFailure(404, 'music_not_found');
  }

  Future<T> _patiently<T>(int turn, Future<T> Function() ask) async {
    for (var wait = 1; ; wait = (wait * 2).clamp(1, 15)) {
      try {
        final found = await ask();
        if (turn == _turn) _wait(false);
        return found;
      } on ApiFailure catch (failure) {
        final passing = failure.unavailable || failure.status == 429;
        if (!passing || turn != _turn || closed) rethrow;
        _wait(true);
        await Future<void>.delayed(Duration(seconds: wait));
        if (turn != _turn || closed) rethrow;
      }
    }
  }

  Future<void> _begin(int at, int turn) async {
    _at = at;
    final item = _tracks[at];
    track = item;
    seconds = 0;
    length = item.details?.seconds?.toDouble();
    _loaded = false;
    _level = 0;
    changed();
    if (at + 1 >= _tracks.length) unawaited(_reachFurther(turn));
    bool ready;
    try {
      ready = await output.load(_Track(this, item.id));
    } on ApiFailure catch (failure) {
      if (turn != _turn || closed || item != track) return;
      if (failure.code == 'music_source_not_found' ||
          failure.code == 'music_not_signed_in' ||
          failure.signedOut) {
        rethrow;
      }
      if (failure.code == 'cancelled') return;
      await _skipBroken(turn, _troubleOf(failure));
      return;
    }
    if (turn != _turn || closed || item != track) return;
    if (!ready) return _skipBroken(turn, MusicTrouble.cannotPlay);
    _loaded = true;
    output.volume(0);
    if (_on) {
      output.play();
      unawaited(_fade(_target, _changeSlowly ? changing : starting));
    }
    _changeSlowly = false;
    changed();
  }

  Future<void> _reachFurther(int turn) async {
    final cursor = _more, album = opened?.item;
    if (cursor == null || album == null || _tracks.length >= _mostTracks) {
      return;
    }
    _more = null;
    try {
      final page = await shelf.inside(source.id, album, cursor: cursor);
      if (turn != _turn || closed) return;
      _tracks = [..._tracks, ...page.items];
      _more = page.next;
      changed();
    } on ApiFailure catch (_) {
      if (turn == _turn) _more = cursor;
    }
  }

  Future<void> _skipBroken(int turn, MusicTrouble trouble) async {
    if (++_broken >= _tracks.length) {
      _stop(trouble);
      return;
    }
    await _begin((_at + 1) % _tracks.length, turn);
  }

  void _stop(MusicTrouble why) {
    trouble = why;
    opened = null;
    _on = false;
    _loaded = false;
    _wait(false);
    output.clear();
    changed();
  }

  MusicTrouble _troubleOf(ApiFailure failure) => switch (failure.code) {
    'music_source_not_found' => MusicTrouble.gone,
    'music_not_signed_in' => MusicTrouble.signIn,
    'music_not_found' => MusicTrouble.missing,
    _ when failure.signedOut => MusicTrouble.gone,
    _ => MusicTrouble.cannotPlay,
  };

  @override
  Future<void> pause() async {
    if (!_on) return;
    _on = false;
    changed();
    if (!_loaded) return;
    await _fade(0, stopping);
    if (!_on && !closed && _level == 0) output.pause();
  }

  void hush() {
    _on = false;
    _ramp?.cancel();
    _level = 0;
    if (_loaded) output.pause();
    changed();
  }

  @override
  Future<void> next() async {
    if (_tracks.isEmpty) return;
    final turn = ++_turn;
    if (_loaded && _level > 0) {
      await _fade(0, stopping ~/ 2);
      if (turn != _turn || closed) return;
    }
    await _advance(turn);
  }

  Future<void> _advance(int turn) async {
    _on = true;
    try {
      await _begin((_at + 1) % _tracks.length, turn);
    } on ApiFailure catch (failure) {
      if (turn == _turn && !closed) _stop(_troubleOf(failure));
    }
  }

  @override
  Future<void> seek(double to) async {
    if (!_loaded) return;
    seconds = to.clamp(0, length ?? to);
    output.seek(seconds!);
    changed();
  }

  void _place(double at, double? whole) {
    if (!_loaded) return;
    if (at > 0) _broken = 0;
    final moved = seconds?.floor() != at.floor() || whole != length;
    seconds = at;
    if (whole != null) length = whole;
    if (moved) changed();
  }

  void _signal(MusicSignal signal) {
    switch (signal) {
      case MusicSignal.ended:
        if (!_loaded) return;
        if (_tracks.length == 1) {
          output.seek(0);
          if (_on) output.play();
        } else {
          unawaited(_advance(_turn));
        }
      case MusicSignal.failed:
        if (track == null) return;
        _loaded = false;
        unawaited(_skipBroken(_turn, MusicTrouble.cannotPlay));
      case MusicSignal.waiting:
        _wait(true);
      case MusicSignal.sounding:
        _wait(false);
      default:
        outside?.call(signal);
    }
  }

  void _wait(bool on) {
    if (!on) {
      _slow?.cancel();
      _slow = null;
      if (!waiting) return;
      waiting = false;
      changed();
      return;
    }
    if (waiting) return;
    _slow ??= Timer(_longWait, () {
      _slow = null;
      if (closed) return;
      waiting = true;
      changed();
    });
  }

  @override
  void close() {
    _turn++;
    _on = false;
    _ramp?.cancel();
    _slow?.cancel();
    output.dispose();
  }
}

class _Track implements MusicSound {
  _Track(this._player, this._item)
    : _stream = TrackStream(
        (from, to) => _player.shelf.part(_player.source.id, _item, from, to),
      ) {
    _stream.onWaiting = _player._wait;
  }
  final PhonePlayer _player;
  final String _item;
  final TrackStream _stream;

  @override
  Uri get address => _player.shelf.address(_player.source.id, _item);

  @override
  Future<({int length, String type})> open() async {
    await _stream.open();
    return (length: _stream.length, type: _stream.type);
  }

  @override
  Future<Uint8List> read(int from, int count) => _stream.read(from, count);

  @override
  void close() => _stream.close();
}
