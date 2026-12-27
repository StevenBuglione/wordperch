import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../data/api.dart';
import '../data/api/calls.g.dart';
import '../data/api/models.g.dart' as wire;
import '../data/decode.dart';
import '../data/device_screen.dart';
import '../data/reading_settings.dart';
import '../data/remote.dart';
import '../domain/focus_pace.dart';
import '../domain/lent_ai.dart';
import '../domain/narration.dart';
import 'guest/guest.dart';
import 'reading_session.dart';
import 'remote/card.dart';
import 'tv_controls.dart';
import 'tv_typing.dart';
import 'watch/film_on_tv.dart';

const _goesOn = 'listen:on';
const _ways = {
  'pages': ReadingWay.page,
  'focus': ReadingWay.focus,
  'listen': ReadingWay.listen,
};

ReadingWay? wayNamed(String? name) => _ways[name];
String wayWord(ReadingWay way) =>
    _ways.entries.firstWhere((entry) => entry.value == way).key;

extension OnceOnTv on ValueListenable<TvControls?> {
  void once(String book, void Function(TvControls tv) then) {
    late final Timer patience;
    void heard() {
      final tv = value;
      if (tv == null || tv.r.bookId != book) return;
      patience.cancel();
      removeListener(heard);
      then(tv);
    }

    patience = Timer(const Duration(seconds: 20), () => removeListener(heard));
    addListener(heard);
  }
}

typedef OpenOnTv =
    Future<void> Function(String id, ReadingWay? way, {required bool plays});

class TvLink {
  TvLink(
    this.api,
    this.controls,
    this.open, {
    TvTyping? typing,
    this.shows = false,
    this.goHome,
    this.films,
    this.watch,
    DeviceScreen? screen,
  }) : typing = typing ?? TvTyping(),
       _screen = screen ?? DeviceScreen();

  static const _wait = Duration(seconds: 15);
  static const _gather = Duration(milliseconds: 120);
  static const _drift = Duration(seconds: 5);

  final Api api;
  final ValueListenable<TvControls?> controls;
  final OpenOnTv open;
  final TvTyping typing;
  final bool shows;
  final VoidCallback? goHome;
  final ValueListenable<FilmOnTv?>? films;
  final Future<void> Function(String work)? watch;
  final DeviceScreen _screen;
  late final guest = TvGuest(controls, phoneNear: _phoneNear);
  final phone = ValueNotifier(false), ai = ValueNotifier(LentAi.everything);
  final _clock = Stopwatch()..start();
  FilmOnTv? _film;
  final _done = <String>{};
  ReadingSession? current;
  bool Function()? visible;
  String? Function()? known;
  void Function(String mark)? changed;

  AppLifecycleListener? _life;
  TvControls? _heard;
  Timer? _soon, _later;
  Completer<void>? _held;
  wire.DisplayStateInput? _told;
  Duration _toldAt = Duration.zero;
  String? _after, _server;
  bool _started = false, _closed = false, _away = false, _older = false;
  bool _telling = false, _again = false;
  List<String> _takes = const [];
  int _turn = 0, _failed = 0;

  void start() {
    if (!api.isDisplay || _started) return;
    _started = true;
    controls.addListener(_opened);
    films?.addListener(_filmed);
    typing
      ..start()
      ..addListener(_changed);
    guest.addListener(_changed);
    _life = AppLifecycleListener(onHide: _leave, onShow: _return);
    _opened();
    unawaited(_listen(++_turn));
  }

  void attach(ReadingSession next, bool Function() active) {
    current = next;
    visible = active;
  }

  void detach(ReadingSession? old) {
    if (current != old) return;
    current = null;
    visible = null;
  }

  void dispose() {
    _closed = true;
    _turn++;
    _soon?.cancel();
    _later?.cancel();
    _heard?.removeListener(_changed);
    _film?.watching.removeListener(_changed);
    if (_started) {
      controls.removeListener(_opened);
      films?.removeListener(_filmed);
      typing.removeListener(_changed);
    }
    guest
      ..removeListener(_changed)
      ..dispose();
    typing.dispose();
    phone.dispose();
    ai.dispose();
    _life?.dispose();
    _letGo();
    current = null;
    visible = null;
  }

  Future<bool> _phoneNear() async {
    try {
      return (await ApiCalls(api).getDisplayPhone()).near;
    } on ApiFailure catch (_) {
      return false;
    }
  }

  void _letGo() {
    final held = _held;
    _held = null;
    if (held != null && !held.isCompleted) held.complete();
  }

  void _leave() {
    if (_away || _closed) return;
    _away = true;
    _turn++;
    _told = null;
    phone.value = false;
    _letGo();
    if (!_older) unawaited(_left());
  }

  Future<void> _left() async {
    try {
      await ApiCalls(api).deleteDisplayState();
    } on ApiFailure catch (_) {}
  }

  void _return() {
    if (!_away || _closed) return;
    _away = false;
    _failed = 0;
    _changed();
    unawaited(_listen(++_turn));
  }

  void _opened() {
    _heard?.removeListener(_changed);
    _heard = controls.value?..addListener(_changed);
    _changed();
  }

  void _filmed() {
    _film?.watching.removeListener(_changed);
    _film = films?.value?..watching.addListener(_changed);
    _changed();
  }

  void _changed() {
    if (_closed || _away) return;
    _soon ??= Timer(_gather, () {
      _soon = null;
      unawaited(tell());
    });
  }

  wire.DisplayStateInput snapshot() {
    final field = typing.value;
    final can = [
      'open',
      if (_takes.contains('goes-on')) 'goes-on',
      if (field != null) 'text',
      if (_takes.contains('showing')) ...[
        if (shows) 'show',
        if (defaultTargetPlatform == TargetPlatform.android) 'key',
      ],
      if (guest.handoff != null) 'handoff',
      if (watch != null && _takes.contains('film')) 'watch',
    ];
    final typed = field == null
        ? null
        : wire.RemoteField(id: field.id, label: field.label, text: field.text);
    final film = _takes.contains('film') ? _film : null;
    if (film?.told case final told?) {
      return wire.DisplayStateInput(
        mode: 'film',
        playing: film!.plays,
        saved: film.watching.kept,
        can: [
          ...can,
          'settle',
          if (!told.trailer!) ...['back', 'forward', 'seek'],
          if (told.sounds!.length > 1 || told.subtitles!.isNotEmpty) 'tracks',
        ],
        field: typed,
        showing: guest.showing,
        handoff: guest.handoff,
        film: told,
      );
    }
    final now = _film == null ? controls.value?.now : null;
    if (now == null) {
      return wire.DisplayStateInput(
        mode: 'home',
        can: can,
        field: typed,
        showing: guest.showing,
        handoff: guest.handoff,
      );
    }
    final able = now.able;
    final listens = now.way == ReadingWay.listen;
    int? pace(num? speed) => speed == null
        ? null
        : listens
        ? (speed * 100).round()
        : speed.round();
    return wire.DisplayStateInput(
      mode: wayWord(now.way),
      bookId: now.book,
      editionId: now.edition,
      title: now.title,
      chapter: now.chapter,
      section: now.section,
      href: now.href,
      offset: now.offset,
      percent: _percent,
      playing: now.way == ReadingWay.page ? null : now.playing,
      speed: pace(now.speed),
      slowest: listens
          ? pace(listenRates.first)
          : now.speed == null
          ? null
          : FocusPace.minimum,
      fastest: listens
          ? pace(listenRates.last)
          : now.speed == null
          ? null
          : _fastest,
      saved: now.kept == PlaceKept.here,
      bookmarked: now.bookmarked,
      can: [
        ...can,
        'settle',
        if (_takes.contains('card')) 'card',
        if (controls.value?.carded ?? false) 'uncard',
        if (able.step) ...['back', 'forward'],
        if (able.speed) 'speed',
        if (able.mode) 'mode',
        if (able.goTo) ...['chapter', 'place'],
        if (able.textSize) 'size',
        if (able.bookmark) 'bookmark',
      ],
      field: typed,
      showing: guest.showing,
      handoff: guest.handoff,
    );
  }

  int? get _percent {
    final r = controls.value?.r;
    if (r == null) return null;
    final part = r.fractionAt(r.href, r.offset);
    return part == null ? null : (part * 100).floor().clamp(0, 100);
  }

  int? get _fastest => switch (controls.value?.r) {
    final r? => r.playback.mobilePace ? r.look.phoneTop : r.look.top,
    null => null,
  };

  Future<void> _catchUp(ReadingSession r) async {
    final there = await r.journal.elsewhere();
    if (there == null || r.closed) return;
    r.journal.take(there);
    await r.useRemote();
  }

  static bool _onlyDrifted(Json before, Json now) {
    if (now['playing'] != true) return false;
    const drifts = {'offset', 'percent', 'saved', 'bookmarked'};
    return now.keys
        .followedBy(before.keys)
        .where((key) => !drifts.contains(key))
        .every((key) => _still(before[key]) == _still(now[key]));
  }

  static String _still(Object? value) =>
      value is Map ? '${{...value}..remove('positionMs')}' : '$value';

  bool _leapt(wire.DisplayStateInput next) {
    final before = _told?.film, now = next.film;
    if (before == null || now == null) return false;
    final gone = (_clock.elapsed - _toldAt).inMilliseconds;
    return (now.positionMs - before.positionMs - gone).abs() > 1500;
  }

  Duration _due(wire.DisplayStateInput next) {
    final told = _told?.toJson();
    if (told == null) return Duration.zero;
    if (_leapt(next) || !_onlyDrifted(told, next.toJson())) {
      return Duration.zero;
    }
    final rest = _toldAt + _drift - _clock.elapsed;
    return rest.isNegative ? Duration.zero : rest;
  }

  Future<void> tell({bool anyway = false}) async {
    if (_closed || _away || _older || !api.isDisplay) return;
    if (_telling) {
      _again = true;
      return;
    }
    final state = snapshot();
    if (!anyway) {
      if ('${_told?.toJson()}' == '${state.toJson()}') return;
      final rest = _due(state);
      if (rest > Duration.zero) {
        if (_later?.isActive != true) _later = Timer(rest, _changed);
        return;
      }
    }
    _telling = true;
    try {
      await ApiCalls(api).putDisplayState(body: state);
      _told = state;
      _toldAt = _clock.elapsed;
    } on ApiFailure catch (e) {
      if (olderServer(e)) {
        _older = true;
      } else if (!e.signedOut) {
        _later?.cancel();
        _later = Timer(const Duration(seconds: 2), _changed);
      }
    } finally {
      _telling = false;
      if (_again) {
        _again = false;
        _changed();
      }
    }
  }

  Future<void> _listen(int turn) async {
    while (turn == _turn && !_closed && !_away) {
      final took = Stopwatch()..start();
      try {
        if (_older) {
          await _report();
          await Future<void>.delayed(
            Duration(seconds: controls.value == null ? 10 : 2),
          );
          continue;
        }
        final held = _held = Completer<void>();
        final reply = await api.call(
          Operation.getDisplayCommands,
          query: {
            'after': ?_after,
            'known': ?known?.call(),
            'wait': _server == null ? '0' : '${_wait.inSeconds}',
          },
          cancellation: held,
          requestTimeout: _wait + const Duration(seconds: 10),
        );
        if (turn != _turn) return;
        final waiting = reply.decode(wire.DisplayWaiting.fromJson);
        _failed = 0;
        ai.value = LentAi.told(on: waiting.ai, byUse: waiting.aiByUse);
        if (waiting.changed case final mark?) changed?.call(mark);
        final met = _server == null;
        if (_server != waiting.server) {
          _server = waiting.server;
          _takes = waiting.takes ?? const [];
          guest.takesHandoffs = _takes.contains('handoff');
          if (!met) unawaited(tell(anyway: true));
          _changed();
        }
        if (waiting.commands.isNotEmpty) phone.value = true;
        for (final command in waiting.commands) {
          _after = command.id;
          if (_done.add(command.id)) await _carryOut(command.action);
          if (turn != _turn) return;
        }
        if (_done.length > 200) _done.removeAll(_done.take(100).toList());
        if (!met && waiting.commands.isEmpty && took.elapsed.inSeconds < 1) {
          await Future<void>.delayed(const Duration(seconds: 1));
        }
      } on ApiFailure catch (e) {
        if (turn != _turn || e.signedOut) return;
        if (!_older && olderServer(e)) {
          _older = true;
          continue;
        }
        _failed++;
        await Future<void>.delayed(
          Duration(seconds: math.min(10, 1 << math.min(_failed - 1, 4))),
        );
      }
    }
  }

  Future<void> _report() async {
    final now = controls.value?.now;
    final reply = await api.get(
      Operation.putDisplayNow,
      body: {
        'mode': now == null ? 'home' : wayWord(now.way),
        if (now != null) ...{
          'bookId': now.book,
          'editionId': now.edition,
          'title': now.title,
          'chapter': ?now.chapter,
          'href': now.href,
          'offset': now.offset,
          if (now.way != ReadingWay.page) 'playing': now.playing,
        },
      },
    );
    for (final command in (reply['commands'] as List? ?? []).cast<Json>()) {
      await _carryOut(command['action'] as String);
    }
  }

  bool get _covered => current != null && visible?.call() != true;

  Future<void> _carryOut(String action) async {
    final at = action.indexOf(':');
    final word = at < 0 ? action : action.substring(0, at);
    final rest = at < 0 ? '' : action.substring(at + 1);
    try {
      switch (word) {
        case 'show':
          guest.show(rest == 'none' ? null : rest);
        case 'hear':
          guest.hear(on: rest == 'on');
        case 'took':
          guest.took(rest);
        case 'key':
          await _press(rest);
        case 'open':
          guest.leave(goOn: false);
          final split = rest.indexOf(':');
          final id = split < 0 ? rest : rest.substring(0, split);
          final way = split < 0 ? null : rest.substring(split + 1);
          final plays = way == _goesOn;
          await _open(id, plays ? ReadingWay.listen : _ways[way], plays: plays);
        case 'watch':
          guest.leave(goOn: false);
          await watch?.call(rest);
        case 'text':
          final split = rest.indexOf(':');
          typing.write(rest.substring(0, split), rest.substring(split + 1));
        case 'submit':
          typing.submit(rest);
        case 'settle':
          unawaited(_settle());
        default:
          await _control(word, rest);
      }
    } on Object catch (_) {}
  }

  Future<void> _press(String key) async {
    if (key != 'home') return _screen.press(key);
    guest.leave(goOn: false);
    goHome?.call();
  }

  Future<void> _open(String id, ReadingWay? way, {required bool plays}) async {
    final here = controls.value;
    if (here == null || here.now.book != id || current == null) {
      return open(id, way, plays: plays);
    }
    await _catchUp(here.r);
    if (way != null) here.opensIn(way, plays: plays);
  }

  Future<void> _settle() async {
    if (_film case final film?) {
      await film.does('settle', '');
      return tell(anyway: true);
    }
    final here = controls.value;
    if (here == null) return;
    here.pause();
    try {
      await here.keepPlace();
    } on ApiFailure catch (_) {}
    await tell(anyway: true);
  }

  Future<void> _control(String word, String rest) async {
    if (guest.open) {
      if (word == 'pause') return guest.stayPaused();
      guest.leave();
    }
    if (_film case final film?) return film.does(word, rest);
    final here = controls.value;
    if (here == null) return;
    final asking = here.r.openOver.asking.value;
    const over = {'play', 'card', 'uncard'};
    if (_covered && !(asking && over.contains(word))) return;
    switch (word) {
      case 'card':
        if (TvCard.read(rest) case final card?) here.shows?.call(card);
      case 'uncard':
        here.shows?.call(null);
      case 'next':
        here.nextPage();
      case 'previous':
        here.previousPage();
      case 'play':
        here.play();
      case 'pause':
        here.pause();
      case 'back':
        here.back();
      case 'forward':
        here.forward();
      case 'speed':
        final speed = int.parse(rest);
        here.setSpeed(here.way == ReadingWay.listen ? speed / 100 : speed);
      case 'mode':
        if (_ways[rest] case final way?) here.turnTo(way);
      case 'chapter':
        await here.goToChapter(int.parse(rest));
      case 'place':
        final split = rest.indexOf(':');
        await here.goTo(
          rest.substring(split + 1),
          int.parse(rest.substring(0, split)),
        );
      case 'size':
        rest == 'up' ? here.largerText() : here.smallerText();
      case 'bookmark':
        await here.bookmark(on: rest == 'on');
    }
  }
}
