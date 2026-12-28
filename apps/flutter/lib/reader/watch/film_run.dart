import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../../data/films.dart';
import '../../data/watching.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import 'film_hands.dart';
import 'film_on_tv.dart';
import 'film_outside.dart';

class FilmRun with WidgetsBindingObserver {
  FilmRun(this.session, this.watching)
    : hands = FilmHands(single: session.filmSeats.single);
  final LibrarySession session;
  final Watching watching;
  final FilmHands hands;
  late final _outside = FilmOutside(
    FilmOnTv(watching, resume: () => unawaited(watching.resume())),
    session.films,
    session.sounding,
  );
  final _done = Completer<void>();
  bool _away = false, _left = false, _closed = false, _follows = false;
  bool _small = false, _upright = false;

  bool get small => _small;
  bool get minimizes => !watching.trailer && !_left;

  void start(
    VideoCard card, {
    bool trailer = false,
    bool beginning = false,
    bool rests = false,
    Duration? from,
  }) {
    WidgetsBinding.instance.addObserver(this);
    session.sounding
      ..hush()
      ..addListener(_yield);
    watching.addListener(_goesOn);
    unawaited(
      watching.start(
        card,
        trailer: trailer,
        beginning: beginning,
        rests: rests,
        at: from,
      ),
    );
  }

  void speak(ReaderStrings words) => _outside.speak(words);

  void sit() {
    if (minimizes) session.filmRun.value = this;
  }

  void minimize({required bool upright}) {
    if (!minimizes) return;
    _small = true;
    sit();
    if (upright) {
      _upright = true;
      unawaited(
        SystemChrome.setPreferredOrientations([DeviceOrientation.portraitUp]),
      );
    }
    _goesOn();
  }

  void stow() => hands.stow(at: _small ? session.filmSeats.place : null);

  void expand() {
    _small = false;
    _turnFreely();
  }

  void _turnFreely() {
    if (!_upright) return;
    _upright = false;
    unawaited(SystemChrome.setPreferredOrientations([]));
  }

  Future<void> toggle() {
    if (watching.trouble != null) return watching.again();
    final runs = watching.playing || watching.state == FilmState.waiting;
    if (!runs) session.sounding.hush();
    return watching.over && watching.next != null
        ? watching.playNext()
        : watching.toggle();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    switch (state) {
      case AppLifecycleState.resumed:
        _away = false;
      case AppLifecycleState.hidden || AppLifecycleState.paused:
        if (_away) return;
        _away = true;
        unawaited(watching.pause());
      case AppLifecycleState.inactive || AppLifecycleState.detached:
        return;
    }
  }

  void _goesOn() {
    if (!watching.over) return;
    _follows |= watching.next != null;
    if (!_small || watching.next != null && !watching.asks) return;
    scheduleMicrotask(() {
      if (_small) unawaited(close());
    });
  }

  void _yield() {
    if (session.sounding.on) unawaited(watching.pause());
  }

  bool leave() {
    if (!_left) _leave();
    return !watching.trailer &&
        session.lastFilm.card?.work == watching.card?.work;
  }

  void _leave() {
    _left = true;
    _small = false;
    _turnFreely();
    unawaited(watching.pause());
    final card = watching.card, length = watching.length;
    if (card != null && !watching.trailer && watching.ran) {
      session.lastFilm.left(
        card,
        watching.over ? length ?? watching.at : watching.at,
        length,
        watching.next,
        follows: _follows,
        settled: _done.future,
      );
    }
    if (session.filmRun.value == this) session.filmRun.value = null;
  }

  Future<void> close() {
    if (_closed) return _done.future;
    leave();
    _closed = true;
    _outside.dispose();
    session.sounding.removeListener(_yield);
    watching.removeListener(_goesOn);
    WidgetsBinding.instance.removeObserver(this);
    hands.dispose();
    unawaited(watching.finish().whenComplete(_done.complete));
    return _done.future;
  }
}
