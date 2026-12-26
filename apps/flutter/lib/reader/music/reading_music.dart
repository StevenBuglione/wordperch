import 'dart:async';
import 'dart:typed_data';

import 'package:flutter/widgets.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/music_shelf.dart';
import '../../domain/music.dart';
import '../../speech/live_voice.dart';
import '../../speech/music_output.dart';
import '../library_session.dart';
import '../now_playing.dart';
import 'desk.dart';
import 'phone_player.dart';
import 'player.dart';
import 'remote_player.dart';
import 'scored_book.dart';

enum MusicHold { voice, question, call, away, rest, preview, parked, listen }

typedef MusicWords = ({String next, String play, String pause, String heading});

class ReadingMusic extends ChangeNotifier with WidgetsBindingObserver {
  ReadingMusic(
    this.session,
    this.r,
    this.book, {
    required this.words,
    this.screenReader = false,
    this.unlocked,
  }) {
    choices.reading(r.musicEdition, r.musicChapters);
    _pressed = choices.pressed;
    _href = r.href;
    WidgetsBinding.instance.addObserver(this);
    r
      ..music = this
      ..addListener(_read)
      ..speaking.addListener(_spoke);
    desk.addListener(_offers);
    choices.addListener(_chosen);
    liveVoice.addListener(_talked);
    desk.preview.addListener(_heard);
    NowPlaying.shown.addListener(_show);
    _hold(MusicHold.voice, on: liveVoice.value);
    unawaited(_begin());
  }

  static const chapterPause = Duration(milliseconds: 1200);
  static const grace = Duration(seconds: 60);

  final LibrarySession session;
  final ScoredBook r;
  MusicDesk get desk => session.music;
  final String book;
  final bool screenReader;
  final Future<void> Function()? unlocked;
  MusicWords words;

  late final BookChoices choices = desk.choices(book);
  final _players = <String, MusicPlayer>{};
  final _holds = <MusicHold>{};
  final _elsewhere = <String, bool>{};
  Timer? _turning, _leaving;
  late String _href;
  late int _pressed;
  int _step = 0;
  bool _wanted = false, _away = false, _kept = false, _closed = false;
  bool _telling = false, _beginning = false, _started = false, _parked = false;
  MusicChoice? _due;
  (String?, Uint8List?)? _cover;

  bool get offered => desk.offered;
  bool get on => choices.music?.on ?? false;
  MusicChoice? get due => _due;
  MusicSource? get source => desk.source(_due?.source);
  MusicPlayer? get player => _players[_due?.source];
  bool get elsewhere => _elsewhere[_due?.source] ?? false;
  MusicPlaces? get places {
    final source = this.source;
    return source != null && source.can.destinations
        ? desk.places(source)
        : null;
  }

  bool get wanted => _wanted;
  bool get playing =>
      _wanted && _holds.isEmpty && _due != null && player?.trouble == null;
  bool holds(MusicHold hold) => _holds.contains(hold);
  bool get waiting => playing && (player?.waiting ?? false);

  MusicTrouble? get trouble {
    if (!on || _due == null) return null;
    return player?.trouble;
  }

  void _changed() {
    if (_closed || _telling) return;
    _telling = true;
    scheduleMicrotask(() {
      _telling = false;
      if (_closed) return;
      _show();
      notifyListeners();
    });
  }

  Future<void> _begin() async {
    if (_beginning) return;
    _beginning = true;
    try {
      await desk.ready();
      if (_closed || !desk.offered) return;
      await choices.load();
      if (!_closed) await _open();
    } on ApiFailure catch (_) {
    } finally {
      _beginning = false;
    }
  }

  Future<void> _open() async {
    final due = musicDue(choices.music, r.href);
    final source = desk.source(due?.source);
    _due = due;
    if (due == null || source == null) {
      _wanted = on && !desk.quieted.contains(book) && !screenReader;
      _changed();
      return;
    }
    final away = await _playsElsewhere(source);
    if (_closed || !sameMusic(_due, due)) return;
    if (away) {
      await _findPlaying(source, due);
    } else if (!desk.quieted.contains(book) && !screenReader) {
      final others = await _phone(source).output.othersPlaying();
      if (_closed || !sameMusic(_due, due) || _wanted) return;
      _wanted = _started = !others;
    }
    _settle();
  }

  Future<void> _findPlaying(MusicSource source, MusicChoice due) async {
    try {
      final now = await desk.shelf.now(source.id);
      if (_closed || !now.playing || now.item?.id != due.item) return;
      _remote(source).adopt(due);
      _wanted = _started = true;
    } on ApiFailure catch (failure) {
      if (!_closed) _remote(source).refuse(failure);
    }
  }

  Future<bool> _playsElsewhere(MusicSource source) async {
    try {
      final away = await desk.elsewhere(source);
      return _elsewhere[source.id] = away;
    } on ApiFailure catch (_) {
      return _elsewhere[source.id] ??= !source.can.streams;
    }
  }

  PhonePlayer _phone(MusicSource source) {
    final known = _players[source.id];
    if (known is PhonePlayer) return known;
    _drop(source.id);
    final player =
        PhonePlayer(
            desk.shelf,
            source,
            desk.makeOutput(),
            volume: r.look.musicVolume ?? usualVolume,
          )
          ..outside = _signal
          ..speak(on: r.speaking.value)
          ..addListener(_phoneChanged);
    return _players[source.id] = player;
  }

  RemotePlayer _remote(MusicSource source) {
    final known = _players[source.id];
    if (known is RemotePlayer) return known;
    _drop(source.id);
    final player = RemotePlayer(desk.shelf, source)
      ..speak(on: r.speaking.value)
      ..addListener(_remoteChanged);
    return _players[source.id] = player;
  }

  void _drop(String source) {
    final player = _players.remove(source);
    if (player == null) return;
    player
      ..removeListener(_phoneChanged)
      ..removeListener(_remoteChanged);
    scheduleMicrotask(player.dispose);
  }

  void _phoneChanged() {
    if (player?.trouble == MusicTrouble.gone) unawaited(desk.refresh());
    _changed();
  }

  void _remoteChanged() {
    final player = this.player;
    if (player?.trouble == MusicTrouble.gone) unawaited(desk.refresh());
    if (player is RemotePlayer && player.trouble == MusicTrouble.lostPlace) {
      _wanted = false;
      unawaited(_lookAtPlaces());
    }
    if (player is RemotePlayer &&
        player.started &&
        player.trouble == null &&
        _holds.isEmpty) {
      _wanted = player.sounding;
    }
    _changed();
  }

  Future<void> _lookAtPlaces() async {
    try {
      await places?.load();
    } on ApiFailure catch (_) {}
    _changed();
  }

  void _offers() {
    if (_closed) return;
    final gone = [
      for (final id in _players.keys)
        if (desk.source(id) == null) id,
    ];
    gone.forEach(_drop);
    if (choices.music == null && desk.offered) {
      unawaited(_begin());
    } else {
      _changed();
    }
  }

  void _chosen() {
    if (_closed) return;
    if (choices.pressed != _pressed) {
      _pressed = choices.pressed;
      _press();
    }
    _follow();
  }

  void _read() {
    if (_closed) return;
    final chapters = r.musicChapters;
    if (choices.edition == r.musicEdition &&
        (chapters.length != choices.chapters.length ||
            chapters.any((chapter) => chapter.title != null))) {
      choices.chapters = chapters;
    }
    if (r.href == _href) return;
    _turning?.cancel();
    _turning = Timer(chapterPause, _follow);
  }

  void _follow() {
    if (_closed) return;
    _turning?.cancel();
    final from = _href, before = _due;
    _href = r.href;
    final next = musicDue(choices.music, _href);
    _due = next;
    if (sameMusic(before, next)) {
      _settle();
      return;
    }
    unawaited(_move(from, before, next));
  }

  Future<void> _move(
    String from,
    MusicChoice? before,
    MusicChoice? next,
  ) async {
    final step = ++_step;
    final source = desk.source(next?.source);
    final was = before?.source;
    final leavesPlace = was != null && (_elsewhere[was] ?? false);
    final goesToPlace = source != null && await _playsElsewhere(source);
    if (_closed || step != _step) return;
    if (goesToPlace && !_started) _wanted = false;
    final told = _wanted && _holds.isEmpty && (leavesPlace || goesToPlace);
    if (was != null && was != next?.source) {
      final old = _players[was];
      if (old is PhonePlayer) unawaited(old.pause());
    }
    if (told && from != _href) {
      try {
        final followed = await desk.shelf.follow(
          book,
          r.musicEdition,
          from,
          _href,
        );
        if (_closed || step != _step) return;
        if (goesToPlace) {
          if (followed.started) {
            _remote(source).adopt(next);
          } else {
            _wanted = false;
          }
        }
      } on ApiFailure catch (failure) {
        if (_closed || step != _step) return;
        if (goesToPlace) {
          _wanted = false;
          _remote(source).refuse(failure);
        }
      }
    } else if (leavesPlace && was != next?.source) {
      await _players[was]?.pause();
    }
    if (!_closed && step == _step) _settle();
  }

  void _settle() {
    if (_closed) return;
    final due = _due, source = this.source;
    if (due == null || source == null) {
      for (final player in _players.values) {
        if (player is PhonePlayer || !on) unawaited(player.pause());
      }
      _changed();
      return;
    }
    final player = (_elsewhere[source.id] ?? !source.can.streams)
        ? _remote(source)
        : _phone(source);
    _hold(
      MusicHold.listen,
      on: r.speaking.value && !player.lowers,
      settle: false,
    );
    final sound = _wanted && _holds.isEmpty;
    if (!sound) {
      unawaited(player.pause());
    } else if (player.trouble == null) {
      if (player is! RemotePlayer ||
          !player.sounding ||
          !sameMusic(player.opened, due)) {
        unawaited(player.play(due));
      }
    }
    _changed();
  }

  void _hold(MusicHold hold, {required bool on, bool settle = true}) {
    final changed = on ? _holds.add(hold) : _holds.remove(hold);
    if (changed && settle) _settle();
  }

  void _press() {
    _wanted = _started = true;
    desk.quieted.remove(book);
    _holds.removeAll([MusicHold.call, MusicHold.away, MusicHold.rest]);
    if (_away) _kept = true;
    player?.trouble = null;
  }

  void play() {
    _press();
    final places = this.places;
    if (elsewhere && places != null && places.place == null) {
      _wanted = false;
      final source = this.source;
      if (source != null) {
        _remote(source).trouble = places.known?.lost == null
            ? MusicTrouble.needsPlace
            : MusicTrouble.lostPlace;
      }
    }
    _settle();
  }

  void pause() {
    _wanted = false;
    desk.quieted.add(book);
    _settle();
  }

  void toggle() => playing ? pause() : play();

  void next() {
    final player = this.player;
    if (player == null || !player.skips) return;
    if (!playing) _press();
    _changed();
    unawaited(player.next());
  }

  Future<void> choosePlace(MusicDestination place) async {
    final source = this.source;
    if (source == null) return;
    _wanted = false;
    await _players[source.id]?.pause();
    await desk.places(source).choose(place.id);
    await _placed(source);
  }

  Future<void> playHere() async {
    final source = this.source;
    if (source == null) return;
    _wanted = false;
    await _players[source.id]?.pause();
    await desk.places(source).leave();
    await _placed(source);
  }

  Future<void> _placed(MusicSource source) async {
    await _playsElsewhere(source);
    if (_closed) return;
    player?.trouble = null;
    _wanted = false;
    _settle();
  }

  void setVolume(double level) {
    player?.setVolume(level);
    _changed();
  }

  void keepVolume(double level) {
    if (player is PhonePlayer) r.look.setMusicVolume(level);
  }

  void watch({required bool on}) {
    final player = this.player;
    if (player is RemotePlayer) player.watch(on: on);
  }

  void park({required bool on}) =>
      _hold(MusicHold.parked, on: on && !r.speaking.value);
  void minimized({required bool on}) {
    _parked = on;
    park(on: on);
  }

  Future<T> during<T>(Future<T> question) async {
    _hold(MusicHold.question, on: true);
    try {
      return await question;
    } finally {
      if (!_closed) _hold(MusicHold.question, on: false);
    }
  }

  void rest() => _hold(MusicHold.rest, on: true);
  void carryOn() => _hold(MusicHold.rest, on: false);

  void _spoke() {
    final speaking = r.speaking.value;
    for (final player in _players.values) {
      player.speak(on: speaking);
    }
    if (_parked) park(on: true);
    if (speaking) {
      _holds.remove(MusicHold.rest);
    } else if (_away && _leaving?.isActive != true) {
      _hush();
    }
    _settle();
  }

  void _talked() => _hold(MusicHold.voice, on: liveVoice.value);
  void _heard() => _hold(MusicHold.preview, on: desk.preview.on);

  void _signal(MusicSignal signal) {
    switch (signal) {
      case MusicSignal.play ||
              MusicSignal.pause ||
              MusicSignal.lost ||
              MusicSignal.toggle ||
              MusicSignal.next ||
              MusicSignal.back ||
              MusicSignal.ahead
          when r.showsItself:
        return;
      case MusicSignal.interrupted:
        final player = this.player;
        if (player is PhonePlayer && playing) player.hush();
        _hold(MusicHold.call, on: true);
      case MusicSignal.resumed:
        _hold(MusicHold.call, on: false);
      case MusicSignal.unplugged:
        if (!playing) return;
        final player = this.player;
        if (player is PhonePlayer) player.hush();
        pause();
      case MusicSignal.play:
        play();
      case MusicSignal.pause || MusicSignal.lost:
        if (playing) pause();
      case MusicSignal.toggle:
        toggle();
      case MusicSignal.next:
        next();
      case MusicSignal.ended ||
          MusicSignal.failed ||
          MusicSignal.waiting ||
          MusicSignal.sounding ||
          MusicSignal.back ||
          MusicSignal.ahead:
        return;
    }
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      _leaving?.cancel();
      _leaving = null;
      _away = _kept = false;
      unawaited(_return());
    } else if (!_away &&
        (state == AppLifecycleState.hidden ||
            state == AppLifecycleState.paused)) {
      _away = true;
      _leaving = Timer(grace, _hush);
    }
  }

  Future<void> _return() async {
    if (_holds.contains(MusicHold.away)) await unlocked?.call();
    if (_closed || _away) return;
    if (choices.music == null) unawaited(_begin());
    final player = this.player;
    if (player is RemotePlayer && player.started) unawaited(player.look());
    _hold(MusicHold.away, on: false);
  }

  void _hush() {
    if (_closed || !_away || _kept || r.speaking.value) return;
    if (player is RemotePlayer) return;
    _hold(MusicHold.away, on: true);
  }

  void _show() {
    if (_closed) return;
    final player = this.player;
    if (player is! PhonePlayer) return;
    final track = player.track;
    if (!on || track == null || NowPlaying.shown.value || r.showsItself) {
      player.output.show(null);
      return;
    }
    if (_cover?.$1 != track.id) {
      _cover = (track.id, null);
      unawaited(_findCover(player.source, track.id));
    }
    player.output.show((
      title: track.title,
      artist: track.details?.artist,
      cover: _cover?.$2,
      playing: playing,
      more: player.skips,
      seconds: player.seconds ?? 0,
      length: player.length,
      next: words.next,
      play: words.play,
      pause: words.pause,
      heading: words.heading,
      back: null,
      ahead: null,
    ));
  }

  Future<void> _findCover(MusicSource source, String track) async {
    if (!source.can.artwork) return;
    final found = await desk.shelf.cover(source.id, track, 640);
    if (_closed || found == null || _cover?.$1 != track) return;
    _cover = (track, found);
    _show();
  }

  @override
  void dispose() {
    _closed = true;
    _step++;
    _turning?.cancel();
    _leaving?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    r
      ..removeListener(_read)
      ..speaking.removeListener(_spoke);
    desk.removeListener(_offers);
    choices.removeListener(_chosen);
    liveVoice.removeListener(_talked);
    desk.preview
      ..removeListener(_heard)
      ..stop();
    NowPlaying.shown.removeListener(_show);
    for (final player in _players.values) {
      if (player is RemotePlayer && _wanted && player.sounding) {
        unawaited(player.leave());
      }
      player.dispose();
    }
    _players.clear();
    super.dispose();
  }
}
