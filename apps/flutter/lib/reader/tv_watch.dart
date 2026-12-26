import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../data/api.dart';
import '../data/remote.dart';

class TvWatch extends ChangeNotifier {
  TvWatch(Api api, {bool offline = false})
    : _remote = RemoteControl(api),
      _barred = offline || api.isDisplay;

  static const wait = Duration(seconds: 25), silence = Duration(seconds: 30);
  static const _often = Duration(seconds: 2), _seldom = Duration(seconds: 15);

  final RemoteControl _remote;
  final bool _barred;
  bool input = false;
  String? Function()? known;
  void Function(String mark)? changed;
  AppLifecycleListener? _life;
  Completer<void>? _held;
  Completer<void>? _rest;
  List<RemoteNow> _all = const [];
  String? _version;
  Object? _failure;
  int _turn = 0, _closeUp = 0, _failed = 0;
  bool _running = false, _away = false, _closed = false;
  bool _older = false, _silent = false;
  Timer? _hearing;

  List<RemoteNow> get all => _all;
  Object? get failure => _failed > 1 ? _failure : null;
  bool get _reached => !_silent && _failed < 2;
  Iterable<RemoteNow> get on =>
      _reached ? _all.where((tv) => tv.live) : const [];
  Iterable<RemoteNow> get reading => on.where((tv) => tv.reading);
  RemoteNow? named(String id) => _all.where((tv) => tv.id == id).firstOrNull;

  bool get _wanted => hasListeners && !_away && !_closed && !_barred;

  @override
  void addListener(VoidCallback listener) {
    super.addListener(listener);
    _life ??= _follows();
    look();
  }

  AppLifecycleListener _follows() {
    _away = switch (WidgetsBinding.instance.lifecycleState) {
      AppLifecycleState.hidden ||
      AppLifecycleState.paused ||
      AppLifecycleState.detached => true,
      _ => false,
    };
    return AppLifecycleListener(onHide: _leave, onShow: _return);
  }

  @override
  void removeListener(VoidCallback listener) {
    super.removeListener(listener);
    if (!hasListeners) _stop();
  }

  void lookClosely(VoidCallback listener) {
    _closeUp++;
    addListener(listener);
  }

  void lookAway(VoidCallback listener) {
    _closeUp--;
    removeListener(listener);
  }

  void look() {
    _begin();
    _wake();
  }

  void _leave() {
    _away = true;
    _stop();
  }

  void _return() {
    _away = false;
    _failed = 0;
    look();
  }

  void _begin() {
    if (_running || !_wanted) return;
    _running = true;
    _listen();
    unawaited(_follow(++_turn));
  }

  void _listen() {
    _hearing?.cancel();
    _hearing = Timer(silence, () {
      _silent = true;
      notifyListeners();
    });
  }

  void _stop() {
    _hearing?.cancel();
    _turn++;
    _running = false;
    _version = null;
    final held = _held;
    _held = null;
    if (held != null && !held.isCompleted) held.complete();
    _wake();
  }

  void _wake() {
    final rest = _rest;
    _rest = null;
    if (rest != null && !rest.isCompleted) rest.complete();
  }

  Future<void> _pause(Duration time) async {
    final rest = _rest = Completer<void>();
    final timer = Timer(time, () {
      if (!rest.isCompleted) rest.complete();
    });
    await rest.future;
    timer.cancel();
  }

  Future<void> _follow(int turn) async {
    while (turn == _turn && _wanted) {
      final took = Stopwatch()..start();
      final before = _version;
      try {
        if (_older) {
          final all = await _remote.askedOneByOne();
          if (turn != _turn) return;
          _show(all, null);
          await _pause(_closeUp > 0 ? _often : _seldom);
          continue;
        }
        final held = _held = Completer<void>();
        final news = await _remote.waitForNews(
          after: before,
          known: known?.call(),
          wait: wait,
          input: input,
          cancellation: held,
        );
        if (turn != _turn) return;
        _show(news.tvs, news.version);
        if (news.changed case final mark?) changed?.call(mark);
        if (news.version == before && took.elapsed < _often) {
          await _pause(_seldom);
        }
      } on ApiFailure catch (e) {
        if (turn != _turn) return;
        if (!_older && olderServer(e)) {
          _older = true;
          continue;
        }
        if (e.signedOut) break;
        _failure = e;
        _failed++;
        if (_failed == 2) notifyListeners();
        await _pause(
          Duration(seconds: math.min(10, 1 << math.min(_failed, 4))),
        );
      }
    }
    if (turn == _turn) _running = false;
  }

  void _show(List<RemoteNow> all, String? version) {
    _silent = false;
    _listen();
    _all = all;
    _version = version;
    _failed = 0;
    _failure = null;
    notifyListeners();
  }

  Future<RemoteNow?> settled(String id, {required Duration within}) async {
    final asked = Completer<RemoteNow?>();
    final before = named(id);
    void heard() {
      final now = named(id);
      if (asked.isCompleted || now == null || identical(now, before)) return;
      if (now.saved && !now.playing) asked.complete(now);
    }

    lookClosely(heard);
    final timer = Timer(within, () {
      if (!asked.isCompleted) asked.complete(null);
    });
    try {
      return await asked.future;
    } finally {
      timer.cancel();
      lookAway(heard);
    }
  }

  @override
  void dispose() {
    _closed = true;
    _stop();
    _life?.dispose();
    super.dispose();
  }
}
