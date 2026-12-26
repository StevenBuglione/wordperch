import 'dart:async';

import 'package:flutter/foundation.dart';

import 'api.dart';
import 'films.dart';

enum FilmState { opening, playing, paused, waiting, ended, failed }

typedef FilmTrack = ({String id, String? name, String? language});

abstract interface class FilmPlayer implements Listenable {
  FilmState get state;
  Duration get at;
  Duration? get length;
  List<FilmTrack> get sounds;
  List<FilmTrack> get subtitles;
  String? get sound;
  String? get subtitle;
  String? get line;
  Future<void> open(Uri address, {required Duration start});
  Future<void> play();
  Future<void> pause();
  Future<void> seek(Duration at);
  Future<void> chooseSound(String id);
  Future<void> chooseSubtitles(String? id);
  Future<void> close();
  void dispose();
}

enum FilmTrouble { cannot, away }

class Watching extends ChangeNotifier {
  Watching(this.films, this.player) {
    player.addListener(_heard);
  }
  final Films films;
  final FilmPlayer player;

  static const stride = Duration(seconds: 10);
  static const countdown = 10, mostUntouched = 3;
  static const triesAway = 3;
  static const patience = [
    Duration(seconds: 1),
    Duration(seconds: 2),
    Duration(seconds: 4),
    Duration(seconds: 8),
    Duration(seconds: 15),
    Duration(seconds: 15),
  ];

  VideoCard? _card;
  VideoWork? _about;
  VideoPlay? _play;
  FilmTrouble? _trouble;
  bool _trailer = false, _closed = false, _over = false;
  bool _ran = false, _broken = false, _goesOn = true;
  Duration? _seen;
  int _turn = 0, _untouched = 0;
  int? _nextIn;
  Timer? _reports, _count;
  Duration? _reported, _kept;
  FilmState _was = FilmState.opening;

  VideoCard? get card => _card;
  bool get kept => _kept != null && _kept == at;
  VideoWork? get about => _about;
  bool get trailer => _trailer;
  FilmTrouble? get trouble => _trouble;
  bool get over => _over;
  VideoCard? get next => _play?.next;
  int? get nextIn => _nextIn;
  bool get asks => _over && next != null && _untouched >= mostUntouched;
  List<VideoMark> get marks => _play?.marks ?? const [];
  FilmState get state => _trouble != null
      ? FilmState.failed
      : _broken
      ? _goesOn
            ? FilmState.waiting
            : FilmState.paused
      : player.state;
  bool get playing => state == FilmState.playing;
  Duration get at =>
      _broken || _trouble != null ? _seen ?? player.at : player.at;
  Duration? get length =>
      player.length ??
      switch (_play?.durationMs ?? _card?.durationMs) {
        final ms? => Duration(milliseconds: ms),
        null => null,
      };
  double get share {
    final whole = length?.inMilliseconds ?? 0;
    return whole <= 0 ? 0 : (at.inMilliseconds / whole).clamp(0, 1);
  }

  Future<void> start(
    VideoCard card, {
    bool trailer = false,
    bool beginning = false,
    Duration? at,
  }) async {
    final turn = ++_turn;
    await _leave();
    if (turn != _turn || _closed) return;
    _card = card;
    _trailer = trailer;
    _about = null;
    _trouble = null;
    _over = _ran = _broken = false;
    _seen = at;
    _was = FilmState.opening;
    notifyListeners();
    unawaited(_tell(card.work, turn));
    try {
      final play = await films.play(card.work, trailer: trailer);
      if (turn != _turn || _closed) {
        return await films.end(play.play);
      }
      _play = play;
      final from = at ?? Duration(milliseconds: beginning ? 0 : play.startMs);
      _reported = from;
      _kept = from;
      _seen = from;
      await player.open(films.addressOf(play), start: from);
      if (turn != _turn || _closed) return;
      _reportEvery(play);
      notifyListeners();
    } on ApiFailure catch (failure) {
      if (turn != _turn || _closed) return;
      _trouble = failure.code == 'video_cannot_play'
          ? FilmTrouble.cannot
          : FilmTrouble.away;
      notifyListeners();
    }
  }

  void _reportEvery(VideoPlay play) {
    _reports?.cancel();
    _reports = Timer.periodic(
      Duration(seconds: play.reportEverySeconds),
      (_) => unawaited(report()),
    );
  }

  Future<void> again() async {
    final card = _card;
    if (card != null) await start(card, trailer: _trailer, at: _seen);
  }

  Future<void> _mend() async {
    final turn = _turn, card = _card;
    final sound = player.sound, subtitle = player.subtitle;
    if (card == null) return;
    _reports?.cancel();
    _play = null;
    for (final (tried, pause) in patience.indexed) {
      await Future<void>.delayed(pause);
      if (turn != _turn || _closed) return;
      final VideoPlay play;
      try {
        play = await films.play(card.work, trailer: _trailer);
      } on ApiFailure catch (failure) {
        if (turn != _turn || _closed) return;
        if (failure.status case >= 400 && < 500) break;
        final away = failure.code == 'video_unreachable';
        if (away && tried + 1 >= triesAway) break;
        continue;
      }
      if (turn != _turn || _closed) {
        await films.end(play.play);
        return;
      }
      _play = play;
      _was = FilmState.opening;
      final from = _seen ?? Duration(milliseconds: play.startMs);
      await player.open(films.addressOf(play), start: from);
      if (await _runs(turn)) {
        if (!_goesOn) await player.pause();
        if (_seen case final to? when to != from) await player.seek(to);
        if (subtitle != null) await player.chooseSubtitles(subtitle);
        if (sound != null && sound != player.sound) {
          await player.chooseSound(sound);
        }
        if (turn != _turn || _closed) return;
        _broken = false;
        _reportEvery(play);
        return notifyListeners();
      }
      if (turn != _turn || _closed) return;
      _play = null;
      await films.end(play.play);
    }
    if (turn != _turn || _closed) return;
    _broken = false;
    _trouble = FilmTrouble.away;
    notifyListeners();
  }

  Future<bool> _runs(int turn) async {
    final done = Completer<bool>();
    void look() {
      if (done.isCompleted) return;
      switch (player.state) {
        case FilmState.playing || FilmState.paused:
          done.complete(true);
        case FilmState.failed || FilmState.ended:
          done.complete(false);
        case FilmState.opening || FilmState.waiting:
          if (turn != _turn || _closed) done.complete(false);
      }
    }

    player.addListener(look);
    look();
    final runs = await done.future.timeout(
      const Duration(seconds: 20),
      onTimeout: () => false,
    );
    player.removeListener(look);
    return runs;
  }

  Future<void> _tell(String work, int turn) async {
    try {
      final found = await films.about(work);
      if (turn != _turn || _closed) return;
      _about = found;
      notifyListeners();
    } on ApiFailure catch (_) {}
  }

  Future<void> resume() async {
    touch();
    if (_broken) return _later(goesOn: true);
    await player.play();
  }

  void touch() => _untouched = 0;

  Future<void> _later({required bool goesOn}) async {
    _goesOn = goesOn;
    notifyListeners();
  }

  Future<void> toggle() async {
    touch();
    if (_broken) return _later(goesOn: !_goesOn);
    if (playing || state == FilmState.waiting) {
      await player.pause();
      await report();
    } else {
      await player.play();
    }
  }

  Future<void> pause() async {
    if (_broken) return _later(goesOn: false);
    if (playing || state == FilmState.waiting) {
      await player.pause();
      await report();
    }
  }

  Future<void> goTo(Duration to) async {
    touch();
    final whole = length;
    final end = whole == null ? to : whole - const Duration(seconds: 1);
    final next = to < Duration.zero
        ? Duration.zero
        : to > end && end > Duration.zero
        ? end
        : to;
    _stopCount();
    _over = false;
    if (_broken) {
      _seen = next;
      return notifyListeners();
    }
    await player.seek(next);
    await report();
  }

  Future<void> step(int sign) => goTo(at + stride * sign);

  Future<void> report() async {
    final play = _play;
    if (play == null || _trailer || _broken || state == FilmState.failed) {
      return;
    }
    final now = at;
    if (_reported == now) return;
    _reported = now;
    await films.report(play.play, now, length);
    if (play != _play) return;
    _kept = now;
    notifyListeners();
  }

  void _heard() {
    if (_closed || _broken) return;
    final now = player.state;
    if (now == FilmState.playing || now == FilmState.paused) {
      _ran = true;
      _seen = player.at;
    }
    if (now == FilmState.ended && _was != FilmState.ended) _ended();
    if (now == FilmState.failed && _was != FilmState.failed) {
      if (_ran) {
        _broken = true;
        _goesOn = _was != FilmState.paused;
        unawaited(_mend());
      } else {
        _trouble = FilmTrouble.cannot;
      }
    }
    if (now == FilmState.paused && _was == FilmState.playing) {
      unawaited(report());
    }
    _was = now;
    notifyListeners();
  }

  void _ended() {
    _over = true;
    unawaited(_finish());
    if (next == null || asks) return;
    _nextIn = countdown;
    _count = Timer.periodic(const Duration(seconds: 1), (_) {
      final left = (_nextIn ?? 1) - 1;
      if (left > 0) {
        _nextIn = left;
        return notifyListeners();
      }
      _untouched++;
      unawaited(_goOn());
    });
  }

  Future<void> _finish() async {
    final play = _play, whole = length;
    if (play == null || _trailer || whole == null) return;
    _reported = whole;
    await films.report(play.play, whole, whole);
  }

  Future<void> _goOn() async {
    final then = next;
    _stopCount();
    if (then != null) await start(then);
  }

  Future<void> playNext() {
    touch();
    return _goOn();
  }

  void stayHere() {
    touch();
    if (_nextIn == null) return;
    _stopCount();
    notifyListeners();
  }

  void _stopCount() {
    _count?.cancel();
    _count = null;
    _nextIn = null;
  }

  Future<void> _leave() async {
    _stopCount();
    _reports?.cancel();
    _reports = null;
    final play = _play;
    if (play == null) return;
    if (!_over) await report();
    _play = null;
    await player.close();
    await films.end(play.play);
  }

  Future<void> close() async {
    _turn++;
    await _leave();
    await films.look(again: true);
  }

  @override
  void notifyListeners() {
    if (!_closed) super.notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    player.removeListener(_heard);
    unawaited(close().whenComplete(player.dispose));
    super.dispose();
  }
}
