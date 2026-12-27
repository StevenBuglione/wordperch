import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import 'films.dart';
import 'watching.dart';

class TvFilmPlayer extends ChangeNotifier implements FilmPlayer {
  TvFilmPlayer({Duration Function()? clock}) : _clock = clock ?? _running() {
    _channel.setMethodCallHandler(_called);
  }
  static const _channel = MethodChannel('wordperch/watch');
  final Duration Function() _clock;

  static Duration Function() _running() {
    final watch = Stopwatch()..start();
    return () => watch.elapsed;
  }

  int _turn = 0;
  bool _closed = false, _silent = false;
  FilmState _state = FilmState.opening;
  Duration _at = Duration.zero, _told = Duration.zero;
  Duration? _length;
  List<FilmTrack> _sounds = const [], _subtitles = const [];
  String? _sound, _subtitle, _line;
  Timer? _tick;

  @override
  FilmState get state => _state;
  @override
  Duration? get length => _length;
  @override
  List<FilmTrack> get sounds => _sounds;
  @override
  List<FilmTrack> get subtitles => _subtitles;
  @override
  String? get sound => _sound;
  @override
  String? get subtitle => _subtitle;
  @override
  String? get line => _line;

  @override
  bool get silent => _silent;

  @override
  Duration get at {
    if (_state != FilmState.playing) return _at;
    final now = _at + _clock() - _told, whole = _length;
    return whole != null && now > whole ? whole : now;
  }

  static List<FilmTrack> _tracks(Object? given) => [
    for (final one in (given as List?) ?? const [])
      (
        id: (one as Map)['id'] as String,
        name: one['name'] as String?,
        language: one['language'] as String?,
        forced: one['forced'] == true,
        sounds: one['sounds'] == true,
      ),
  ];

  Future<void> _called(MethodCall call) async {
    final given = call.arguments;
    if (_closed || given is! Map || given['turn'] != _turn) return;
    switch (call.method) {
      case 'line':
        _line = given['text'] as String?;
      case 'state':
        _state =
            FilmState.values.asNameMap()[given['state']] ?? FilmState.failed;
        _at = Duration(milliseconds: math.max(0, given['at'] as int? ?? 0));
        _told = _clock();
        _length = switch (given['length']) {
          final int ms when ms > 0 => Duration(milliseconds: ms),
          _ => _length,
        };
        _sounds = _tracks(given['sounds']);
        _subtitles = _tracks(given['subtitles']);
        _sound = given['sound'] as String?;
        _subtitle = given['subtitle'] as String?;
        _silent = given['silent'] == true;
      default:
        return;
    }
    _beat();
    notifyListeners();
  }

  void _beat() {
    if (_state != FilmState.playing) {
      _tick?.cancel();
      _tick = null;
      return;
    }
    _tick ??= Timer.periodic(
      const Duration(milliseconds: 500),
      (_) => notifyListeners(),
    );
  }

  Future<void> _tell(String name, [Object? given]) async {
    try {
      await _channel.invokeMethod<void>(name, {'turn': _turn, 'value': given});
    } on MissingPluginException {
      _state = FilmState.failed;
      if (!_closed) notifyListeners();
    }
  }

  @override
  Future<void> open(
    Uri address, {
    required Duration start,
    List<FilmSubtitles> beside = const [],
    bool plays = true,
  }) async {
    _turn++;
    _state = FilmState.opening;
    _at = start;
    _told = _clock();
    _length = null;
    _line = _sound = _subtitle = null;
    _sounds = _subtitles = const [];
    _silent = false;
    _beat();
    notifyListeners();
    await _tell('open', {
      'address': '$address',
      'start': start.inMilliseconds,
      'subtitles': [
        for (final one in beside)
          {
            'id': one.id,
            'address': '${one.address}',
            'name': one.name,
            'language': one.language,
            'forced': one.forced,
            'sounds': one.sounds,
          },
      ],
    });
    if (!plays) await pause();
  }

  @override
  Future<void> play() => _tell('play');
  @override
  Future<void> pause() => _tell('pause');
  @override
  Future<void> seek(Duration at) {
    _at = at;
    _told = _clock();
    notifyListeners();
    return _tell('seek', at.inMilliseconds);
  }

  @override
  Future<void> chooseSound(String id) => _tell('sound', id);
  @override
  Future<void> chooseSubtitles(String? id) => _tell('subtitles', id);

  @override
  Future<void> close() {
    _tick?.cancel();
    _tick = null;
    _line = null;
    final gone = _tell('close');
    _turn++;
    return gone;
  }

  @override
  void notifyListeners() {
    if (!_closed) super.notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    _tick?.cancel();
    super.dispose();
  }
}
